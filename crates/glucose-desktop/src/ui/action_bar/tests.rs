//! Ce que la barre d'action montre, où elle le montre, et ce qu'elle refuse de laisser
//! passer.

use super::*;
use crate::typography::Typography;
use glucose_core::types::{Annotation, BoardImage};

const SCREEN: (f32, f32) = (1440.0, 900.0);

fn store_with(images: usize, cartes: usize) -> Store {
    let mut store = Store::new("barre");
    let board = store.project.active_board_id.clone();
    for k in 0..images {
        store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 100.0, 100.0),
        );
    }
    for k in 0..cartes {
        store.add_annotation(&board, Annotation::text(format!("a{k}"), 0.0, 0.0, "x"));
    }
    store.set_selected_image_ids((0..images).map(|k| format!("i{k}")).collect());
    store.set_selected_annotation_ids((0..cartes).map(|k| format!("a{k}")).collect());
    store
}

fn bar(store: &Store, typo: &Typography) -> Option<ActionBar> {
    layout_action_bar(
        store,
        typo,
        (crate::ui::visible::Visible::nu(SCREEN), 1.0),
        glucose_core::groupe::Origine::Commune,
    )
}

#[test]
fn test_sans_selection_la_barre_nexiste_pas() {
    let typo = Typography::new();
    let mut store = store_with(2, 0);
    store.clear_selection();
    assert!(
        bar(&store, &typo).is_none(),
        "une barre vide volerait une bande de canevas pour ne rien dire"
    );
}

#[test]
fn test_le_compteur_saccorde() {
    let typo = Typography::new();
    assert_eq!(
        bar(&store_with(1, 0), &typo)
            .expect("une barre")
            .count_label,
        "1 sélectionné"
    );
    assert_eq!(
        bar(&store_with(2, 0), &typo)
            .expect("une barre")
            .count_label,
        "2 sélectionnés"
    );
    // Images et cartes comptent ensemble : c'est « ce qui est sélectionné », pas « les
    // images sélectionnées ».
    assert_eq!(
        bar(&store_with(2, 3), &typo)
            .expect("une barre")
            .count_label,
        "5 sélectionnés"
    );
}

/// Fiche 10 — la pastille est **centrée** et posée à 12 px du bas.
#[test]
fn test_la_pastille_est_centree_en_bas() {
    let typo = Typography::new();
    let b = bar(&store_with(3, 0), &typo).expect("une barre");
    let (x, y, w, h) = b.rect;
    assert!(
        ((x + w / 2.0) - SCREEN.0 / 2.0).abs() < 0.5,
        "centre à {} au lieu de {}",
        x + w / 2.0,
        SCREEN.0 / 2.0
    );
    assert!(
        ((y + h) - (SCREEN.1 - BOTTOM)).abs() < 0.5,
        "bas à {} au lieu de {}",
        y + h,
        SCREEN.1 - BOTTOM
    );
}

/// Une carte ou un dossier ne porte pas de verrou : le bouton n'a alors rien à faire là.
#[test]
fn test_sans_image_le_bouton_du_verrou_nest_pas_propose() {
    let typo = Typography::new();
    let b = bar(&store_with(0, 2), &typo).expect("une barre");
    let clics: Vec<_> = b.buttons.iter().map(|x| x.click).collect();
    assert_eq!(
        clics,
        vec![
            ActionBarClick::BasculerLOrigine,
            ActionBarClick::Faire(Commande::Grouper),
            ActionBarClick::Delete
        ]
    );
}

/// **L'origine du groupe n'a de bouton que pour un groupe**, et il dit l'origine choisie
/// (fiche 53 § 10).
#[test]
fn test_le_bouton_de_l_origine_dit_l_origine_et_n_existe_qu_en_groupe() {
    use glucose_core::groupe::Origine;
    let typo = Typography::new();
    let seule = bar(&store_with(1, 0), &typo).expect("une barre");
    assert!(seule
        .buttons
        .iter()
        .all(|b| b.click != ActionBarClick::BasculerLOrigine));
    let deux = store_with(2, 0);
    let commune = layout_action_bar(
        &deux,
        &typo,
        (crate::ui::visible::Visible::nu(SCREEN), 1.0),
        Origine::Commune,
    )
    .expect("");
    let chacune = layout_action_bar(
        &deux,
        &typo,
        (crate::ui::visible::Visible::nu(SCREEN), 1.0),
        Origine::Individuelle,
    )
    .expect("");
    let bouton = |b: &ActionBar| {
        b.buttons
            .iter()
            .find(|x| x.click == ActionBarClick::BasculerLOrigine)
            .map(|x| (x.label, x.icon))
    };
    assert_eq!(
        bouton(&commune),
        Some(("Origine commune", IconType::OrigineCommune))
    );
    assert_eq!(
        bouton(&chacune),
        Some(("Origines individuelles", IconType::OriginesIndividuelles))
    );
}

