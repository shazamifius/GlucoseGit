//! **🐞 178, depuis la porte** : une membrane sans hauteur et démesurément large (ou l'inverse),
//! posée par une IA, ne coûte pas plus de tours à l'index qu'une membrane saine — à sa pose, à la
//! première image et à son déplacement. On compte les tours du parcours des cases
//! (`SpatialHash::tours_du_parcours`), jamais une durée. Avant le remède, 2³¹ tours par passage.
//! Si la porte refuse un jour la taille (fiche 405 § 6), l'épreuve tient toujours : moins de tours.

use crate::app::GlucoseApp;

/// Les tours qu'une membrane de cette taille coûte : sa pose, une image, son déplacement, une image.
fn tours_d_une_membrane(largeur: &str, hauteur: &str) -> u64 {
    let mut app = GlucoseApp::new();
    app.une_image_sans_fenetre((1200, 800));
    let avant = app.renderer.spatial_hash.tours_du_parcours();
    let poser = format!(
        r#"{{"id":"bulle","titre":"Bulle","x":0,"y":0,"largeur":{largeur},"hauteur":{hauteur}}}"#
    );
    let _ = app.executer_pour_un_agent("glucose_poser_membrane", &super::args(&poser));
    app.une_image_sans_fenetre((1200, 800));
    let deplacer = r#"{"id":"bulle","x":300,"y":200}"#;
    let _ = app.executer_pour_un_agent("glucose_deplacer", &super::args(deplacer));
    app.une_image_sans_fenetre((1200, 800));
    app.renderer.spatial_hash.tours_du_parcours() - avant
}

#[test]
fn parcours_178_une_membrane_demesuree_ne_coute_pas_plus_qu_une_saine() {
    let sain = tours_d_une_membrane("600", "400");
    assert!(
        sain > 0,
        "la membrane saine passe par la grille : l'épreuve compte bien"
    );
    for (largeur, hauteur) in [("1e30", "-500"), ("-500", "1e30")] {
        let malade = tours_d_une_membrane(largeur, hauteur);
        assert!(
            malade <= sain,
            "largeur {largeur}, hauteur {hauteur} : {malade} tours, contre {sain} pour une saine"
        );
    }
}
