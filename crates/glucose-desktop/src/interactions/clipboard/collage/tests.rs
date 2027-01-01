//! 🐞 305 : une application qui ne répond pas ne tient plus l'écran.

use super::*;
use crate::plateforme::selection::Pixels;
use glucose_core::types::Annotation;
use std::sync::mpsc::Sender;
use winit::window::CursorIcon;

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.ui.current_toast = None;
    app
}

fn tableau(app: &GlucoseApp) -> Cible {
    Cible::Tableau(app.endroit((0.0, 0.0)))
}

/// Une application qui répond quand l'épreuve le veut : lâcher l'envoi, c'est la voir tomber.
fn une_lente(app: &mut GlucoseApp, cible: Cible) -> Sender<Lu<Forme>> {
    let (envoi, recu) = channel::<Lu<Forme>>();
    app.lire_ailleurs(cible, move || recu.recv().unwrap_or(Ok(None)));
    envoi
}

fn texte(t: &str) -> Lu<Forme> {
    Ok(Some(Forme::Texte(t.into())))
}

fn textes(app: &GlucoseApp) -> Vec<String> {
    (app.store
        .active_board()
        .expect("tableau")
        .annotations
        .iter())
    .filter_map(|a| match a {
        Annotation::Text { text, .. } => Some(text.clone()),
        _ => None,
    })
    .collect()
}

/// Ouvre un texte à écrire, son curseur à la fin.
fn ecrire(app: &mut GlucoseApp, id: &str, contenu: &str) {
    let board = app.store.project.active_board_id.clone();
    (app.store).add_annotation(&board, Annotation::text(id, 0.0, 0.0, contenu));
    let curseur = glucose_core::text::Selection::at(contenu.len());
    app.start_text_edit_at(id.into(), contenu.into(), curseur);
}

/// **Une application muette** : la boucle passe et repasse sans l'attendre ; à une seconde le collage se voit au curseur,
/// à deux minutes il se renonce, et rien ne reste en route.
#[test]
fn bug_305_une_application_muette_ne_tient_pas_l_ecran() {
    let mut app = app();
    let cible = tableau(&app);
    let muette = une_lente(&mut app, cible);
    let debut = app.echanges.collages[0].depuis;

    app.suivre_les_collages(false, debut);
    assert!(app.echanges.en_cours());
    assert_eq!(app.ui.toast_message(), None, "rien à dire si tôt");

    assert_ne!(app.current_cursor(), CursorIcon::Progress, "ni à montrer");

    app.suivre_les_collages(false, debut + SE_VOIT);
    assert_eq!(app.current_cursor(), CursorIcon::Progress);
    assert_eq!(app.ui.toast_message(), None, "le curseur suffit");

    app.suivre_les_collages(false, debut + RENONCE);
    let dit = app
        .ui
        .toast_message()
        .expect("le renoncement se dit")
        .to_string();
    assert!(dit.contains("ne répond pas"), "{dit}");
    assert!(!app.echanges.en_cours(), "plus rien n'est en route");
    assert_ne!(app.current_cursor(), CursorIcon::Progress);
    let _ = muette.send(texte("trop tard"));
    app.suivre_les_echanges(true);
    assert_eq!(textes(&app), Vec::<String>::new());
}

/// **Un second collage n'attend pas le premier** : il se pose, l'autre reste en route et se pose à son heure,
/// là où il visait.
#[test]
fn bug_305_un_collage_lent_ne_retient_pas_le_suivant() {
    let mut app = app();
    let cible = tableau(&app);
    let lente = une_lente(&mut app, cible.clone());
    app.lire_ailleurs(cible, || texte("le second"));
    while app.echanges.collages.len() > 1 {
        app.suivre_les_echanges(false);
        std::thread::yield_now();
    }
    assert_eq!(textes(&app), ["le second"]);
    lente.send(texte("le premier")).expect("attendu");
    app.suivre_les_echanges(true);
    assert_eq!(textes(&app), ["le second", "le premier"]);
}

/// **Le texte arrive dans ce qu'on écrit**, au curseur, d'un seul saut de ligne, et s'annule à part.
#[test]
fn bug_305_le_texte_colle_arrive_dans_la_saisie() {
    let mut app = app();
    ecrire(&mut app, "n", "avant ");
    let lente = une_lente(&mut app, Cible::Saisie("n".into()));
    lente.send(texte("a\r\nb")).expect("attendu");
    app.suivre_les_echanges(true);
    let ecrit = |a: &GlucoseApp| a.editing_session.as_ref().map(|s| s.buffer.clone());
    assert_eq!(ecrit(&app).as_deref(), Some("avant a\nb"));
    app.apply_text_command(crate::interactions::text_edit::keys::Command::Undo, false);
    assert_eq!(ecrit(&app).as_deref(), Some("avant "));
}

