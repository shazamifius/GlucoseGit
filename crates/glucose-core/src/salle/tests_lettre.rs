//! **La porte des versions d'une lettre** (cargo-mutants, 04/12 : `>` devenu `>=` survivait).

use super::lettre::{Corps, Lettre};
use crate::persist::DOCUMENT_VERSION;
use crate::store::journal::Main;

/// Une lettre qui dit le schéma d'aujourd'hui n'est pas « plus récente » : seule celle d'après l'est.
#[test]
fn une_lettre_du_schema_d_aujourd_hui_n_est_pas_refusee_comme_trop_neuve() {
    let lettre = Lettre {
        marque: "m".into(),
        appareil: String::new(),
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

/// **FUSION-132, sans montée** (fiche 367) : un geste qui change un nœud part au plus ancien schéma
/// qu'on écrit — une version d'avant le reçoit, et le pose nœud entier, comme aujourd'hui.
#[test]
fn fusion_132_un_geste_reste_lisible_d_une_version_d_avant() {
    use crate::persist::SCHEMA_ECRIT_AU_MOINS;
    use crate::store::journal::partage::{EditionPartagee, GestePartage};
    use crate::store::journal::{Edit, Slot};
    use crate::types::BoardImage;
    let photo = |x| BoardImage::new("a", x, 0.0, 100.0, 100.0);
    let geste = GestePartage {
        editions: vec![EditionPartagee::Telle(Edit::Image {
            board: "main".into(),
            slot: Slot::changed(0, photo(0.0), photo(1.0)),
        })],
    };
    let lettre = Lettre {
        marque: "m".into(),
        appareil: String::new(),
        nom: "N".into(),
        couleur: 1,
        main: Main::Humain,
        corps: Corps::Geste(geste),
    };
    assert_eq!(
        Lettre::schema_de(&lettre.ecrire()),
        Some(SCHEMA_ECRIT_AU_MOINS)
    );
}

/// **Le curseur d'un pair suit la loi d'une place** (fiche 436) : au bord s'il sort du monde, tel
/// quel sinon. Son schéma et son en-tête n'y changent rien.
#[test]
fn nombre_436_le_curseur_d_un_pair_reste_dans_le_monde() {
    use crate::monde::MONDE;
    let lu = |x: f64, y: f64| {
        let lettre = Lettre {
            marque: "m".into(),
            appareil: String::new(),
            nom: "N".into(),
            couleur: 1,
            main: Main::Humain,
            corps: Corps::Curseur {
                tableau: "main".into(),
                x,
                y,
            },
        };
        match Lettre::lire(&lettre.ecrire()).expect("elle se lit").corps {
            Corps::Curseur { x, y, .. } => (x, y),
            autre => panic!("un curseur, pas {autre:?}"),
        }
    };
    assert_eq!(lu(1e300, -1e300), (MONDE, -MONDE));
    assert_eq!(lu(-MONDE - 1.0, MONDE + 1.0), (-MONDE, MONDE));
    assert_eq!(lu(1.0 / 3.0, -7.25), (1.0 / 3.0, -7.25));
}
