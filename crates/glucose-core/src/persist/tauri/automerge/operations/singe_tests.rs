//! Les épreuves du singe : des morceaux bâtis à la main, octet par octet, pour que chaque
//! colonne de `operations.rs` se lise à sa place.

use super::*;
use crate::persist::tauri::automerge::Budget;

fn uleb(mut n: u64) -> Vec<u8> {
    let mut o = Vec::new();
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            o.push(b);
            return o;
        }
        o.push(b | 0x80);
    }
}

fn sleb(mut n: i64) -> Vec<u8> {
    let mut o = Vec::new();
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if (n == 0 && b & 0x40 == 0) || (n == -1 && b & 0x40 != 0) {
            o.push(b);
            return o;
        }
        o.push(b | 0x80);
    }
}

/// Une plage littérale d'entiers non signés.
fn lit(valeurs: &[u64]) -> Vec<u8> {
    let mut o = sleb(-(valeurs.len() as i64));
    for v in valeurs {
        o.extend(uleb(*v));
    }
    o
}

/// Une plage littérale de deltas (entiers signés).
fn lit_d(valeurs: &[i64]) -> Vec<u8> {
    let mut o = sleb(-(valeurs.len() as i64));
    for v in valeurs {
        o.extend(sleb(*v));
    }
    o
}

fn lit_s(valeurs: &[&str]) -> Vec<u8> {
    let mut o = sleb(-(valeurs.len() as i64));
    for v in valeurs {
        o.extend(uleb(v.len() as u64));
        o.extend(v.as_bytes());
    }
    o
}

/// Un nul répété `n` fois.
fn nuls(n: u64) -> Vec<u8> {
    let mut o = vec![0];
    o.extend(uleb(n));
    o
}

fn tampon(cols: &[(u64, Vec<u8>)]) -> (Vec<(u64, u64)>, Vec<u8>) {
    let table = cols.iter().map(|(s, o)| (*s, o.len() as u64)).collect();
    let donnees = cols.iter().flat_map(|(_, o)| o.clone()).collect();
    (table, donnees)
}

fn lire_cols(
    cols: &[(u64, Vec<u8>)],
    forme: &Forme,
    auteurs: &[u32],
) -> Result<Vec<Op>, CoreError> {
    let (table, donnees) = tampon(cols);
    let c = Colonnes::decouper(&table, &donnees, Some(&mut Budget::entier()))?;
    lire(&c, forme, auteurs, &mut Budget::entier())
}

fn id(compteur: u64, auteur: u32) -> OpId {
    OpId { compteur, auteur }
}

#[test]
fn test_un_delta_deduit_ses_identifiants_et_lit_ses_predecesseurs() {
    let cols = [
        (spec::ACTION, lit(&[1, 1])),
        (spec::CLE_CHAINE, lit_s(&["a", "b"])),
        (spec::INSERTION, vec![1, 1]),
        (spec::VALEUR_META, lit(&[0x13, 0x26])),
        (spec::VALEUR, [vec![5], b"hi".to_vec()].concat()),
        (spec::PRED_GROUPE, lit(&[1, 0])),
        (spec::PRED_AUTEUR, lit(&[0])),
        (spec::PRED_COMPTEUR, lit_d(&[3])),
    ];
    let ops = lire_cols(&cols, &Forme::Delta { start_op: 10 }, &[7]).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].id, id(10, 7));
    assert_eq!(ops[1].id, id(11, 7));
    assert_eq!(ops[0].objet, Objet::Racine);
    assert_eq!(ops[0].cle, Cle::Carte("a".into()));
    assert_eq!(ops[1].cle, Cle::Carte("b".into()));
    assert!(!ops[0].insertion && ops[1].insertion);
    assert_eq!(ops[0].action, 1);
    assert_eq!(ops[0].valeur, Primitive::Entier(5));
    assert_eq!(ops[1].valeur, Primitive::Texte("hi".into()));
    assert_eq!(ops[0].liens, vec![id(3, 7)]);
    assert!(ops[1].liens.is_empty());
}

