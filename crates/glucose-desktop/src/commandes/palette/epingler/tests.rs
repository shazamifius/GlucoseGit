//! L'étoile dans la vraie palette : au clavier, à la souris, au téléphone ; et ce qu'elle suit.

use super::*;
use crate::epreuve::Dossier;
use std::path::{Path, PathBuf};
use winit::event::MouseButton;
use winit::keyboard::{ModifiersState, NamedKey};

/// Un vrai document, que l'ouverture lit.
fn document(chemin: &Path) {
    let mut s = glucose_core::store::Store::new("Essai");
    let tableau = s.project.active_board_id.clone();
    let note = glucose_core::types::Annotation::text("n", 0.0, 0.0, "une note");
    s.add_annotation(&tableau, note);
    let octets =
        glucose_core::persist::encode(&s.project, &glucose_core::types::AssetStore::default(), 0);
    std::fs::write(chemin, octets).expect("un document");
}

/// Une application qui habite `glucose` et connaît ces documents.
fn application(glucose: &Path, connus: &[&PathBuf]) -> GlucoseApp {
    let liste: String = (connus.iter())
        .map(|p| format!("{}\n", p.display()))
        .collect();
    std::fs::write(glucose.join(crate::recensement::FICHIER), liste).expect("connus");
    let mut app = GlucoseApp::new();
    app.habiter(glucose);
    let reveil = std::sync::Arc::new(|| {});
    app.disque.recenseur.demarrer(glucose, Vec::new(), reveil);
    app
}

/// Trois documents dans `ici`.
fn trois(ici: &Path) -> [PathBuf; 3] {
    ["Alpha", "Beta", "Gamma"].map(|n| {
        let chemin = ici.join(format!("{n}.glucose"));
        document(&chemin);
        chemin
    })
}

fn etat(app: &GlucoseApp) -> &Etat {
    match &app.ui.question {
        Some((_, Suite::Palette(e))) => e,
        autre => panic!("pas de palette : {autre:?}"),
    }
}

/// Les lignes de documents, dans leur ordre, une étoile devant les épinglés.
fn lignes(app: &GlucoseApp) -> Vec<String> {
    let nom = |p: &Path| crate::persist::documents::nom_de(p);
    (etat(app).documents.iter())
        .map(|d| format!("{}{}", if d.epingle { "*" } else { "" }, nom(&d.chemin)))
        .collect()
}

/// `Ctrl+D`, enfoncé tant de fois sans se lever, puis levé.
fn ctrl_d(app: &mut GlucoseApp, fois: usize) {
    let d = Key::Character("d".into());
    app.modifiers = ModifiersState::CONTROL;
    for _ in 0..fois {
        assert!(app.touche_de_la_question(&d, true, None));
    }
    app.touche_de_la_question(&d, false, None);
    app.modifiers = ModifiersState::empty();
}

/// **`Ctrl+D` épingle la ligne en évidence**, une fois par appui même tenu ; sa ligne ne bouge pas, pas
/// même quand la fouille recompose la liste ; à la prochaine ouverture, elle est en tête. La liste des
/// documents connus, qu'une version d'avant relit, n'en sait rien.
#[test]
fn recents_3_ctrl_d_epingle_la_ligne_en_evidence() {
    let (glucose, ici) = (Dossier::nouveau("etoile"), Dossier::nouveau("etoile-ici"));
    let [a, b, c] = trois(&ici);
    let mut app = application(&glucose, &[&a, &b, &c]);
    app.choisir_un_document();
    let connus = || std::fs::read(glucose.join(crate::recensement::FICHIER)).expect("lue");
    let avant = connus();
    app.touche_de_la_question(&Key::Named(NamedKey::ArrowDown), true, None);
    ctrl_d(&mut app, 2);
    assert_eq!(
        lignes(&app),
        ["Alpha", "*Beta", "Gamma"],
        "épinglé, en place"
    );
    assert!(
        etat(&app).filtre.is_empty(),
        "la lettre ne s'écrit pas dans le champ"
    );

    if let Some((_, Suite::Palette(e))) = &mut app.ui.question {
        e.fouillee = u64::MAX;
    }
    app.suivre_la_palette();
    assert_eq!(lignes(&app), ["Alpha", "*Beta", "Gamma"], "recomposée");
    app.choisir_un_document();
    assert_eq!(lignes(&app), ["*Beta", "Alpha", "Gamma"], "rouverte");
    assert_eq!(connus(), avant, "la liste des connus est la même");
    for attendue in ["Beta", "*Beta", "Beta"] {
        ctrl_d(&mut app, 1);
        assert_eq!(lignes(&app)[0], attendue, "levée, la touche resert");
    }
    app.choisir_un_document();
    assert_eq!(lignes(&app), ["Alpha", "Beta", "Gamma"], "détaché");
}

