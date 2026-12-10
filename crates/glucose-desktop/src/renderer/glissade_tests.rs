//! **Un nœud poussé se voit à sa place vue, et le rendu est celui d'un document où il est
//! vraiment déplacé** (🐞 57, fiche 292) : au pixel près, au départ, à mi-course et à l'arrivée.

use super::{Cadrage, Renderer};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (480, 360);

/// Un texte et une membrane, le texte à `(x, y)`.
fn document(x: f64, y: f64) -> Store {
    let mut store = Store::new("Glissade");
    let board = store.project.active_board_id.clone();
    if let Some(b) = store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    store.add_annotation(&board, Annotation::text("t", x, y, "glisse"));
    store.add_annotation(&board, Annotation::text("fixe", 300.0, 250.0, "reste"));
    let mut lien = Annotation::arrow("f", x + 100.0, y + 25.0, 300.0, 275.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut lien
    {
        *source_id = Some("t".to_string());
        *target_id = Some("fixe".to_string());
    }
    store.add_annotation(&board, lien);
    store.clear_selection();
    store
}

fn rendre(renderer: &mut Renderer, store: &Store) -> Pixmap {
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut ui = crate::ui::UiState::new();
    ui.current_toast = None;
    let guides: &'static glucose_core::smart_align::SnapGuides =
        Box::leak(Box::new(glucose_core::smart_align::SnapGuides::default()));
    let overlay = crate::params::SceneOverlay::sans_rien(guides);
    renderer.magasin.ouvrir();
    renderer.rendre_la_region(
        &mut pixmap.as_mut(),
        store,
        &ui,
        overlay,
        0.0,
        Cadrage::region((0.0, 0.0, ECRAN.0 as f32, ECRAN.1 as f32)),
    );
    renderer.magasin.fermer();
    pixmap
}

/// Le texte est vraiment en `vrai`, il se voyait en `de` à l'instant 0 : l'image à `ms`.
fn vu(vrai: (f64, f64), de: (f64, f64), ms: f64) -> Pixmap {
    let mut renderer = Renderer::new();
    renderer.glissements.declarer("t", de, vrai, 0.0);
    renderer.horloge_ms = Some(ms);
    rendre(&mut renderer, &document(vrai.0, vrai.1))
}

/// L'image d'un document où le texte est vraiment là, sans aucune glissade.
fn reel(x: f64, y: f64) -> Pixmap {
    rendre(&mut Renderer::new(), &document(x, y))
}

#[test]
fn au_depart_le_noeud_se_voit_ou_il_etait() {
    let (de, vers) = ((40.0, 40.0), (40.0, 160.0));
    assert!(
        vu(vers, de, 0.0).data() == reel(de.0, de.1).data(),
        "au départ le nœud doit se voir à son ancienne place, pixel pour pixel"
    );
    assert!(
        vu(vers, de, 0.0).data() != reel(vers.0, vers.1).data(),
        "l'épreuve est aveugle : la place vue ne diffère pas de la vraie"
    );
}

#[test]
fn a_l_arrivee_le_noeud_se_voit_a_sa_place_vraie() {
    let (de, vers) = ((40.0, 40.0), (40.0, 160.0));
    assert!(vu(vers, de, 200.0).data() == reel(vers.0, vers.1).data());
    assert!(vu(vers, de, 5000.0).data() == reel(vers.0, vers.1).data());
}

#[test]
fn a_mi_course_il_se_voit_entre_les_deux() {
    let (de, vers) = ((40.0, 40.0), (40.0, 160.0));
    let milieu = vu(vers, de, 80.0);
    assert!(milieu.data() != reel(de.0, de.1).data());
    assert!(milieu.data() != reel(vers.0, vers.1).data());
}

#[test]
fn sans_horloge_tout_se_voit_a_sa_place_vraie() {
    let mut renderer = Renderer::new();
    renderer
        .glissements
        .declarer("t", (40.0, 40.0), (40.0, 160.0), 0.0);
    let image = rendre(&mut renderer, &document(40.0, 160.0));
    assert!(image.data() == reel(40.0, 160.0).data());
}

/// **Le même renderer enchaîne les images, comme l'application** : ses caches (itinéraires des
/// flèches, tuiles, cadrage) ne doivent jamais resservir l'image d'un instant à un autre.
#[test]
fn un_seul_renderer_suit_la_glissade_fleche_comprise() {
    let (de, vers) = ((40.0, 40.0), (40.0, 160.0));
    let mut renderer = Renderer::new();
    renderer.glissements.declarer("t", de, vers, 0.0);
    for ms in [0.0, 80.0, 120.0, 200.0, 400.0] {
        renderer.horloge_ms = Some(ms);
        let (dx, dy) = renderer.glissements.decalage("t", ms);
        let vue = rendre(&mut renderer, &document(vers.0, vers.1));
        let attendu = reel(vers.0 + dx, vers.1 + dy);
        assert!(
            vue.data() == attendu.data(),
            "à {ms} ms, l'image diffère de celle d'un document vraiment déplacé (décalage {dx}, {dy})"
        );
    }
}

/// **Une carte hors écran qui glisse, sa flèche visible** : la flèche lit la place vue de son
/// bout, même quand la carte n'est pas parmi ce qui se voit.
#[test]
fn la_fleche_suit_une_carte_qui_glisse_hors_de_l_ecran() {
    let (de, vers) = ((40.0, -1900.0), (40.0, -2400.0));
    let mut renderer = Renderer::new();
    renderer.glissements.declarer("t", de, vers, 0.0);
    for ms in [0.0, 100.0, 200.0] {
        renderer.horloge_ms = Some(ms);
        let (dx, dy) = renderer.glissements.decalage("t", ms);
        let vue = rendre(&mut renderer, &document(vers.0, vers.1));
        let attendu = reel(vers.0 + dx, vers.1 + dy);
        assert!(
            vue.data() == attendu.data(),
            "à {ms} ms, la flèche ne suit pas la carte hors écran"
        );
    }
}

/// Le document, avec une carte `mur` en `(mx, my)` en travers du chemin de la flèche : son
/// itinéraire la contourne.
fn document_au_mur(mx: f64, my: f64) -> Store {
    let mut store = document(40.0, 40.0);
    let board = store.project.active_board_id.clone();
    store.add_annotation(
        &board,
        Annotation::text("mur", mx, my, "un mur\nbien large\net haut"),
    );
    store
}

/// **Les itinéraires retenus ne servent pas l'image d'un autre instant** : la flèche contourne
/// une carte qui glisse — elle ne touche à aucun bout de la flèche, seul l'itinéraire retenu la
/// connaît. À chaque image, le chemin d'un document où la carte est vraiment là.
#[test]
fn les_itineraires_suivent_la_glissade() {
    let (de, vers) = ((60.0, 60.0), (160.0, 170.0));
    let mut renderer = Renderer::new();
    renderer.glissements.declarer("mur", de, vers, 0.0);
    for ms in [0.0, 60.0, 130.0, 200.0, 400.0] {
        renderer.horloge_ms = Some(ms);
        let (dx, dy) = renderer.glissements.decalage("mur", ms);
        let vue = rendre(&mut renderer, &document_au_mur(vers.0, vers.1));
        let attendu = rendre(
            &mut Renderer::new(),
            &document_au_mur(vers.0 + dx, vers.1 + dy),
        );
        assert!(
            vue.data() == attendu.data(),
            "à {ms} ms, le chemin de la flèche n'est pas celui du document vraiment déplacé"
        );
    }
}

/// **Aucun site de peinture ne passe `vues: &[]`** (🐞 57) : la voie de la carte graphique le
/// faisait, et au pilote le voisin sautait — aucune épreuve du rendu par le processeur ne
/// pouvait le voir. Seuls ceux-ci le peuvent : des lecteurs qui n'affichent rien d'animé (la
/// main, l'export, les épreuves de preuve, les tuiles de photos, les minimisées — fiche 278).
#[test]
fn seuls_les_lecteurs_sans_image_passent_des_vues_vides() {
    const ADMIS: [&str; 10] = [
        "interactions/selection.rs",
        "interactions/arrow_edit.rs",
        "interactions/survol.rs",
        "renderer/cadrage.rs",
        "renderer/export.rs",
        "renderer/grille.rs",
        "renderer/domain/proof.rs",
        "renderer/arrow/itineraires.rs",
        "renderer/card/proof.rs",
        "renderer/arrow/noeuds.rs",
    ];
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut piles = vec![racine.clone()];
    let mut hors_liste = Vec::new();
    while let Some(d) = piles.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            let nom = p.to_string_lossy().to_string();
            if p.is_dir() {
                piles.push(p);
            } else if nom.ends_with(".rs") && !nom.contains("test") {
                let source = std::fs::read_to_string(&p).unwrap();
                let relatif = p
                    .strip_prefix(&racine)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if source.contains(concat!("vues: ", "&[]")) && !ADMIS.contains(&relatif.as_str()) {
                    hors_liste.push(relatif);
                }
            }
        }
    }
    assert!(
        hors_liste.is_empty(),
        "des vues vides dans la peinture : {hors_liste:?}"
    );
}

