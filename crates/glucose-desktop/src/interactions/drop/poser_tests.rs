//! 🐞 363 : deux longs fichiers lâchés du téléphone tombaient l'un sur l'autre et sur trois membranes, l'un haut de
//! 19 573 unités. Son cas, puis chaque chemin qui pose un texte long.

use super::super::tests::Bac;
use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::renderer::Renderer;
use glucose_core::geometry::Rect;
use glucose_core::store::pousser::{hauteur_de_page, LARGEUR_DE_LECTURE};
use glucose_core::types::Annotation;

const TROIS: [(&str, f64, f64); 3] = [("a", 0.0, 0.0), ("b", 700.0, 0.0), ("c", 0.0, 500.0)];

/// Un tableau vide, sauf trois membranes de 600 sur 400.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
        for (id, x, y) in TROIS {
            b.annotations
                .push(Annotation::membrane(id, x, y, 600.0, 400.0));
        }
    }
    app.store.journal.clear();
    app
}

fn longue(lignes: usize) -> String {
    let lignes: Vec<String> = (1..=lignes).map(|i| format!("- ligne {i}")).collect();
    lignes.join("\n")
}

fn textes(app: &GlucoseApp) -> Vec<(String, String, Rect)> {
    let b = app.store.active_board().expect("le tableau");
    (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Text { id, text, .. } => Some((id.clone(), text.clone(), a.rect()?)),
            _ => None,
        })
        .collect()
}

fn sans_chevauchement(app: &GlucoseApp) {
    let board = app.store.active_board_id();
    let c = app.store.verifier_le_tableau(board).expect("le tableau");
    assert!(c.chevauchements.is_empty(), "{:?}", c.chevauchements);
}

fn lacher(app: &mut GlucoseApp, bac: &Bac, point: (f64, f64)) {
    let deux = [
        bac.ecrit("format.md", longue(900).as_bytes()),
        bac.ecrit("fichiers.md", longue(300).as_bytes()),
    ];
    app.deposer(&deux, Vec::new(), &[], point, None);
}

#[test]
fn bug_363_deux_longs_fichiers_ne_recouvrent_rien_et_defilent() {
    let bac = Bac::neuf("363");
    let mut app = app();
    // Entre deux membranes : le coin est libre, le texte ne tient pas.
    lacher(&mut app, &bac, (620.0, 100.0));
    sans_chevauchement(&app);
    let poses = textes(&app);
    assert_eq!(poses.len(), 2);
    let page = hauteur_de_page(LARGEUR_DE_LECTURE);
    for (id, texte, boite) in &poses {
        assert_eq!((boite.width, boite.height), (LARGEUR_DE_LECTURE, page));
        assert!(texte.contains("- ligne 300"), "le texte entier est gardé");
        let board = app.store.active_board().expect("le tableau").clone();
        app.renderer.defilement.poser_les_murs(&board);
        let n = texte.lines().count();
        let f = app.renderer.defilement.fenetre(id, *boite, n);
        assert!(f.coupee() && f.cachees_en_bas() > 0, "il défile : {f:?}");
        let montree = app.renderer.hauteurs_montrees(&board, None);
        assert_eq!(montree.get(id), None, "le dessin montre sa boîte");
    }
    for (id, x, y) in TROIS {
        let b = app.store.boite_d_un_noeud(app.store.active_board_id(), id);
        assert_eq!(
            b.ok(),
            Some(Rect::new(x, y, 600.0, 400.0)),
            "{id} n'a pas bougé"
        );
    }
    app.store.undo();
    assert!(textes(&app).is_empty(), "un seul Ctrl+Z");
}

#[test]
fn bug_363_dans_une_membrane_ils_sont_a_elle() {
    let bac = Bac::neuf("363-dedans");
    let mut app = app();
    let avant = app.store.project.boards.clone();
    lacher(&mut app, &bac, (500.0, 300.0));
    sans_chevauchement(&app);
    let b = app.store.active_board().expect("le tableau");
    let siens = (b.annotations.iter()).filter(|a| a.membrane_id() == Some("a"));
    assert_eq!(siens.count(), 2);
    app.store.undo();
    assert_eq!(
        app.store.project.boards, avant,
        "ce qui a été poussé revient"
    );
}

