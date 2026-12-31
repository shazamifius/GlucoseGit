//! **La trace d'un texte effacé, dans la lumière de la fenêtre** (fiches 711, 713, 715) : le bloc est parti, sa lumière reste, puis
//! perd la mise au point. Un coin garde une pointe chaude, le reste est violet puis bleu nuit : ce que ses images ont presque toutes.
//!
//! Elle se pose sur le fond, sous tout le reste (fiche 723). **Là où il y a quelque chose, elle pâlit au quart** : le présent se lit
//! d'abord. Pleine dans le vide, elle s'efface à mesure qu'on en approche un nœud, sans saut pendant qu'on le glisse.

use super::grain::Reglage;
use super::{Loi, Lumiere, Passe};
use crate::essais::trace::Trace;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::Visibles;
use glucose_core::types::{Annotation, Board};

/// Ce qu'une trace garde sous un nœud ; et à combien d'unités de lui elle est pleine.
const DESSOUS: f32 = 0.25;
const PRES: f64 = 60.0;

/// Ce que chaque teinte donne au plus fort : la chaude, la violette, la froide.
const CHAUDE: [f32; 3] = [0.56, 0.27, 0.16];
const VIOLETTE: [f32; 3] = [0.33, 0.21, 0.56];
const FROIDE: [f32; 3] = [0.10, 0.15, 0.42];

/// **Les traces de l'écran**, de la plus faible à la plus forte.
pub(super) fn poser(passe: &Passe<'_>, board: &Board, traces: &[Trace], poses: &mut Vec<Lumiere>) {
    let pass = passe.pass;
    let mut rangs = Vec::new();
    let unite = pass.echelle().world(1.0).max(1e-4);
    let fond = passe.kit.theme.bg_canvas;
    for t in traces.iter().filter(|t| t.tableau == board.id) {
        let (x, y) = pass.vp.vers_l_ecran((t.boite.left, t.boite.top));
        let (l, h) = (t.boite.width as f32 * unite, t.boite.height as f32 * unite);
        poses.push(Lumiere {
            carte: glucose_core::membrane_forme::Arrondi::nouveau(x as f32, y as f32, l, h, 0.0),
            unite,
            grain: passe.grain,
            fond: [fond.red(), fond.green(), fond.blue()],
            loi: Loi::Trace {
                force: t.force * seule(passe, board, (t.boite, &mut rangs)),
                flou: t.flou,
            },
        });
    }
}

/// **Ce que garde une trace de cette boîte**, selon ce qui est posé dessus ou à côté. Une flèche n'est qu'un trait : sa boîte dirait
/// « occupé » d'un vide.
fn seule(passe: &Passe<'_>, board: &Board, (ici, rangs): (Rect, &mut Vec<u32>)) -> f32 {
    let (x, y) = (ici.right(), ici.bottom());
    (passe.pass.index).query_rect_ranks_into(ici.left, ici.top, x, y, PRES, rangs);
    let la = Visibles::nouvelles(rangs, board);
    let poses = (la.annotations())
        .filter(|a| !matches!(a, Annotation::Arrow { .. }))
        .map(Annotation::encre)
        .chain(la.images().map(|i| i.rect()));
    let loin = |b: Rect| {
        let x = (b.left - ici.right()).max(ici.left - b.right()).max(0.0);
        let y = (b.top - ici.bottom()).max(ici.top - b.bottom()).max(0.0);
        x.hypot(y)
    };
    let t = (poses.map(loin).fold(PRES, f64::min) / PRES) as f32;
    DESSOUS + (1.0 - DESSOUS) * t * t * (3.0 - 2.0 * t)
}

/// **Ce qu'elle pose en ce point.**
pub(super) fn en(
    (x, y): (f32, f32),
    (l, h): (f32, f32),
    (force, flou): (f32, f32),
    (clarte, grain): (f32, &Reglage),
) -> [f32; 4] {
    let bord = |t: f32, cote: f32| (doux(t / flou) + doux((cote - t) / flou) - 1.0).max(0.0);
    let ici = force * bord(x, l) * bord(y, h);
    // Depuis le coin en bas à gauche : la source y était.
    let loin = (x / l).clamp(0.0, 1.0) * 0.6 + (1.0 - y / h).clamp(0.0, 1.0) * 0.4;
    // Le chaud s'en va le premier.
    let chaud = force * (1.0 - loin / 0.45).max(0.0);
    let froid = ((loin - 0.25) / 0.6).clamp(0.0, 1.0);
    let k = grain.force * (1.0 - ici).max(0.0).powf(grain.perte);
    let prise = 1.0 - (-2.2 * ici * (k * clarte - 0.5 * k * k).exp()).exp();
    let canal = |c: usize| {
        let nuit = VIOLETTE[c] + (FROIDE[c] - VIOLETTE[c]) * froid;
        (nuit + (CHAUDE[c] - nuit) * chaud) * prise
    };
    [canal(0), canal(1), canal(2), prise]
}

/// Un bord défait sur `±1` : zéro dehors, un dedans, sans cassure.
fn doux(u: f32) -> f32 {
    let t = (0.5 + 0.5 * u).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
