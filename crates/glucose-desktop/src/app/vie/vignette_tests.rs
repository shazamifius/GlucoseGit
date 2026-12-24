//! **Passer derrière une autre application fait la vignette** (RECENTS-3) : un téléphone ne ferme
//! jamais Glucose, il le tue ; elle doit être faite avant.

use crate::epreuve::Dossier;
use crate::persist::disque::tests::noter;

#[test]
fn recents_3_passer_derriere_fait_la_vignette() {
    let d = Dossier::nouveau("vie-vignette");
    let mut app = crate::app::GlucoseApp::new();
    app.habiter(&d);
    app.disque
        .recents
        .vignettes
        .brancher(std::sync::Arc::new(|| {}));
    noter(&mut app, "c1", "un document");
    let chemin = d.join("vu.glucose");
    app.save_to(chemin.clone());
    app.suspendre();
    app.disque.recents.vignettes.finir();
    let nom = crate::chemins::nom_d_une_vignette(&chemin.to_string_lossy());
    assert!(d.join(crate::chemins::VIGNETTES).join(nom).exists());
}
