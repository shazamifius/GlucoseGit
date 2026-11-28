//! Tests complets portés de src/canvas/hitPriority.test.ts.

use glucose_core::hit_priority::{
    advance_on_release, collect_candidates, pick_at_down, CycleState, PickInput, PickKind,
    PickOptions,
};
use glucose_core::types::{Annotation, BoardImage, CanvasFolder, MembraneMode};

fn img(id: &str, x: f64, y: f64, w: f64, h: f64, locked: bool) -> BoardImage {
    let mut i = BoardImage::new(id, x, y, w, h);
    i.locked = locked;
    i
}

fn membrane(id: &str, x: f64, y: f64, w: f64, h: f64, text: Option<&str>) -> Annotation {
    Annotation::Membrane {
        id: id.to_string(),
        x,
        y,
        width: w,
        height: h,
        color: None,
        text: text.map(String::from),
        mode: MembraneMode::Classic,
        curtains: Vec::new(),
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
    }
}

fn text_ann(id: &str, x: f64, y: f64, w: f64, h: f64) -> Annotation {
    Annotation::Text {
        id: id.to_string(),
        x,
        y,
        width: Some(w),
        height: Some(h),
        text: "hello".to_string(),
        font_size: None,
        color: None,
        cursor_pos: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        libre: false,
    }
}

fn sticky(id: &str, x: f64, y: f64, w: f64, h: f64) -> Annotation {
    Annotation::Sticky {
        id: id.to_string(),
        x,
        y,
        width: Some(w),
        height: Some(h),
        text: "note".to_string(),
        font_size: None,
        color: None,
        bg_color: None,
        cursor_pos: None,
        operator: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
    }
}

fn folder(id: &str, x: f64, y: f64, w: f64, h: f64) -> CanvasFolder {
    CanvasFolder {
        id: id.into(),
        name: id.into(),
        color: "#60a5fa".into(),
        x,
        y,
        width: w,
        height: h,
        child_board_id: format!("{}-child", id),
        mirror_of: None,
        mirror_source: None,
    }
}

fn order(input: &PickInput) -> Vec<String> {
    collect_candidates(input)
        .into_iter()
        .map(|c| format!("{}:{}", c.kind.as_str(), c.id))
        .collect()
}

#[test]
fn test_hit_priority_rules() {
    let memb = membrane("M1", 0.0, 0.0, 1000.0, 800.0, None);
    let images = [img("I1", 500.0, 400.0, 200.0, 150.0, false)];
    let annotations = [memb];
    let empty_folders = [];
    let empty: [String; 0] = [];

    // Clic centre image -> image gagne
    let input = PickInput {
        wx: 500.0,
        wy: 400.0,
        scale: 1.0,
        images: &images,
        annotations: &annotations,
        folders: &empty_folders,
        selected_image_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };
    let cands = collect_candidates(&input);
    assert_eq!(cands[0].id, "I1");
    assert_eq!(cands[0].kind, PickKind::Image);
    assert_eq!(cands[1].id, "M1");
    assert_eq!(cands[1].kind, PickKind::MembraneBody);

    // Clic sur les pointillés d'une membrane, que deux photos recouvrent -> les photos d'abord,
    // la plus haute devant ; le bord après elles (PICK-3 : il ne se prend que là où il se voit).
    let images2 = [
        img("I1", 5.0, 400.0, 200.0, 150.0, false),
        img("I2", 40.0, 400.0, 200.0, 150.0, false),
    ];
    let input2 = PickInput {
        wx: 5.0,
        wy: 400.0,
        images: &images2,
        ..input
    };
    assert_eq!(
        order(&input2),
        vec!["image:I2", "image:I1", "membrane-edge:M1"]
    );
    // Les mêmes pointillés, découverts -> le bord gagne.
    let input2b = PickInput {
        wx: 5.0,
        wy: 100.0,
        images: &images2,
        ..input
    };
    assert_eq!(order(&input2b), vec!["membrane-edge:M1"]);

    // Bord depuis l'extérieur de la membrane
    let input3 = PickInput {
        wx: -8.0,
        wy: 400.0,
        images: &[],
        ..input
    };
    assert_eq!(order(&input3), vec!["membrane-edge:M1"]);

    // Étiquette peinte au-dessus du bord haut
    let with_label = membrane("M2", 0.0, 0.0, 1000.0, 800.0, Some("Recherche"));
    let anns_label = [with_label];
    let input_label = PickInput {
        wx: 200.0,
        wy: -20.0,
        annotations: &anns_label,
        images: &[],
        ..input
    };
    assert_eq!(order(&input_label), vec!["membrane-edge:M2"]);

    // Clic texte posé dans membrane -> texte puis corps membrane
    let anns_text = [
        membrane("M1", 0.0, 0.0, 1000.0, 800.0, None),
        text_ann("T1", 400.0, 380.0, 200.0, 60.0),
    ];
    let input_text = PickInput {
        wx: 500.0,
        wy: 400.0,
        annotations: &anns_text,
        images: &[],
        ..input
    };
    let cands_text = collect_candidates(&input_text);
    assert_eq!(cands_text[0].kind, PickKind::Text);
    assert_eq!(cands_text[1].kind, PickKind::MembraneBody);
}

