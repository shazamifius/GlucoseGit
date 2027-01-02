//! La barre d'action contextuelle (fiche 10 § 3, capture `00_user_production_board`).
//!
//! # Ce qu'elle est
//!
//! Une pastille flottante en bas de l'écran, centrée, qui n'apparaît **que** lorsque quelque
//! chose est sélectionné : le compte de ce qui l'est, puis les gestes qu'on veut faire sur
//! une sélection sans rien apprendre par cœur — écrire, répondre, verrouiller, grouper,
//! supprimer (fiche 666). « Supprimer » est toujours au bout, « Grouper » toujours juste avant :
//! la main apprend une place, pas une liste.
//!
//! Elle ne fait rien que le clavier ou le menu ne fassent déjà (`Entrée`, `L`, `Ctrl+G`, `Suppr`). C'est exactement sa raison
//! d'être : un raccourci ne se découvre pas, un bouton si. Le libellé du bouton porte
//! d'ailleurs sa touche, comme dans la référence.
//!
//! # La mise en page est une fonction pure
//!
//! [`layout_action_bar`] rend les rectangles sans rien dessiner ; le tracé et le clic lisent
//! la même liste, donc ne peuvent pas viser des endroits différents (loi L4). C'est la
//! discipline de `layout_topbar`, `layout_minimap` et [`super::breadcrumb`].
//!
//! # Ce qui manque encore, et qui est dans la référence
//!
//! Les **tags** d'une image, quand elle est seule sélectionnée : une rangée de pastilles et
//! un champ de saisie, entre le verrou et la suppression. Le modèle porte `tags`, rien ne les
//! montre — c'est un chantier à part, pas un oubli de celui-ci.

use super::visible::Visible;
use crate::commandes::applique::au_seul_choix;
use crate::commandes::Commande;
use crate::icons::{draw_icon_scaled, IconType};
use crate::interactions::geste_de_photo::GesteDePhoto;
use crate::interactions::ouvrir_le_choisi::{a_ouvrir, AOuvrir};
use crate::portee::Portee;
use crate::theme::{Theme, CIBLE_DU_DOIGT};
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::groupe::Origine;
use glucose_core::store::Store;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Transform};

// ── Les mesures des barres du bas, en points (pixels logiques) ─────────────────
//
// Elles suivaient la fiche 10 à la lettre : un corps de 11, des boutons plats hauts de 15, une
// barre de 23. Il les a trouvées **beaucoup trop petites**, et un bouton plat ne se lisait pas
// comme un bouton (« on ne sait même pas que c'est un bouton »). Celles de Glucose Tauri
// faisaient environ 37 points, chaque bouton encadré. Les barres du bas en prennent la
// mesure et l'habit : un corps de 13, des boutons encadrés de 23, une barre de 37 — sous la
// barre du haut (44), dont elles restent les cadettes.

/// Distance entre le bas de la fenêtre et celui de la barre.
const BOTTOM: f32 = 14.0;
/// Marges intérieures de la pastille.
pub(super) const PAD_X: f32 = 10.0;
pub(super) const PAD_Y: f32 = 7.0;
/// Rayon de ses coins.
pub(super) const RADIUS: f32 = 8.0;
/// Écart entre deux éléments de la rangée.
pub(super) const GAP: f32 = 6.0;
/// Corps du texte.
pub(super) const FONT: f32 = 13.0;
/// Retrait entre le compteur et son filet séparateur.
const COUNT_PAD: f32 = 8.0;
/// Marges intérieures d'un bouton.
pub(super) const BTN_PAD_X: f32 = 10.0;
pub(super) const BTN_PAD_Y: f32 = 5.0;
/// **L'écart entre deux boutons, au doigt** (fiche 676). Il appartient aux deux qu'il sépare ([`ActionBar::jeu`]) : avec la hauteur
/// d'un bouton, il fait la cible du doigt.
const ECART_AU_DOIGT: f32 = 8.0;
/// Rayon des coins d'un bouton.
pub(super) const BTN_RADIUS: f32 = 5.0;
/// Côté de l'icône d'un bouton.
pub(super) const ICON: f32 = 13.0;
/// Écart entre l'icône et son libellé.
pub(super) const ICON_GAP: f32 = 6.0;
/// Épaisseur du trait d'une icône, rapportée à sa boîte de 14 unités.
pub(super) const ICON_STROKE: f32 = 1.3;