#[test]
fn test_le_bouton_dit_letat_et_pas_seulement_laction() {
    let typo = Typography::new();
    let mut store = store_with(2, 0);
    let b = bar(&store, &typo).expect("une barre");
    let verrou = &b.buttons[0];
    assert_eq!(verrou.label, "Verrouiller");
    assert_eq!(verrou.icon, IconType::Unlock);
    assert!(!verrou.on);

    let board = store.project.active_board_id.clone();
    store.toggle_lock_selection(&board);
    let b = bar(&store, &typo).expect("une barre");
    let verrou = &b.buttons[0];
    assert_eq!(verrou.label, "Verrouillé", "l'état, pas l'action");
    assert_eq!(verrou.icon, IconType::Lock);
    assert!(verrou.on, "et il porte le rouge de l'interface");
}

/// Une sélection mixte n'est pas « verrouillée » : le bouton propose de la fermer.
#[test]
fn test_une_selection_partiellement_verrouillee_propose_de_verrouiller() {
    let typo = Typography::new();
    let mut store = store_with(3, 0);
    let board = store.project.active_board_id.clone();
    store.set_selected_image_ids(vec!["i0".into()]);
    store.toggle_lock_selection(&board);
    store.set_selected_image_ids(vec!["i0".into(), "i1".into(), "i2".into()]);

    let b = bar(&store, &typo).expect("une barre");
    assert_eq!(b.buttons[0].label, "Verrouiller");
    assert!(!b.buttons[0].on);
}

/// Le clic et le tracé lisent la même géométrie (loi L4) : viser le centre d'un bouton
/// déclenche ce bouton, toujours.
#[test]
fn test_chaque_bouton_repond_en_son_centre() {
    let typo = Typography::new();
    let b = bar(&store_with(2, 1), &typo).expect("une barre");
    assert_eq!(
        b.buttons.len(),
        6,
        "verrou, tourner, recadrer, origine du groupe, groupement et suppression"
    );
    for btn in &b.buttons {
        let (x, y, w, h) = btn.rect;
        assert_eq!(
            hit_action_bar(&b, x + w / 2.0, y + h / 2.0),
            Some(btn.click),
            "{:?} ne répond pas en son centre",
            btn.click
        );
    }
}

/// Ce qui tombe sur la pastille ne descend jamais au canevas : sinon, cliquer entre deux
/// boutons désélectionne, et la barre disparaît sous le doigt.
#[test]
fn test_la_pastille_prend_tout_ce_qui_tombe_dessus() {
    let typo = Typography::new();
    let b = bar(&store_with(2, 0), &typo).expect("une barre");
    let (x, y, w, h) = b.rect;

    // Le creux entre le compteur et le premier bouton : aucun bouton, mais la pastille.
    let creux = (b.separator_x + 1.0, y + h / 2.0);
    assert!(covers(&b, creux.0, creux.1));
    assert_eq!(hit_action_bar(&b, creux.0, creux.1), None);

    assert!(!covers(&b, x - 1.0, y + h / 2.0), "à gauche de la pastille");
    assert!(!covers(&b, x + w / 2.0, y - 1.0), "au-dessus");
}