#[test]
fn test_un_document_ecrit_ses_identifiants_ses_objets_ses_cles_et_ses_successeurs() {
    let cols = [
        (spec::ACTION, lit(&[0, 1])),
        (spec::ID_AUTEUR, lit(&[1, 0])),
        (spec::ID_COMPTEUR, lit_d(&[5, 1])),
        // Ligne 0 : la racine ; ligne 1 : l'objet créé par (5, auteur local 1).
        (spec::OBJ_AUTEUR, [nuls(1), lit(&[1])].concat()),
        (spec::OBJ_COMPTEUR, [nuls(1), lit(&[5])].concat()),
        // Ligne 0 : la clé « k » ; ligne 1 : l'élément (7, auteur local 1).
        (spec::CLE_CHAINE, [lit_s(&["k"]), nuls(1)].concat()),
        (spec::CLE_AUTEUR, [nuls(1), lit(&[1])].concat()),
        (spec::CLE_COMPTEUR, [nuls(1), lit_d(&[7])].concat()),
        (spec::INSERTION, vec![1, 1]),
        // Ligne 0 : aucun successeur ; ligne 1 : (3, local 0) et (5, local 1).
        (spec::SUCC_GROUPE, lit(&[0, 2])),
        (spec::SUCC_AUTEUR, lit(&[0, 1])),
        (spec::SUCC_COMPTEUR, lit_d(&[3, 2])),
    ];
    let ops = lire_cols(&cols, &Forme::Document, &[4, 5]).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].id, id(5, 5));
    assert_eq!(ops[1].id, id(6, 4));
    assert_eq!(ops[0].objet, Objet::Racine);
    assert_eq!(ops[1].objet, Objet::Cree(id(5, 5)));
    assert_eq!(ops[0].cle, Cle::Carte("k".into()));
    assert_eq!(ops[1].cle, Cle::Element(id(7, 5)));
    assert!(!ops[0].insertion && ops[1].insertion);
    assert_eq!(ops[0].action, 0);
    assert_eq!(ops[1].action, 1);
    assert_eq!(ops[0].valeur, Primitive::Nul);
    assert!(ops[0].liens.is_empty());
    assert_eq!(ops[1].liens, vec![id(3, 4), id(5, 5)]);
}

#[test]
fn test_la_tete_et_un_objet_de_compteur_nul() {
    let cols = [
        (spec::ACTION, lit(&[1])),
        (spec::CLE_COMPTEUR, lit_d(&[0])),
        // Un auteur d'objet avec un compteur nul : c'est la racine.
        (spec::OBJ_AUTEUR, lit(&[0])),
        (spec::OBJ_COMPTEUR, lit(&[0])),
    ];
    let ops = lire_cols(&cols, &Forme::Delta { start_op: 1 }, &[9]).unwrap();
    assert_eq!(ops[0].cle, Cle::Tete);
    assert_eq!(ops[0].objet, Objet::Racine);
}

#[test]
fn test_chaque_refus_dit_son_nom() {
    let delta = Forme::Delta { start_op: 1 };
    let dit = |r: Result<Vec<Op>, CoreError>| format!("{:?}", r.expect_err("une erreur"));
    // Aucune clé.
    let e = dit(lire_cols(&[(spec::ACTION, lit(&[1]))], &delta, &[0]));
    assert!(e.contains("sans clé"), "{e}");
    // Un auteur hors de la table.
    let e = dit(lire_cols(&[(spec::ACTION, lit(&[1]))], &delta, &[]));
    assert!(e.contains("auteur"), "{e}");
    // Un objet avec un auteur mais sans compteur.
    let cols = [
        (spec::ACTION, lit(&[1])),
        (spec::CLE_CHAINE, lit_s(&["k"])),
        (spec::OBJ_AUTEUR, lit(&[0])),
    ];
    let e = dit(lire_cols(&cols, &delta, &[0]));
    assert!(e.contains("objet sans compteur"), "{e}");
    // Une opération sans action.
    let cols = [(spec::CLE_CHAINE, lit_s(&["k"])), (spec::ACTION, nuls(1))];
    let e = dit(lire_cols(&cols, &delta, &[0]));
    assert!(e.contains("sans action"), "{e}");
    // Un compteur d'identifiant négatif, puis absent, dans un document.
    for ids in [lit_d(&[-1]), nuls(1)] {
        let cols = [
            (spec::ACTION, lit(&[1])),
            (spec::CLE_CHAINE, lit_s(&["k"])),
            (spec::ID_AUTEUR, lit(&[0])),
            (spec::ID_COMPTEUR, ids),
        ];
        let e = dit(lire_cols(&cols, &Forme::Document, &[0]));
        assert!(e.contains("compteur"), "{e}");
    }
    // Un compteur de delta qui déborde à la deuxième ligne.
    let cols = [
        (spec::ACTION, lit(&[1, 1])),
        (spec::CLE_CHAINE, lit_s(&["k", "l"])),
    ];
    let e = dit(lire_cols(&cols, &Forme::Delta { start_op: u64::MAX }, &[0]));
    assert!(e.contains("démesuré"), "{e}");
}

