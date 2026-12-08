//! **Ce qu'un nœud peint hors de sa boîte se peint aussi dans une région** (🐞 54).
//!
//! Une région repeinte se rend seule, dans une image à sa taille. Une passe qui écarte un nœud
//! parce que sa **boîte** sort de cette image perd ce qu'il peint au-delà — le halo d'une
//! membrane, ses poignées, la réglette au-dessus d'un texte — là où la région le montrait. Le
//! rendu complet, lui, le peint : la région et l'image entière divergeaient.

use super::{Cadrage, Renderer};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Domain, Viewport};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (640, 480);

/// Ce nœud seul, porteur d'un domaine, choisi ou non, sous une vue à cette échelle.
fn document(noeud: Annotation, choisi: bool, echelle: f64) -> Store {
    let mut store = Store::new("Débord");
    let board = store.project.active_board_id.clone();
    if let Some(b) = store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: echelle,
        };
    }
    let id = noeud.id().to_string();
    store.add_annotation(&board, noeud);
    let domaine = Domain {
        id: "dom".into(),
        name: "Domaine".into(),
        color: "#f472b6".into(),
        icon: "dom".into(),
        defini_a: 0,
    };
    store.try_add_domain(domaine).expect("un domaine");
    store
        .try_assign_domain_to_node(&board, &id, "dom", 0.7)
        .expect("une affectation");
    store.clear_selection();
    if choisi {
        store.select_annotation(id, false);
    }
    store
}

/// L'écran entier, sous ce cadrage.
fn rendre_sous(renderer: &mut Renderer, store: &Store, cadrage: Cadrage) -> Pixmap {
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut ui = crate::ui::UiState::new();
    ui.current_toast = None;
    let guides: &'static glucose_core::smart_align::SnapGuides =
        Box::leak(Box::new(glucose_core::smart_align::SnapGuides::default()));
    let overlay = crate::params::SceneOverlay::sans_rien(guides);
    renderer.magasin.ouvrir();
    renderer.rendre_la_region(&mut pixmap.as_mut(), store, &ui, overlay, 0.0, cadrage);
    renderer.magasin.fermer();
    pixmap
}

/// La région `(x, y, l, h)` de l'écran, peinte comme `scene_de_la_region` : l'écran entier,
/// le cadrage borné à la zone — puis découpée. Hors de l'écran, ses pixels restent vides.
fn rendre(renderer: &mut Renderer, store: &Store, (x, y, l, h): (i32, i32, u32, u32)) -> Pixmap {
    let (x0, y0) = (x as f32, y as f32);
    let zone = (x0, y0, x0 + l as f32, y0 + h as f32);
    let ecran = rendre_sous(renderer, store, Cadrage::region(zone));
    let mut morceau = Pixmap::new(l, h).expect("une région");
    for j in 0..h {
        for i in 0..l {
            let (ex, ey) = (x + i as i32, y + j as i32);
            if let Some(p) = (ex >= 0 && ey >= 0)
                .then(|| ecran.pixel(ex as u32, ey as u32))
                .flatten()
            {
                morceau.pixels_mut()[(j * l + i) as usize] = p;
            }
        }
    }
    morceau
}

/// Les pixels de la région `(x, y, l, h)` qui diffèrent de l'image entière.
fn ecarts(entiere: &Pixmap, region: &Pixmap, (x, y): (i32, i32)) -> usize {
    let mut n = 0;
    for j in 0..region.height() {
        for i in 0..region.width() {
            let (ex, ey) = (x + i as i32, y + j as i32);
            if ex < 0 || ey < 0 || ex >= ECRAN.0 as i32 || ey >= ECRAN.1 as i32 {
                continue;
            }
            let a = region.pixel(i, j);
            let b = entiere.pixel(ex as u32, ey as u32);
            if a != b && std::env::var("DEBORD_VOIR").is_ok() {
                eprintln!("({ex}, {ey}) région {a:?} entière {b:?}");
            }
            n += usize::from(a != b);
        }
    }
    n
}

/// Une région de l'écran : `(x, y, largeur, hauteur)`.
type Zone = (i32, i32, u32, u32);