/// **Toucher l'étoile épingle sans ouvrir** ; la palette reste posée.
#[test]
fn recents_3_toucher_l_etoile_epingle_sans_ouvrir() {
    let (glucose, ici) = (Dossier::nouveau("toucher"), Dossier::nouveau("toucher-ici"));
    let [a, b, c] = trois(&ici);
    let mut app = application(&glucose, &[&a, &b, &c]);
    app.choisir_un_document();
    let (w, h) = app.taille_de_la_fenetre();
    let (question, _) = app.ui.question.clone().expect("la palette");
    let placee = crate::ui::question::placer(
        &question,
        &app.renderer.typography,
        (w, h),
        app.ui.scale_factor,
    );
    let ((x, y, l, e), _, _) = placee.boutons[2].clone();
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + l - e / 2.0),
        f64::from(y + e / 2.0),
    ));
    app.handle_mouse_down(MouseButton::Left, w, h);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(lignes(&app), ["Alpha", "Beta", "*Gamma"]);
    assert!(app.project_path.is_none(), "aucun document ne s'ouvre");
}

/// **Un épinglé disparu reste montré, introuvable, en tête** ; l'oublier l'en retire pour de bon.
#[test]
fn recents_3_un_epingle_disparu_reste_montre_puis_s_oublie() {
    let (glucose, ici) = (Dossier::nouveau("disparu"), Dossier::nouveau("disparu-ici"));
    let [a, b, c] = trois(&ici);
    let mut app = application(&glucose, &[&a, &b]);
    app.disque.recents.basculer(&c).expect("épinglé");
    std::fs::remove_file(&c).expect("disparu");
    app.choisir_un_document();
    assert_eq!(lignes(&app), ["*Gamma", "Alpha", "Beta"]);
    assert_eq!(etat(&app).documents[0].sorte, Sorte::Introuvable);
    app.repondre_a_l_oubli(&c, true);
    assert_eq!(lignes(&app), ["Alpha", "Beta"]);
}

/// **Au téléphone, l'épingle suit le document qu'on renomme** et part avec celui qu'on supprime.
#[test]
fn recents_3_au_telephone_l_epingle_suit_et_part() {
    let glucose = Dossier::nouveau("telephone");
    let ranges = glucose.join("documents");
    std::fs::create_dir_all(&ranges).expect("le dossier");
    let [a, _, _] = trois(&ranges);
    let vieux = std::time::SystemTime::now() - std::time::Duration::from_secs(172_800);
    let fichier = std::fs::File::options().write(true).open(&a);
    (fichier.expect("ouvert").set_modified(vieux)).expect("daté");
    let mut app = application(&glucose, &[]);
    app.ui.documents_ranges = true;
    app.disque.recents.basculer(&a).expect("épinglé");
    app.choisir_un_document();
    assert_eq!(lignes(&app)[0], "*Alpha", "le plus ancien, en tête");
    // Ouvert, il change de nom par une copie : son numéro change aussi, il faut le dire à l'épingle.
    app.open_from(a.clone());
    app.renommer_le_document(&a, "Neuf");
    assert_eq!(lignes(&app)[0], "*Neuf");
    app.supprimer_le_document(&ranges.join("Neuf.glucose"));
    assert_eq!(lignes(&app).len(), 2);
    assert!(!lignes(&app).iter().any(|l| l.starts_with('*')));
}

/// **Quitter un document pour un autre fait sa vignette**, et la ligne la montre quand elle arrive ; un
/// document trouvé sur ce PC et jamais ouvert ne se lit pas.
#[test]
fn recents_3_changer_de_document_fait_sa_vignette_et_la_montre() {
    let (glucose, ici) = (Dossier::nouveau("change"), Dossier::nouveau("change-ici"));
    let [a, b, inconnu] = trois(&ici);
    let mut app = application(&glucose, &[&a]);
    let reveil = std::sync::Arc::new(|| {});
    app.disque.recents.vignettes.brancher(reveil.clone());
    app.open_from(a.clone());
    app.open_from(b.clone());
    app.disque.recents.vignettes.finir();
    let rangee = |document: &Path| {
        let nom = crate::chemins::nom_d_une_vignette(&document.to_string_lossy());
        glucose.join(crate::chemins::VIGNETTES).join(nom).exists()
    };
    assert!(rangee(&a), "celle du document quitté");

    app.disque.recents.vignettes.brancher(reveil);
    app.choisir_un_document();
    app.disque.recents.vignettes.finir();
    let _ = app.prendre_la_salissure();
    app.suivre_le_disque();
    assert_ne!(
        app.prendre_la_salissure(),
        crate::salissure::Salissure::Rien,
        "la vignette prête redessine"
    );
    app.suivre_la_palette();
    let (question, _) = app.ui.question.as_ref().expect("la palette");
    let montrees = (question.precisions.iter())
        .filter(|(_, p)| p.tuile.as_ref().is_some_and(|t| t.image.is_some()))
        .count();
    assert_eq!(montrees, 2, "les deux documents ouverts ici");
    assert!(!rangee(&inconnu), "jamais ouvert : jamais lu");
}
