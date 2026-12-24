//! **L'après en différence** (DIFFERENCE-1, fiche 325) : le surcoût de l'après ne dépend que de
//! ce qui change ; tout se relit au bit près ; la salle garde la forme entière.

use super::super::geste::{ecrire_partage, lire_partage, Geste};
use super::super::{contenu_geste, lire_geste};
use super::{differer, refaire};
use crate::persist::bytes::{Reader, Reste};
use crate::persist::{au_plus_petit_schema, APRES_EN_DIFFERENCE_DEPUIS, SCHEMA_ECRIT_AU_MOINS};
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Slot, Transaction};
use crate::types::Annotation;

fn texte(lettres: usize, hauteur: f64) -> Annotation {
    let mut t = Annotation::text("t", 10.0, 20.0, "é".repeat(lettres));
    if let Annotation::Text { height, .. } = &mut t {
        *height = Some(hauteur);
    }
    t
}

fn geste(avant: Option<Annotation>, apres: Option<Annotation>) -> Geste {
    Geste {
        instant: 1,
        auteur: 2,
        transaction: Transaction {
            edits: vec![Edit::Annotation {
                board: "main".into(),
                slot: Slot {
                    index: 0,
                    before: avant.map(Box::new),
                    after: apres.map(Box::new),
                },
            }],
        },
    }
}

/// Refait l'après depuis sa différence, comme la lecture.
fn aller_retour(avant: &[u8], apres: &[u8]) -> Vec<u8> {
    let refaire_depuis = |chercher| {
        let d = differer(avant, apres, chercher);
        let mut r = Reader::new(&d);
        let refait = refaire(&mut r, avant).expect("se refait");
        assert_eq!(r.remaining(), 0, "toute la différence est lue");
        refait
    };
    assert_eq!(
        refaire_depuis(false),
        apres,
        "sans chercher dans le milieu aussi"
    );
    refaire_depuis(true)
}

