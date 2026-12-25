//! **Un onglet par rideau, en haut de la bande** (🐞 88) : la bande ne montrait que
//! le premier rideau de la membrane, et il fallait l'ouvrir pour voir les autres. Quand la membrane
//! en a plusieurs, chacun a sa ligne en haut de la bande — le liseré de son propriétaire, son nom ;
//! celle du rideau montré est enfoncée. Un clic sur une ligne montre ce rideau dans la bande, sans
//! quitter le focus. Avec un seul rideau, la bande garde son titre : un onglet seul ne choisit rien.
//!
//! Le choix est un regard, pas un geste sur le document : il vit dans l'interface, par membrane
//! ([`super::super::UiState::rideaux_choisis`]), comme la caméra — ni Ctrl+Z, ni la collaboratrice
//! qui regarde la même membrane ne le voient.

use super::{bande, dans, tronquer, Boite, Couleur, Rideaux, LANGUETTE, LISERE};
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use crate::ui::UiState;
use glucose_core::store::{Ouverture, Store};
use glucose_core::types::MembraneCurtain;
use tiny_skia::{Color, PixmapMut, Rect};

/// La hauteur d'un onglet (points d'interface).
const RANG: f32 = 24.0;
/// La hauteur du titre seul, au-dessus de l'autre espace.
const TITRE: f32 = 30.0;

/// Un onglet : le tableau du rideau, son nom, la couleur de son propriétaire.
pub type Onglet = (String, String, Couleur);

/// **Comment un rideau se nomme** : par son propriétaire, et à qui il est ouvert — on sait, avant d'y
/// écrire, si les autres le liront. Celui d'un autre, venu avec un fichier copié ici, est une copie : ce
/// qu'on y écrit ne va pas chez lui, et le nom le dit.
pub fn nom_de(store: &Store, c: &MembraneCurtain) -> String {
    let ferme_ici =
        (c.board_id.as_deref()).is_some_and(|t| store.mon_rideau(t) == Some(Ouverture::MoiSeul));
    let d_un_autre = (store.proprietaire.as_deref()).is_some_and(|m| m != c.owner_id);
    match Ouverture::de(c) {
        Ouverture::MoiSeul if ferme_ici && d_un_autre => format!("{}, ta copie", c.owner_name),
        Ouverture::MoiSeul => c.owner_name.clone(),
        Ouverture::Montre => format!("{} · montré", c.owner_name),
    }
}

/// **Les onglets d'une membrane**, nommés par leur propriétaire ; deux rideaux du même
/// propriétaire se distinguent par leur rang (« Lina », « Lina · 2 »).
pub fn nommer(rideaux: Vec<(String, String, Couleur)>) -> Vec<Onglet> {
    let mut vus: Vec<&str> = Vec::new();
    let noms: Vec<String> = (rideaux.iter())
        .map(|(_, nom, _)| {
            vus.push(nom);
            match vus.iter().filter(|v| **v == nom).count() {
                1 => nom.clone(),
                n => format!("{nom} · {n}"),
            }
        })
        .collect();
    (rideaux.into_iter().zip(noms))
        .map(|((t, _, c), nom)| (t, nom, c))
        .collect()
}

/// Les onglets se montrent-ils ? Seulement à partir de deux rideaux.
fn montres(r: &Rideaux) -> bool {
    r.onglets.len() >= 2
}

/// **La hauteur de l'en-tête de la bande**, au-dessus de l'autre espace : le titre, ou les onglets.
pub fn en_tete(r: &Rideaux, s: f32) -> f32 {
    if montres(r) {
        (r.onglets.len() as f32 * RANG + 6.0) * s
    } else {
        TITRE * s
    }
}

/// La place de chaque onglet, à l'écran : sous le haut de la bande, entre son liseré et la
/// colonne des languettes.
pub fn places(ui: &UiState, ecran: (f32, f32)) -> Vec<Boite> {
    let (Some(r), Some((x, y, w, _))) = (ui.rideaux.as_ref(), bande(ui, ecran)) else {
        return Vec::new();
    };
    if !montres(r) {
        return Vec::new();
    }
    let s = ui.scale();
    let gauche = x + LISERE * s;
    let largeur = (w - LISERE * s - LANGUETTE.0 * s).max(0.0);
    (0..r.onglets.len())
        .map(|i| (gauche, y + 3.0 * s + i as f32 * RANG * s, largeur, RANG * s))
        .collect()
}

/// **Le rideau de l'onglet sous `p`**, s'il y en a un.
pub fn sous(p: (f32, f32), ecran: (f32, f32), ui: &UiState) -> Option<String> {
    let r = ui.rideaux.as_ref()?;
    let i = (places(ui, ecran).iter()).position(|b| dans(b, p))?;
    Some(r.onglets[i].0.clone())
}

/// **Dessine les onglets** dans le tampon de la bande (`origine` : son coin à l'écran).
pub(super) fn dessiner(
    tampon: &mut PixmapMut,
    (ui, ecran, origine): (&UiState, (f32, f32), (f32, f32)),
    (typo, theme): (&Typography, &Theme),
) {
    let Some(r) = ui.rideaux.as_ref() else {
        return;
    };
    let s = ui.scale();
    let style = TextStyle {
        size: 13.0 * s,
        color: theme.text_primary,
        face: Face::Regular,
    };
    for ((tableau, nom, couleur), b) in r.onglets.iter().zip(places(ui, ecran)) {
        let (x, y, w, h) = (b.0 - origine.0, b.1 - origine.1, b.2, b.3);
        // Le montré : enfoncé, son nom en clair ; les autres, leur nom en retrait.
        let montre = r.tableau.as_ref().is_some_and(|(t, _)| t == tableau);
        if let (true, Some(fond)) = (montre, Rect::from_xywh(x, y, w, h)) {
            fill_crisp(tampon, fond, theme.border_subtle);
        }
        let style = TextStyle {
            color: if montre {
                theme.text_primary
            } else {
                theme.text_muted
            },
            ..style
        };
        if let (Some((cr, cg, cb)), Some(pastille)) = (
            couleur,
            Rect::from_xywh(x + 6.0 * s, y + 6.0 * s, LISERE * s, h - 12.0 * s),
        ) {
            fill_crisp(tampon, pastille, Color::from_rgba8(*cr, *cg, *cb, 255));
        }
        let marge = (6.0 + LISERE + 7.0) * s;
        let titre = tronquer(typo, nom, (w - marge - 4.0 * s).max(0.0), style);
        let haut = typo.measure_text(&titre, style.size, style.face).1;
        typo.draw_text(tampon, &titre, x + marge, y + (h - haut) / 2.0, style);
    }
}