/// **On n'écrit plus au même endroit** : le texte ne va pas dans un autre, et cela se dit.
#[test]
fn bug_305_un_texte_ne_se_colle_pas_dans_un_autre() {
    let mut app = app();
    ecrire(&mut app, "ici", "ici");
    let lente = une_lente(&mut app, Cible::Saisie("ailleurs".into()));
    lente.send(texte(" perdu")).expect("attendu");
    app.suivre_les_echanges(true);
    let session = app.editing_session.as_ref().expect("toujours ouverte");
    assert_eq!(session.buffer, "ici");
    assert!((app.ui.toast_message()).is_some_and(|m| m.contains("trop tard")));

    // La même règle pour un champ : une autre question posée depuis n'est pas la sienne.
    app.ui.current_toast = None;
    let question = crate::ui::question::Question {
        titre: "Celle d'à présent".into(),
        champ: Some(Default::default()),
        ..Default::default()
    };
    app.demander(question, crate::ui::question::Suite::Rejoindre);
    let champ = Cible::Champ(OuEcrire::Question, Some("Une question d'avant".into()));
    let lente = une_lente(&mut app, champ);
    lente.send(texte("perdu")).expect("attendu");
    app.suivre_les_echanges(true);
    assert!((app.ui.toast_message()).is_some_and(|m| m.contains("trop tard")));
}

/// **Un autre document ouvert** : ce qui se lisait pour l'ancien ne s'y pose pas, et cela se dit — même dans un texte
/// du même nom, qu'on y écrit déjà.
#[test]
fn bug_305_un_autre_document_oublie_les_collages() {
    let mut app = app();
    let cible = tableau(&app);
    let lente = une_lente(&mut app, cible);
    app.quitter_le_document();
    lente.send(texte("pour l'ancien")).expect("elle attend");
    app.suivre_les_echanges(true);
    assert_eq!(textes(&app), Vec::<String>::new());
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(dit.contains("changement de document"), "{dit}");

    ecrire(&mut app, "t", "le premier");
    let lente = une_lente(&mut app, Cible::Saisie("t".into()));
    app.quitter_le_document();
    app.start_text_edit("t".into(), "le second".into());
    let _ = lente.send(texte("pour l'ancien"));
    app.suivre_les_echanges(true);
    let session = app.editing_session.as_ref().expect("on y écrit");
    assert_eq!(session.buffer, "le second");
}

/// **Un fil tombé se dit**, au lieu d'attendre toujours.
#[test]
fn bug_305_une_lecture_tombee_se_dit() {
    let mut app = app();
    let cible = tableau(&app);
    app.lire_ailleurs(cible, || panic!("exprès"));
    app.suivre_les_echanges(true);
    assert!((app.ui.toast_message()).is_some_and(|m| m.contains("arrêtée")));
}

/// Le presse-papiers du système se lit ailleurs, sauf sous Android ; celui d'une épreuve, sur place.
#[test]
fn bug_305_celui_du_systeme_ne_s_attend_pas_ici() {
    assert!(Acces::Systeme.se_fait_attendre());
    assert!(!Acces::ASoi.se_fait_attendre());
}

/// **Un lot, puis la première autre forme** : ce que lit le fil d'un `Ctrl+V`.
#[test]
fn bug_305_le_fil_lit_le_lot_puis_le_reste() {
    let mut acces = Acces::ASoi;
    acces.ecrire("un texte".into()).expect("écrit");
    assert_eq!(lire_tout(&mut acces, || None), texte("un texte"));
    let octets = glucose_core::persist::encode(
        &glucose_core::types::Project::new("lot"),
        &Default::default(),
        0,
    );
    let lot = crate::plateforme::presse_papiers::lot_deja_la;
    assert!(matches!(
        lire_le_lot(lot(octets), || None),
        Ok(Some(Forme::Lot(_)))
    ));
    assert!(
        lire_le_lot(lot(vec![1, 2, 3]), || None).is_err(),
        "illisible : il le dit"
    );
    presse_papiers::oublier_le_sien();
}

