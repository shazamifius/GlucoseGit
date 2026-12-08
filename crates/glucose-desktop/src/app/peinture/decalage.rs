//! **Défiler par décalage** (🐞 53, fiche 282) : quand seule la vue a glissé de pixels entiers,
//! l'image d'avant, décalée, est l'image neuve — sauf la bande que le décalage découvre, que la
//! sonde de la scène salit (`sonde/scene/decalage.rs`), et ce qui reste fixe à l'écran : la
//! chrome. Ses pixels ont été emportés avec la scène ; chacun de ses morceaux se repeint là où il
//! est (la scène y a glissé dessous) et là où le décalage l'a emporté. C'est la voie des
//! navigateurs sans compositeur — Firefox copie l'image décalée, puis peint ce qu'elle découvre.

use crate::salissure::Region;
use tiny_skia::Pixmap;

/// **L'image glisse de `(dx, dy)` pixels, d'une seule copie.** Tampon d'un seul tenant, ligne
/// après ligne : glisser de `dy` lignes et `dx` colonnes, c'est glisser de `dy × largeur + dx`
/// pixels. Ce qui sort d'un bord retombe au bord opposé, une ligne plus haut ou plus bas —
/// c'est-à-dire dans la bande découverte, qui se repeint.
fn decaler(pixmap: &mut Pixmap, (dx, dy): (i32, i32)) {
    let largeur = pixmap.width() as isize;
    let octets = pixmap.data_mut();
    let n = octets.len() as isize;
    let pas = (dy as isize * largeur + dx as isize) * 4;
    if pas.abs() >= n {
        return;
    }
    if pas > 0 {
        octets.copy_within(..(n - pas) as usize, pas as usize);
    } else {
        octets.copy_within((-pas) as usize.., 0);
    }
}

/// **Les régions de la chrome sous un décalage** : celles qui ont changé et la place de chaque
/// morceau, chacune là où elle est et là où le décalage a emporté ses pixels.
pub(super) fn chrome_decalee(
    changees: Vec<Region>,
    places: impl Iterator<Item = Region>,
    (dx, dy): (i32, i32),
    fenetre: (u32, u32),
) -> Vec<Region> {
    let emportee = |r: Region| {
        let (x, y) = (r.x as f32 + dx as f32, r.y as f32 + dy as f32);
        Region::couvrant((x, y, r.largeur as f32, r.hauteur as f32), fenetre)
    };
    let toutes: Vec<Region> = changees.into_iter().chain(places).collect();
    let decalees: Vec<Region> = toutes.iter().copied().filter_map(emportee).collect();
    toutes.into_iter().chain(decalees).collect()
}

/// **L'image d'avant glisse, si la vue n'a fait que glisser**, et la chrome qu'elle emporte
/// s'ajoute aux régions — ce que la sonde de la scène a reconnu, pris une fois. Si l'image se
/// repeint finalement entière (trop de régions), la copie est perdue, rien n'est faux.
pub(super) fn glisser(
    tampons: &mut crate::app::Tampons,
    pixmap: &mut Pixmap,
    chrome: Option<Vec<Region>>,
    fenetre: (u32, u32),
) -> Option<Vec<Region>> {
    let Some(d) = tampons.scene_sondee.prendre_le_decalage() else {
        return chrome;
    };
    decaler(pixmap, d);
    let places = tampons.chrome_posee.places();
    chrome.map(|c| chrome_decalee(c, places, d, fenetre))
}