/// Les boutons se suivent sans se chevaucher ni sortir de la pastille.
#[test]
fn test_les_boutons_tiennent_dans_la_pastille_et_ne_se_marchent_pas_dessus() {
    let typo = Typography::new();
    for (images, cartes) in [(1, 0), (0, 1), (3, 2), (11, 0)] {
        let store = store_with(images, cartes);
        let b = bar(&store, &typo).expect("une barre");
        let (bx, _, bw, _) = b.rect;
        let mut precedent = b.separator_x;
        for btn in &b.buttons {
            let (x, _, w, _) = btn.rect;
            assert!(x >= precedent, "{images}+{cartes} : {btn:?} recule");
            assert!(
                x + w <= bx + bw + 0.5,
                "{images}+{cartes} : {btn:?} déborde de la pastille"
            );
            precedent = x + w;
        }
    }
}

/// La barre garde sa marge sous elle, à toutes les échelles d'interface.
///
/// Sur la capture témoin, elle **paraît** toucher le bord. L'œil sur une image réduite n'est
/// pas une preuve — celui-ci mesure. Si la marge est là, le reproche porte sur sa valeur et
/// non sur un défaut de calcul, et c'est une question de goût qui se tranche en la comparant
/// à la référence.
#[test]
fn test_the_action_bar_keeps_its_margin_below() {
    let typo = crate::typography::Typography::new();
    let store = store_with(2, 2);
    for s in [1.0f32, 1.25, 1.5, 2.0] {
        for (w, h) in [(1280.0f32, 720.0f32), (1800.0, 900.0), (3840.0, 2160.0)] {
            let Some(bar) = layout_action_bar(
                &store,
                &typo,
                (crate::ui::visible::Visible::nu((w, h)), s),
                glucose_core::groupe::Origine::Commune,
            ) else {
                panic!("une barre pour 4 éléments");
            };
            let bas = bar.rect.1 + bar.rect.3;
            let marge = h - bas;
            assert!(
                marge >= BOTTOM * s - 0.5,
                "échelle {s}, écran {w}×{h} : {marge} px sous la barre, attendu {}",
                BOTTOM * s
            );
        }
    }
}

/// **Un dossier choisi a sa barre** (DOSSIER-1, fiche 60) : elle le comptait pour rien, et
/// n'apparaissait pas — un dossier n'avait aucun bouton pour s'effacer.
#[test]
fn test_dossier_1_un_dossier_seul_a_sa_barre_et_son_bouton_supprimer() {
    let typo = Typography::new();
    let mut store = store_with(0, 0);
    let board = store.project.active_board_id.clone();
    store.create_folder(
        &board,
        glucose_core::types::CanvasFolder::new("d", "Dossier", ""),
    );
    store.select_folder("d".into(), false);
    let barre = bar(&store, &typo).expect("une barre");
    assert_eq!(barre.count_label, "1 sélectionné");
    let clics: Vec<ActionBarClick> = barre.buttons.iter().map(|b| b.click).collect();
    assert_eq!(
        clics,
        vec![
            ActionBarClick::Faire(Commande::OuvrirLeChoisi),
            ActionBarClick::Delete
        ],
        "on y entre ; ni verrou ni origine pour un dossier seul"
    );
}

/// Les mots de la barre pour ce choix, dans l'ordre.
fn mots(store: &Store) -> Vec<&'static str> {
    let b = bar(store, &Typography::new()).expect("une barre");
    b.buttons.iter().map(|b| b.label).collect()
}

/// Un tableau avec un texte, un post-it, une membrane, une flèche et une photo, un seul choisi.
fn un_seul(id: &str) -> Store {
    let mut store = Store::new("un-seul");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("t", 0.0, 0.0, "un texte"));
    store.add_annotation(&board, Annotation::sticky("p", 300.0, 0.0, "un post-it"));
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 600.0, 300.0, 200.0));
    store.add_annotation(&board, Annotation::arrow("f", 0.0, 1500.0, 100.0, 1500.0));
    store.add_image(&board, BoardImage::new("i", 900.0, 0.0, 100.0, 100.0));
    store.clear_selection();
    if id == "i" {
        store.set_selected_image_ids(vec!["i".into()]);
    } else {
        store.set_selected_annotation_ids(vec![id.into()]);
    }
    store
}

