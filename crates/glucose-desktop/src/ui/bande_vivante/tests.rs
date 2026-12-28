//! BANDE-VIVANTE-1 — l'autre espace se dessine pour de vrai dans la bande (fiche 277).

use super::*;
use crate::ui::rideaux::decider;
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::types::Annotation;

const ECRAN: (f32, f32) = (1600.0, 900.0);

/// Un projet avec la membrane « m » (un texte dedans) et son rideau ; l'actif est la membrane.
fn monde() -> (Store, String, String) {
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    store.add_annotation(&tableau, Annotation::membrane("m", 0.0, 0.0, 600.0, 400.0));
    store.add_annotation(
        &tableau,
        Annotation::text("t", 40.0, 40.0, "Chimie des eaux"),
    );
    let moi = CurtainOwner {
        id: "lina".into(),
        name: "Lina".into(),
        color: "#ff0d4b".into(),
    };
    let rideau = store.creer_un_rideau("m", moi, 7).expect("la membrane");
    store.set_active_board_id(&tableau);
    (store, tableau, rideau)
}

fn de_l_encre(p: &Pixmap) -> bool {
    let d = p.data();
    d.iter().any(|&o| o != d[0]) || d.len() < 4
}

/// **Dans la membrane, la bande montre le rideau, vivant** ; tant que rien ne change, le
/// tampon est gardé ; quand le document change, il se refait ; sans bande, il disparaît.
#[test]
fn bande_vivante_1_l_autre_espace_se_dessine_et_se_garde() {
    let (mut store, _tableau, rideau) = monde();
    store.add_annotation(&rideau, Annotation::text("r", 10.0, 10.0, "Chez Lina"));
    let theme = Theme::dark();
    let mut ui = UiState::default();
    decider(&mut ui, &store, Some("m"));
    peindre(&mut ui, &store, &theme, ECRAN);
    let z = zone(&ui, ECRAN).expect("la zone");
    let p = ui.bande_vivante.pixmap.clone().expect("le tampon");
    assert_eq!(
        (p.width(), p.height()),
        (z.2.ceil() as u32, z.3.ceil() as u32)
    );
    assert!(
        de_l_encre(&p),
        "le rideau a un fond et un texte : pas un aplat"
    );
    let n = ui.bande_vivante.dessins;
    peindre(&mut ui, &store, &theme, ECRAN);
    assert_eq!(
        ui.bande_vivante.dessins, n,
        "rien n'a changé : le tampon se garde"
    );
    store.add_annotation(&rideau, Annotation::text("u", 80.0, 120.0, "Un de plus"));
    peindre(&mut ui, &store, &theme, ECRAN);
    assert_eq!(
        ui.bande_vivante.dessins,
        n + 1,
        "le document a changé : il se refait"
    );
    ui.rideaux = None;
    peindre(&mut ui, &store, &theme, ECRAN);
    assert!(ui.bande_vivante.pixmap.is_none(), "sans bande, rien ne vit");
    assert!(
        ui.bande_vivante.rendu.is_none(),
        "sans bande, le second rendu est relâché (sa mémoire aussi)"
    );
}

/// **Dans un rideau**, la bande montre la membrane du tableau qui la porte.
#[test]
fn bande_vivante_1_dans_un_rideau_elle_montre_la_membrane() {
    let (mut store, tableau, rideau) = monde();
    store.set_active_board_id(&rideau);
    let mut ui = UiState::default();
    decider(&mut ui, &store, None);
    assert_eq!(
        ui.rideaux.as_ref().and_then(|r| r.tableau.clone()),
        Some((tableau, Some("m".into())))
    );
    peindre(&mut ui, &store, &Theme::dark(), ECRAN);
    assert!(ui.bande_vivante.pixmap.as_deref().is_some_and(de_l_encre));
}

/// **BANDE-VIVANTE-2 — la membrane seule, entière** : dans un rideau, ce qui l'entoure (un
/// voisin que le cadre couperait au bord) est sous le masque du focus ; ce qu'elle contient se voit.
#[test]
fn bande_vivante_2_les_voisins_de_la_membrane_sont_sous_le_masque() {
    let (mut store, tableau, rideau) = monde();
    store.add_annotation(&tableau, Annotation::text("voisin", 700.0, 100.0, "À côté"));
    store.set_active_board_id(&rideau);
    let mut ui = UiState::default();
    decider(&mut ui, &store, None);
    peindre(&mut ui, &store, &Theme::dark(), ECRAN);
    let rendu = ui.bande_vivante.rendu.as_ref().expect("le second rendu");
    assert!(
        rendu.focus.laisse_voir("t"),
        "le contenu de la membrane se voit"
    );
    assert!(
        !rendu.focus.laisse_voir("voisin"),
        "un voisin est sous le masque"
    );
    // 🐞 87 : la scène dessine le dehors du focus, la bande, non — « la membrane seule ».
    let mut rangs: Vec<u32> = (0..10).collect();
    rendu.focus.filtrer(&mut rangs);
    assert!(rangs.len() < 10, "la bande cache le dehors au dessin");
}

/// **BANDE-VIVANTE-3 — une photo de l'autre espace se lit** : le second rendu lit les octets
/// là où la scène les lit (mêmes objets), sinon la photo restait un cadre « Image […] ».
#[test]
fn bande_vivante_3_le_second_rendu_lit_les_photos_comme_la_scene() {
    let (store, _tableau, rideau) = monde();
    let mut store = store;
    store.set_active_board_id(&rideau);
    let disque = crate::persist::disque::Disque::nouveau(store.project.clone());
    let mut scene = Renderer::new();
    scene
        .magasin
        .atelier
        .brancher_les_objets(std::sync::Arc::clone(&disque.objets));
    let mut ui = UiState::default();
    ui.bande_vivante.partager(
        scene.magasin.atelier.a_partager(),
        scene.polices_a_partager(),
    );
    decider(&mut ui, &store, None);
    peindre(&mut ui, &store, &Theme::dark(), ECRAN);
    let rendu = ui.bande_vivante.rendu.as_ref().expect("le second rendu");
    let objets = rendu.magasin.atelier.objets().expect("des objets");
    assert!(
        std::sync::Arc::ptr_eq(&objets, &disque.objets),
        "mêmes objets que la scène"
    );
}

/// **BANDE-VIVANTE-5 — le second rendu ne relit pas les polices** : à sa première image, lire
/// les polices coûtait 46 ms d'un coup (mesuré au pilote, `Typography::new` + `MathRenderer::new`).
/// Il prend celles de la scène : mêmes polices, mêmes fontes des formules.
#[test]
fn bande_vivante_5_le_second_rendu_partage_les_polices_de_la_scene() {
    let (mut store, _tableau, rideau) = monde();
    store.set_active_board_id(&rideau);
    let scene = Renderer::new();
    let mut ui = UiState::default();
    ui.bande_vivante.partager(
        scene.magasin.atelier.a_partager(),
        scene.polices_a_partager(),
    );
    decider(&mut ui, &store, None);
    peindre(&mut ui, &store, &Theme::dark(), ECRAN);
    let rendu = ui.bande_vivante.rendu.as_ref().expect("le second rendu");
    assert!(
        rendu
            .typography
            .polices_a_partager()
            .sont_les_memes(&scene.typography.polices_a_partager()),
        "mêmes polices de texte"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            &rendu.math.fontes_a_partager(),
            &scene.math.fontes_a_partager()
        ),
        "mêmes fontes de formules"
    );
}