/// Ce qu'un clic sur la barre demande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionBarClick {
    /// Bascule le verrou des images sélectionnées.
    ToggleLock,
    /// Supprime toute la sélection.
    Delete,
    /// Bascule l'origine des transformations du groupe (fiche 53 § 10).
    BasculerLOrigine,
    /// **Lance cette commande**, celle que le menu et la palette lancent aussi (fiche 666).
    Faire(Commande),
}

/// Un bouton de la barre : sa boîte, son icône, son libellé, et ce qu'il demande.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionButton {
    pub click: ActionBarClick,
    pub rect: (f32, f32, f32, f32),
    pub icon: IconType,
    pub label: &'static str,
    /// Vrai quand le bouton **est** l'état qu'il décrit — « Verrouillé » plutôt que
    /// « Verrouiller ». Il porte alors le rouge de l'interface, fond et filet compris.
    pub on: bool,
    /// Le geste que ce bouton a armé attend la main : il s'éclaire, et dit comment en sortir.
    pub arme: bool,
    /// Les photos choisies sont verrouillées : il reste à sa place, pâle, et dit pourquoi si on le presse.
    pub eteint: bool,
}

/// La barre, une fois placée.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionBar {
    /// La pastille entière.
    pub rect: (f32, f32, f32, f32),
    /// « 3 sélectionnés », déjà accordé.
    pub count_label: String,
    /// L'abscisse du filet qui sépare le compte des actions.
    pub separator_x: f32,
    /// La hauteur d'une rangée : le compte et le filet se posent sur la première, quand les
    /// boutons passent à la ligne sur un écran étroit ([`super::bas::ranger`]).
    pub rangee: f32,
    /// Ce qu'un bouton prend autour de lui : rien à la souris, la moitié de l'écart au doigt.
    pub jeu: f32,
    pub buttons: Vec<ActionButton>,
}

/// La barre pour la sélection courante, ou `None` s'il n'y a rien à montrer.
///
/// Fonction pure : elle ne lit que le store et la typographie, et ne dessine rien.
pub fn layout_action_bar(
    store: &Store,
    typography: &Typography,
    (screen, scale): (Visible, f32),
    origine: Origine,
) -> Option<ActionBar> {
    let board = store.active_board().filter(|_| !screen.clavier)?;
    let images = store.selected_image_ids.len();
    let total = store.compte_de_la_selection();
    if total == 0 {
        return None;
    }

    let s = crate::theme::clamp_ui_scale(scale);
    if screen.en_ligne {
        return Some(ActionBar::ailleurs(screen, s));
    }
    let font = FONT * s;
    let pluriel = if total > 1 { "s" } else { "" };
    let count_label = format!("{total} sélectionné{pluriel}");
    let (count_w, _) = typography.measure_text(&count_label, font, Face::Regular);

    let defs = boutons_de_la_selection(store, board, (images, total), origine);
    // Le verrou le dit déjà : son bouton est allumé quand toutes sont fermées.
    let fermees = (defs.iter()).any(|&(c, _, _, on)| c == ActionBarClick::ToggleLock && on);

    let (hauteur_btn, gap) = match screen.au_doigt {
        true => ((CIBLE_DU_DOIGT - ECART_AU_DOIGT) * s, ECART_AU_DOIGT),
        false => (font + BTN_PAD_Y * s * 2.0, GAP),
    };

    // Le compte, puis chaque bouton, comme un texte : ce qui ne tient pas sur une rangée passe à
    // la suivante — un téléphone debout n'a pas la place d'« Origines individuelles » à côté du
    // reste (fiche 101).
    let elements: Vec<(f32, f32)> = std::iter::once((0.0, count_w))
        .chain(defs.iter().enumerate().map(|(i, &(click, _, label, _))| {
            let ecart = if i == 0 { COUNT_PAD + gap } else { gap };
            (ecart * s, largeur_du_bouton(typography, s, (click, label)))
        }))
        .collect();
    let interieur = super::bas::largeur_utile(screen, s) - PAD_X * s * 2.0;
    let (places, plus_longue) = super::bas::ranger(&elements, interieur);
    let rangees = places.last().map_or(1, |&(r, _)| r + 1) as f32;
    let largeur = plus_longue + PAD_X * s * 2.0;
    let hauteur = rangees * hauteur_btn + (rangees - 1.0) * gap * s + PAD_Y * s * 2.0;
    let (x, y) = super::bas::poser(screen, s, (largeur, hauteur), screen.h - BOTTOM * s);
    let a = |(rangee, dx): (usize, f32)| {
        let haut = y + PAD_Y * s + rangee as f32 * (hauteur_btn + gap * s);
        (x + PAD_X * s + dx, haut)
    };

    let buttons = defs
        .into_iter()
        .zip(places[1..].iter().zip(&elements[1..]))
        .map(|((click, icon, label, on), (&place, &(_, w)))| {
            let (bx, by) = a(place);
            ActionButton {
                click,
                rect: (bx, by, w, hauteur_btn),
                icon,
                label,
                on,
                arme: false,
                eteint: fermees && [TOURNER, RECADRER].contains(&click),
            }
        })
        .collect();

    Some(ActionBar {
        rect: (x, y, largeur, hauteur),
        count_label,
        separator_x: a(places[0]).0 + count_w + COUNT_PAD * s,
        rangee: hauteur_btn,
        jeu: if screen.au_doigt { gap * s / 2.0 } else { 0.0 },
        buttons,
    })
}