#[test]
fn bug_363_pose_hors_de_l_ecran_la_vue_va_le_montrer() {
    let bac = Bac::neuf("363-vue");
    let mut ici = app();
    ici.store
        .active_board_mut()
        .expect("le tableau")
        .annotations
        .clear();
    ici.deposer(
        &[bac.ecrit("court.md", b"trois mots ici")],
        Vec::new(),
        &[],
        (300.0, 300.0),
        None,
    );
    assert!(
        !ici.vol.en_cours(),
        "posé sous le doigt, la vue ne bouge pas"
    );

    let mut ailleurs = app();
    let geante = Annotation::membrane("geante", -9000.0, -9000.0, 9290.0, 20_000.0);
    let droite = Annotation::membrane("droite", 330.0, -9000.0, 9000.0, 20_000.0);
    let b = ailleurs.store.active_board_mut().expect("le tableau");
    b.annotations = vec![geante, droite];
    lacher(&mut ailleurs, &bac, (300.0, 300.0));
    sans_chevauchement(&ailleurs);
    assert!(ailleurs.vol.en_cours(), "posé loin, la vue y va");
}

#[test]
fn bug_363_un_long_texte_colle_nait_en_page_et_ecrire_ne_le_deplie_pas() {
    let mut app = app();
    let board = app.store.active_board_id().to_string();
    app.coller_un_texte(&board, (1500.0, 0.0), &longue(400));
    let (id, texte, boite) = textes(&app).remove(0);
    assert_eq!(boite.height, hauteur_de_page(boite.width));
    app.start_text_edit(id, texte);
    app.apply_text_command(Command::Insert("\nencore\nencore".into()), false);
    assert_eq!(textes(&app)[0].2.height, boite.height, "pendant la frappe");
    app.commit_editing();
    let (_, texte, apres) = textes(&app).remove(0);
    assert!(texte.contains("encore"), "la frappe est gardée");
    assert_eq!(apres.height, boite.height, "une fois validé");
}

/// **Une feuille garde sa largeur** : une lettre qui allonge sa plus longue ligne ne bouge ni la boîte, ni la page, ni ce qui
/// l'entoure, pendant la frappe comme une fois validé. Réduit à quelques mots, le texte reprend la largeur de ses lignes.
#[test]
fn bug_363_une_lettre_ne_change_pas_la_feuille() {
    let mut app = app();
    let board = app.store.active_board_id().to_string();
    let phrase = "Une phrase ordinaire, avec des mots courts et longs, des accents et une fin. ";
    let long = format!("{}\n\n", phrase.repeat(6)).repeat(30);
    app.coller_un_texte(&board, (1500.0, 0.0), &long);
    let (id, texte, boite) = textes(&app).remove(0);
    app.start_text_edit(id.clone(), texte);
    let lieux: Vec<usize> = long.match_indices("mots").map(|(i, _)| i + 2).collect();
    for ou in lieux.iter().step_by(9) {
        let s = app.editing_session.as_mut().expect("la saisie");
        s.selection = glucose_core::text::Selection::at(*ou);
        for lettre in ["a", "b", "c", "d", "e"] {
            app.apply_text_command(Command::Insert(lettre.into()), false);
            assert_eq!(textes(&app)[0].2, boite, "une lettre en {ou}");
        }
    }
    app.commit_editing();
    let (_, texte, apres) = textes(&app).remove(0);
    assert!(texte.contains("moabcdets"), "la frappe est gardée");
    assert_eq!(apres, boite, "une fois validé");
    // Sous la page puis au-dessus, deux fois, dans une seule saisie : la largeur ne bouge qu'une fois validé.
    app.start_text_edit(id, texte);
    let large = format!("{}\n{}", "m".repeat(400), "un mot ".repeat(40));
    for ecrit in [&large, &long, "court", &long, "court"] {
        app.apply_text_command(Command::SelectAll, false);
        app.apply_text_command(Command::Insert(ecrit.to_string()), false);
        assert_eq!(textes(&app)[0].2.width, boite.width, "pendant la frappe");
    }
    app.commit_editing();
    let court = textes(&app)[0].2;
    assert!(court.width < boite.width / 2.0, "{court:?}");
}