/// **La barre dit ce qu'on fait du nœud choisi** (fiche 666), et rien de ce qui ne marcherait pas : une flèche ne se groupe
/// pas, et son « Écrire » est déjà dans sa propre barre.
#[test]
fn barre_666_chaque_noeud_dit_ce_qu_on_en_fait() {
    for (id, attendus) in [
        ("t", vec!["Écrire", "Répondre", "Grouper", "Supprimer"]),
        ("p", vec!["Écrire", "Répondre", "Grouper", "Supprimer"]),
        (
            "m",
            vec!["Entrer", "Nommer", "Répondre", "Grouper", "Supprimer"],
        ),
        (
            "i",
            vec![
                "Répondre",
                "Verrouiller",
                "Tourner",
                "Recadrer",
                "Grouper",
                "Supprimer",
            ],
        ),
        ("f", vec!["Supprimer"]),
    ] {
        assert_eq!(mots(&un_seul(id)), attendus, "{id}");
    }
}

/// **La place d'une action ne dépend pas de ce qu'on a choisi** : « Supprimer » au bout, « Grouper » juste avant.
#[test]
fn barre_666_supprimer_au_bout_et_grouper_juste_avant() {
    for (images, cartes) in [(1, 0), (0, 1), (2, 0), (0, 3), (4, 2)] {
        let m = mots(&store_with(images, cartes));
        assert_eq!(
            m[m.len() - 2..],
            ["Grouper", "Supprimer"],
            "{images} photos, {cartes} textes"
        );
    }
}

/// Clique ce bouton de la barre, là où elle le pose.
fn cliquer(app: &mut crate::app::GlucoseApp, mot: &str) {
    app.ui.current_toast = None;
    let (l, h) = app.taille_de_la_fenetre();
    let lieu = (app.ui.ecran_visible((l, h)), app.ui.scale_factor);
    let b = layout_action_bar(
        &app.store,
        &app.renderer.typography,
        lieu,
        app.ui.origine_du_groupe,
    )
    .expect("la barre");
    let (x, y, bl, bh) = b.buttons.iter().find(|b| b.label == mot).expect(mot).rect;
    let ici = (f64::from(x + bl / 2.0), f64::from(y + bh / 2.0));
    app.handle_cursor_moved(ici.into());
    app.handle_mouse_down(winit::event::MouseButton::Left, l, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// **Chaque bouton neuf fait ce qu'il dit** : « Écrire » ouvre ce texte, « Répondre » pose un texte et sa
/// flèche (`Ctrl+Z` : `repondre_201`), « Grouper » l'entoure.
#[test]
fn barre_666_les_boutons_font_ce_qu_ils_disent() {
    let mut app = crate::app::GlucoseApp::new();
    app.store = un_seul("t");
    cliquer(&mut app, "Écrire");
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.ann_id.as_str()),
        Some("t")
    );

    let mut app = crate::app::GlucoseApp::new();
    app.store = un_seul("t");
    cliquer(&mut app, "Répondre");
    let ecrit = app
        .editing_session
        .as_ref()
        .expect("la réponse s'écrit")
        .ann_id
        .clone();
    let relie = |a: &Annotation| {
        matches!(a, Annotation::Arrow { source_id, target_id, .. }
        if source_id.as_deref() == Some(ecrit.as_str()) && target_id.as_deref() == Some("t"))
    };
    assert!(
        app.store
            .active_board()
            .expect("")
            .annotations
            .iter()
            .any(relie),
        "reliée à t"
    );

    let mut app = crate::app::GlucoseApp::new();
    app.store = un_seul("t");
    let combien = app.store.active_board().expect("").annotations.len();
    cliquer(&mut app, "Grouper");
    assert_eq!(
        app.store.active_board().expect("").annotations.len(),
        combien + 1
    );
}