/// **Un bouton à deux états a la largeur du plus long de ses deux mots** (fiche 101) :
/// basculer ne déplace rien sous la main, et la hauteur de la barre — que les barres posées
/// sur elle lisent — ne dépend pas de l'état qu'il montre.
fn largeur_du_bouton(
    typography: &Typography,
    s: f32,
    (click, label): (ActionBarClick, &str),
) -> f32 {
    let mot = |m: &str| typography.measure_text(m, FONT * s, Face::Regular).0;
    let w = match click {
        ActionBarClick::ToggleLock => mot(VERROU[0]).max(mot(VERROU[1])),
        ActionBarClick::BasculerLOrigine => mot(ORIGINE[0]).max(mot(ORIGINE[1])),
        RECADRER => mot(RECADRAGE[0]).max(mot(RECADRAGE[1])),
        _ => mot(label),
    };
    ICON * s + ICON_GAP * s + w + BTN_PAD_X * s * 2.0
}

/// Les deux mots du verrou : à ouvrir, puis fermé.
const VERROU: [&str; 2] = ["Verrouiller", "Verrouillé"];
/// Le bouton du recadrage, et ses deux mots : à armer, puis armé.
pub(super) const RECADRER: ActionBarClick =
    ActionBarClick::Faire(Commande::ArmerLaPhoto(GesteDePhoto::Recadrer));
/// Celui du quart de tour.
const TOURNER: ActionBarClick = ActionBarClick::Faire(Commande::TournerDUnQuart);
pub(super) const RECADRAGE: [&str; 2] = ["Recadrer", "Fini"];
/// Les deux mots de l'origine d'un groupe : commune, puis individuelle.
const ORIGINE: [&str; 2] = ["Origine commune", "Origines individuelles"];

/// **Les boutons du choix**, pour qui les pose autrement (`ui/neuve/choix.rs`) : la même liste, le même ordre.
pub(in crate::ui) fn boutons_du_choix(store: &Store, origine: Origine) -> Vec<Def> {
    let (images, total) = (
        store.selected_image_ids.len(),
        store.compte_de_la_selection(),
    );
    match store.active_board().filter(|_| total > 0) {
        Some(board) => boutons_de_la_selection(store, board, (images, total), origine),
        None => Vec::new(),
    }
}

impl ActionBar {
    /// **Ses boutons sont dans la rangée** de l'interface neuve : rien à voir ni à toucher ici, mais une place, sur laquelle les
    /// barres du dessus se posent.
    fn ailleurs(screen: Visible, s: f32) -> Self {
        Self {
            rect: (
                screen.w / 2.0,
                screen.h - screen.au_dessus - GAP * s,
                0.0,
                0.0,
            ),
            count_label: String::new(),
            separator_x: 0.0,
            rangee: 0.0,
            jeu: 0.0,
            buttons: Vec::new(),
        }
    }

    /// **Le recadrage est-il armé ?** La mise en page n'en dépend pas — le bouton a la largeur de son plus long mot — : seul
    /// le dessin le dit (fiche 666).
    pub(crate) fn dire_l_arme(&mut self, arme: Option<GesteDePhoto>) {
        if arme != Some(GesteDePhoto::Recadrer) {
            return;
        }
        for b in self.buttons.iter_mut().filter(|b| b.click == RECADRER) {
            (b.arme, b.label) = (true, RECADRAGE[1]);
        }
    }
}

