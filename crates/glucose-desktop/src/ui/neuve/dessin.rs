//! **Le dessin de la rangée**, tenu dans un tampon : il ne se refait que quand une case change, jamais quand la vue bouge.

use super::rangee::{placer, Case, Rangee, OMBRE};
use super::Boite;
use crate::icons::draw_icon_scaled;
use crate::portee::Portee;
use crate::renderer::push_rounded_rect;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use crate::ui::chrome::Morceau;
use crate::ui::UiState;
use glucose_core::report::Melange;
use glucose_core::store::Store;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapMut, Rect, Transform};

/// Ce que la rangée montre, de quoi savoir s'il faut la refaire.
#[derive(PartialEq)]
struct Cle {
    rangee: Rangee,
    survol: Option<usize>,
    echelle: u32,
    theme: u64,
}

pub(super) struct RangeeCache {
    pixmap: std::rc::Rc<Pixmap>,
    cle: Cle,
    origine: (f32, f32),
    pub(super) dessins: u64,
}

/// Les mesures d'une case, en points : l'icône, son trait, son centre ; le corps du mot et sa ligne de base.
struct Mesures {
    icone: f32,
    trait_: f32,
    centre: f32,
    corps: f32,
    base: f32,
}

const LARGES: Mesures = Mesures {
    icone: 27.0,
    trait_: 1.8,
    centre: 32.0,
    corps: 15.0,
    base: 72.0,
};
const ETROITES: Mesures = Mesures {
    icone: 22.0,
    trait_: 1.5,
    centre: 24.0,
    corps: 11.0,
    base: 53.0,
};
/// L'arrondi de la plaque, et celui du fond d'une case, à cette marge de ses bords.
const COIN: f32 = 14.0;
const COIN_DE_CASE: f32 = 8.0;
const RETRAIT: f32 = 4.0;

pub(super) fn tenir<'a>(
    ui: &'a mut UiState,
    store: &Store,
    (typo, theme): (&Typography, &Theme),
    ecran: (f32, f32),
) -> Option<Morceau<'a>> {
    let rangee = placer(store, ui, ecran)?;
    let s = ui.scale();
    let neuve = ui.neuve.as_mut()?;
    let cle = Cle {
        survol: neuve.survol.filter(|i| !rangee.cases[*i].eteinte),
        rangee,
        echelle: s.to_bits(),
        theme: theme.empreinte(),
    };
    if neuve.cache.as_ref().is_none_or(|c| c.cle != cle) {
        let dessins = neuve.cache.as_ref().map_or(0, |c| c.dessins) + 1;
        neuve.cache = dessiner(cle, (typo, theme), s, dessins);
    }
    let c = neuve.cache.as_ref()?;
    Some(Morceau::Tampon {
        nom: "neuve",
        dessins: c.dessins,
        pixmap: &c.pixmap,
        origine: c.origine,
        melange: Melange::Composer,
        opacite: 1.0,
    })
}

fn dessiner(
    cle: Cle,
    (typo, theme): (&Typography, &Theme),
    s: f32,
    dessins: u64,
) -> Option<RangeeCache> {
    let r = &cle.rangee;
    let deborde = if r.etroite { 0.0 } else { (OMBRE * s).ceil() };
    let (x, y, w, h) = r.plaque;
    let origine = (x - deborde, y - deborde);
    let taille = |c: f32| (c + 2.0 * deborde).ceil() as u32;
    let mut tampon = Pixmap::new(taille(w), taille(h))?;
    let mut vue = tampon.as_mut();
    fond(&mut vue, (deborde, deborde, w, h), r.etroite, (theme, s));
    let ici = |(bx, by, bw, bh): Boite| (bx - origine.0, by - origine.1, bw, bh);
    let m = if r.etroite { &ETROITES } else { &LARGES };
    for (i, case) in r.cases.iter().enumerate() {
        let survolee = cle.survol == Some(i);
        dessiner_une_case(
            &mut vue,
            (case, ici(case.boite), survolee),
            m,
            (typo, theme, s),
        );
    }
    if !r.etroite {
        // Après « Annuler » et avant « Chercher ».
        for i in [1, 5] {
            let (cx, cy, ..) = ici(r.cases[i].boite);
            remplir(
                &mut vue,
                (cx.round(), cy + 18.0 * s, 1.0, 54.0 * s),
                0.0,
                theme.border_medium,
            );
        }
    }
    Some(RangeeCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        origine,
        dessins,
    })
}

/// La plaque, de la couleur de la feuille ; large, elle s'y fond par cinq couches de plus en plus étroites, sans un trait.
fn fond(pixmap: &mut PixmapMut, (x, y, w, h): Boite, etroite: bool, (theme, s): (&Theme, f32)) {
    let couleur = theme.bg_canvas;
    if etroite {
        remplir(pixmap, (x, y, w, h), 0.0, couleur);
        return remplir(pixmap, (x, y, w, 1.0), 0.0, theme.border_subtle);
    }
    let mut lueur = couleur;
    lueur.set_alpha(0.22);
    for n in (1..=5u8).rev() {
        let d = 3.0 * f32::from(n) * s;
        let couche = (x - d, y - d, w + 2.0 * d, h + 2.0 * d);
        remplir(pixmap, couche, COIN * s + d, lueur);
    }
    remplir(pixmap, (x, y, w, h), COIN * s, couleur);
}

fn dessiner_une_case(
    pixmap: &mut PixmapMut,
    (case, (x, y, w, h), survolee): (&Case, Boite, bool),
    m: &Mesures,
    (typo, theme, s): (&Typography, &Theme, f32),
) {
    let (fond, encre) = match (case.eteinte, case.active, survolee) {
        (true, ..) => (None, theme.text_muted),
        (_, true, _) => (Some(theme.bg_active), theme.text_accent),
        (.., true) => (Some(theme.bg_hover), theme.text_primary),
        _ => (None, theme.text_secondary),
    };
    if let Some(fond) = fond {
        let r = RETRAIT * s;
        let dedans = (x + r, y + r, w - 2.0 * r, h - 2.0 * r);
        remplir(pixmap, dedans, COIN_DE_CASE * s, fond);
    }
    let cote = m.icone * s;
    let (ix, iy) = (x + (w - cote) / 2.0, y + m.centre * s - cote / 2.0);
    draw_icon_scaled(pixmap, case.icone, ix, iy, cote, encre, m.trait_ * s);
    let corps = m.corps * s;
    let large = typo.measure_text(case.mot, corps, Face::Regular).0;
    // `draw_text` pose sa ligne de base un corps plus bas que le point donné.
    let (mx, my) = (x + (w - large) / 2.0, y + m.base * s - corps);
    let style = TextStyle {
        size: corps,
        color: encre,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, case.mot, mx, my, style);
}

/// Un rectangle plein, ses coins arrondis de `coin` ; droits, il se pose net sur la grille de l'écran.
pub(super) fn remplir(pixmap: &mut PixmapMut, (x, y, w, h): Boite, coin: f32, couleur: Color) {
    if coin <= 0.0 {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            fill_crisp(pixmap, r, couleur);
        }
        return;
    }
    let mut peinture = Paint::default();
    peinture.set_color(couleur);
    peinture.anti_alias = true;
    let mut pb = PathBuilder::new();
    push_rounded_rect(&mut pb, x, y, w, h, coin);
    if let Some(chemin) = pb.finish() {
        pixmap.remplir(&chemin, &peinture, FillRule::Winding, Transform::identity());
    }
}
