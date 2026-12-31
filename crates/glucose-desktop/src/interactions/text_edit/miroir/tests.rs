//! CLAVIER-1 à 3 — le clavier du système, miroir de la saisie.
//!
//! Le faux clavier ([`faux`]) fait ce que fait `MainActivity` : ce qu'on lui écrit part dans une
//! file, et n'est tenu que quand l'épreuve la **sert** — c'est ce qui rend CLAVIER-2 éprouvable.

mod faux;

use super::*;
use crate::app::GlucoseApp;
use crate::plateforme::clavier::{EtatDuClavier, Genre};
use crate::renderer::card::{text_box, TEXT_ORIGIN};
use faux::Faux;
use glucose_core::types::{Annotation, Viewport};
use winit::keyboard::{Key, NamedKey};

/// Une carte de texte en saisie, à `y` dans le monde, avec un clavier de téléphone branché.
fn sur_petit_ecran(texte: &str, y: f64) -> (GlucoseApp, Faux) {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut carte = Annotation::text("c", 0.0, y, texte);
    if let Annotation::Text { width, height, .. } = &mut carte {
        *width = Some(400.0);
        *height = Some(200.0);
    }
    app.store.add_annotation(&board, carte);
    let faux = Faux::default();
    app.lancement.clavier.brancher(Box::new(faux.clone()));
    app.start_text_edit("c".into(), texte.into());
    (app, faux)
}

fn texte_de(app: &GlucoseApp) -> &str {
    &app.editing_session.as_ref().expect("une saisie").buffer
}

// ── La frontière des unités ─────────────────────────────────────────────────

/// Java compte en `char` (UTF-16), Glucose en octets : « é » fait deux octets et une unité,
/// un emoji (U+1F600) quatre octets et deux unités. Il s'écrit échappé : la police d'Inter n'en
/// a pas le dessin, et FONT-1 refuse toute chaîne du crate qu'elle ne sait pas dessiner.
#[test]
fn test_clavier_1_les_positions_se_convertissent_entre_utf16_et_utf8() {
    let texte = "é\u{1F600}a";
    for (octet, unite) in [(0, 0), (2, 1), (6, 3), (7, 4)] {
        assert_eq!(utf8_vers_utf16(texte, octet), unite, "octet {octet}");
        assert_eq!(utf16_vers_utf8(texte, unite), octet, "unité {unite}");
    }
    assert_eq!(
        utf16_vers_utf8(texte, 2),
        2,
        "au milieu de l'emoji : le début du caractère, jamais un octet coupé"
    );
    assert_eq!(utf16_vers_utf8(texte, 99), texte.len(), "au-delà : la fin");
}

/// La plus petite réécriture, sur des caractères entiers.
#[test]
fn test_clavier_1_l_epissure_est_la_plus_petite_reecriture() {
    assert_eq!(epissure("abc", "abc"), (3..3, ""));
    assert_eq!(epissure("aa", "aaa"), (2..2, "a"), "l'ajout va à la fin");
    assert_eq!(epissure("bonjoue", "bonjour "), (6..7, "r "));
    assert_eq!(epissure("abc", "ac"), (1..2, ""));
    assert_eq!(epissure("le chat dort", "le chien dort"), (5..7, "ien"));
    assert_eq!(
        epissure("é", "è"),
        (0..2, "è"),
        "deux caractères qui partagent leur premier octet ne se coupent pas"
    );
    assert_eq!(epissure("", "salut"), (0..0, "salut"));
}

// ── Le miroir ───────────────────────────────────────────────────────────────

/// Une saisie qui s'ouvre sort le clavier sur son texte, le curseur compté en UTF-16.
#[test]
fn test_clavier_1_une_saisie_sort_le_clavier_sur_son_texte() {
    let (mut app, faux) = sur_petit_ecran("café", 0.0);
    app.suivre_le_clavier();
    faux.servir();
    assert!(faux.sorti());
    assert_eq!(faux.tient().texte, "café");
    assert_eq!(
        faux.tient().selection,
        (4, 4),
        "quatre unités, pas cinq octets"
    );
    app.commit_editing();
    app.suivre_le_clavier();
    assert!(!faux.sorti(), "la saisie finie rentre le clavier");
    assert!(!app.lancement.clavier.est_ouvert());
}

