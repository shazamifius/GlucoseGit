//! 🐞 404 — un onglet, un dossier supprimés se regardent dans le passé, tels qu'ils étaient, sans rien écrire dans le document.

use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use glucose_core::types::{Annotation, Viewport};

fn poser(app: &mut GlucoseApp, tableau: &str, id: &str) {
    app.store
        .add_annotation(tableau, Annotation::text(id, 0.0, 0.0, id));
    app.consigner();
}

/// L'onglet « Perdu » et son texte « mot », puis l'onglet supprimé. Rend l'onglet qui reste, et le supprimé ; la Time Machine est
/// ouverte, et son dernier geste est la suppression.
fn onglet_supprime(dossier: &Dossier) -> (GlucoseApp, String, String) {
    let mut app = GlucoseApp::new();
    app.habiter(dossier);
    let reste = app.store.active_board_id().to_string();
    poser(&mut app, &reste, "ici");
    let perdu = app.store.add_board("Perdu");
    app.consigner();
    poser(&mut app, &perdu, "mot");
    app.store.try_remove_board(&perdu).expect("supprimé");
    app.consigner();
    app.basculer_la_machine();
    (app, reste, perdu)
}

fn gestes(app: &GlucoseApp) -> usize {
    app.dock_manager.temps.gestes.len()
}

/// Ce que l'écran montre : le tableau, et ses textes.
fn montre(app: &GlucoseApp) -> (String, Vec<String>) {
    let b = app.vu().active_board().expect("un tableau");
    let textes = b.annotations.iter().filter_map(Annotation::own_text);
    (b.id.clone(), textes.collect())
}

/// **Un clic l'ouvre tel qu'il était**, on s'y promène, et revenir au présent rend l'onglet d'avant : le document n'a pas changé d'un
/// octet, ni d'un geste.
#[test]
fn regard_404_un_onglet_supprime_s_ouvre_et_rien_ne_s_ecrit() {
    let dossier = Dossier::nouveau("regard-404-onglet");
    let (mut app, reste, perdu) = onglet_supprime(&dossier);
    let present = montre(&app);
    assert_eq!(present.0, reste);
    let (avant, n) = (app.store.project.clone(), gestes(&app));
    app.voir_le_geste(n - 1);
    assert!(app.vu().onglets().any(|(id, ..)| id == perdu));
    app.cliquer_un_onglet(perdu.clone());
    assert_eq!(montre(&app), (perdu.clone(), vec!["mot".to_string()]));
    let vue = Viewport {
        x: 40.0,
        y: 7.0,
        scale: 2.0,
    };
    app.store.set_viewport(&perdu, vue);
    app.suivre_la_camera_du_passe();
    assert_eq!(app.vu().viewport().scale, 2.0, "la main s'y promène");
    app.revenir_au_present();
    assert_eq!(montre(&app), present);
    assert!(app.store.board(&perdu).is_none());
    assert_eq!(app.store.project, avant);
    app.consigner();
    app.basculer_la_machine();
    app.basculer_la_machine();
    assert_eq!(gestes(&app), n, "pas un geste de plus");
}

/// **D'un pas à l'autre, on y reste** ; là où il n'existait pas encore, on voit celui du présent, et on l'y retrouve ensuite.
#[test]
fn regard_404_d_un_pas_a_l_autre_on_y_reste() {
    let dossier = Dossier::nouveau("regard-404-pas");
    let (mut app, reste, perdu) = onglet_supprime(&dossier);
    let n = gestes(&app);
    app.voir_le_geste(n - 1);
    app.cliquer_un_onglet(perdu.clone());
    app.voir_le_geste(n - 2);
    assert_eq!(montre(&app), (perdu.clone(), vec![]), "avant son texte");
    app.voir_le_geste(1);
    assert_eq!(montre(&app).0, reste);
    app.voir_le_geste(n - 1);
    assert_eq!(montre(&app), (perdu, vec!["mot".to_string()]));
}

/// **Avant que mon onglet n'existe**, le passé en montre un autre, et le présent reste sur le mien.
#[test]
fn regard_404_avant_mon_onglet_le_present_ne_le_quitte_pas() {
    let dossier = Dossier::nouveau("regard-404-avant");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    let premier = app.store.active_board_id().to_string();
    poser(&mut app, &premier, "ici");
    let neuf = app.store.add_board("Plus tard");
    app.store.set_active_board_id(neuf.clone());
    app.consigner();
    let vue = app.store.board(&premier).expect("lui").viewport;
    app.basculer_la_machine();
    app.voir_le_geste(1);
    assert_eq!(montre(&app).0, premier);
    app.store
        .set_viewport(&premier, Viewport { scale: 2.0, ..vue });
    app.suivre_la_camera_du_passe();
    assert_eq!(app.vu().viewport().scale, 2.0, "la main s'y promène");
    app.revenir_au_present();
    assert_eq!(app.store.active_board_id(), neuf);
    assert_eq!(app.store.board(&premier).expect("lui").viewport, vue);
}