/// 🐞 540 — des blocs venus d'ailleurs n'entrent que dans la place libre : rien ne se pose, et la phrase dit quoi faire.
#[test]
fn place_540_des_blocs_trop_grands_ne_se_collent_pas() {
    let mut blocs = glucose_core::types::Project::new("lot");
    for i in 0..10 {
        let t = Annotation::text(&format!("t{i}"), 0.0, 0.0, "copié");
        blocs.boards[0].annotations.push(t);
    }
    let octets = glucose_core::persist::encode(&blocs, &Default::default(), 0);
    let etroite: Machine = || {
        Some(Memoire {
            totale: 1 << 30,
            disponible: 1000,
        })
    };
    for (machine, colles) in [(etroite, 0), ((|| None) as Machine, 10)] {
        let mut app = app();
        app.disque.machine = machine;
        let Cible::Tableau(endroit) = tableau(&app) else {
            panic!("un tableau");
        };
        let lot = crate::plateforme::presse_papiers::lot_deja_la(octets.clone());
        app.coller_ce_lot(endroit, lot);
        app.suivre_les_echanges(true);
        let b = app.store.board(&app.store.project.active_board_id);
        assert_eq!(b.map_or(0, |b| b.annotations.len()), colles);
        let dit = app.ui.toast_message().unwrap_or_default();
        assert_eq!(dit.contains(PAS_LA_PLACE), colles == 0, "{dit}");
    }
}

/// **Un collage lent se pose sur le tableau de son `Ctrl+V`**, quelle que soit sa forme ; ce tableau parti, rien
/// ne se colle, et cela se dit.
#[test]
fn endroit_un_collage_lent_reste_sur_son_tableau() {
    let formes: [fn() -> Forme; 4] = [
        || {
            let ici = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
            Forme::Fichiers(vec![ici.into()])
        },
        || Forme::Texte("bonjour".into()),
        || {
            Forme::Image(Image::Pixels(Pixels {
                width: 1,
                height: 1,
                bytes: vec![255; 4],
            }))
        },
        || {
            let mut lot = glucose_core::types::Project::new("lot");
            let board = &mut lot.boards[0];
            (board.annotations).push(Annotation::text("t", 0.0, 0.0, "copié"));
            let octets = glucose_core::persist::encode(&lot, &Default::default(), 0);
            Forme::Lot(Box::new(
                glucose_core::persist::decode(&octets).expect("un lot"),
            ))
        },
    ];
    for (i, forme) in formes.into_iter().enumerate() {
        for parti in [false, true] {
            let mut app = app();
            let ailleurs = app.store.project.active_board_id.clone();
            let ici = app.store.add_board("ici");
            app.store.set_active_board_id(&ici);
            let cible = tableau(&app);
            let lente = une_lente(&mut app, cible);
            app.store.set_active_board_id(&ailleurs);
            if parti {
                app.store.try_remove_board(&ici).expect("retiré");
            }
            let compte = |app: &GlucoseApp, b: &str| {
                (app.store.board(b)).map_or(0, |b| b.images.len() + b.annotations.len())
            };
            lente.send(Ok(Some(forme()))).expect("elle attend");
            app.suivre_les_echanges(true);
            assert_eq!(compte(&app, &ailleurs), 0, "forme {i} : rien ici");
            assert_eq!(compte(&app, &ici), usize::from(!parti), "forme {i}");
            let dit = app.ui.toast_message().unwrap_or_default();
            assert_eq!(dit.contains("rien n'est posé"), parti, "forme {i} : {dit}");
        }
    }
}

/// **🐞 463 : une photo collée garde ses octets**, et sa taille : un JPEG réencodé en PNG pesait plusieurs fois son poids.
#[test]
fn bug_463_une_photo_collee_garde_ses_octets() {
    let mut ecrit = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_fn(90, 60, |x, y| image::Rgb([x as u8, y as u8, 90]))
        .write_to(&mut ecrit, image::ImageFormat::Jpeg)
        .expect("un JPEG");
    let jpeg = ecrit.into_inner();
    let mut app = app();
    let cible = tableau(&app);
    let lue = crate::plateforme::image_collee::lire(jpeg.clone());
    app.lire_ailleurs(cible, move || lue.map(|i| Some(Forme::Image(i))));
    app.suivre_les_echanges(true);
    let image = &app.store.active_board().expect("le tableau").images[0];
    assert_eq!((image.original_width, image.original_height), (90.0, 60.0));
    let cle = image.src.as_deref().expect("sa clé");
    assert_eq!(app.disque.objets.lire_en_attendant(cle), Some(jpeg));
}