/// Un bouton à poser : ce qu'il demande, son icône, son libellé, et s'il est l'état décrit.
pub(in crate::ui) type Def = (ActionBarClick, IconType, &'static str, bool);

/// **Ce qu'on fait d'un seul nœud choisi** : y écrire ou y entrer, nommer une membrane, lui répondre. Une flèche a déjà
/// « Écrire » dans sa propre barre, juste au-dessus.
fn boutons_du_noeud(store: &Store) -> [Option<Def>; 3] {
    let faire = |commande, icone, mot| {
        au_seul_choix(store, commande).then_some((
            ActionBarClick::Faire(commande),
            icone,
            mot,
            false,
        ))
    };
    let ouvrir = match a_ouvrir(store) {
        Some(AOuvrir::Texte(_)) if store.selected_arrows().is_empty() => {
            faire(Commande::OuvrirLeChoisi, IconType::Crayon, "Écrire")
        }
        Some(AOuvrir::Membrane(_)) => faire(Commande::OuvrirLeChoisi, IconType::Entrer, "Entrer"),
        Some(AOuvrir::Dossier(_)) => faire(Commande::OuvrirLeChoisi, IconType::Folder, "Entrer"),
        _ => None,
    };
    [
        ouvrir,
        faire(Commande::NommerLaMembrane, IconType::Crayon, "Nommer"),
        faire(Commande::Repondre, IconType::Arrow, "Répondre"),
    ]
}

/// **Les boutons qu'une sélection appelle**, dans l'ordre de la barre.
///
/// Le bouton du verrou n'existe que s'il a des images à fermer : une carte ou un dossier n'en
/// porte pas (fiche 08 § 1.3).
fn boutons_de_la_selection(
    store: &Store,
    board: &glucose_core::types::Board,
    (images, total): (usize, usize),
    origine: Origine,
) -> Vec<Def> {
    let mut defs: Vec<Def> = Vec::with_capacity(8);
    defs.extend(boutons_du_noeud(store).into_iter().flatten());
    if images > 0 {
        let toutes_fermees = board
            .images
            .iter()
            .filter(|i| store.selected_image_ids.contains(&i.id))
            .all(|i| i.locked);
        let (icon, label) = if toutes_fermees {
            (IconType::Lock, VERROU[1])
        } else {
            (IconType::Unlock, VERROU[0])
        };
        defs.push((ActionBarClick::ToggleLock, icon, label, toutes_fermees));
        // Verrouillées, elles les refusent : les deux boutons s'éteignent sans partir — le verrou qu'on vient de presser ne
        // bouge pas sous la main (fiche 101).
        defs.push((TOURNER, IconType::Tourner, "Tourner", false));
        defs.push((RECADRER, IconType::Recadrer, RECADRAGE[0], false));
    }
    // **Autour de quoi le groupe se transforme** — le point de pivot de Blender (fiche 53
    // § 10) : seulement quand il y a un groupe. Le bouton dit l'état, comme le verrou.
    if total > 1 {
        let (icon, label) = match origine {
            Origine::Commune => (IconType::OrigineCommune, ORIGINE[0]),
            Origine::Individuelle => (IconType::OriginesIndividuelles, ORIGINE[1]),
        };
        defs.push((ActionBarClick::BasculerLOrigine, icon, label, false));
    }
    if au_seul_choix(store, Commande::Grouper) {
        let grouper = ActionBarClick::Faire(Commande::Grouper);
        defs.push((grouper, IconType::Membrane, "Grouper", false));
    }
    defs.push((ActionBarClick::Delete, IconType::Trash, "Supprimer", false));
    defs
}

/// Ce qu'un clic en `(px, py)` demande à la barre — `None` s'il tombe à côté.
pub fn hit_action_bar(bar: &ActionBar, px: f32, py: f32) -> Option<ActionBarClick> {
    bar.buttons
        .iter()
        .find(|b| {
            let (x, y, l, h) = b.rect;
            let jeu = bar.jeu;
            dans((x - jeu, y - jeu, l + 2.0 * jeu, h + 2.0 * jeu), px, py)
        })
        .map(|b| b.click)
}

/// Le clic tombe-t-il dans la pastille, bouton ou pas ?
///
/// Ce qui tombe dessus ne doit **jamais** atteindre le canevas : sans cela, cliquer à côté
/// d'un bouton désélectionne — donc fait disparaître la barre sous le doigt.
pub fn covers(bar: &ActionBar, px: f32, py: f32) -> bool {
    !bar.buttons.is_empty() && dans(bar.rect, px, py)
}

pub(super) fn dans((x, y, w, h): (f32, f32, f32, f32), px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Dessine la barre placée.
pub fn draw_action_bar(
    pixmap: &mut PixmapMut,
    bar: &ActionBar,
    (typography, theme): (&Typography, &Theme),
    scale: f32,
) {
    if bar.buttons.is_empty() {
        return;
    }
    let s = crate::theme::clamp_ui_scale(scale);
    let font = FONT * s;

    pastille(pixmap, bar.rect, s, theme);

    // Le compte et le filet tiennent la première rangée.
    let base = bar.rect.1 + PAD_Y * s + (bar.rangee - font) / 2.0;
    typography.draw_text(
        pixmap,
        &bar.count_label,
        bar.rect.0 + PAD_X * s,
        base,
        TextStyle {
            size: font,
            color: theme.text_muted,
            face: Face::Regular,
        },
    );
    filet_vertical(
        pixmap,
        bar.separator_x,
        bar.rect.1 + PAD_Y * s,
        bar.rangee,
        theme.border_medium,
    );

    for btn in &bar.buttons {
        let ink = if btn.on {
            theme.alert
        } else if btn.eteint {
            theme.text_muted
        } else {
            theme.text_secondary
        };
        if btn.on {
            fond_arrondi(
                pixmap,
                btn.rect,
                BTN_RADIUS * s,
                theme.alert_bg,
                Some(theme.alert_border),
            );
        } else {
            bouton(pixmap, btn.rect, (s, btn.arme), theme);
        }
        let (bx, by, _, bh) = btn.rect;
        draw_icon_scaled(
            pixmap,
            btn.icon,
            bx + BTN_PAD_X * s,
            by + (bh - ICON * s) / 2.0,
            ICON * s,
            ink,
            ICON_STROKE,
        );
        typography.draw_text(
            pixmap,
            btn.label,
            bx + BTN_PAD_X * s + ICON * s + ICON_GAP * s,
            by + (bh - font) / 2.0,
            TextStyle {
                size: font,
                color: ink,
                face: Face::Regular,
            },
        );
    }
}

/// Un filet vertical d'un pixel, **posé sur la grille de pixels et sans anti-aliasage**.
///
/// Les deux vont ensemble : un trait d'un pixel à une abscisse fractionnaire s'étale sur deux
/// colonnes et devient un gris pâle — c'est R-46 appliqué à un filet plutôt qu'à un glyphe.
/// L'arrondir le garde net, et le sortir du chemin anti-aliasé évite au passage le tracé
/// « hairline » du rastériseur, qui n'aime pas les rectangles plus fins qu'un pixel.
pub(super) fn filet_vertical(pixmap: &mut PixmapMut, x: f32, y: f32, hauteur: f32, color: Color) {
    let Some(rect) = Rect::from_xywh(x.round(), y.round(), 1.0, hauteur.round().max(1.0)) else {
        return;
    };
    let mut paint = Paint {
        anti_alias: false,
        ..Default::default()
    };
    paint.set_color(color);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

/// **La pastille d'une barre du bas** : le panneau sombre de Tauri (`#111`), bordé (`#2a2a2a`).
pub(super) fn pastille(pixmap: &mut PixmapMut, rect: (f32, f32, f32, f32), s: f32, theme: &Theme) {
    fond_arrondi(
        pixmap,
        rect,
        RADIUS * s,
        theme.bg_panel,
        Some(theme.border_medium),
    );
}

/// **Un bouton d'une barre du bas** : une boîte encadrée — ce qui le fait lire comme un
/// bouton. Allumé, il s'éclaire (`#2d2d2d`, filet `#444`), comme l'état actif de Tauri.
pub(super) fn bouton(
    pixmap: &mut PixmapMut,
    rect: (f32, f32, f32, f32),
    (s, allume): (f32, bool),
    theme: &Theme,
) {
    let (fond, filet) = if allume {
        (theme.bg_active, theme.border_accent)
    } else {
        (theme.btn_bg, theme.btn_border)
    };
    fond_arrondi(pixmap, rect, BTN_RADIUS * s, fond, Some(filet));
}

/// Une pastille : son fond, puis son filet.
pub(super) fn fond_arrondi(
    pixmap: &mut PixmapMut,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    fill: Color,
    border: Option<Color>,
) {
    let mut pb = PathBuilder::new();
    crate::renderer::push_rounded_rect(&mut pb, x, y, w, h, radius);
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(fill);
    pixmap.remplir(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
    );
    if let Some(c) = border {
        paint.set_color(c);
        pixmap.tracer(
            &path,
            &paint,
            &tiny_skia::Stroke {
                width: 1.0,
                ..Default::default()
            },
            Transform::identity(),
        );
    }
}

#[cfg(test)]
mod tests;