/// **Restaurer pendant qu'on le regarde** le rend, et l'on y reste.
#[test]
fn regard_404_restaurer_laisse_sur_l_onglet_rendu() {
    let dossier = Dossier::nouveau("regard-404-rendre");
    let (mut app, _, perdu) = onglet_supprime(&dossier);
    let k = gestes(&app) - 1;
    app.voir_le_geste(k);
    app.cliquer_un_onglet(perdu.clone());
    app.restaurer_le_geste(k);
    assert!(app.store.tableau_prete().is_none());
    assert_eq!(app.store.active_board_id(), perdu);
    assert_eq!(montre(&app), (perdu, vec!["mot".to_string()]));
}

/// **Un dossier supprimé** s'ouvre de même, et l'on en remonte.
#[test]
fn regard_404_un_dossier_supprime_s_ouvre_et_l_on_en_remonte() {
    let dossier = Dossier::nouveau("regard-404-dossier");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    let ici = app.store.active_board_id().to_string();
    poser(&mut app, &ici, "mot");
    (app.store
        .ranger_dans_un_dossier_neuf(&ici, "rangé", &["mot"]))
    .expect("rangé");
    app.consigner();
    let porteur = app.store.board(&ici).expect("lui");
    let (id, dedans) = {
        let f = &porteur.folders[0];
        (f.id.clone(), f.child_board_id.clone())
    };
    app.store.remove_folders(&ici, &[&id]);
    app.consigner();
    app.basculer_la_machine();
    app.voir_le_geste(gestes(&app) - 1);
    assert!(app.regarder_le_tableau(&dedans));
    assert_eq!(montre(&app), (dedans, vec!["mot".to_string()]));
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(l, h);
    app.remonter_au_niveau(0, ecran);
    assert_eq!(montre(&app).0, ici);
}

/// **La main du présent est celle du passé** : le rideau personnel d'un autre s'y tait pareil.
#[test]
fn regard_404_le_passe_se_lit_de_la_meme_main() {
    let dossier = Dossier::nouveau("regard-404-main");
    let (mut app, ..) = onglet_supprime(&dossier);
    app.store.proprietaire = Some("k1".into());
    app.voir_le_geste(gestes(&app) - 1);
    let passe = app.vu();
    assert_eq!(passe.proprietaire.as_deref(), Some("k1"));
    assert_eq!(passe.appareil, app.store.appareil);
}

/// **Le fichier est le même qu'on ait regardé ou non** : chaque moment du passé, chaque tableau supprimé où l'on se promène, un
/// `Ctrl+S` au milieu du regard ; fermé puis rouvert, c'est le présent, à l'octet près de celui qu'on n'a fait qu'enregistrer.
#[test]
fn regard_404_regarder_puis_enregistrer_ne_change_pas_le_fichier() {
    let dossier = Dossier::nouveau("regard-404-fichier");
    let (mut app, reste, _) = onglet_supprime(&dossier);
    poser(&mut app, &reste, "rangé");
    (app.store
        .ranger_dans_un_dossier_neuf(&reste, "dossier", &["rangé"]))
    .expect("rangé");
    app.consigner();
    let id = app.store.board(&reste).expect("lui").folders[0].id.clone();
    app.store.remove_folders(&reste, &[&id]);
    app.consigner();
    let origine = dossier.join("origine.glucose");
    app.save_to(origine.clone());
    assert!(app.fermer_le_document());
    drop(app);

    let passer = |nom: &str, regarder: bool| {
        let chemin = dossier.join(nom);
        std::fs::copy(&origine, &chemin).expect("copié");
        let mut app = GlucoseApp::new();
        app.habiter(&dossier);
        app.open_from(chemin.clone());
        if regarder {
            app.basculer_la_machine();
            let mut supprimes = 0;
            for k in 0..gestes(&app) {
                app.voir_le_geste(k);
                let tableaux: Vec<_> = app
                    .vu()
                    .project
                    .boards
                    .iter()
                    .map(|b| b.id.clone())
                    .collect();
                for t in tableaux.iter().filter(|t| **t != reste) {
                    assert!(app.regarder_le_tableau(t));
                    let vue = app.store.viewport();
                    let loin = Viewport {
                        x: 90.0,
                        scale: 3.0,
                        ..vue
                    };
                    app.store.set_viewport(t, loin);
                    app.suivre_la_camera_du_passe();
                    supprimes += 1;
                }
                app.consigner();
            }
            assert!(
                supprimes > 2,
                "l'onglet et le dossier se sont vus : {supprimes}"
            );
            assert!(app.disque.voyage.is_some(), "on y est encore");
        }
        app.save_project();
        assert!(app.fermer_le_document());
        drop(app);
        let mut relu = GlucoseApp::new();
        relu.habiter(&dossier);
        relu.open_from(chemin.clone());
        let projet = relu.store.project.clone();
        assert!(relu.fermer_le_document());
        (projet, std::fs::read(&chemin).expect("lu"))
    };
    let (sans, octets_sans) = passer("sans.glucose", false);
    let (avec, octets_avec) = passer("avec.glucose", true);
    assert_eq!(avec, sans);
    assert!(octets_avec == octets_sans, "à l'octet près");
}
