//! **Glucose sur un téléphone, hors écran** : la taille de son Redmi 9 — 720 × 1600
//! pixels, interface à 200 % — debout et couché, le rail replié puis déplié ; et le menu que
//! deux touchers ouvrent sur le vide, à la taille du doigt. Écrit en PNG pour être
//! montré avant qu'il essaie.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example apercu_telephone -- <dossier>
//! ```

use glucose_core::store::Store;
use glucose_core::text::Selection;
use glucose_core::types::BoardImage;
use glucose_desktop::bench;
use glucose_desktop::plateforme::marges::Marges;

/// **Les marges d'un Redmi 9 en bord à bord** (BORD-1) : la barre d'état en haut,
/// la navigation en bas ; couché, la barre d'état à gauche de l'encoche n'existe pas.
fn marges(w: u32, clavier: f32) -> Marges {
    let debout = w < 1000;
    Marges {
        haut: if debout { 60.0 } else { 0.0 },
        gauche: if debout { 0.0 } else { 60.0 },
        bas: 96.0,
        clavier,
        ..Marges::default()
    }
}
use glucose_desktop::ui::question::tuiles::{Image, Tuile};
use glucose_desktop::ui::question::{Champ, Precision, Question, Reponse, Suite};

fn document() -> Store {
    let mut store = Store::new("apercu");
    let board = store.project.active_board_id.clone();
    for i in 0..12 {
        let (col, rang) = ((i % 3) as f64, (i / 3) as f64);
        let (w, h) = [(200.0, 200.0), (260.0, 170.0), (160.0, 240.0)][i % 3];
        store.add_image(
            &board,
            BoardImage::new(format!("p{i}"), col * 290.0, rang * 290.0, w, h),
        );
    }
    store.clear_selection();
    bench::ouvert(store)
}

fn main() {
    let dossier = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    for (nom, (w, h)) in [("debout", (720, 1600)), ("couche", (1600, 720))] {
        for ouvert in [false, true] {
            let mut store = document();
            bench::frame_document(&mut store, 0.6, w, h);
            let png = bench::capture_with(&store, w, h, |ui| {
                ui.scale_factor = 2.0;
                ui.marges = marges(w, 0.0);
                ui.rail.ouvert = ouvert;
            });
            let etat = if ouvert { "deplie" } else { "replie" };
            let chemin = format!("{dossier}/telephone-{nom}-{etat}.png");
            ecrire(&chemin, &png);
        }
    }
    // Le menu du vide, ouvert par deux touchers au milieu de l'écran.
    let mut store = document();
    bench::frame_document(&mut store, 0.6, 720, 1600);
    let png = bench::capture_with(&store, 720, 1600, |ui| {
        ui.scale_factor = 2.0;
        ui.marges = marges(720, 0.0);
        ui.context_menu_at = Some((200.0, 700.0));
        ui.menu_au_doigt = true;
    });
    ecrire(
        &format!("{dossier}/telephone-debout-menu-au-doigt.png"),
        &png,
    );
    // La liste des documents, telle que le téléphone la dessine (DOCUMENTS-1).
    // Et ce qu'un appui long y demande (DOCUMENTS-2). « Renommer » se rend le clavier
    // sorti : en bord à bord, il recouvre le bas de la fenêtre (740 pixels de Gboard).
    let ecrans = [
        ("documents", liste(), 0.0),
        ("question", nouveau(), 0.0),
        ("gerer", gerer(), 0.0),
        ("renommer", renommer(), 740.0),
        ("supprimer", supprimer(), 0.0),
    ];
    for (nom, question, clavier) in ecrans {
        let mut store = document();
        bench::frame_document(&mut store, 0.6, 720, 1600);
        let png = bench::capture_with(&store, 720, 1600, |ui| {
            ui.scale_factor = 2.0;
            ui.marges = marges(720, clavier);
            // La suite ne se dessine pas.
            ui.question = Some((question, Suite::Telemetrie));
        });
        ecrire(&format!("{dossier}/telephone-debout-{nom}.png"), &png);
    }
    question_sur_les_panneaux(&dossier);
    chaque_tiroir(&dossier);
}

/// **La question du journal technique, Ordonner et Pomodoro ouverts** (DECISION-1) :
/// un téléphone, le 07/10, montrait les panneaux par-dessus la question. Rendu par le peintre
/// de l'application, panneaux compris — la capture du banc ne les dessine pas.
fn question_sur_les_panneaux(dossier: &str) {
    use glucose_desktop::dock::TabId;
    let mut app = glucose_desktop::app::GlucoseApp::new();
    app.ui.scale_factor = 2.0;
    app.ui.marges = marges(720, 0.0);
    app.ui.current_toast = None;
    app.dock_manager.toggle_tab(TabId::Organize);
    app.dock_manager.toggle_tab(TabId::Pomodoro);
    let question = Question {
        titre: "Journal technique".into(),
        texte: glucose_desktop::telemetrie::QUESTION.into(),
        choix: vec![("Oui".into(), Reponse::Oui), ("Non".into(), Reponse::Non)],
        ..Default::default()
    };
    app.ui.question = Some((question, Suite::Telemetrie));
    app.une_image_sans_fenetre((720, 1600));
    let Some(png) = app.pixmap.as_ref().and_then(|p| p.encode_png().ok()) else {
        eprintln!("aucune image");
        return;
    };
    ecrire(
        &format!("{dossier}/telephone-question-sur-les-panneaux.png"),
        &png,
    );
}