/// **« Recadrer » dit qu'il est armé, et comment en sortir**, sans rien déplacer sous la main ; une photo verrouillée
/// les garde à leur place, éteints.
#[test]
fn barre_666_recadrer_arme_dit_fini_sans_rien_deplacer() {
    let mut store = un_seul("i");
    let mut b = bar(&store, &Typography::new()).expect("une barre");
    let places = |b: &ActionBar| b.buttons.iter().map(|b| b.rect).collect::<Vec<_>>();
    let avant = places(&b);
    b.dire_l_arme(Some(GesteDePhoto::Opacite));
    assert!(
        b.buttons.iter().all(|b| !b.arme),
        "l'opacité n'est pas le recadrage"
    );
    b.dire_l_arme(Some(GesteDePhoto::Recadrer));
    let armes: Vec<_> = b
        .buttons
        .iter()
        .filter(|b| b.arme)
        .map(|b| b.label)
        .collect();
    assert_eq!(armes, ["Fini"]);
    assert_eq!(places(&b), avant);
    let board = store.project.active_board_id.clone();
    store.toggle_lock_selection(&board);
    let b = bar(&store, &Typography::new()).expect("une barre");
    let eteints: Vec<_> = b
        .buttons
        .iter()
        .filter(|b| b.eteint)
        .map(|b| b.label)
        .collect();
    assert_eq!(eteints, ["Tourner", "Recadrer"], "à leur place, éteints");
    assert_eq!(places(&b), avant, "le verrou ne déplace rien");
}

/// **Par la barre, sans une touche** : « Tourner » tourne d'un quart, « Recadrer » arme, « Fini » désarme.
#[test]
fn barre_666_une_photo_se_tourne_et_se_recadre_par_la_barre() {
    let mut app = crate::app::GlucoseApp::new();
    app.store = un_seul("i");
    let angle = |app: &crate::app::GlucoseApp| {
        let tableau = &app.store.project.active_board_id;
        app.store.image(tableau, "i").expect("la photo").rotation
    };
    assert_eq!(angle(&app), 0.0);
    cliquer(&mut app, "Tourner");
    assert_ne!(angle(&app), 0.0);
    assert!(app.store.undo());
    assert_eq!(angle(&app), 0.0, "un geste");
    cliquer(&mut app, "Recadrer");
    assert_eq!(app.geste_arme(), Some(GesteDePhoto::Recadrer));
    cliquer(&mut app, "Recadrer");
    assert_eq!(app.geste_arme(), None, "le même bouton en sort");
    let board = app.store.project.active_board_id.clone();
    app.store.toggle_lock_selection(&board);
    cliquer(&mut app, "Tourner");
    assert_eq!(angle(&app), 0.0, "verrouillée, elle ne tourne pas");
    assert!(app.ui.current_toast.is_some(), "et elle dit pourquoi");
}

/// **« Nommer » écrit le nom de la membrane** (fiche 676), sans viser son bord.
#[test]
fn barre_676_nommer_ouvre_le_nom_de_la_membrane() {
    let mut app = crate::app::GlucoseApp::new();
    app.store = un_seul("m");
    cliquer(&mut app, "Nommer");
    let ecrit = app.editing_session.as_ref().map(|s| s.ann_id.as_str());
    assert_eq!(ecrit, Some("m"));
}

/// **Au doigt, chaque bouton offre 48 points, et l'écart appartient aux deux qu'il sépare** (fiche 676) ; sur un téléphone de
/// 360 points, la barre tient dans l'écran et sous le quart de sa hauteur, une photo choisie comprise.
#[test]
fn barre_676_au_doigt_les_boutons_ont_la_taille_du_doigt() {
    let typo = Typography::new();
    let commune = glucose_core::groupe::Origine::Commune;
    for id in ["t", "m", "i"] {
        let store = un_seul(id);
        let mut ecran = Visible::nu((360.0, 780.0));
        let souris = layout_action_bar(&store, &typo, (ecran, 1.0), commune).expect("à la souris");
        ecran.au_doigt = true;
        let doigt = layout_action_bar(&store, &typo, (ecran, 1.0), commune).expect("au doigt");
        assert_eq!(souris.jeu, 0.0);
        assert_eq!(souris.buttons.len(), doigt.buttons.len());
        for b in &doigt.buttons {
            let (x, y, l, h) = b.rect;
            assert!(h + 2.0 * doigt.jeu >= CIBLE_DU_DOIGT, "{} : {h}", b.label);
            let au_bord = (x + l / 2.0, y + h + doigt.jeu - 0.5);
            assert_eq!(hit_action_bar(&doigt, au_bord.0, au_bord.1), Some(b.click));
        }
        let (x, _, l, h) = doigt.rect;
        assert!(x >= 0.0 && x + l <= 360.0, "{id} : {:?}", doigt.rect);
        assert!(h <= 780.0 / 4.0, "{id} : {h} points de haut");
    }
}
