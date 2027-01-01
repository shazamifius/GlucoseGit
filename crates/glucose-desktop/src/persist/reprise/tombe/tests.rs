//! 🐞 590 — **tué en pleine ouverture, le lancement d'après arrive à l'écran** : il dit pourquoi le document n'est pas là, et un
//! geste le rouvre.

use crate::app::GlucoseApp;
use crate::persist::disque::tests::{application, dossier, image_suivante, noter};
use crate::ui::question::{Reponse, Suite};
use std::path::{Path, PathBuf};

/// Un vrai lancement : il guette les chutes, puis rouvre ce qui attend.
fn lancement(d: &Path, demande: Option<PathBuf>) -> GlucoseApp {
    let mut app = application(d);
    app.guetter_les_chutes();
    app.retrouver_le_travail(demande);
    app
}

/// Un document nommé, le dernier utilisé, refermé.
fn un_document(d: &Path) -> PathBuf {
    let chemin = d.join("carnet.glucose");
    let mut app = application(d);
    noter(&mut app, "c1", "une idée");
    // Un domaine : c'est ce que le recensement lit d'un document.
    let b = app.store.project.active_board_id.clone();
    let allure = ("#123456".to_string(), "IDE".to_string());
    let idee = app.store.creer_un_domaine("Idée", allure, 1).expect("créé");
    (app.store.try_assign_domain_to_node(&b, "c1", &idee, 1.0)).expect("porté");
    app.save_to(chemin.clone());
    image_suivante(&mut app);
    assert!(crate::persist::close::tests::fermer(&mut app));
    chemin
}

fn ouvert(app: &GlucoseApp) -> bool {
    let b = &app.store.project.active_board_id;
    app.store.project.annotation(b, "c1").is_some()
}

fn demande(app: &GlucoseApp) -> bool {
    matches!(&app.ui.question, Some((_, Suite::Rouvrir(_))))
}

#[test]
fn tombe_590_tue_en_l_ouvrant_le_lancement_d_apres_arrive_a_l_ecran() {
    let d = dossier("tombe-tue");
    let chemin = un_document(&d);
    let app = lancement(&d, None);
    assert!(ouvert(&app), "la première fois, il se rouvre");
    // Tué avant la première image entière.
    drop(app);
    for _ in 0..3 {
        let app = lancement(&d, None);
        assert!(!ouvert(&app) && app.project_path.is_none());
        let Some((q, Suite::Rouvrir(de))) = &app.ui.question else {
            panic!("il ne le dit pas");
        };
        assert_eq!(de, &chemin);
        assert!(q.texte.contains("« carnet »") && q.texte.contains("toujours là"));
        drop(app);
    }
    let mut app = lancement(&d, None);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(ouvert(&app), "un geste le rouvre");
    drop(app);
    assert!(demande(&lancement(&d, None)), "retombé, il attend encore");
}

/// Arrivé à l'écran, quitté, ou refusé : il n'a rien fait tomber.
#[test]
fn tombe_590_celui_qui_tient_se_rouvre() {
    let d = dossier("tombe-tient");
    let chemin = un_document(&d);
    let mut app = lancement(&d, None);
    assert!(app.lancement.tombes.s_ouvre());
    app.lancement.tombes.il_tient();
    assert!(!app.lancement.tombes.s_ouvre());
    drop(app);
    let mut app = lancement(&d, None);
    assert!(ouvert(&app) && !demande(&app));
    app.suspendre();
    drop(app);
    let app = lancement(&d, None);
    assert!(ouvert(&app), "passé derrière, Android peut le tuer");
    drop(app);

    // Le même, tombé, mais demandé de la main : il s'ouvre.
    let app = lancement(&d, Some(chemin.clone()));
    assert!(ouvert(&app) && !demande(&app));
    drop(app);

    // Abîmé : il se refuse, et ce refus se dit, rien d'autre.
    std::fs::write(&chemin, b"rien de bon").expect("abîmé");
    let app = lancement(&d, Some(chemin));
    assert!(!app.lancement.tombes.s_ouvre());
    drop(app);
    let app = lancement(&d, None);
    assert!(!demande(&app), "un refus n'est pas une chute");
}

