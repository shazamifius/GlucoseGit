//! **« Personne d'autre ne les voit »** (fiches 726 et 731) : tout allumé, ce qui sort de Glucose est ce qui en sortait tout éteint, à
//! l'octet près. L'écran, lui, a changé.

use super::*;
use crate::persist::export::{png, svg::Photos};
use crate::persist::miniature;
use glucose_core::types::Annotation;
use std::time::{Duration, Instant};

/// Ce que ces essais savent changer : un texte de couleur, son voisin, un texte dans une membrane de couleur.
fn un_tableau() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let ici = app.store.project.active_board_id.clone();
    let mut membrane = Annotation::membrane("m", -40.0, 200.0, 400.0, 220.0);
    if let Annotation::Membrane { color, .. } = &mut membrane {
        *color = Some("#22c55e".into());
    }
    app.store.add_annotation(&ici, membrane);
    for (id, x, y, couleur) in [
        ("colore", 0.0, 0.0, Some("#ff0d4b")),
        ("voisin", 0.0, 80.0, None),
        ("dedans", 0.0, 280.0, None),
    ] {
        let mut texte = crate::renderer::card::tests::probe_card(id, x, y);
        if let Annotation::Text { color, .. } = &mut texte {
            *color = couleur.map(Into::into);
        }
        app.store.add_annotation(&ici, texte);
    }
    app.store.clear_selection();
    app
}

/// **Tout ce qui sort**, chacun par son vrai chemin, et son nom.
fn ce_qui_sort(app: &GlucoseApp) -> Vec<(&'static str, Vec<u8>)> {
    let ici = app.store.active_board_id();
    let image = |scene: Option<png::Scene>| {
        let scene = scene.expect("de quoi dessiner");
        scene.en_png(app.peintre_de_l_export()).expect("un PNG")
    };
    let document = app.renderer.projet_tel_que_montre(&app.store.project);
    let bientot = Instant::now() + Duration::from_secs(60);
    let objets = &app.disque.objets;
    let vignette = miniature::du_projet(document.clone().into_owned(), objets, 256, bientot);
    let ombre = app.ombre_des_noeuds(ici, (10.0, 10.0), 1.0);
    let copie = app.store.extraire_la_selection(ici).map(|mut lot| {
        // Une copie porte son heure.
        lot.created_at = 0;
        format!("{lot:?} {:?}", app.store.selection_as_text())
    });
    // Ses couleurs, écrites sur d'autres : sur les siennes, un preset d'origine n'aurait rien à dire.
    let preset = app.theme_qui_sort();
    let preset = preset.ecrire_sur(&crate::theme::Theme::papier());
    vec![
        ("l'image exportée", image(png::preparer(app))),
        (
            "ce qu'une IA voit",
            image(png::vue_reduite(app, (ici, None), |(l, h)| {
                l.max(h).min(300)
            })),
        ),
        (
            "le SVG, qui est aussi la page",
            app.rendre_le_svg(Photos::Originaux).expect("un SVG").into(),
        ),
        (
            "le document, donc un partage",
            format!("{document:?}").into(),
        ),
        ("sa vignette", vignette.expect("une vignette")),
        ("l'ombre d'un glisser", ombre.expect("une ombre").rgba),
        ("une copie", copie.expect("une sélection").into()),
        ("un preset qu'on donne", preset.into()),
    ]
}

#[test]
fn essais_726_rien_d_allume_ne_sort_de_l_ecran() {
    let mut app = un_tableau();
    app.store.selected_annotation_ids.push("colore".into());
    let hier = ce_qui_sort(&app);
    let a_l_ecran = app.renderer.theme.clone();
    assert_eq!(app.theme_qui_sort(), a_l_ecran, "éteint, le même thème");
    app.montrer_les_essais(None);
    let (q, _) = app.ui.question.clone().expect("la fenêtre des essais");
    for (reponse, _) in &q.interrupteurs {
        let allume = |app: &GlucoseApp| {
            let (q, _) = app.ui.question.as_ref().expect("la fenêtre des essais");
            q.interrupteurs
                .iter()
                .any(|(r, i)| r == reponse && i.allume)
        };
        // La lumière de loin allume aussi « Texte nu » : le toucher ensuite l'éteindrait.
        if !allume(&app) {
            app.repondre_aux_essais(*reponse);
        }
    }
    assert_eq!(app.essais_allumes(), q.interrupteurs.len(), "tout");
    assert_ne!(app.renderer.theme, a_l_ecran, "l'écran a changé");
    assert_eq!(app.theme_qui_sort(), a_l_ecran, "ce qui sort, non");
    for ((quoi, avant), (_, apres)) in hier.iter().zip(ce_qui_sort(&app)) {
        assert!(!avant.is_empty(), "{quoi} : rien à comparer");
        assert!(*avant == apres, "{quoi} n'est plus le même");
    }
    app.repondre_aux_essais(TOUT_ETEINDRE);
    assert_eq!(app.renderer.theme, a_l_ecran, "éteint, l'écran revient");
}
