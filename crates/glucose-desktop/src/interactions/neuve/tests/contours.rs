//! **Les contours dans l'interface neuve** (fiche 708) : où ils s'ouvrent, ce qu'un appui pose, ce qu'un canevas partagé demande.

use super::*;

/// La rangée d'un texte choisi, à cette taille, et un appui sur le mot voulu.
fn contours_de(ecran: (f32, f32)) -> GlucoseApp {
    let mut app = allumee();
    app.store.clear_selection();
    app.store.select_annotation("fond".into(), false);
    let typo = &app.renderer.typography;
    crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ecran);
    app
}

fn appuyer(app: &mut GlucoseApp, mot: &str, ecran: (f32, f32)) {
    let typo = &app.renderer.typography;
    let rangee = rangee::placer(&app.store, &app.ui, typo, ecran).expect("la rangée");
    let c = rangee.cases.iter().find(|c| c.mot == mot);
    let (x, y, w, h) = c.unwrap_or_else(|| panic!("pas de « {mot} »")).boite;
    let ici = PhysicalPosition::new(f64::from(x + w / 2.0), f64::from(y + h / 2.0));
    app.handle_cursor_moved(ici);
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    let typo = &app.renderer.typography;
    crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ecran);
}

fn le_tour(app: &GlucoseApp) -> glucose_core::types::Tour {
    let tableau = &app.store.project.active_board_id;
    let texte = app.store.project.annotation(tableau, "fond");
    texte.expect("le texte").tour()
}

/// **Les contours s'ouvrent avec les couleurs au téléphone, de leur petite case au PC** (fiche 708), en grandes cases nommées ; on en
/// essaie plusieurs sans rouvrir, toucher celui qu'on a le retire, et le halo s'éteint à côté.
#[test]
fn neuve_708_les_contours_s_ouvrent_et_se_posent() {
    use glucose_core::types::Contour;
    for (ecran, porte) in [((360.0, 780.0), "Couleur"), ((1_440.0, 900.0), "Contour")] {
        let mut app = contours_de(ecran);
        appuyer(&mut app, porte, ecran);
        let typo = &app.renderer.typography;
        let rangee = rangee::placer(&app.store, &app.ui, typo, ecran).expect("la rangée");
        let formes = rangee.cases.iter();
        let formes = formes.filter(|c| matches!(c.forme, rangee::Forme::Contour(_)));
        let dits: Vec<_> = (formes.clone()).map(|c| c.mot).collect();
        assert_eq!(dits, ["Rond", "Carré", "Pointillé", "Nu", "Halo"]);
        let grandes = |c: &rangee::Case| c.boite.2 >= 48.0 && c.boite.3 >= 48.0;
        assert!(
            formes.clone().all(grandes),
            "{ecran:?} : la cible d'un doigt"
        );
        for (mot, attendu) in [("Pointillé", Contour::Pointille), ("Carré", Contour::Carre)] {
            appuyer(&mut app, mot, ecran);
            assert_eq!(le_tour(&app).contour, attendu);
        }
        appuyer(&mut app, "Halo", ecran);
        assert!(!le_tour(&app).halo && le_tour(&app).contour == Contour::Carre);
        appuyer(&mut app, "Carré", ecran);
        assert!(!le_tour(&app).choisi, "le même le retire");
        appuyer(&mut app, porte, ecran);
        assert!(!app.ui.neuve.as_ref().expect("allumée").couleurs);
    }
}

/// **Ni un post-it ni une membrane n'ont de contour à choisir** : au PC, les couleurs d'un post-it tiennent sur la ligne, et rien ne
/// s'ouvre au-dessus.
#[test]
fn neuve_708_seul_un_texte_ouvre_les_contours() {
    let mut app = allumee();
    let tableau = app.store.project.active_board_id.clone();
    let membrane = Annotation::membrane("m", 0.0, 0.0, 300.0, 200.0);
    app.store.add_annotation(&tableau, membrane);
    let post_it = Annotation::sticky("p", 0.0, 400.0, "une note");
    app.store.add_annotation(&tableau, post_it);
    let ecran = (1_440.0, 900.0);
    for (choisi, porte, en_ligne) in [
        ("m", false, false),
        ("p", false, true),
        ("fond", true, true),
    ] {
        app.store.clear_selection();
        app.store.select_annotation(choisi.into(), false);
        let typo = &app.renderer.typography;
        crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ecran);
        let rangee = rangee::placer(&app.store, &app.ui, typo, ecran).expect("la rangée");
        let a = |f: fn(&rangee::Forme) -> bool| rangee.cases.iter().any(|c| f(&c.forme));
        assert_eq!(
            a(|f| matches!(f, rangee::Forme::Contours(_))),
            porte,
            "{choisi}"
        );
        assert_eq!(
            a(|f| matches!(f, rangee::Forme::Roue)),
            en_ligne,
            "{choisi}"
        );
    }
}

/// **La teinte du choix, et elle seule, a son anneau** : c'est elle qui est en main quand on en essaie une autre.
#[test]
fn neuve_708_la_teinte_du_choix_est_la_seule_allumee() {
    let ecran = (360.0, 780.0);
    let mut app = contours_de(ecran);
    appuyer(&mut app, "Couleur", ecran);
    let allumees = |app: &GlucoseApp| -> Vec<rangee::Forme> {
        let typo = &app.renderer.typography;
        let rangee = rangee::placer(&app.store, &app.ui, typo, ecran).expect("la rangée");
        let teintes = rangee.cases.into_iter().filter(|c| c.active);
        let teintes = teintes.map(|c| c.forme);
        teintes
            .filter(|f| matches!(f, rangee::Forme::Teinte(_) | rangee::Forme::Roue))
            .collect()
    };
    assert_eq!(allumees(&app), [rangee::Forme::Teinte(None)]);
    app.colorer_la_selection(Some(3));
    assert_eq!(allumees(&app), [rangee::Forme::Teinte(Some(3))]);
}

/// **Le premier contour d'un canevas partagé dit d'abord ce qu'il coûte** : « Annuler » ne pose rien, « Poser » le
/// pose, et le suivant ne demande plus. Seul, ou une fois la question passée, rien à demander.
#[test]
fn neuve_708_le_premier_contour_partage_se_demande() {
    use crate::ui::question::{Reponse, Suite};
    use glucose_core::store::Entourage;
    use glucose_core::types::Contour;
    let ecran = (360.0, 780.0);
    let carre = Entourage::Contour(Contour::Carre);
    let mut seul = contours_de(ecran);
    assert!(seul.entourer_la_selection(carre) && seul.ui.question.is_none());
    assert_eq!(le_tour(&seul).contour, Contour::Carre);
    let mut app = contours_de(ecran);
    assert!(app.store.partager_ce_canevas("a11"));
    for reponse in [Reponse::Annuler, Reponse::Oui] {
        assert!(app.entourer_la_selection(carre));
        let (question, suite) = app.ui.question.as_ref().expect("la question");
        assert_eq!(*suite, Suite::PremierContour(carre));
        assert!(question.texte.contains("n'ouvriront plus ce document"));
        assert_eq!(
            le_tour(&app).contour,
            Contour::Rond,
            "rien avant sa réponse"
        );
        app.repondre_a_la_question(Some(reponse));
        let pose = le_tour(&app).contour == Contour::Carre;
        assert_eq!(pose, reponse == Reponse::Oui);
    }
    assert!(app.entourer_la_selection(Entourage::Halo(false)));
    assert!(app.ui.question.is_none(), "une fois");
}
