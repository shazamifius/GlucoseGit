use super::*;

/// Deux flèches et une carte sur le tableau principal, toutes sélectionnées.
fn tableau() -> (Store, String, Vec<String>) {
    let mut store = Store::new("fleches");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::arrow("f1", 0.0, 0.0, 100.0, 0.0));
    store.add_annotation(&board, Annotation::arrow("f2", 0.0, 50.0, 100.0, 50.0));
    store.add_annotation(&board, Annotation::sticky("c", 200.0, 0.0, "une carte"));
    let ids = vec!["f1".to_string(), "f2".to_string(), "c".to_string()];
    (store, board, ids)
}

fn fleche<'a>(store: &'a Store, id: &str) -> &'a Annotation {
    store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .expect("la flèche")
}

/// **Un réglage touche les flèches, ignore le reste, et se défait d'un geste** (FLECHE-3).
#[test]
fn test_fleche_3_un_reglage_touche_les_fleches_et_se_defait() {
    let (mut store, board, ids) = tableau();
    let avant = store.project.clone();
    for reglage in [
        Reglage::Courbe(true),
        Reglage::DoubleSens(true),
        Reglage::Epaisseur(5.0),
        Reglage::Relation(Some(ArrowPredicate::Inspire)),
    ] {
        store.begin_live_edit();
        assert_eq!(
            store.regler_les_fleches(&board, &ids, reglage),
            2,
            "{reglage:?}"
        );
        store.end_live_edit();
    }
    let Annotation::Arrow {
        arrow_type,
        arrow_bidirectional,
        stroke_width,
        predicate,
        ..
    } = fleche(&store, "f2")
    else {
        panic!("une flèche");
    };
    assert_eq!(arrow_type.as_deref(), Some("curved"));
    assert!(*arrow_bidirectional);
    assert_eq!(*stroke_width, Some(5.0));
    assert_eq!(*predicate, Some(ArrowPredicate::Inspire));
    for _ in 0..4 {
        assert!(store.undo(), "un geste par réglage");
    }
    assert!(store.project == avant, "tout est défait");
}

/// **Droite s'écrit comme Tauri l'écrit** : `"straight"`, pas l'absence de valeur — un document
/// écrit ici se relit là-bas à l'identique.
#[test]
fn test_fleche_3_droite_s_ecrit_comme_tauri() {
    let (mut store, board, ids) = tableau();
    store.regler_les_fleches(&board, &ids, Reglage::Courbe(false));
    assert!(matches!(
        fleche(&store, "f1"),
        Annotation::Arrow { arrow_type: Some(t), .. } if t == "straight"
    ));
}

/// **OPERATEUR-1 — un post-it devient un opérateur, à la taille de son mot, et le redevient
/// papier ; ce qui n'est pas un post-it est ignoré ; un seul `Ctrl+Z` défait tout** (fiche 98).
#[test]
fn test_operateur_1_un_post_it_devient_un_operateur_et_se_defait() {
    let (mut store, board, mut ids) = tableau();
    let mut grand = Annotation::sticky("d", 400.0, 0.0, "un autre");
    if let Annotation::Sticky { width, height, .. } = &mut grand {
        (*width, *height) = (Some(320.0), Some(260.0));
    }
    store.add_annotation(&board, grand);
    ids.push("d".to_string());
    let avant = store.project.clone();

    store.begin_live_edit();
    let changes = store.poser_l_operateur(&board, &ids, Some(StickyOperator::Because));
    store.end_live_edit();
    assert_eq!(changes, 2, "les deux post-it, pas les flèches");
    for id in ["c", "d"] {
        let n = fleche(&store, id);
        let Annotation::Sticky { operator, text, .. } = n else {
            panic!("un post-it")
        };
        assert_eq!(*operator, Some(StickyOperator::Because));
        assert!(!text.is_empty(), "le texte n'est pas touché");
        assert_eq!(
            n.size(),
            Some((
                StickyOperator::Because.default_width(),
                crate::types::DEFAULT_OPERATOR_HEIGHT
            )),
            "un opérateur a la taille de son mot"
        );
    }
    assert_eq!(
        store.poser_l_operateur(&board, &ids, Some(StickyOperator::Because)),
        0,
        "le même opérateur ne change rien"
    );
    assert!(store.undo(), "un seul geste");
    assert_eq!(
        store.project, avant,
        "Ctrl+Z rend les papiers et leur taille"
    );

    store.poser_l_operateur(&board, &ids, Some(StickyOperator::And));
    store.poser_l_operateur(&board, &ids, None);
    let Annotation::Sticky { operator, .. } = fleche(&store, "d") else {
        panic!("un post-it")
    };
    assert_eq!(*operator, None, "Alt+0 : le papier revient");
}