/// Ce que le clavier réécrit devient la saisie — et s'annule comme une frappe.
#[test]
fn test_clavier_1_une_reecriture_du_clavier_devient_la_saisie_et_s_annule() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
    // Une suggestion remplace « chat » par « chien » ; le curseur reste après le mot.
    faux.taper("le chien dort", 8);
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "le chien dort");
    let session = app.editing_session.as_ref().unwrap();
    assert_eq!(session.selection, Selection::at(8));
    // `Ctrl+Z` défait la réécriture, et le clavier reçoit le texte d'avant.
    app.apply_text_command(Command::Undo, false);
    assert_eq!(texte_de(&app), "le chat dort");
    app.suivre_le_clavier();
    faux.servir();
    assert_eq!(faux.tient().texte, "le chat dort");
    // Le curseur que rend le clavier compte en UTF-16 : après « à », quinze unités, seize octets.
    faux.taper("le chat dort là", 15);
    app.suivre_le_clavier();
    let session = app.editing_session.as_ref().unwrap();
    assert_eq!(session.selection, Selection::at("le chat dort là".len()));
}

/// **Au clavier du téléphone aussi** (556) : un mot tapé lettre à lettre, l'effacement, la correction au curseur restent une entrée
/// comme au bureau ; une correction ailleurs dans le texte se défait seule, et la frappe d'après aussi.
#[test]
fn neuve_556_une_correction_ailleurs_se_defait_seule() {
    let (mut app, faux) = sur_petit_ecran("un chat ", 0.0);
    let taper = |app: &mut GlucoseApp, texte: &str, ou: usize| {
        faux.taper(texte, ou);
        app.suivre_le_clavier();
        assert_eq!(texte_de(app), texte);
    };
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
    let profondeur = |app: &GlucoseApp| app.historique_du_texte.profondeur();
    for (texte, ou) in [("un chat d", 9), ("un chat do", 10), ("un chat dor", 11)] {
        taper(&mut app, texte, ou);
    }
    assert_eq!(profondeur(&app), 1, "un mot, une entrée");
    // Une suggestion remplace « chat » ; le curseur reste au bout du texte.
    taper(&mut app, "un chien dor", 12);
    assert_eq!(profondeur(&app), 2, "la correction, à part");
    taper(&mut app, "un chien dort", 13);
    taper(&mut app, "un chien dor", 12);
    taper(&mut app, "un chien do", 11);
    assert_eq!(
        profondeur(&app),
        3,
        "la lettre continue, l'effacement s'ouvre et continue"
    );
    app.apply_text_command(Command::Undo, false);
    assert_eq!(texte_de(&app), "un chien dort");
    app.apply_text_command(Command::Undo, false);
    assert_eq!(texte_de(&app), "un chat dor");
    app.apply_text_command(Command::Undo, false);
    assert_eq!(texte_de(&app), "un chat ");
}

/// **CLAVIER-2** : l'état que le clavier tenait avant un envoi ne défait pas ce que Glucose
/// vient d'écrire — ni à l'ouverture, ni quand un toucher déplace le curseur.
#[test]
fn test_clavier_2_l_etat_d_avant_l_envoi_ne_defait_rien() {
    let (mut app, faux) = sur_petit_ecran("abc", 0.0);
    app.suivre_le_clavier();
    // La file n'est pas servie : le clavier rend encore son texte vide d'avant.
    app.suivre_le_clavier();
    assert_eq!(
        texte_de(&app),
        "abc",
        "le vide d'avant n'efface pas la saisie"
    );
    faux.servir();
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "abc");
    // Glucose pose le curseur au début ; le clavier rend encore la fin.
    app.editing_session.as_mut().unwrap().selection = Selection::at(0);
    app.suivre_le_clavier();
    app.suivre_le_clavier();
    assert_eq!(app.editing_session.as_ref().unwrap().selection.head, 0);
    faux.servir();
    assert_eq!(faux.tient().selection, (0, 0));
    // Et la frappe suivante est bien lue.
    faux.taper("xabc", 1);
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "xabc");
}

