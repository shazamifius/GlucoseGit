//! **La porte des versions d'une lettre** (cargo-mutants, 04/12 : `>` devenu `>=` survivait).

use super::lettre::{Corps, Lettre};
use crate::persist::DOCUMENT_VERSION;
use crate::store::journal::Main;

/// Une lettre qui dit le schéma d'aujourd'hui n'est pas « plus récente » : seule celle d'après l'est.
#[test]
fn une_lettre_du_schema_d_aujourd_hui_n_est_pas_refusee_comme_trop_neuve() {
    let lettre = Lettre {
        marque: "m".into(),
        nom: "N".into(),
        couleur: 1,
        main: Main::Humain,
        corps: Corps::Curseur {
            tableau: "main".into(),
            x: 1.0,
            y: 2.0,
        },
    };
    let mut octets = lettre.ecrire();
    octets[..2].copy_from_slice(&DOCUMENT_VERSION.to_le_bytes());
    if let Err(e) = Lettre::lire(&octets) {
        assert!(
            !e.to_string().contains("plus récent"),
            "le schéma d'aujourd'hui est refusé comme trop neuf : {e}"
        );
    }
    octets[..2].copy_from_slice(&(DOCUMENT_VERSION + 1).to_le_bytes());
    let e = Lettre::lire(&octets).expect_err("le schéma d'après est refusé");
    assert!(e.to_string().contains("plus récent"), "{e}");
}

/// **FUSION-132** : un geste part au schéma de la fusion champ par champ — une version d'avant le
/// refuse en le disant au lieu de le poser en entier et de diverger ; un curseur, lui, reste lisible
/// de tous.
#[test]
fn fusion_132_un_geste_part_au_schema_de_la_fusion() {
    use crate::persist::FUSION_DEPUIS;
    let lettre = |corps| Lettre {
        marque: "m".into(),
        nom: "N".into(),
        couleur: 1,
        main: Main::Humain,
        corps,
    };
    let geste = lettre(Corps::Geste(Default::default())).ecrire();
    assert_eq!(Lettre::schema_de(&geste), Some(FUSION_DEPUIS));
    let curseur = lettre(Corps::Curseur {
        tableau: "main".into(),
        x: 1.0,
        y: 2.0,
    })
    .ecrire();
    assert!(Lettre::schema_de(&curseur).is_some_and(|s| s < FUSION_DEPUIS));
}