/// **COULEUR-1 — colorer touche la couleur de chaque sorte, ignore les flèches, se défait d'un
/// geste, et `None` rend la couleur par défaut** (fiche 98).
#[test]
fn test_couleur_1_colorer_chaque_sorte_et_se_defait() {
    let (mut store, board, mut ids) = tableau();
    store.add_annotation(&board, Annotation::text("t", 0.0, 300.0, "un texte"));
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 600.0, 300.0, 200.0));
    store.add_annotation(&board, Annotation::sticky("o", 0.0, 900.0, "car"));
    store.poser_l_operateur(&board, &["o".to_string()], Some(StickyOperator::But));
    ids.extend(["t".to_string(), "m".to_string(), "o".to_string()]);
    let avant = store.project.clone();

    store.begin_live_edit();
    assert_eq!(
        store.colorer(&board, &ids, Some("#f472b6")),
        3,
        "sans les flèches ni l'opérateur, dont la couleur dit le sens"
    );
    store.end_live_edit();
    let rose = Some("#f472b6".to_string());
    match fleche(&store, "c") {
        Annotation::Sticky {
            bg_color, color, ..
        } => {
            assert_eq!(*bg_color, rose, "le papier d'un post-it");
            assert_eq!(*color, None, "son encre ne change pas");
        }
        _ => panic!("un post-it"),
    }
    assert!(matches!(fleche(&store, "t"), Annotation::Text { color, .. } if *color == rose));
    assert!(matches!(fleche(&store, "m"), Annotation::Membrane { color, .. } if *color == rose));
    assert!(matches!(
        fleche(&store, "f1"),
        Annotation::Arrow { color: None, .. }
    ));
    assert_eq!(store.colorer(&board, &ids, Some("#f472b6")), 0, "déjà rose");
    assert!(store.undo(), "un seul geste");
    assert_eq!(store.project, avant);

    store.colorer(&board, &ids, Some("#60a5fa"));
    store.colorer(&board, &ids, None);
    assert_eq!(
        store.project, avant,
        "par défaut : la couleur d'avant toute couleur"
    );
}

/// **COULEUR-1 — la sélection se colore, dossier compris** : `Par défaut` rend à un dossier la
/// couleur de sa naissance ; la lecture des couleurs le dit (`None`), comme pour un nœud.
#[test]
fn test_couleur_1_le_dossier_choisi_se_colore_avec_la_selection() {
    use crate::types::{CanvasFolder, COULEUR_DE_NAISSANCE};
    let (mut store, board, _) = tableau();
    // Loin de tout : un dossier aspire ce qui tombe sous lui à sa naissance.
    let mut dossier = CanvasFolder::new("d", "Dossier", "");
    dossier.x = 5000.0;
    store.create_folder(&board, dossier);
    store.select_folder("d".into(), false);
    store.set_selected_annotation_ids(vec!["c".into()]);
    assert_eq!(
        store.couleurs_choisies(),
        [None, None],
        "le post-it et le dossier"
    );
    assert_eq!(store.colorer_la_selection(Some("#34d399")), 2);
    assert_eq!(
        store.couleurs_choisies(),
        [Some("#34d399"), Some("#34d399")]
    );
    assert_eq!(store.colorer_la_selection(None), 2);
    let couleur = store
        .active_board()
        .and_then(|b| b.folders.iter().find(|f| f.id == "d"))
        .map(|f| f.color.clone());
    assert_eq!(couleur.as_deref(), Some(COULEUR_DE_NAISSANCE));
}