#[test]
fn test_les_colonnes_absentes_sont_vides_et_les_annonces_demesurees_refusees() {
    let (table, donnees) = tampon(&[(spec::ACTION, lit(&[1]))]);
    let c = Colonnes::decouper(&table, &donnees, None).unwrap();
    assert_eq!(c.octets(spec::ACTION), lit(&[1]).as_slice());
    assert!(c.octets(spec::VALEUR).is_empty());
    // Une table qui annonce plus d'octets qu'il n'y en a.
    assert!(Colonnes::decouper(&[(spec::ACTION, 99)], &[1, 2], None).is_err());
    // Un nombre d'opérations qui dépasse la mémoire.
    let enorme = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01, 0x01];
    let (table, donnees) = tampon(&[(spec::ACTION, [vec![0x01], enorme.to_vec()].concat())]);
    let c = Colonnes::decouper(&table, &donnees, None).unwrap();
    assert!(lire(&c, &Forme::Document, &[], &mut Budget::entier()).is_err());
}

#[test]
fn test_une_colonne_compressee_se_decompresse_dans_un_document_seulement() {
    let brut = lit(&[1, 1]);
    // Un bloc DEFLATE « stocké » : la colonne en clair, précédée de sa longueur.
    let n = brut.len() as u16;
    let mut zip = vec![0x01];
    zip.extend(n.to_le_bytes());
    zip.extend((!n).to_le_bytes());
    zip.extend(&brut);
    let table = [(spec::ACTION | BIT_DEFLATE, zip.len() as u64)];
    let c = Colonnes::decouper(&table, &zip, Some(&mut Budget::entier())).unwrap();
    assert_eq!(c.octets(spec::ACTION), brut.as_slice());
    // Dans un delta, le format l'interdit.
    let e = Colonnes::decouper(&table, &zip, None)
        .err()
        .expect("refusé");
    assert!(format!("{e:?}").contains("interdit"));
    // Des octets qui ne sont pas du DEFLATE.
    let table_courte = [(spec::ACTION | BIT_DEFLATE, 3)];
    let e2 = Colonnes::decouper(
        &table_courte,
        &[0xff, 0xff, 0xff],
        Some(&mut Budget::entier()),
    )
    .err()
    .expect("refusé");
    assert!(format!("{e2:?}").contains("ne se décompresse pas"));
}

/// **🐞 159 : une seule opération annonce un milliard de liens** — refusée par le budget avant
/// que ses liens ne se réservent, et sans rien payer.
#[test]
fn test_bug_159_un_milliard_de_liens_annonces_est_refuse() {
    let cols = [
        (spec::ACTION, lit(&[1])),
        (spec::CLE_CHAINE, lit_s(&["a"])),
        (spec::PRED_GROUPE, lit(&[1_000_000_000])),
    ];
    let (table, donnees) = tampon(&cols);
    let c = Colonnes::decouper(&table, &donnees, None).unwrap();
    let mut b = Budget::de(1 << 20);
    let e = lire(&c, &Forme::Delta { start_op: 1 }, &[7], &mut b).expect_err("refusé");
    assert!(e.to_string().contains("importation peut tenir"), "{e}");
    assert!(b.depasse);
    assert_eq!(b.reste, (1 << 20) - std::mem::size_of::<Op>() - 1);
}

/// **Une clé répétée par le RLE se paie à chaque opération** : cent fois une chaîne de cent
/// octets coûtent dix mille octets, que la colonne n'en fasse que cent.
#[test]
fn test_bug_159_les_cles_repetees_se_paient() {
    let longue = "k".repeat(100);
    let cols = [
        (spec::ACTION, [sleb(100), uleb(1)].concat()),
        (
            spec::CLE_CHAINE,
            [sleb(100), uleb(100), longue.into_bytes()].concat(),
        ),
    ];
    let (table, donnees) = tampon(&cols);
    let c = Colonnes::decouper(&table, &donnees, None).unwrap();
    let ops = 100 * std::mem::size_of::<Op>();
    let forme = Forme::Delta { start_op: 1 };
    assert!(lire(&c, &forme, &[7], &mut Budget::de(ops + 10_000)).is_ok());
    let e = lire(&c, &forme, &[7], &mut Budget::de(ops + 9_999)).expect_err("refusé");
    assert!(e.to_string().contains("importation peut tenir"), "{e}");
}
