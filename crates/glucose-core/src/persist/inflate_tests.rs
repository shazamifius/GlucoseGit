//! Les épreuves du décodeur DEFLATE sur des flux de référence, écrits par la zlib (Python,
//! `compressobj(wbits=-15)`) ou à la main, bit à bit. Ses épreuves contre `miniz_oxide`, le
//! compresseur que Glucose emploie, vivent au bureau (`tests/inflate_miniz.rs`) : le noyau n'a
//! aucune dépendance.

use super::inflate;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// **Des flux de la zlib, au code fixe** : rien, un mot, une répétition (une copie qui se
/// chevauche elle-même).
#[test]
fn inflate_lit_les_flux_de_la_zlib() {
    assert_eq!(inflate(&hex("0300"), 100).unwrap(), b"");
    assert_eq!(inflate(&hex("cb48cdc9c90700"), 100).unwrap(), b"hello");
    assert_eq!(inflate(&hex("4b4c840100"), 100).unwrap(), b"aaaaaaaaaa");
}

/// **Un bloc stocké** : sa longueur, son complément, ses octets tels quels.
#[test]
fn inflate_lit_un_bloc_stocke() {
    assert_eq!(
        inflate(&hex("010500faff68656c6c6f"), 100).unwrap(),
        b"hello"
    );
    let faux = hex("010500fbff68656c6c6f");
    assert!(inflate(&faux, 100).is_err(), "complément faux");
    assert!(inflate(&hex("010500faff6865"), 100).is_err(), "coupé");
}

/// **Tout flux malformé est refusé**, sans panique : le type 3, un flux coupé, des octets après
/// le dernier bloc, une copie d'avant le début (écrite à la main), une sortie plus grande que
/// permis.
#[test]
fn inflate_refuse_ce_qui_est_malforme() {
    assert!(inflate(&hex("07"), 100).is_err(), "type 3");
    assert!(inflate(&hex("cb48cdc9"), 100).is_err(), "coupé");
    assert!(inflate(&[], 100).is_err(), "vide");
    assert!(
        inflate(&hex("cb48cdc9c9070000"), 100).is_err(),
        "octet en trop"
    );
    assert!(
        inflate(&hex("030200"), 100).is_err(),
        "copie d'avant le début"
    );
    assert!(
        inflate(&hex("4b4c840100"), 9).is_err(),
        "dix octets pour neuf permis"
    );
    assert_eq!(
        inflate(&hex("4b4c840100"), 10).unwrap().len(),
        10,
        "dix pour dix"
    );
}

/// **Aucun octet ne fait paniquer** : chaque flux de deux octets, et chaque altération d'un
/// octet d'un flux juste — refusé ou décodé, jamais une panique ni une boucle.
#[test]
fn inflate_ne_panique_sur_rien() {
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            let _ = inflate(&[a, b], 1 << 16);
        }
    }
    let juste = hex("cb48cdc9c90700");
    for i in 0..juste.len() {
        for v in 0..=255u8 {
            let mut f = juste.clone();
            f[i] = v;
            let _ = inflate(&f, 1 << 16);
        }
    }
}

/// **Un bloc sans aucune copie** : son code des distances est vide, ce que `puff.c` permet ; la
/// zlib l'écrit ainsi (`miniz_oxide`, niveau 9, sur 48 octets de son document, fiche 340 — refusé
/// par la première version de ce décodeur).
#[test]
fn inflate_lit_un_bloc_sans_distance() {
    let c = hex("0580490ac0200c45f79ee2ed7a2e0d291452bf53ee2f64e7b7f194124e531e754c11b569f9e20bde9a87998e395b17");
    assert_eq!(inflate(&c, 48).map(|v| v.len()).ok(), Some(48));
}