/// Un travail sans nom attend de même, et revient par le même geste.
#[test]
fn tombe_590_un_brouillon_attend_aussi() {
    let d = dossier("tombe-brouillon");
    let mut app = application(&d);
    noter(&mut app, "c1", "sans nom");
    image_suivante(&mut app);
    drop(app);
    let app = lancement(&d, None);
    assert!(ouvert(&app));
    drop(app);
    let mut app = lancement(&d, None);
    assert!(!ouvert(&app) && demande(&app));
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(ouvert(&app), "son travail est revenu");
    assert!(app.project_path.is_none(), "toujours sans nom");
}

/// Ouvrir un autre document n'oublie pas celui qui attend.
#[test]
fn tombe_590_plus_tard_n_est_pas_oublier() {
    let d = dossier("tombe-plus-tard");
    let chemin = un_document(&d);
    drop(lancement(&d, None));
    let autre = d.join("autre.glucose");
    std::fs::copy(&chemin, &autre).expect("une copie");
    let mut app = lancement(&d, Some(autre));
    app.lancement.tombes.il_tient();
    assert_eq!(app.lancement.tombes.lire(), [chemin]);
}

/// Le recensement, dès le lancement, et la vignette de sa ligne le liraient en entier : ils l'attendent aussi.
#[test]
fn tombe_590_rien_ne_le_lit_a_cote() {
    use crate::persist::recents::vignettes::Vignettes;
    let d = dossier("tombe-a-cote");
    let chemin = un_document(&d);
    drop(lancement(&d, None));
    let voisin = d.join("voisin.glucose");
    std::fs::copy(&chemin, &voisin).expect("une copie");
    // Ce que chacun a lu, le tombé d'abord.
    let lus = |app: &mut GlucoseApp| {
        app.demarrer_le_recensement(std::sync::Arc::new(|| {}));
        app.disque.recenseur.connaitre(&voisin);
        let debut = std::time::Instant::now();
        while app.disque.recenseur.en_cours {
            assert!(debut.elapsed().as_secs() < 20, "jamais fini");
            app.disque.recenseur.relever();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let vue = app.disque.recenseur.etat.vue(None);
        let recense = |p: &Path| {
            let nom = p.display().to_string();
            (vue.iter().flat_map(|c| &c.fichiers)).any(|f| f.chemin == nom)
        };
        let mut v = Vignettes::dans(d.join("vignettes"));
        v.quitter(Some(&chemin));
        v.quitter(Some(&voisin));
        v.finir();
        let dessine = |p: &Path| v.a_une_image(p);
        [&chemin, &voisin].map(|p| (recense(p), dessine(p)))
    };
    let mut app = lancement(&d, None);
    assert!(demande(&app));
    assert_eq!(lus(&mut app), [(false, false), (true, true)]);
    // Arrivé à l'écran puis refermé, il se lit comme les autres.
    app.lancement.tombes.j_ouvre(&chemin);
    app.lancement.tombes.il_tient();
    assert_eq!(lus(&mut app), [(true, true), (true, true)]);
}

/// Le vrai lancement guette avant d'ouvrir, et l'image entière efface : ces deux places ne se jouent pas ici.
#[test]
fn tombe_590_le_lancement_et_l_image_sont_branches() {
    let lancement = include_str!("../../../demarrage.rs");
    let guette = lancement.find("app.guetter_les_chutes()");
    assert!(guette.is_some() && guette < lancement.find("app.retrouver_le_travail("));
    let image = include_str!("../../../app/presentation.rs");
    let depuis = image
        .find("if montre && self.lancement.tombes.s_ouvre()")
        .expect("à l'image");
    assert!(image.contains("let montre = entiere && self.renderer.magasin.en_travail() == 0;"));
    assert!(image[depuis..depuis + 120].contains("self.lancement.tombes.il_tient()"));
    let fin = include_str!("../../../app/fin.rs");
    assert!(fin.contains("self.lancement.tombes.il_tient()"));
}