/// **Le travail de l'image se compte en ce qui se voit, jamais en ce qui bouge** (🐞 69, 10/12) : avec
/// les rangs que l'écran retient, `vues_en_glissade` ne copie que les glissants retenus et ceux qu'une
/// flèche visible vise. Deux nœuds glissent ; seul « fixe » (rang 1) est retenu : « t » n'est pas copié ;
/// retenir la flèche (rang 2, qui vise « t ») le fait revenir. Sabotage attendu : ignorer `visibles`
/// copie les deux dans le premier cas — l'épreuve tombe.
#[test]
fn les_vues_ne_copient_que_ce_qui_se_voit_et_ce_que_vise_une_fleche_visible() {
    let store = document(40.0, 40.0);
    let mut renderer = Renderer::new();
    renderer.sync_spatial_index(&store);
    renderer
        .glissements
        .declarer("t", (0.0, 0.0), (40.0, 40.0), 0.0);
    renderer
        .glissements
        .declarer("fixe", (260.0, 210.0), (300.0, 250.0), 0.0);
    renderer.horloge_ms = Some(10.0);
    let ids = |rangs: Option<&[u32]>| -> Vec<String> {
        renderer
            .vues_en_glissade(&store, rangs)
            .iter()
            .map(|(_, a)| a.id().to_string())
            .collect()
    };
    assert_eq!(ids(None).len(), 2, "sans filtre : tous les glissants");
    assert_eq!(ids(Some(&[1])), ["fixe"], "seul « fixe » se voit");
    let mut avec_la_fleche = ids(Some(&[1, 2]));
    avec_la_fleche.sort();
    assert_eq!(
        avec_la_fleche,
        ["fixe", "t"],
        "la flèche visible vise « t »"
    );
}
