//! Le dessin du tiroir ARBRE : une ligne par nœud, indentée par sa profondeur ; une membrane en
//! gras, une image en encre discrète, le nœud choisi sur fond d'accent. Un libellé trop long se
//! coupe d'une « … » : la ligne ne déborde jamais sur sa voisine.

use super::{layout_arbre_panel, ArbreUi, RETRAIT, SIGNE};
use crate::commandes::dire::selon_la_main;
use crate::dock::paint::Brush;
use crate::params::ScaledRect;
use crate::typography::Face;
use glucose_core::store::arbre::{LigneArbre, SorteDeLigne};
use glucose_core::store::Store;
use tiny_skia::PixmapMut;

/// Ce qui trouve les lignes que l'arbre ne montre pas.
const CHERCHER: &str = selon_la_main(
    concat!(crate::commandes::dire::ctrl!(), "+F"),
    "« Chercher… »",
);

/// Ce que dit une membrane sans titre, un texte vide.
pub const SANS_TITRE: &str = "(sans titre)";

/// Le libellé d'une ligne, tel qu'on le lit.
pub fn libelle(l: &LigneArbre) -> &str {
    if l.libelle.is_empty() {
        SANS_TITRE
    } else {
        &l.libelle
    }
}

/// Ce qui tient de `texte` dans `place`, terminé par « … » quand il a fallu couper.
pub fn tenir(texte: &str, place: f32, large: &dyn Fn(&str) -> f32) -> String {
    if large(texte) <= place {
        return texte.to_string();
    }
    let mut fin = 0;
    for (i, l) in glucose_core::text::lettres(texte) {
        let essai = format!("{}…", &texte[..i + l.len()]);
        if large(&essai) > place {
            break;
        }
        fin = i + l.len();
    }
    format!("{}…", &texte[..fin])
}

fn choisie(store: &Store, l: &LigneArbre) -> bool {
    match l.sorte {
        SorteDeLigne::Image => store.selected_image_ids.contains(&l.id),
        SorteDeLigne::Dossier => store.selected_folder_ids.contains(&l.id),
        _ => store.selected_annotation_ids.contains(&l.id),
    }
}

pub fn render_arbre_panel(
    pixmap: &mut PixmapMut,
    brush: &Brush,
    frame: ScaledRect,
    ui: &ArbreUi,
    store: &Store,
) {
    let layout = layout_arbre_panel(frame, ui);
    let theme = brush.theme;
    let marge = brush.px(12.0);
    brush.text(
        pixmap,
        "ARBRE",
        (frame.x + marge, frame.y + brush.px(22.0)),
        10.0,
        theme.text_muted,
        Face::Bold,
    );
    if ui.lignes.is_empty() {
        brush.text(
            pixmap,
            "Ce tableau est vide.",
            layout.reste,
            10.5,
            theme.text_muted,
            Face::Regular,
        );
        return;
    }
    let large = |t: &str| brush.typo.measure_text(t, brush.px(10.5), Face::Regular).0;
    for (ligne, rect) in ui.lignes.iter().zip(&layout.lignes) {
        if choisie(store, ligne) {
            brush.fill(pixmap, *rect, brush.px(3.0), theme.accent_subtle);
        }
        let retrait = ligne.profondeur as f32 * brush.px(RETRAIT);
        let (encre, face) = match ligne.sorte {
            SorteDeLigne::Membrane => (theme.text_primary, Face::Bold),
            SorteDeLigne::Texte => (theme.text_secondary, Face::Regular),
            SorteDeLigne::Image | SorteDeLigne::Dossier => (theme.text_muted, Face::Regular),
        };
        let place = rect.w - retrait - brush.px(8.0) - brush.px(SIGNE);
        let texte = tenir(libelle(ligne), place, &large);
        let y = rect.y + (rect.h - brush.px(10.5) * 1.2) / 2.0;
        if ligne.contient {
            let signe = if ui.est_pliee(&ligne.id) { "+" } else { "-" };
            brush.text(
                pixmap,
                signe,
                (rect.x + brush.px(4.0) + retrait, y),
                10.5,
                theme.text_muted,
                Face::Bold,
            );
        }
        brush.text(
            pixmap,
            &texte,
            (rect.x + brush.px(4.0) + retrait + brush.px(SIGNE), y),
            10.5,
            encre,
            face,
        );
    }
    let (_, tues) = ui.montrees();
    if tues > 0 {
        let dit = format!("… et {tues} autres ({CHERCHER} les trouve)");
        brush.text(
            pixmap,
            &dit,
            layout.reste,
            9.0,
            theme.text_muted,
            Face::Regular,
        );
    }
}