#[test]
fn test_nested_containers_smallest_wins() {
    let inner = membrane("PETITE", 400.0, 300.0, 200.0, 200.0, None);
    let outer = membrane("GRANDE", 0.0, 0.0, 1000.0, 800.0, None);
    let empty: [String; 0] = [];

    let input1 = PickInput {
        wx: 500.0,
        wy: 400.0,
        scale: 1.0,
        images: &[],
        annotations: &[outer.clone(), inner.clone()],
        folders: &[],
        selected_image_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };
    assert_eq!(order(&input1)[0], "membrane-body:PETITE");

    let input2 = PickInput {
        annotations: &[inner, outer],
        ..input1
    };
    assert_eq!(order(&input2)[0], "membrane-body:PETITE");

    // Dossier dans membrane : conteneur le plus petit gagne
    let f1 = folder("F1", 420.0, 330.0, 300.0, 200.0);
    let input_f = PickInput {
        annotations: &[membrane("M1", 0.0, 0.0, 1000.0, 800.0, None)],
        folders: &[f1],
        ..input1
    };
    let cands_f = collect_candidates(&input_f);
    assert_eq!(cands_f[0].id, "F1");
    assert_eq!(cands_f[1].id, "M1");
}

/// **PICK-2 — ce qui est peint au-dessus gagne** (registre de Tauri, n° 8 : « une image SOUS un
/// texte : même la souris sur le texte sélectionne l'image — c'est faux »).
///
/// Glucose peint les photos, puis les cartes, puis les pense-bêtes par-dessus : sous la souris,
/// la note, puis le texte, puis l'image. Tauri disait l'inverse — l'image d'abord, le texte
/// toujours dernier.
#[test]
fn test_pick_2_ce_qui_est_peint_dessus_gagne() {
    let empty: [String; 0] = [];
    let t = text_ann("T1", 0.0, 0.0, 200.0, 100.0);
    let s = sticky("S1", 0.0, 0.0, 200.0, 100.0);
    let i = img("I1", 100.0, 50.0, 300.0, 200.0, false);

    let input = PickInput {
        wx: 100.0,
        wy: 50.0,
        scale: 1.0,
        images: &[i],
        annotations: &[t, s],
        folders: &[],
        selected_image_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };

    let cands = collect_candidates(&input);
    assert_eq!(cands[0].kind, PickKind::Sticky);
    assert_eq!(cands[1].kind, PickKind::Text);
    assert_eq!(cands[2].kind, PickKind::Image);

    // Une flèche passe devant une image. Elle est désormais désignée par sa géométrie
    // (ARROW-1) et non par un nom reçu du DOM : il en faut donc une vraie, qui passe sous
    // le curseur.
    let fleche = Annotation::arrow("A1", 0.0, 50.0, 200.0, 50.0);
    let input_arr = PickInput {
        annotations: std::slice::from_ref(&fleche),
        ..input
    };
    let cands_arr = collect_candidates(&input_arr);
    assert_eq!(cands_arr[0].kind, PickKind::Arrow);
    assert_eq!(cands_arr[1].kind, PickKind::Image);
}

