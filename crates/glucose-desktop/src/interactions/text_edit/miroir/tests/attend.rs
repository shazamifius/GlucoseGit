//! **Au téléphone, le clavier attend le doigt dans une liste qu'on parcourt** (RECENTS-2, fiche 634) : il en couvrirait la moitié.
//! Là où rien ne se fait sans écrire, il sort tout de suite.

use super::*;
use crate::commandes::palette::But;

fn au_telephone(dossier: &std::path::Path) -> (GlucoseApp, Faux) {
    let mut app = GlucoseApp::new();
    app.ui.documents_ranges = true;
    app.disque.documents = dossier.join("documents");
    let faux = Faux::default();
    app.lancement.clavier.brancher(Box::new(faux.clone()));
    (app, faux)
}

fn un_tour(app: &mut GlucoseApp, faux: &Faux) {
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
}

fn toucher_le_champ(app: &mut GlucoseApp) {
    let (question, _) = app.ui.question.clone().expect("la palette");
    let (w, h) = app.taille_de_la_fenetre();
    let typo = &app.renderer.typography;
    let placee = crate::ui::question::placer(&question, typo, (w, h), app.ui.scale_factor);
    let ((x, y, cw, ch), _) = placee.champ.expect("le champ");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + cw / 2.0),
        f64::from(y + ch / 2.0),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, w, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

const LISTES: [But; 4] = [
    But::Ouvrir,
    But::Lancer,
    But::ChangerLeRaccourci,
    But::Interface,
];

#[test]
fn test_recents_2_le_clavier_attend_qu_on_touche_le_champ() {
    let bac = crate::epreuve::Dossier::nouveau("clavier-documents");
    for but in LISTES {
        let (mut app, faux) = au_telephone(&bac);
        app.ouvrir_la_palette(but);
        un_tour(&mut app, &faux);
        assert!(!faux.sorti(), "{but:?} : le clavier attend");
        toucher_le_champ(&mut app);
        un_tour(&mut app, &faux);
        assert!(faux.sorti(), "{but:?} : touché, le champ le sort");
        assert!(app.ui.question.is_some(), "et la palette attend toujours");
    }
}

/// **Un clavier branché au téléphone écrit sans rien toucher**, et celui de l'écran attend encore.
#[test]
fn palette_634_un_vrai_clavier_ecrit_dans_la_liste() {
    let bac = crate::epreuve::Dossier::nouveau("clavier-branche");
    for but in LISTES {
        let (mut app, faux) = au_telephone(&bac);
        app.ouvrir_la_palette(but);
        un_tour(&mut app, &faux);
        let touche = Key::Character("z".into());
        app.frapper(&crate::interactions::shortcuts::Frappe {
            logique: &touche,
            raccourci: touche.clone(),
            appuyee: true,
            texte: Some("z"),
            repetee: false,
        });
        un_tour(&mut app, &faux);
        let (q, _) = app.ui.question.as_ref().expect("la palette");
        assert_eq!(q.champ.as_ref().unwrap().texte, "z", "{but:?}");
        assert!(!faux.sorti(), "{but:?} : il attend toujours");
    }
}

/// **Chercher dans le document le sort tout de suite**, même choisi dans la palette où il attendait : les deux questions se suivent
/// d'un seul geste, et il ne doit pas croire que c'est la même.
#[test]
fn palette_634_chercher_sort_le_clavier_meme_depuis_la_palette() {
    let bac = crate::epreuve::Dossier::nouveau("clavier-chercher");
    let (mut app, faux) = au_telephone(&bac);
    app.ouvrir_la_palette(But::Chercher);
    un_tour(&mut app, &faux);
    assert!(faux.sorti(), "rien ne se cherche sans écrire");

    let (mut app, faux) = au_telephone(&bac);
    app.ouvrir_la_palette(But::Lancer);
    un_tour(&mut app, &faux);
    assert!(!faux.sorti(), "aveugle : il devait attendre");
    app.ouvrir_la_palette(But::Chercher);
    un_tour(&mut app, &faux);
    assert!(faux.sorti(), "venu de la palette");
}