/// Les quatre régions qui longent la boîte `(x0, y0, x1, y1)`, chacune à `k` pixels de son bord.
fn regions_autour((x0, y0, x1, y1): (i32, i32, i32, i32), k: i32) -> [(&'static str, Zone); 4] {
    let (l, h) = ((x1 - x0 + 160) as u32, (y1 - y0 + 160) as u32);
    [
        ("à droite", (x1 + k, y0 - 80, 90, h)),
        ("à gauche", (x0 - k - 90, y0 - 80, 90, h)),
        ("au-dessus", (x0 - 80, y0 - k - 90, l, 90)),
        ("au-dessous", (x0 - 80, y1 + k, l, 90)),
    ]
}

#[test]
fn test_bug_54_une_region_qui_longe_un_noeud_peint_ce_qui_deborde_de_lui() {
    // De loin, la poignée — en pixels d'écran — déborde plus que le halo, qui suit le zoom.
    let noeuds = [
        (Annotation::membrane("m", 200.0, 180.0, 220.0, 130.0), 1.0),
        (Annotation::text("t", 200.0, 180.0, "un texte"), 1.0),
        (Annotation::sticky("s", 200.0, 180.0, "un pense-bête"), 1.0),
        (
            Annotation::membrane("loin", 2000.0, 1800.0, 2200.0, 1500.0),
            0.1,
        ),
    ];
    let mut fautes = Vec::new();
    for (noeud, echelle) in noeuds {
        for choisi in [false, true] {
            let store = document(noeud.clone(), choisi, echelle);
            let mut renderer = Renderer::new();
            let entiere = rendre_sous(&mut renderer, &store, Cadrage::plein());
            let b = noeud.bounds();
            let ecran = |v: f64| v * echelle;
            let boite = (
                ecran(b.left).floor() as i32,
                ecran(b.top).floor() as i32,
                ecran(b.left + b.width).ceil() as i32,
                ecran(b.top + b.height).ceil() as i32,
            );
            for k in 1..=40 {
                for (cote, r) in regions_autour(boite, k) {
                    let n = ecarts(&entiere, &rendre(&mut renderer, &store, r), (r.0, r.1));
                    if n > 0 {
                        fautes.push(format!(
                            "{} choisi {choisi}, {cote} à {k} px : {n}",
                            noeud.id()
                        ));
                    }
                }
            }
        }
    }
    assert!(
        fautes.is_empty(),
        "{} régions fausses :\n{}",
        fautes.len(),
        fautes.join("\n")
    );
}

/// Les pixels de la colonne `x` de l'écran.
fn colonne(image: &Pixmap, x: u32) -> Vec<Option<tiny_skia::PremultipliedColorU8>> {
    (0..ECRAN.1).map(|y| image.pixel(x, y)).collect()
}

/// **Au bord de l'écran, ce qui déborde d'un nœud se voit encore** (🐞 54) : une membrane dont
/// la boîte vient de sortir à gauche garde son halo sur la première colonne, et, choisie et vue
/// de loin, ses poignées. Écartée sur sa boîte seule, elle les perdait d'un coup.
#[test]
fn test_bug_54_au_bord_de_l_ecran_ce_qui_deborde_d_un_noeud_se_voit() {
    let mut renderer = Renderer::new();
    // La boîte finit 10 pixels avant l'écran : plus loin que la poignée ne déborde (7), plus près
    // que le halo (20).
    let pres = Annotation::membrane("m", -230.0, 180.0, 220.0, 130.0);
    let avec = rendre_sous(&mut renderer, &document(pres, false, 1.0), Cadrage::plein());
    let loin = Annotation::membrane("v", 5000.0, 180.0, 220.0, 130.0);
    let sans = rendre_sous(&mut renderer, &document(loin, false, 1.0), Cadrage::plein());
    assert_ne!(colonne(&avec, 0), colonne(&sans, 0), "le halo au bord");
    // À 0,1, la boîte finit 3 pixels avant l'écran ; le halo n'en déborde que de 2, la poignée
    // de 6.
    let grande = Annotation::membrane("g", -2230.0, 1800.0, 2200.0, 1500.0);
    let choisie = document(grande.clone(), true, 0.1);
    let choisie = rendre_sous(&mut renderer, &choisie, Cadrage::plein());
    let seule = rendre_sous(
        &mut renderer,
        &document(grande, false, 0.1),
        Cadrage::plein(),
    );
    assert_ne!(
        colonne(&choisie, 0),
        colonne(&seule, 0),
        "les poignées au bord"
    );
}
