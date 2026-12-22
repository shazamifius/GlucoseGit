//! **Aucun texte ne disparaît quand on entre dans une membrane** (🐞 84, fiche 479).
//!
//! Vus de loin, les textes sont des barres que les tuiles du monde portent. Elles laissaient de côté le
//! contenu d'une membrane minimisée, même quand on y était entré : tous ses textes disparaissaient, et
//! ceux du dehors restaient. L'épreuve compare deux images de la carte graphique, le même tableau avec
//! ses mots et sans : à chaque échelle, dans chaque mode, dedans comme dehors, chaque nœud y diffère.
//! Sans carte, elle se saute ; `test_305_le_contenu_d_une_minimisee_n_a_pas_de_tuile` garde la même
//! règle sans carte.

use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode, Viewport};
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::present::banc_gpu;
use glucose_desktop::renderer::{Regard, Renderer};
use glucose_desktop::ui::UiState;
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (900, 600);

/// Où regarder, en unités du monde : les textes et les post-it, dans la membrane et dehors ; puis, dans
/// la membrane, le trait d'une flèche, le mot d'une autre, le titre d'une sous-membrane.
const NOEUDS: [(&str, [f64; 4]); 8] = [
    ("court", [600.0, 900.0, 600.0, 90.0]),
    ("long", [1800.0, 900.0, 600.0, 400.0]),
    ("post-it", [600.0, 1300.0, 600.0, 300.0]),
    ("dehors", [3600.0, 900.0, 600.0, 90.0]),
    ("post-it dehors", [3600.0, 1300.0, 600.0, 300.0]),
    ("trait", [1500.0, 1450.0, 800.0, 100.0]),
    ("mot", [1700.0, 1650.0, 400.0, 100.0]),
    ("titre", [600.0, 1850.0, 800.0, 250.0]),
];

/// Un nœud de la liste, avec ce que l'épreuve en guette ou sans.
fn noeud(id: &str, [x, y, large, haut]: [f64; 4], mots: bool) -> Annotation {
    let phrase = "Une phrase qui revient à la ligne. ";
    let corps = phrase.repeat(match (mots, id) {
        (false, _) => 0,
        (true, "long") => 12,
        (true, _) => 1,
    });
    let mut n = match id {
        // Sans elle, le trait est réduit à rien ; l'autre garde son trait, et perd son mot.
        "trait" => Annotation::arrow(
            id,
            1400.0,
            1500.0,
            if mots { 2400.0 } else { 1401.0 },
            1500.0,
        ),
        "mot" => Annotation::arrow(id, 1400.0, 1700.0, 2400.0, 1700.0),
        "titre" => Annotation::membrane(id, x, 2000.0, large, 400.0),
        _ if id.starts_with("post-it") => Annotation::sticky(id, x, y, corps),
        _ => Annotation::text(id, x, y, corps),
    };
    match &mut n {
        Annotation::Text { width, height, .. } | Annotation::Sticky { width, height, .. } => {
            (*width, *height) = (Some(large), Some(haut));
        }
        Annotation::Arrow { text, .. } | Annotation::Membrane { text, .. } => {
            *text = (mots && id != "trait").then(|| "un mot".into());
        }
    }
    if !id.ends_with("dehors") {
        n.set_membrane_id(Some("m".into()));
    }
    n
}

/// Le même document, avec ses mots ou sans.
fn document(mode: MembraneMode, echelle: f64, mots: bool) -> Store {
    let mut store = Store::new("focus");
    let b = store.project.active_board_id.clone();
    // Plus petite que ce qu'elle porte : minimisée, elle le réduit, et rien n'est à sa place vraie sans y entrer.
    let mut m = Annotation::membrane("m", 200.0, 600.0, 1000.0, 700.0);
    if let Annotation::Membrane { mode: le_sien, .. } = &mut m {
        *le_sien = mode;
    }
    store.add_annotation(&b, m);
    for (id, boite) in NOEUDS {
        store.add_annotation(&b, noeud(id, boite, mots));
    }
    store.clear_selection();
    store.set_viewport(
        &b,
        Viewport {
            x: 0.0,
            y: 0.0,
            scale: echelle,
        },
    );
    store
}

/// L'image que la carte graphique montre, le focus réglé.
fn image(
    renderer: &mut Renderer,
    carte: (&wgpu::Device, &wgpu::Queue),
    store: &Store,
    focus: Option<&str>,
) -> Option<Pixmap> {
    renderer.regler_le_focus(store, focus);
    let mut dessous = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let mut dessus = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let guides = glucose_core::smart_align::SnapGuides::default();
    let confie = renderer.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut UiState::new(), Pointer { x: 0.0, y: 0.0 }),
        SceneOverlay::sans_rien(&guides),
        Regard::immobile(),
    );
    let couches = (&dessous, &dessus);
    let moteur = &*renderer;
    banc_gpu::composer_les_cinq_temps(carte, TAILLE, &confie, couches, &|cle| {
        confie.pixels(moteur, cle)
    })
}

/// Combien de pixels de cette boîte du monde changent quand le document perd ses mots.
fn encre((avec, sans): (&Pixmap, &Pixmap), [x, y, large, haut]: [f64; 4], echelle: f64) -> usize {
    let colonnes = (x * echelle) as u32..((x + large) * echelle) as u32;
    let lignes = (y * echelle) as u32..((y + haut) * echelle) as u32;
    lignes
        .flat_map(|l| colonnes.clone().map(move |c| (c, l)))
        .filter(|&(c, l)| avec.pixel(c, l) != sans.pixel(c, l))
        .count()
}

#[test]
fn bug_84_aucun_texte_ne_disparait_quand_on_entre_dans_une_membrane() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte utilisable : épreuve sautée");
        return;
    };
    for mode in [MembraneMode::Minimized, MembraneMode::Stretched] {
        // 0,11 est le zoom de sa capture ; 0,2 est le seuil des barres.
        for echelle in [0.11, 0.199, 0.201] {
            let documents = [true, false].map(|mots| document(mode, echelle, mots));
            let mut rendus = [Renderer::new(), Renderer::new()];
            // On entre, on sort, on y revient : les tuiles suivent à chaque fois.
            for focus in [None, Some("m"), None, Some("m")] {
                let [avec, sans] = [0, 1].map(|k| {
                    let mut vue = None;
                    // Les tuiles se relèvent sous un budget : l'image se juge posée.
                    for _ in 0..5 {
                        let carte = (&peripherique, &file);
                        vue = image(&mut rendus[k], carte, &documents[k], focus);
                    }
                    vue.expect("la carte compose")
                });
                let a_leur_place = focus.is_some() || mode == MembraneMode::Stretched;
                for (id, boite) in NOEUDS {
                    if !a_leur_place && !id.ends_with("dehors") {
                        continue;
                    }
                    assert!(
                        encre((&avec, &sans), boite, echelle) > 0,
                        "« {id} » a disparu : mode {mode:?}, zoom {echelle}, focus {focus:?}"
                    );
                }
            }
        }
    }
}