/// Un texte qu'on écrit à la main, et qui montrait tout, montre toujours tout : la page est pour ce qui arrive déjà long.
#[test]
fn bug_363_un_texte_qu_on_ecrit_grandit_comme_avant() {
    let mut app = app();
    let board = app.store.active_board_id().to_string();
    app.coller_un_texte(&board, (1500.0, 0.0), "une ligne");
    let (id, texte, _) = textes(&app).remove(0);
    app.start_text_edit(id, texte);
    // Il franchit la page en écrivant, et y repasse : ni l'un ni l'autre ne change sa largeur.
    let court = format!("une ligne\n{}", longue(5));
    let long = format!("{court}{}", "\n- ligne 5".repeat(120));
    let ecrire = |app: &mut GlucoseApp, t: &str| {
        app.apply_text_command(Command::SelectAll, false);
        app.apply_text_command(Command::Insert(t.into()), false);
        textes(app)[0].2
    };
    let depart = ecrire(&mut app, &court);
    for _ in 0..2 {
        let deplie = ecrire(&mut app, &long);
        assert!(deplie.height > 2.0 * hauteur_de_page(deplie.width));
        assert_eq!(deplie.width, depart.width, "au-delà de la page");
        assert_eq!(ecrire(&mut app, &court), depart, "en deçà");
    }
    ecrire(&mut app, &long);
    app.commit_editing();
    let (id, _, boite) = textes(&app).remove(0);
    assert!(
        boite.height > 2.0 * hauteur_de_page(boite.width),
        "{boite:?}"
    );
    let a = app.store.project.annotation(&board, &id).expect("le texte");
    assert!(!app.renderer.defile_en_page(a), "rien n'est caché");
}

#[test]
fn bug_363_un_document_rouvert_garde_ses_pages() {
    let bac = Bac::neuf("363-rouvert");
    let mut app = app();
    lacher(&mut app, &bac, (3000.0, 0.0));
    let avant = textes(&app);
    app.fit_all_text_cards();
    assert_eq!(textes(&app), avant);
}

#[test]
fn bug_363_une_page_rangee_au_hasard_ne_couvre_rien() {
    use glucose_core::hasard::Hasard;
    let bac = Bac::neuf("363-hasard");
    let mut h = Hasard::de(363);
    let mut app = app();
    for tour in 0..12 {
        let n = 1 + h.sous(10);
        let lot: Vec<_> = (0..n)
            .map(|i| match h.sous(4) {
                0 => bac.png(&format!("{tour}-{i}.png")),
                1 => bac.ecrit(&format!("{tour}-{i}.blend"), &[0; 4]),
                2 => bac.ecrit(&format!("{tour}-{i}.md"), longue(200).as_bytes()),
                _ => bac.ecrit(&format!("{tour}-{i}.md"), b"court"),
            })
            .collect();
        let point = (h.reel() * 3000.0 - 500.0, h.reel() * 2000.0 - 500.0);
        app.deposer(&lot, Vec::new(), &[], point, None);
        sans_chevauchement(&app);
    }
}

/// Le rendu ne sert qu'à mesurer : une page tirée plus haut montre plus de lignes, et le texte entier au bout.
#[test]
fn bug_363_tiree_a_la_main_une_page_montre_plus() {
    let r = Renderer::new();
    let montre = |h: f64| {
        r.defilement
            .fenetre("t", Rect::new(0.0, 0.0, LARGEUR_DE_LECTURE, h), 400)
    };
    let page = montre(hauteur_de_page(LARGEUR_DE_LECTURE));
    assert!(page.coupee());
    assert!(montre(2_000.0).visibles > page.visibles);
    assert!(!montre(50_000.0).coupee());
}

/// **🐞 500 : tout ce qu'un lot pose est choisi**, photos et fichiers, et rien d'avant ; un seul fichier l'est comme avant.
#[test]
fn bug_500_tout_le_lot_reste_choisi() {
    let mut app = app();
    let bac = Bac::neuf("lot-500");
    app.store.select_annotation("a".into(), false);
    let mut lot: Vec<_> = (0..5).map(|i| bac.png(&format!("{i}.png"))).collect();
    app.deposer(&lot, Vec::new(), &[], (3000.0, 0.0), None);
    assert_eq!(app.store.selected_image_ids.len(), 5);
    assert!(app.store.selected_annotation_ids.is_empty());

    lot.push(bac.ecrit("note.md", b"- une note"));
    app.deposer(&lot, Vec::new(), &[], (6000.0, 0.0), None);
    assert_eq!(app.store.selected_image_ids.len(), 5, "les neuves seules");
    assert_eq!(app.store.selected_annotation_ids.len(), 1, "et la note");

    app.deposer(&lot[..1], Vec::new(), &[], (9000.0, 0.0), None);
    assert_eq!(app.store.selected_image_ids.len(), 1);
}