#[test]
fn test_handles_absolute_priority() {
    let memb = membrane("M1", 0.0, 0.0, 1000.0, 800.0, None);
    let i = img("I1", 10.0, 10.0, 300.0, 300.0, false);
    let sel_m = ["M1".to_string()];
    let empty: [String; 0] = [];

    let input = PickInput {
        wx: 10.0,
        wy: 10.0,
        scale: 1.0,
        images: &[i],
        annotations: &[memb],
        folders: &[],
        selected_image_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(sel_m.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };

    let cands = collect_candidates(&input);
    assert_eq!(cands[0].kind, PickKind::Handle);
    assert_eq!(cands[0].corner.as_deref(), Some("tl"));

    // Pas de sélection -> aucune poignée
    let input_nosel = PickInput {
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        ..input
    };
    assert!(collect_candidates(&input_nosel)
        .iter()
        .all(|c| c.kind != PickKind::Handle));

    // Préhension constante à l'écran (grandit au dézoom)
    let far_scale1 = PickInput {
        wx: 50.0,
        wy: 0.0,
        scale: 1.0,
        ..input
    };
    assert_ne!(collect_candidates(&far_scale1)[0].kind, PickKind::Handle);

    let far_scale025 = PickInput {
        scale: 0.25,
        ..far_scale1
    };
    assert_eq!(collect_candidates(&far_scale025)[0].kind, PickKind::Handle);
}

#[test]
fn test_click_cycle_chain() {
    let memb = membrane("M1", 0.0, 0.0, 1000.0, 800.0, None);
    let t = text_ann("T1", 0.0, 380.0, 100.0, 40.0);
    let i = img("I1", 8.0, 400.0, 200.0, 150.0, false);
    let empty: [String; 0] = [];

    let input = PickInput {
        wx: 8.0,
        wy: 400.0,
        scale: 1.0,
        images: &[i],
        annotations: &[memb, t],
        folders: &[],
        selected_image_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };

    let cands = collect_candidates(&input);
    let mut cycle: Option<CycleState> = None;
    let mut time = 1000i64;
    let mut seen = Vec::new();

    for _ in 0..5 {
        let (down_picked, down_cycle) = pick_at_down(
            &cands,
            cycle.as_ref(),
            300.0,
            300.0,
            time,
            PickOptions::default(),
        );
        cycle = down_cycle;
        time += 60; // appui court
        let (up_picked, up_cycle) = advance_on_release(&cands, cycle.as_ref(), time);
        cycle = up_cycle;
        let final_picked = up_picked.or(down_picked);
        seen.push(format!(
            "{}:{}",
            final_picked.as_ref().unwrap().kind.as_str(),
            final_picked.unwrap().id
        ));
        time += 500; // pause au-delà du double-clic
    }

    // Chaque re-clic descend d'un cran — le texte peint au-dessus de l'image, l'image, puis le
    // bord de la membrane qu'ils recouvrent (PICK-3) — puis la pile recommence (PICK-2 : le
    // texte n'en est plus le fond).
    assert_eq!(
        seen,
        vec![
            "text:T1",
            "image:I1",
            "membrane-edge:M1",
            "text:T1",
            "image:I1",
        ]
    );
}

// ── Fiche 07 § 3 — les chiffres de l'arbitre de clic, un par un ─────────────

use glucose_core::hit_priority::pick_consts;

/// L'échelle de priorité : poignée 0, bords de conteneur 10, flèche 20 — les affordances
/// fines —, puis les contenus dans l'ordre où ils sont peints, note 30, texte 40, image 50,
/// et le corps des conteneurs 60 : un conteneur ne gagne jamais sur son contenu.
///
/// La fiche 07 § 3.1 donnait l'ordre de Tauri (image 30, note 40, texte 50) ; le registre de
/// Tauri (n° 8) le refuse, et PICK-2 le remplace.
#[test]
fn test_les_rangs_suivent_les_affordances_puis_l_ordre_de_peinture() {
    use glucose_core::hit_priority::*;
    assert_eq!(PICK_RANK_HANDLE, 0);
    assert_eq!(PICK_RANK_MEMBRANE_EDGE, 10);
    assert_eq!(PICK_RANK_FOLDER_EDGE, 10);
    assert_eq!(PICK_RANK_ARROW, 20);
    assert_eq!(PICK_RANK_STICKY, 30);
    assert_eq!(PICK_RANK_TEXT, 40);
    assert_eq!(PICK_RANK_IMAGE, 50);
    assert_eq!(PICK_RANK_MEMBRANE_BODY, 60);
    assert_eq!(PICK_RANK_FOLDER_BODY, 60);
}

/// § 3.1 et § 3.2 — bande de 14 px autour d'un contour ; rayon de saisie d'une poignée
/// 24 px, plafonné à 35 % du petit côté. Le plancher de 6 px est parti (POIGNEE-1) : un nœud
/// trop petit pour un carré de poignée n'en porte plus.
/// § 3.3 — re-clic au même endroit : moins de 8 px, moins de 2,5 s ; fenêtre du double-clic.
#[test]
fn test_the_pick_tolerances_are_those_of_the_spec() {
    assert_eq!(pick_consts::EDGE_BAND_PX, 14.0);
    assert_eq!(pick_consts::HANDLE_SLOP_PX, 24.0);
    assert_eq!(pick_consts::HANDLE_SLOP_MAX_RATIO, 0.35);
    assert_eq!(pick_consts::HANDLE_SIDE_PX, 9.0);
    assert_eq!(pick_consts::CYCLE_RADIUS_PX, 8.0);
    assert_eq!(pick_consts::CYCLE_TTL_MS, 2500);
    assert_eq!(
        pick_consts::DBLCLICK_MS,
        350,
        "une seule fenêtre de double-clic"
    );
}

/// Fiche 08 § 1.3 — le verrou retire le **geste**, pas l'existence.
///
/// Une image verrouillée reste désignable : sans cela, la sélectionner devient impossible, et
/// donc la déverrouiller aussi — un aller sans retour que rien dans la fiche ne demande. Ce
/// qu'elle perd, ce sont ses poignées, et le droit de bouger.
#[test]
fn test_a_locked_image_is_still_pickable_but_offers_no_handle() {
    let images = vec![img("L1", 400.0, 300.0, 200.0, 200.0, true)];
    let annotations: Vec<Annotation> = Vec::new();
    let folders: Vec<CanvasFolder> = Vec::new();
    let empty: Vec<String> = Vec::new();
    let selected = ["L1".to_string()];

    let input = PickInput {
        wx: 400.0,
        wy: 300.0,
        scale: 1.0,
        images: &images,
        annotations: &annotations,
        folders: &folders,
        // Sélectionnée : c'est la seule situation où des poignées pourraient naître.
        selected_image_ids: &glucose_core::store::choix::Choix::from(selected.to_vec()),
        selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
        selected_folder_ids: &glucose_core::store::choix::Choix::default(),
        noeuds: None,
    };
    let cands = collect_candidates(&input);

    assert!(
        cands
            .iter()
            .any(|c| c.id == "L1" && c.kind == PickKind::Image),
        "une image verrouillée doit rester désignable : {cands:?}"
    );
    assert!(
        cands.iter().all(|c| c.corner.is_none()),
        "et n'offrir aucune poignée : {cands:?}"
    );
}

/// **POIGNEE-1 — une vignette ne porte pas de poignée.** Une photo de 200 unités vue au
/// dixième fait 20 px à l'écran : trop petite pour un carré de poignée, elle n'en dessine
/// pas, et le clic n'en trouve pas — la prendre près d'un coin la **déplace**.
///
/// L'ancienne loi est rejouée : avec son plancher de 6 px, quatre prises de 70 unités
/// couvraient la vignette entière, et on la redimensionnait en voulant la déplacer.
#[test]
fn test_poignee_1_une_vignette_se_deplace_au_lieu_de_se_redimensionner() {
    let images = vec![img("V", 0.0, 0.0, 200.0, 200.0, false)];
    let annotations: Vec<Annotation> = Vec::new();
    let folders: Vec<CanvasFolder> = Vec::new();
    let empty: Vec<String> = Vec::new();
    let selected = vec!["V".to_string()];
    let (choisies, aucune) = (
        glucose_core::store::choix::Choix::from(selected),
        glucose_core::store::choix::Choix::from(empty),
    );
    let pres_du_coin = |scale: f64| PickInput {
        wx: -90.0,
        wy: -90.0,
        scale,
        images: &images,
        annotations: &annotations,
        folders: &folders,
        selected_image_ids: &choisies,
        selected_annotation_ids: &aucune,
        selected_folder_ids: &aucune,
        noeuds: None,
    };

    let vignette = collect_candidates(&pres_du_coin(0.1));
    assert!(
        vignette.iter().all(|c| c.corner.is_none()),
        "une vignette de 20 px offre une poignee : {vignette:?}"
    );
    assert!(vignette
        .iter()
        .any(|c| c.id == "V" && c.kind == PickKind::Image));
    assert_eq!(
        glucose_core::hit_priority::handle_slop_world(0.1, 200.0, 200.0),
        None
    );

    // La meme photo vue en grand garde ses poignees.
    let grande = collect_candidates(&pres_du_coin(1.0));
    assert!(grande.iter().any(|c| c.corner.as_deref() == Some("tl")));

    // L'ancienne loi : min(24 px, max(6 px, 35 % du petit cote)), en unites du monde.
    let s: f64 = 0.1;
    let ancienne = (24.0 / s).min((6.0 / s).max(200.0 * 0.35));
    let distance_au_coin = f64::hypot(-90.0 + 100.0, -90.0 + 100.0);
    assert!(
        distance_au_coin <= ancienne,
        "l'ancienne loi n'offrait pas de poignee ici : l'epreuve ne prouve rien"
    );
}

/// **POIGNEE-1 — le carré est le cœur de la prise, dans la proportion 9 : 24**, et il
/// n'existe que s'il reste un carré.
#[test]
fn test_poignee_1_le_carre_et_la_prise_retrecissent_ensemble() {
    use glucose_core::hit_priority::{handle_reach_px, handle_side_px};
    assert_eq!(handle_reach_px(400.0), Some(24.0));
    assert_eq!(handle_side_px(400.0), Some(9.0));
    // 40 px : la prise est plafonnee a 14 px, le carre suit.
    assert_eq!(handle_reach_px(40.0), Some(14.0));
    assert_eq!(handle_side_px(40.0), Some(14.0 * 9.0 / 24.0));
    // Le plus petit carre : 3 px, donc une prise de 8 px, donc un petit cote de 8 / 0,35.
    let seuil = 8.0 / 0.35;
    assert!(handle_side_px(seuil + 0.01).is_some());
    assert_eq!(handle_side_px(seuil - 0.01), None);
}

/// **Deux nœuds choisis n'ont que les poignées de leur groupe** (fiche 53 § 10) : aux coins du
/// cadre qui les englobe, et plus aux coins de chacun ; un seul nœud garde les siennes ; une
/// image verrouillée ne compte pas dans le groupe.
#[test]
fn test_deux_noeuds_choisis_n_ont_que_les_poignees_du_groupe() {
    use glucose_core::hit_priority::PickOwner;
    // Deux images de 100 × 100 centrées en (100, 100) et (400, 300) : le groupe va de
    // (50, 50) à (450, 350).
    let images = [
        img("A", 100.0, 100.0, 100.0, 100.0, false),
        img("B", 400.0, 300.0, 100.0, 100.0, false),
        img("V", 800.0, 800.0, 100.0, 100.0, true),
    ];
    let deux = ["A".to_string(), "B".to_string()];
    let empty: [String; 0] = [];
    let a = |wx, wy, sel: &[String]| {
        let input = PickInput {
            wx,
            wy,
            scale: 1.0,
            images: &images,
            annotations: &[],
            folders: &[],
            selected_image_ids: &glucose_core::store::choix::Choix::from(sel.to_vec()),
            selected_annotation_ids: &glucose_core::store::choix::Choix::from(empty.to_vec()),
            selected_folder_ids: &glucose_core::store::choix::Choix::default(),
            noeuds: None,
        };
        collect_candidates(&input)
            .into_iter()
            .find(|c| c.kind == PickKind::Handle)
    };
    let coin = a(450.0, 350.0, &deux).expect("le coin du groupe");
    assert_eq!(
        (coin.owner, coin.corner.as_deref()),
        (PickOwner::Groupe, Some("br"))
    );
    assert!(
        a(150.0, 150.0, &deux).is_none(),
        "le coin de A n'est plus une poignée"
    );
    let seule = a(150.0, 150.0, &deux[..1]).expect("une image seule garde ses poignées");
    assert_eq!(seule.owner, PickOwner::Image);
    let avec_la_verrouillee = ["A".to_string(), "V".to_string()];
    assert_eq!(
        a(150.0, 150.0, &avec_la_verrouillee).map(|c| c.owner),
        Some(PickOwner::Image),
        "une image et une verrouillée : pas de groupe"
    );
}