/// **OPACITE-1 — l'opacité d'un dossier choisi, et sa teinte, chacune à sa place** (fiche 133) :
/// opacifier ne touche ni la teinte d'un dossier, ni ce qui n'est pas un dossier ; colorer, ni
/// « Par défaut », ne touchent son opacité ; ce que la roue lit et que la pipette prend est la
/// teinte seule ; revenir à l'opacité de la naissance rend les six chiffres d'avant.
#[test]
fn opacite_1_l_opacite_et_la_teinte_d_un_dossier_ne_se_touchent_pas() {
    use crate::types::{CanvasFolder, COULEUR_DE_NAISSANCE, OPACITE_DE_NAISSANCE};
    let (mut store, board, _) = tableau();
    let mut dossier = CanvasFolder::new("d", "Dossier", "");
    dossier.x = 5000.0;
    store.create_folder(&board, dossier);
    store.select_folder("d".into(), false);
    store.set_selected_annotation_ids(vec!["c".into()]);
    let couleur_du_dossier = |s: &Store| {
        s.active_board()
            .and_then(|b| b.folders.iter().find(|f| f.id == "d"))
            .map(|f| f.color.clone())
            .unwrap_or_default()
    };
    store.colorer_la_selection(Some("#34d399"));
    assert_eq!(store.opacifier_la_selection(0x80), 1, "le dossier seul");
    assert_eq!(couleur_du_dossier(&store), "#34d39980");
    assert_eq!(
        store.couleurs_choisies(),
        [Some("#34d399"), Some("#34d399")],
        "la roue lit la teinte"
    );
    assert_eq!(
        store.couleur_du_noeud("d"),
        Some("#34d399"),
        "la pipette aussi"
    );
    store.colorer_la_selection(Some("#ff0000"));
    assert_eq!(
        couleur_du_dossier(&store),
        "#ff000080",
        "la teinte change seule"
    );
    store.colorer_la_selection(None);
    assert_eq!(
        couleur_du_dossier(&store),
        format!("{COULEUR_DE_NAISSANCE}80")
    );
    assert_eq!(
        store.couleurs_choisies(),
        [None, None],
        "« Par défaut » se lit"
    );
    assert_eq!(
        store.couleur_du_noeud("d"),
        None,
        "un dossier de naissance n'a rien à donner à la pipette (ROUE-1)"
    );
    assert_eq!(store.opacifier_la_selection(OPACITE_DE_NAISSANCE), 1);
    assert_eq!(couleur_du_dossier(&store), COULEUR_DE_NAISSANCE);
    assert_eq!(
        store.opacifier_la_selection(OPACITE_DE_NAISSANCE),
        0,
        "déjà"
    );
}

/// **ROUE-1 — la couleur que porte un nœud, pour la pipette** (fiche 99) : celle qu'on a choisie
/// pour un post-it ou un dossier ; rien pour un dossier à sa couleur de naissance, ni pour un nœud
/// qu'on n'a pas coloré, ni pour un nœud inconnu.
#[test]
fn roue_1_la_couleur_que_porte_un_noeud() {
    use crate::types::CanvasFolder;
    let (mut store, board, _) = tableau();
    let mut dossier = CanvasFolder::new("d", "Dossier", "");
    dossier.x = 5000.0;
    store.create_folder(&board, dossier);
    assert_eq!(
        store.couleur_du_noeud("d"),
        None,
        "à sa couleur de naissance"
    );
    assert_eq!(
        store.couleur_du_noeud("c"),
        None,
        "un post-it sans couleur choisie"
    );
    store.select_folder("d".into(), false);
    store.set_selected_annotation_ids(vec!["c".into()]);
    store.colorer_la_selection(Some("#34d399"));
    assert_eq!(store.couleur_du_noeud("d"), Some("#34d399"));
    assert_eq!(store.couleur_du_noeud("c"), Some("#34d399"));
    assert_eq!(store.couleur_du_noeud("inconnu"), None);
}