/// Toucher le texte en saisie ressort le clavier, que le geste retour a rentré.
#[test]
fn test_clavier_1_toucher_le_texte_ressort_le_clavier() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    app.suivre_le_clavier();
    faux.servir();
    faux.rentrer();
    assert!(app.click_text_at((30.0, 20.0), 1, false));
    app.suivre_le_clavier();
    assert!(faux.sorti());
}

// ── CLAVIER-3 ───────────────────────────────────────────────────────────────

/// La ligne qu'on écrit remonte juste au-dessus du bas de la fenêtre — du moins possible ; une
/// ligne visible ne bouge rien.
#[test]
fn test_clavier_3_la_ligne_ecrite_reste_au_dessus_du_bas() {
    let (mut app, _) = sur_petit_ecran("une ligne", 2000.0);
    app.garder_la_ligne_en_vue();
    let vue = app.store.active_board().unwrap().viewport;
    let hauteur = f64::from(text_box(400.0).line_height);
    let bas = 2000.0 + f64::from(TEXT_ORIGIN.1) + hauteur + vue.y;
    // Le bas de ce qui se voit : le haut de la barre de couleur, que la saisie fait naître
    // (SUIVRE-1) — la fenêtre entière laissait la ligne sous elle.
    let plancher = f64::from(app.ce_qui_se_voit().1);
    // Au pixel entier près : la vue glisse de pixels entiers.
    assert!(
        (0.0..1.0).contains(&(plancher - bas)),
        "le bas de la ligne au bas : {bas}"
    );
    // Au milieu de la fenêtre, rien ne bouge : le décalage le plus proche de zéro est zéro.
    let (mut app, _) = sur_petit_ecran("une ligne", 300.0);
    let vue = app.store.active_board().unwrap().viewport;
    app.garder_la_ligne_en_vue();
    assert_eq!(
        app.store.active_board().unwrap().viewport,
        vue,
        "une ligne déjà visible ne déplace rien"
    );
}

/// Une ligne passée au-dessus — sous la bande — redescend juste sous elle.
#[test]
fn test_clavier_3_la_ligne_ecrite_redescend_sous_la_bande() {
    let (mut app, _) = sur_petit_ecran("une ligne", -500.0);
    app.garder_la_ligne_en_vue();
    let vue = app.store.active_board().unwrap().viewport;
    let haut = -500.0 + f64::from(TEXT_ORIGIN.1) + vue.y;
    let plafond = f64::from(app.ui.header_height());
    assert!(
        (haut - plafond).abs() < 1e-9,
        "le haut de la ligne sous la bande : {haut}"
    );
}

/// **Le champ d'une question passe devant le nœud** (DOCUMENTS-2) : le clavier y écrit le nom
/// tout sélectionné, ce qu'on tape le remplace, et la question partie, il revient au nœud.
#[test]
fn test_clavier_1_le_champ_d_une_question_prend_le_clavier() {
    use crate::ui::question::{Champ, Question, Suite};
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    app.suivre_le_clavier();
    faux.servir();
    let question = Question {
        titre: "Renommer".into(),
        champ: Some(Champ {
            texte: "Canevas 1".into(),
            selection: Selection::all("Canevas 1"),
        }),
        ..Default::default()
    };
    app.demander(question, Suite::Renommer("x".into()));
    app.suivre_le_clavier();
    faux.servir();
    assert_eq!(faux.tient().texte, "Canevas 1");
    assert_eq!(faux.tient().selection, (0, 9), "tout sélectionné");
    faux.taper("Lina", 4);
    app.suivre_le_clavier();
    let (question, _) = app.ui.question.as_ref().expect("la question");
    let champ = question.champ.as_ref().expect("le champ");
    assert_eq!(champ.texte, "Lina");
    assert_eq!(champ.selection, Selection::at(4));
    assert_eq!(texte_de(&app), "le chat dort", "le nœud n'a rien reçu");
    app.ui.question = None;
    app.suivre_le_clavier();
    faux.servir();
    assert_eq!(
        faux.tient().texte,
        "le chat dort",
        "le clavier revient au nœud"
    );
}