/// **Chaque tiroir, à la taille du téléphone** : un mot dessiné trop grand s'y voit d'un coup d'œil.
/// Celui des domaines porte un nom trop long, en saisie.
fn chaque_tiroir(dossier: &str) {
    use glucose_desktop::dock::domains::DomainRename;
    use glucose_desktop::dock::TabId;
    use glucose_desktop::interactions::text_entry::TextEntry;
    let tiroirs = [
        TabId::Organize,
        TabId::Pomodoro,
        TabId::Storyboard,
        TabId::Plugins,
        TabId::Preset,
        TabId::Domains,
        TabId::Temps,
        TabId::Discussion,
        TabId::Arbre,
    ];
    for tiroir in tiroirs {
        let mut app = glucose_desktop::app::GlucoseApp::new();
        app.store = document();
        app.ui.scale_factor = 2.0;
        app.ui.marges = marges(720, 0.0);
        app.ui.current_toast = None;
        for id in ["Eau", "Physique"] {
            let domaine = glucose_core::types::Domain {
                id: id.into(),
                name: id.into(),
                color: "#3b82f6".into(),
                icon: "◆".into(),
                defini_a: 0,
            };
            let _ = app.store.try_add_domain(domaine);
        }
        app.dock_manager.toggle_tab(tiroir);
        if tiroir == TabId::Domains {
            let domain_id = "Eau".to_string();
            app.dock_manager.domains.rename = Some(DomainRename {
                domain_id,
                entry: TextEntry::new("Un domaine au nom bien trop long pour sa rangée"),
            });
        }
        app.dock_manager
            .arbre
            .lire(&app.store, &app.disque.objets.noms());
        app.une_image_sans_fenetre((720, 1600));
        if let Some(png) = app.pixmap.as_ref().and_then(|p| p.encode_png().ok()) {
            ecrire(&format!("{dossier}/tiroir-{tiroir:?}.png"), &png);
        }
    }
}

/// La question de l'appui long sur un document.
fn gerer() -> Question {
    Question {
        titre: "« Canevas 2 »".into(),
        choix: vec![
            ("Renommer…".into(), Reponse::Choix(0)),
            ("Dupliquer".into(), Reponse::Choix(1)),
            ("Supprimer…".into(), Reponse::Choix(2)),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// Renommer : le nom tout sélectionné, que la première lettre tapée remplace.
fn renommer() -> Question {
    Question {
        titre: "Renommer".into(),
        champ: Some(Champ {
            texte: "Canevas 2".into(),
            selection: Selection::all("Canevas 2"),
        }),
        choix: vec![
            ("Renommer".into(), Reponse::Oui),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// Supprimer : définitif, et dit.
fn supprimer() -> Question {
    Question {
        titre: "Supprimer « Canevas 2 » ?".into(),
        texte: "C'est définitif : le document, son histoire et ses images disparaissent de ce \
                téléphone."
            .into(),
        choix: vec![
            ("Supprimer".into(), Reponse::Oui),
            ("Annuler".into(), Reponse::Annuler),
        ],
        // Entrée ne détruit rien (POPUP-1).
        focus: 1,
        ..Default::default()
    }
}

/// Une vignette d'essai : un tableau tout en largeur, d'une teinte unie.
fn vignette(rang: usize) -> Option<Image> {
    let teintes = [(70, 110, 160), (150, 90, 70), (90, 130, 80)];
    let (r, v, b) = *teintes.get(rang)?;
    let mut pixels = tiny_skia::Pixmap::new(72, 48)?;
    pixels.fill(tiny_skia::Color::from_rgba8(r, v, b, 255));
    Some(Image::nouvelle(pixels))
}

/// La palette des documents au téléphone (RECENTS-2) : chacun avec son âge, « Annuler » en bas.
fn liste() -> Question {
    let documents = [
        ("Canevas 3", "il y a 2 min"),
        ("Planches Lina", "il y a 3 h"),
        ("Canevas 2", "il y a 4 j"),
        ("Canevas 1", "il y a 12 j"),
    ];
    let mut choix: Vec<(String, Reponse)> = (documents.iter().enumerate())
        .map(|(i, (n, _))| (n.to_string(), Reponse::Choix(i)))
        .collect();
    choix.push(("Annuler".into(), Reponse::Annuler));
    let precisions = (documents.iter().enumerate())
        .map(|(i, (_, age))| {
            let texte = age.to_string();
            let introuvable = false;
            (
                Reponse::Choix(i),
                Precision {
                    texte,
                    introuvable,
                    eclats: Vec::new(),
                    rails: Vec::new(),
                    groupe: None,
                    dessous: false,
                    // Le dernier n'a pas encore la sienne ; le premier est épinglé.
                    tuile: Some(Tuile {
                        image: vignette(i),
                        epinglee: i == 0,
                    }),
                },
            )
        })
        .collect();
    Question {
        titre: "Ouvrir un document".into(),
        texte: "Touche le champ pour chercher, l'étoile pour garder un document en tête. Un appui \
            long : le renommer, le dupliquer, le supprimer."
            .into(),
        choix,
        champ: Some(Champ::default()),
        clavier_au_toucher: true,
        precisions,
        ..Default::default()
    }
}

/// La question de « Nouveau document ».
fn nouveau() -> Question {
    Question {
        titre: "Créer un nouveau document ?".into(),
        texte: "« Canevas 2 » est enregistré : il reste où il est, et se rouvre par Ouvrir.".into(),
        choix: vec![
            ("Créer".into(), Reponse::Oui),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

fn ecrire(chemin: &str, png: &[u8]) {
    match std::fs::write(chemin, png) {
        Ok(()) => println!("{chemin}"),
        Err(e) => eprintln!("{chemin} : {e}"),
    }
}
