//! **Le dessin de la rangée**, tenu dans un tampon : il ne se refait que quand une case change, jamais quand la vue bouge.

mod contours;

use super::choix::{CORPS, ENTRE, ICONE, LIGNE};
use super::rangee::{placer, Case, Forme, Rangee, OMBRE};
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
    let rangee = placer(store, ui, typo, ecran)?;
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
    // Les places du dessus dépassent de la rangée étroite : le tampon monte jusqu'à elles.
    let dessus: Vec<_> = r
        .cases
        .iter()
        .map(|c| c.boite)
        .filter(|b| b.1 < y)
        .collect();
    let sommet = dessus.first().map_or(y, |b| b.1.floor());
    let origine = (x - deborde, sommet - deborde);
    let taille = |c: f32| (c + 2.0 * deborde).ceil() as u32;
    let mut tampon = Pixmap::new(taille(w), taille(y + h - sommet))?;
    let mut vue = tampon.as_mut();
    let ici = |(bx, by, bw, bh): Boite| (bx - origine.0, by - origine.1, bw, bh);
    for boite in dessus {
        fond_du_dessus(&mut vue, ici(boite), (theme, s));
    }
    fond(&mut vue, ici(r.plaque), r.etroite, (theme, s));
    let m = if r.etroite { &ETROITES } else { &LARGES };
    let kit = (typo, theme, s);
    for (i, case) in r.cases.iter().enumerate() {
        let (boite, survolee) = (ici(case.boite), cle.survol == Some(i));
        match case.forme {
            Forme::Haute => dessiner_une_case(&mut vue, (case, boite, survolee), m, kit),
            Forme::Ligne => dessiner_un_geste(&mut vue, (case, boite, survolee), kit),
            Forme::Teinte(_) | Forme::Roue => {
                dessiner_une_teinte(&mut vue, (case, boite, survolee), kit);
            }
            Forme::Contour(_) | Forme::Contours(_) => {
                contours::dessiner(&mut vue, (case, boite, survolee), kit);
            }
        }
    }
    let six = &r.cases[r.cases.len() - 6..];
    let (_, cy, ..) = ici(six[0].boite);
    if six[0].boite.1 > y {
        // Ce qui est ouvert ou choisi est au-dessus des six : un filet les sépare.
        let retrait = if r.etroite { 0.0 } else { 18.0 * s };
        let filet = (deborde + retrait, cy.round(), w - 2.0 * retrait, 1.0);
        remplir(&mut vue, filet, 0.0, theme.border_medium);
    }
    if !r.etroite {
        // Après « Annuler » et avant « Chercher ».
        for i in [1, 5] {
            let (cx, cy, ..) = ici(six[i].boite);
            let trait_ = (cx.round(), cy + 18.0 * s, 1.0, 54.0 * s);
            remplir(&mut vue, trait_, 0.0, theme.border_medium);
        }
    }
    Some(RangeeCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        origine,
        dessins,
    })
}

/// Le fond d'une place du dessus : un onglet de la même matière que la rangée, bordé du même filet.
fn fond_du_dessus(pixmap: &mut PixmapMut, (x, y, w, h): Boite, (theme, s): (&Theme, f32)) {
    // Son bas passe sous la rangée ; au bord de l'écran, son côté gauche en sort.
    let (d, coin) = (COIN_DE_CASE * s, COIN_DE_CASE * s);
    let (x, w) = if x <= 0.0 { (x - d, w + d) } else { (x, w) };
    remplir(pixmap, (x, y, w, h + d), coin, theme.border_subtle);
    let dedans = (x + 1.0, y + 1.0, w - 2.0, h + d);
    remplir(pixmap, dedans, coin - 1.0, theme.bg_canvas);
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

/// Un geste de la ligne : l'icône, le mot à côté.
fn dessiner_un_geste(
    pixmap: &mut PixmapMut,
    (case, (x, y, w, h), survolee): (&Case, Boite, bool),
    (typo, theme, s): (&Typography, &Theme, f32),
) {
    let encre = if case.eteinte {
        theme.text_muted
    } else if survolee || case.active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    if survolee || case.active {
        let fond = if case.active {
            theme.bg_active
        } else {
            theme.bg_hover
        };
        let dedans = (x, y + 9.0 * s, w, h - 17.0 * s);
        remplir(pixmap, dedans, COIN_DE_CASE * s, fond);
    }
    let (cote, corps) = (ICONE * s, CORPS * s);
    let mot = typo.measure_text(case.mot, corps, Face::Regular).0;
    let ix = x + (w - cote - ENTRE * s - mot) / 2.0;
    let iy = y + (LIGNE * s - cote) / 2.0;
    draw_icon_scaled(pixmap, case.icone, ix, iy, cote, encre, 1.4 * s);
    let style = TextStyle {
        size: corps,
        color: encre,
        face: Face::Regular,
    };
    let haut = y + LIGNE / 2.0 * s + 5.0 * s - corps;
    typo.draw_text(pixmap, case.mot, ix + cote + ENTRE * s, haut, style);
}

/// Une teinte : un rond plein ; celle d'origine, un rond vide ; la roue, toutes les autres. Celle du choix a son anneau.
fn dessiner_une_teinte(
    pixmap: &mut PixmapMut,
    (case, (x, y, w, h), survolee): (&Case, Boite, bool),
    (_, theme, s): (&Typography, &Theme, f32),
) {
    let (cx, cy, r) = (x + w / 2.0, y + h / 2.0, w.min(h) * 0.29);
    let rond = |r: f32| (cx - r, cy - r, 2.0 * r, 2.0 * r);
    if case.active || survolee {
        let anneau = if case.active {
            theme.text_primary
        } else {
            theme.border_accent
        };
        remplir(pixmap, rond(r + 3.5 * s), r + 3.5 * s, anneau);
        remplir(pixmap, rond(r + 2.0 * s), r + 2.0 * s, theme.bg_canvas);
    }
    match case.forme {
        Forme::Teinte(Some(rang)) => {
            let hex = crate::ui::couleurs::teinte(rang).unwrap_or_default();
            let (rouge, vert, bleu) = crate::renderer::parse_hex_color(hex, 0, 0, 0);
            let teinte = Color::from_rgba8(rouge, vert, bleu, 255);
            remplir(pixmap, rond(r), r, teinte);
        }
        Forme::Roue => crate::ui::couleurs::roue(pixmap, (cx, cy), r),
        _ => {
            remplir(pixmap, rond(r), r, theme.text_secondary);
            remplir(pixmap, rond(r - 1.4 * s), r - 1.4 * s, theme.bg_canvas);
        }
    }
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
