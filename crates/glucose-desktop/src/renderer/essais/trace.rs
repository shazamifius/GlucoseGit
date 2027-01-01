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

/// Combien elle prend de place à pleine force : elle sature, comme une pellicule.
const PRISE: f32 = 2.2;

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
    let (large, haut) = passe.ecran;
    for t in traces.iter().filter(|t| t.tableau == board.id) {
        let (x, y) = pass.vp.vers_l_ecran((t.boite.left, t.boite.top));
        let (l, h) = (t.boite.width as f32 * unite, t.boite.height as f32 * unite);
        let mut trace = Lumiere {
            carte: glucose_core::membrane_forme::Arrondi::nouveau(x as f32, y as f32, l, h, 0.0),
            unite,
            grain: passe.grain,
            fond: [fond.red(), fond.green(), fond.blue()],
            loi: Loi::Trace {
                force: t.force,
                flou: t.flou,
            },
        };
        // Hors de l'écran, ni question à l'index, ni place chez la carte graphique : un vieux document en a des centaines.
        let [g, h, d, b] = trace.bornes();
        if d <= 0.0 || b <= 0.0 || g >= large || h >= haut {
            continue;
        }
        if let Loi::Trace { force, .. } = &mut trace.loi {
            *force = palie(*force, seule(passe, board, (t.boite, &mut rangs)));
        }
        poses.push(trace);
    }
}

/// **La force qui montre cette part de la lumière** : une trace sature, et le quart de sa force en montrait encore les deux
/// cinquièmes.
fn palie(force: f32, part: f32) -> f32 {
    -(1.0 - part * (1.0 - (-PRISE * force).exp())).ln() / PRISE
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
    ((clarte, grain), fond): ((f32, &Reglage), [f32; 3]),
) -> [f32; 4] {
    let bord = |t: f32, cote: f32| (doux(t / flou) + doux((cote - t) / flou) - 1.0).max(0.0);
    let ici = force * bord(x, l) * bord(y, h);
    // Depuis le coin en bas à gauche : la source y était.
    let loin = (x / l).clamp(0.0, 1.0) * 0.6 + (1.0 - y / h).clamp(0.0, 1.0) * 0.4;
    // Le chaud s'en va le premier.
    let chaud = force * (1.0 - loin / 0.45).max(0.0);
    let froid = ((loin - 0.25) / 0.6).clamp(0.0, 1.0);
    let k = grain.force * (1.0 - ici).max(0.0).powf(grain.perte);
    let prise = 1.0 - (-PRISE * ici * (k * clarte - 0.5 * k * k).exp()).exp();
    let [chaude, violette, froide] = [CHAUDE, VIOLETTE, FROIDE].map(|t| sur(fond, t));
    let canal = |c: usize| {
        let nuit = violette[c] + (froide[c] - violette[c]) * froid;
        (nuit + (chaude[c] - nuit) * chaud) * prise
    };
    [canal(0), canal(1), canal(2), prise]
}

/// **La même teinte, aussi pâle sur une feuille claire que sur une noire** : là elle éclaire, ici elle retient de la lumière. Telle
/// quelle, elle y faisait un pavé bleu nuit, plus fort que les textes. Chaque teinte se pâlit avant de se fondre dans la suivante :
/// après, le passage de l'une à l'autre ferait une bande rose.
fn sur(fond: [f32; 3], teinte: [f32; 3]) -> [f32; 3] {
    if fond.iter().sum::<f32>() < 1.5 {
        return teinte;
    }
    let vive = teinte.into_iter().fold(0.0, f32::max);
    std::array::from_fn(|c| (fond[c] - vive + teinte[c]).max(0.0))
}

/// Un bord défait sur `±1` : zéro dehors, un dedans, sans cassure.
fn doux(u: f32) -> f32 {
    let t = (0.5 + 0.5 * u).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Une trace n'est jamais plus forte sur le papier clair que sur le noir** : de la toile à elle, le contraste le plus haut reste
    /// celui qu'elle a sur le noir, et sa couleur se devine encore.
    #[test]
    fn essais_726_une_trace_est_aussi_pale_sur_le_papier_clair() {
        use glucose_core::couleur::contraste;
        let octets = |c: [f32; 3]| {
            let [r, v, b] = c.map(|c| (c * 255.0).round() as u8);
            (r, v, b)
        };
        let (noir, clair) = ([0.051; 3], [0.953, 0.941, 0.918]);
        let fort = |fond: [f32; 3]| {
            let contrastes =
                [CHAUDE, VIOLETTE, FROIDE].map(|t| contraste(octets(sur(fond, t)), octets(fond)));
            (
                contrastes.into_iter().fold(f64::MAX, f64::min),
                contrastes.into_iter().fold(0.0, f64::max),
            )
        };
        assert!(
            fort(clair).1 < fort(noir).1,
            "{:?}",
            (fort(clair), fort(noir))
        );
        assert!(fort(clair).0 > 1.3, "elle se voit : {:?}", fort(clair));
    }
}