/// **Toucher le champ d'une question ressort le clavier**, que le geste retour a rentré.
#[test]
fn test_clavier_1_toucher_le_champ_ressort_le_clavier() {
    use crate::ui::question::{placer, Champ, Question, Suite};
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    let question = Question {
        titre: "Renommer".into(),
        champ: Some(Champ {
            texte: "Canevas 1".into(),
            selection: Selection::at(9),
        }),
        ..Default::default()
    };
    app.demander(question.clone(), Suite::Renommer("x".into()));
    app.suivre_le_clavier();
    faux.servir();
    faux.rentrer();
    let (w, h) = app.taille_de_la_fenetre();
    let placee = placer(
        &question,
        &app.renderer.typography,
        (w, h),
        app.ui.scale_factor,
    );
    let ((x, y, cw, ch), _) = placee.champ.expect("le champ");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + cw / 2.0),
        f64::from(y + ch / 2.0),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, w, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);
    app.suivre_le_clavier();
    assert!(faux.sorti(), "le clavier ressort");
    assert!(app.ui.question.is_some(), "et la question attend toujours");
}

mod attend;
mod champs;
mod longs;
mod retard;

/// **Entrée lance ce qu'on vient d'écrire**, sans attendre l'image d'après : le mot et la touche
/// arrivent souvent ensemble.
#[test]
fn clavier_244_entree_vise_ce_que_le_clavier_vient_d_ecrire() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    app.ouvrir_la_palette(crate::commandes::palette::But::Lancer);
    app.suivre_le_clavier();
    faux.servir();
    faux.taper("changer un raccourci", 20);
    let entree = Key::Named(NamedKey::Enter);
    app.frapper(&crate::interactions::shortcuts::Frappe {
        logique: &entree,
        raccourci: entree.clone(),
        appuyee: true,
        texte: None,
        repetee: false,
    });
    let (question, _) = app.ui.question.as_ref().expect("la suite");
    assert_eq!(question.titre, "Changer un raccourci");
}

/// **Un champ dit au clavier qu'il n'a qu'une ligne**, au toucher aussi ; un nœud, qu'il en a
/// plusieurs. Android tire de là sa touche Entrée et sa correction.
#[test]
fn clavier_244_un_champ_se_dit_d_une_ligne() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    app.suivre_le_clavier();
    assert_eq!(faux.genre(), Some(Genre::Texte), "un nœud");
    app.ouvrir_la_palette(crate::commandes::palette::But::Lancer);
    app.suivre_le_clavier();
    assert_eq!(faux.genre(), Some(Genre::Ligne), "un champ qui s'ouvre");
    faux.oublier_le_genre();
    app.lancement.clavier.redemander();
    app.suivre_le_clavier();
    assert_eq!(faux.genre(), Some(Genre::Ligne), "un champ qu'on touche");
}

/// **Un champ de chiffres demande le clavier des nombres** (🐞 530), et ce qu'un clavier y écrit d'autre n'y reste pas.
#[test]
fn code_530_le_clavier_des_nombres_sort() {
    use crate::ui::question::{Champ, Question, Reponse, Suite};
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    let question = Question {
        champ: Some(Champ::default()),
        chiffres: Some(3),
        choix: vec![("Continuer".into(), Reponse::Oui)],
        eteintes: vec![Reponse::Oui],
        ..Default::default()
    };
    app.demander(question, Suite::Renommer("x".into()));
    app.suivre_le_clavier();
    faux.servir();
    assert_eq!(faux.genre(), Some(Genre::Nombre));
    for (tape, reste, eteintes) in [("2,7", "27", 1), ("27a24", "272", 0)] {
        faux.taper(tape, tape.len());
        app.suivre_le_clavier();
        faux.servir();
        let (q, _) = app.ui.question.as_ref().expect("la question");
        assert_eq!(q.champ.as_ref().expect("le champ").texte, reste);
        assert_eq!(q.eteintes.len(), eteintes, "{tape}");
        assert_eq!(faux.tient().texte, reste, "le clavier le réapprend");
    }
}
