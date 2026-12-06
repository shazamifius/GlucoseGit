//! **Le décompte de l'attente** (cargo-mutants, 04/12 : treize mutants survivaient dans
//! `Reassemblage` et `CURSEUR_CLAIR`) : ce que la salle garde de lettres inachevées se compte à
//! l'octet près, se rend quand la lettre s'achève ou s'oublie, et ses refus tiennent à la limite.

use super::code::Code;
use super::morceaux::{
    self, associees, sceller_un, Reassemblage, ATTENTE_MAX, COUT_D_UN_MORCEAU, CURSEUR_CLAIR,
    CURSEUR_MAX, MORCEAUX_MAX,
};
use crate::persist::bytes::Writer;

fn hasard(graine: u8) -> [u8; 32] {
    std::array::from_fn(|i| graine.wrapping_mul(31).wrapping_add(i as u8))
}

/// Un nonce de test, tiré de sa graine : aucun littéral de clé ni de nonce dans les épreuves.
fn nonce_de(graine: u8) -> [u8; 12] {
    std::array::from_fn(|i| graine.wrapping_mul(17).wrapping_add(i as u8))
}

/// Un morceau forgé à la main : son nom local, son rang et son total *dits* (peut-être faux).
fn forger(code: &Code, local: &str, rang: usize, total: usize, part: &[u8]) -> (String, String) {
    let mut w = Writer::with_capacity(part.len() + 8);
    w.count(rang);
    w.count(total);
    w.raw(part);
    let mut nonce = nonce_de(rang as u8);
    nonce[..8].copy_from_slice(&(part.len() as u64 + rang as u64).to_le_bytes());
    let o = sceller_un(
        &code.cle(),
        nonce,
        &associees(&code.salle(), local),
        &w.into_bytes(),
    );
    (local.to_string(), o)
}

fn recevoir(r: &mut Reassemblage, code: &Code, m: &(String, String)) -> Result<bool, String> {
    r.recevoir(&code.cle(), &code.salle(), &m.0, &m.1)
        .map(|fin| fin.is_some())
}

#[test]
fn attente_se_compte_a_l_octet_et_se_rend_quand_la_lettre_s_acheve() {
    let code = Code::neuf(hasard(4));
    let a0 = forger(&code, "a-1_0", 0, 2, &[1; 100]);
    let a1 = forger(&code, "a-1_1", 1, 2, &[2; 40]);
    let b0 = forger(&code, "b-1_0", 0, 2, &[3; 10]);
    let mut r = Reassemblage::default();
    assert!(!recevoir(&mut r, &code, &a0).unwrap());
    assert_eq!(r.attente, 100 + COUT_D_UN_MORCEAU);
    // Le même morceau redit remplace : il ne se compte pas deux fois.
    assert!(!recevoir(&mut r, &code, &a0).unwrap());
    assert_eq!(r.attente, 100 + COUT_D_UN_MORCEAU, "un doublon se recompte");
    assert!(!recevoir(&mut r, &code, &b0).unwrap());
    assert_eq!(r.attente, 110 + 2 * COUT_D_UN_MORCEAU);
    // `a` s'achève alors que `b` est la plus récente : seule `b` reste, comptée.
    assert!(recevoir(&mut r, &code, &a1).unwrap());
    assert_eq!(
        r.attente,
        10 + COUT_D_UN_MORCEAU,
        "l'attente d'une lettre achevée n'est pas rendue"
    );
    assert_eq!(r.ordre.iter().collect::<Vec<_>>(), ["b-1"]);
    assert_eq!(r.partiels.len(), 1);
    // Une lettre seule, achevée : plus rien n'attend.
    let c0 = forger(&code, "c-1_0", 0, 1, &[5; 7]);
    assert!(recevoir(&mut r, &code, &c0).unwrap());
    assert_eq!(r.attente, 10 + COUT_D_UN_MORCEAU);
    assert_eq!(r.ordre.iter().collect::<Vec<_>>(), ["b-1"]);
}

#[test]
fn un_morceau_ment_sur_son_rang_ou_son_total_et_les_limites_tiennent() {
    let code = Code::neuf(hasard(5));
    let mut r = Reassemblage::default();
    // Son nom dit 1, son en-tête dit 0 : refusé, bien que son rang tienne dans son total.
    assert!(recevoir(&mut r, &code, &forger(&code, "x-1_1", 0, 2, &[])).is_err());
    // Rang hors du total : refusé même si le nom et l'en-tête s'accordent.
    assert!(recevoir(&mut r, &code, &forger(&code, "x-2_2", 2, 2, &[])).is_err());
    // Au plafond : 64 morceaux se reçoivent, 65 se refusent.
    let ok = recevoir(&mut r, &code, &forger(&code, "x-3_0", 0, MORCEAUX_MAX, &[]));
    assert_eq!(ok, Ok(false), "soixante-quatre morceaux sont permis");
    let trop = forger(&code, "x-4_0", 0, MORCEAUX_MAX + 1, &[]);
    assert!(
        recevoir(&mut r, &code, &trop).is_err(),
        "soixante-cinq, non"
    );
    assert_eq!(r.partiels.len(), 1, "les refus ne laissent rien");
}

/// Le plafond au morceau près : exactement `ATTENTE_MAX`, rien ne s'oublie ; un morceau de plus,
/// la plus ancienne s'oublie et l'attente se recompte sur ce qui reste.
#[test]
fn le_plafond_de_l_attente_tient_au_morceau_pres() {
    let code = Code::neuf(hasard(6));
    // Le sens du plafond, écrit en toutes lettres : deux lettres maximales de soixante-quatre mébioctets.
    assert_eq!(ATTENTE_MAX, 2 * 64 * 1024 * 1024);
    let moitie = ATTENTE_MAX / 2 - COUT_D_UN_MORCEAU;
    let a = forger(&code, "a-1_0", 0, 2, &vec![1; moitie]);
    let b = forger(&code, "b-1_0", 0, 2, &vec![2; moitie]);
    let mut r = Reassemblage::default();
    assert!(!recevoir(&mut r, &code, &a).unwrap());
    assert!(!recevoir(&mut r, &code, &b).unwrap());
    assert_eq!(r.attente, ATTENTE_MAX);
    assert_eq!(r.partiels.len(), 2, "pile au plafond, rien ne s'oublie");
    let c = forger(&code, "c-1_0", 0, 2, &[3; 5]);
    assert!(!recevoir(&mut r, &code, &c).unwrap());
    assert_eq!(r.partiels.len(), 2, "la plus ancienne s'est oubliée");
    assert!(!r.partiels.contains_key("a-1"));
    assert_eq!(
        r.attente,
        (moitie + COUT_D_UN_MORCEAU) + (5 + COUT_D_UN_MORCEAU)
    );
}

/// Ce qu'un curseur porte en clair tient, scellé, pile dans ce que la salle passe.
#[test]
fn un_curseur_plein_tient_pile_sous_la_limite_de_la_salle() {
    let code = Code::neuf(hasard(7));
    let (cle, salle) = (code.cle(), code.salle());
    let plein = morceaux::sceller_curseur(&cle, &salle, &vec![0; CURSEUR_CLAIR], nonce_de(1));
    assert_eq!(plein.len(), CURSEUR_MAX);
    let trop = morceaux::sceller_curseur(&cle, &salle, &vec![0; CURSEUR_CLAIR + 3], nonce_de(1));
    assert!(trop.len() > CURSEUR_MAX);
}