#[test]
fn difference_1_chaque_forme_se_refait_a_l_octet() {
    let long: Vec<u8> = (0..5_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let mut milieu = long.clone();
    milieu.splice(2_000..2_010, b"tout neuf, au milieu".iter().copied());
    let mut deplace = long[2_500..].to_vec();
    deplace.extend_from_slice(&long[..2_500]);
    for (avant, apres) in [
        (&long[..], &long[..]),
        (&long[..], &milieu[..]),
        (&long[..], &deplace[..]),
        (&long[..], &b"rien de commun"[..]),
        (&b""[..], &long[..]),
        (&long[..], &b""[..]),
        (&b"abc"[..], &b"abd"[..]),
    ] {
        assert_eq!(aller_retour(avant, apres), apres);
    }
}

/// **L'épreuve du coût** : changer la hauteur d'un texte coûte le même petit surcoût, qu'il ait
/// dix lettres ou cent mille — l'avant reste entier, l'après ne coûte que ce qui change.
#[test]
fn difference_2_le_surcout_de_l_apres_ne_depend_pas_de_la_longueur() {
    for lettres in [10, 1_000, 100_000] {
        let seul = contenu_geste(&geste(Some(texte(lettres, 50.0)), None)).len();
        let g = geste(Some(texte(lettres, 50.0)), Some(texte(lettres, 72.0)));
        let contenu = contenu_geste(&g);
        let surcout = contenu.len() - seul;
        assert!(
            surcout <= 24,
            "{lettres} lettres : l'après coûte {surcout} octets"
        );
        assert_eq!(lire_geste(&contenu).expect("se relit"), g);
        let schema = u16::from_le_bytes([contenu[0], contenu[1]]);
        assert_eq!(
            schema, APRES_EN_DIFFERENCE_DEPUIS,
            "le geste qui y gagne l'exige"
        );
    }
}

/// Un nœud posé ou retiré n'a pas les deux : sa case s'écrit comme avant, et n'exige rien.
#[test]
fn difference_3_un_noeud_pose_ou_retire_reste_au_plus_petit_schema() {
    let t = Annotation::text("a", 0.0, 0.0, "un");
    for g in [geste(None, Some(t.clone())), geste(Some(t), None)] {
        let contenu = contenu_geste(&g);
        let schema = u16::from_le_bytes([contenu[0], contenu[1]]);
        assert_eq!(schema, SCHEMA_ECRIT_AU_MOINS);
        assert_eq!(lire_geste(&contenu).expect("se relit"), g);
    }
}

/// **La salle garde la forme entière** : sa lettre ne monte pas au schéma de la différence, et
/// l'après y est entier — la bêta 6 d'un téléphone la lit encore.
#[test]
fn difference_4_la_salle_garde_l_apres_entier() {
    let g = geste(Some(texte(10_000, 50.0)), Some(texte(10_000, 72.0)));
    let partage = GestePartage {
        editions: (g.transaction.edits.iter().cloned())
            .map(EditionPartagee::Telle)
            .collect(),
    };
    let (schema, octets) = au_plus_petit_schema(|w| ecrire_partage(w, &partage));
    assert_eq!(schema, SCHEMA_ECRIT_AU_MOINS);
    assert!(octets.len() > 2 * 10_000, "l'avant et l'après entiers");
    let mut r = Reader::new(&octets);
    assert_eq!(lire_partage(&mut r, schema).expect("se relit"), partage);
}

/// Une différence lue sous un schéma qui ne la connaît pas est une corruption, pas un après.
#[test]
fn difference_5_le_marqueur_de_la_difference_n_existe_qu_a_son_schema() {
    let g = geste(Some(texte(1_000, 50.0)), Some(texte(1_000, 72.0)));
    let mut contenu = contenu_geste(&g);
    contenu[0..2].copy_from_slice(&(APRES_EN_DIFFERENCE_DEPUIS - 1).to_le_bytes());
    assert!(lire_geste(&contenu).is_err());
}

/// **La forme la plus courte des deux** : un après sans rien de commun avec son avant reste
/// entier, même au schéma de la différence ; un après presque égal passe en différence.
#[test]
fn difference_6_l_ecrivain_prend_la_forme_la_plus_courte() {
    let ecrit = |avant: &[u8], apres: &[u8]| {
        let mut w = crate::persist::bytes::Writer::au_schema(APRES_EN_DIFFERENCE_DEPUIS);
        w.u8(1);
        w.raw(avant);
        let marque = w.octets().len();
        w.u8(1);
        w.raw(apres);
        super::raccourcir_l_apres(&mut w, 1..marque, marque);
        w.into_bytes()[marque..].to_vec()
    };
    let neuf: Vec<u8> = (0..64u8).map(|i| i.wrapping_mul(37) ^ 0x5a).collect();
    let entier = ecrit(b"un avant court", &neuf);
    assert_eq!(entier[0], 1, "entier");
    assert_eq!(&entier[1..], &neuf[..]);
    assert_eq!(
        ecrit(b"un avant courT", b"un avant court")[0],
        2,
        "en différence"
    );
    // Au plus petit schéma, l'après reste entier ; le geste exige le schéma de la différence dès
    // qu'elle gagne — même quand seul le milieu le prouve (deux moitiés échangées).
    let moitie: Vec<u8> = (0..200u32).map(|i| (i * 13 % 251) as u8).collect();
    let autre: Vec<u8> = (0..200u32).map(|i| (i * 29 % 241) as u8 ^ 0x80).collect();
    let avant = [&moitie[..], &autre[..]].concat();
    let apres = [&autre[..], &moitie[..]].concat();
    let mut w = crate::persist::bytes::Writer::au_schema(SCHEMA_ECRIT_AU_MOINS);
    w.u8(1);
    w.raw(&avant);
    let marque = w.octets().len();
    w.u8(1);
    w.raw(&apres);
    super::raccourcir_l_apres(&mut w, 1..marque, marque);
    assert_eq!(w.exige(), Some(APRES_EN_DIFFERENCE_DEPUIS));
    assert_eq!(
        &w.into_bytes()[marque..],
        &[&[1u8][..], &apres[..]].concat()[..]
    );
}

/// **Chaque copie commence où le morceau commence** : deux moitiés échangées, de longueurs que
/// les blocs de huit ne tombent pas juste, se disent en deux copies — sa longueur (2 octets) et
/// deux pas avec leur décalage (4 et 3), rien de neuf.
#[test]
fn difference_7_deux_moities_echangees_tiennent_en_deux_copies() {
    let moitie: Vec<u8> = (0..203u32).map(|i| (i * 13 % 251) as u8).collect();
    let autre: Vec<u8> = (0..197u32).map(|i| (i * 29 % 241) as u8 ^ 0x80).collect();
    let avant = [&moitie[..], &autre[..]].concat();
    let apres = [&autre[..], &moitie[..]].concat();
    assert_eq!(aller_retour(&avant, &apres), apres);
    assert_eq!(differer(&avant, &apres, true).len(), 9);
}

/// 🐞 302 — **quelques octets n'en font pas naître des millions** : l'avant recopié une fois est gratuit, chaque copie de
/// plus se paie, et ce que l'ouverture ne peut plus payer se refuse avant de naître.
#[test]
fn dilatation_302_recopier_l_avant_se_paie() {
    let avant = [7u8; 1000];
    let recopie = |fois: usize| {
        let mut w = crate::persist::bytes::Writer::new();
        w.uvarint((avant.len() * fois) as u64);
        (0..fois).for_each(|_| super::copier(&mut w, 0, avant.len()));
        w.into_bytes()
    };
    let lire = |fois, reste| {
        let octets = recopie(fois);
        let mut r = Reader::avec(&octets, Reste::de(reste));
        let refait = refaire(&mut r, &avant).map(|a| a.len());
        (refait.ok(), r.reste())
    };
    let rien = Reste::de(0);
    assert_eq!(
        lire(1, 0),
        (Some(1000), rien),
        "l'avant est dans le fichier"
    );
    assert_eq!(lire(4, 3000), (Some(4000), rien), "payé");
    let (refait, reste) = lire(4, 2999);
    assert!(refait.is_none() && reste.depasse());
    // Une longueur que rien ne porte se refuse avant la première copie.
    let mut w = crate::persist::bytes::Writer::new();
    w.uvarint(1 << 40);
    super::copier(&mut w, 0, avant.len());
    let octets = w.into_bytes();
    let mut r = Reader::new(&octets);
    assert!(refaire(&mut r, &avant).is_err() && r.reste().depasse());
}
