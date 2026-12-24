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

/// **Ce que la vignette ajoute à un enregistrement**, au pire : son fil relit et redessine le document sans arrêt pendant qu'on
/// écrit, alors qu'il ne le fait qu'en quittant. `cargo test -p glucose-desktop --lib cout_vignette -- --ignored --nocapture`
#[test]
#[ignore = "une mesure : deux cents gestes, avec et sans, en alternance"]
fn cout_vignette_un_enregistrement() {
    let mut temps = [Vec::new(), Vec::new()];
    for tour in 0..4 {
        for avec in [false, true] {
            let d = Dossier::nouveau(&format!("cout-vignette-{tour}-{avec}"));
            let mut app = crate::app::GlucoseApp::new();
            app.habiter(&d);
            app.disque
                .recents
                .vignettes
                .brancher(std::sync::Arc::new(|| {}));
            let chemin = d.join("vu.glucose");
            app.save_to(chemin.clone());
            for i in 0..200 {
                noter(&mut app, &format!("n{i}"), "une note ordinaire");
                if avec {
                    app.disque.recents.vignettes.quitter(Some(&chemin));
                }
                let debut = std::time::Instant::now();
                app.consigner();
                let ecriture = app.disque.ecriture.as_ref().expect("un fichier");
                ecriture.synchroniser().expect("écrit");
                temps[usize::from(avec)].push(debut.elapsed());
            }
        }
    }
    for (quoi, t) in ["sans", "avec"].iter().zip(&mut temps) {
        t.sort();
        println!(
            "{quoi} : médiane {:?}, neuf sur dix sous {:?}",
            t[400], t[720]
        );
    }
}