/// **BOUT-1 — rebrancher un bout** : il prend son nouveau nœud, ou sa place libre ; le passage de
/// texte qu'il désignait part quand il change de nœud, et reste quand il y revient.
#[test]
fn test_bout_1_rebrancher_un_bout_oublie_le_passage_de_l_ancien_noeud() {
    use crate::arrow::Extremite;
    use crate::types::{TextAnchor, TextSelection};
    let (mut store, board, _) = tableau();
    let passage = TextSelection::Anchors(vec![TextAnchor {
        start: 0,
        end: 3,
        quote: "une".into(),
        prefix: None,
        suffix: None,
    }]);
    store.update_annotation(&board, "f1", |a| {
        if let Annotation::Arrow {
            target_id,
            target_text_sel,
            ..
        } = a
        {
            *target_id = Some("c".into());
            *target_text_sel = Some(passage.clone());
        }
    });
    let cible = |s: &Store| match fleche(s, "f1") {
        Annotation::Arrow {
            target_id,
            target_text_sel,
            x2,
            y2,
            ..
        } => (target_id.clone(), target_text_sel.is_some(), (*x2, *y2)),
        _ => unreachable!(),
    };
    store.rebrancher_la_fleche(&board, "f1", Extremite::Arrivee, (Some("c"), (210.0, 5.0)));
    assert_eq!(
        cible(&store),
        (Some("c".into()), true, (210.0, 5.0)),
        "même nœud : le passage reste"
    );
    store.rebrancher_la_fleche(&board, "f1", Extremite::Arrivee, (None, (500.0, 70.0)));
    assert_eq!(
        cible(&store),
        (None, false, (500.0, 70.0)),
        "libre : le passage part"
    );
    match fleche(&store, "f1") {
        Annotation::Arrow {
            source_id, x, y, ..
        } => {
            assert_eq!(
                (source_id.clone(), *x, *y),
                (None, 0.0, 0.0),
                "l'autre bout n'a pas bougé"
            );
        }
        _ => unreachable!(),
    }
}

/// **Retirer un nœud emporte toute la chaîne de flèches qui en dépend** (fiche 230 § 4, trouvé
/// par le singe) : « a » vise la carte, « b » vise « a » ; la carte partie, les deux partent —
/// sans quoi « b » visait un absent. Et le geste se défait entier.
#[test]
fn test_singe_230_retirer_emporte_la_chaine_de_fleches() {
    let mut store = Store::new("chaine");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::sticky("c", 200.0, 0.0, "une carte"));
    // Posées à rebours de la chaîne : une seule passe n'en verrait que la première.
    for (id, cible) in [("d", "b"), ("b", "a"), ("a", "c")] {
        let mut f = Annotation::arrow(id, 0.0, 0.0, 100.0, 0.0);
        if let Annotation::Arrow { target_id, .. } = &mut f {
            *target_id = Some(cible.into());
        }
        store.add_annotation(&board, f);
    }
    let avant = store.project.clone();
    store.remove_annotations(&board, &["c"]);
    let restent: Vec<&str> = store
        .active_board()
        .map(|b| b.annotations.iter().map(Annotation::id).collect())
        .unwrap_or_default();
    assert!(
        !restent.iter().any(|id| ["a", "b", "d"].contains(id)),
        "une flèche de la chaîne reste : {restent:?}"
    );
    assert!(store.undo());
    assert_eq!(store.project.boards, avant.boards);
}
