//! **La rangée des onglets** (sortie de `bande.rs`, 25/11) : les onglets, le « + », le champ de
//! renommage, et le témoin du partage (SYNCHRO-1).

use super::super::onglets::{self, TabButtonLayout};
use super::super::{Synchro, UiState, TABS_HEIGHT};
use crate::icons::{draw_icon_scaled, IconType};
use crate::portee::Portee;
use crate::renderer::scale::fill_crisp;
use crate::renderer::scene::grid::draw_grid;
use crate::renderer::scene::points_effaces::PointsEffaces;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::types::Viewport;
use tiny_skia::{PixmapMut, Rect};

/// **La bande de l'interface neuve est la feuille** (fiche 708) : sa couleur et sa grille, sans bord. Une bande unie cacherait les
/// points, et se verrait.
pub(super) fn poser_la_feuille(pixmap: &mut PixmapMut, theme: &Theme, vue: Viewport) {
    let taille = (pixmap.width(), pixmap.height(), 0.0);
    pixmap.fill(theme.bg_canvas);
    draw_grid(pixmap, &vue, taille, (None, &PointsEffaces::default()));
}

/// Le fond de la rangée, et son bord. Dans l'interface neuve, la feuille est déjà dessous.
fn fond_des_onglets(pixmap: &mut PixmapMut, (ui, theme): (&UiState, &Theme), width: f32) {
    let (y_start, tabs_h) = (ui.topbar_height(), ui.tabs_height());
    if ui.neuve.is_some() {
        return;
    }
    if let Some(rect) = Rect::from_xywh(0.0, y_start, width, tabs_h) {
        fill_crisp(pixmap, rect, theme.bg_canvas);
    }
    if let Some(rect) = Rect::from_xywh(0.0, y_start + tabs_h - 1.0, width, 1.0) {
        fill_crisp(pixmap, rect, theme.border_subtle);
    }
}

pub(super) fn render_board_tabs(
    pixmap: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    width: f32,
    (onglets, bout): (&[TabButtonLayout], &onglets::Bout),
    survole: Option<usize>,
) {
    let s = ui.scale();
    let y_start = ui.topbar_height();
    let tabs_h = ui.tabs_height();
    fond_des_onglets(pixmap, (ui, theme), width);
    let width = super::super::neuve::coins::fin(ui, typo, width);
    // Étroite, elle est plus haute : le champ d'un nom qu'on tape s'y tient au milieu.
    let (y_start, tabs_h) = match ui.neuve_etroite() {
        true => (y_start + (tabs_h - TABS_HEIGHT * s) / 2.0, TABS_HEIGHT * s),
        false => (y_start, tabs_h),
    };

    let etat = &ui.onglets;
    let glisse = etat
        .tenu
        .as_ref()
        .filter(|t| t.glisse)
        .map(|t| t.id.as_str());
    for (i, tab) in onglets.iter().enumerate() {
        let is_hover = survole == Some(i);
        // Pendant un glisser, l'onglet survolé est la place d'arrivée : il porte le trait.
        let plus = tab.bouton == onglets::Bouton::Plus;
        let arrivee = glisse.is_some_and(|g| {
            is_hover && tab.bouton == onglets::Bouton::Onglet && tab.board_id != g
        });
        if plus {
            if is_hover {
                if let Some(rect) = Rect::from_xywh(tab.x, y_start + 5.0 * s, 24.0 * s, 24.0 * s) {
                    fill_crisp(pixmap, rect, theme.bg_hover);
                }
            }
            draw_icon_scaled(
                pixmap,
                IconType::Plus,
                tab.x + 5.0 * s,
                y_start + 10.0 * s,
                14.0 * s,
                theme.text_muted,
                1.5 * s,
            );
        } else {
            let tenu = glisse == Some(tab.board_id.as_str());
            dessiner_un_onglet(
                pixmap,
                typo,
                theme,
                tab,
                (is_hover, tenu),
                (s, y_start, tabs_h),
            );
            if let Some((_, entree)) = etat.renomme.as_ref().filter(|(id, _)| *id == tab.board_id) {
                dessiner_le_champ(pixmap, typo, theme, tab, entree, (s, y_start, tabs_h));
            }
            if arrivee {
                if let Some(r) =
                    Rect::from_xywh(tab.x, y_start + tabs_h - 2.0 * s, tab.width, 2.0 * s)
                {
                    fill_crisp(pixmap, r, theme.text_muted);
                }
            }
        }
    }
    if let (Some(synchro), Some(t)) = (ui.synchro, &bout.temoin) {
        dessiner_le_temoin(pixmap, (ui, typo, theme), width, (synchro, &t.mot));
    }
    super::super::ligne_de_mise_a_jour::dessiner(pixmap, (ui, typo, theme), bout.ligne.as_ref());
}

/// **Le témoin du partage** (SYNCHRO-1), au bout de la rangée : un point et un mot. Coupé, ou
/// sous un code qui ne fait que regarder, il prend la couleur du danger, et dit combien de gestes
/// attendent — ce qu'on écrit alors reste ici, et part au retour du lien. Son fond couvre un
/// onglet qui irait jusque-là : il se lit toujours.
fn dessiner_le_temoin(
    pixmap: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    largeur: f32,
    (synchro, mot): (Synchro, &str),
) {
    let (couleur, plein) = match synchro {
        Synchro::Reliee => (theme.text_muted, true),
        Synchro::EnRoute => (theme.text_muted, false),
        Synchro::Dehors
        | Synchro::Regarde
        | Synchro::Coupee(_)
        | Synchro::PasEcrit(..)
        | Synchro::Remplace
        | Synchro::Parti => (theme.danger, false),
    };
    let (s, y, h) = (ui.scale(), ui.topbar_height(), ui.tabs_height());
    let corps = onglets::CORPS * s;
    let x = x_du_temoin(mot, typo, s, largeur);
    let (cx, cy) = (x - 10.0 * s, y + h / 2.0);
    let fond = Rect::from_xywh(cx - 10.0 * s, y, largeur - cx + 10.0 * s, h - 1.0);
    // Dans l'interface neuve, rien ne va jusque-là, et ce fond effacerait la feuille.
    if let Some(fond) = fond.filter(|_| ui.neuve.is_none()) {
        fill_crisp(pixmap, fond, theme.bg_canvas);
    }
    let mut peinture = tiny_skia::Paint::default();
    peinture.set_color(couleur);
    peinture.anti_alias = true;
    if let Some(rond) = tiny_skia::PathBuilder::from_circle(cx, cy, 3.5 * s) {
        let t = tiny_skia::Transform::identity();
        if plein {
            pixmap.remplir(&rond, &peinture, tiny_skia::FillRule::Winding, t);
        } else {
            let trait_ = tiny_skia::Stroke {
                width: 1.2 * s,
                ..Default::default()
            };
            pixmap.tracer(&rond, &peinture, &trait_, t);
        }
    }
    let style = TextStyle {
        size: corps,
        color: couleur,
        face: Face::Regular,
    };
    let haut = match ui.neuve_etroite() {
        true => (h - 14.0 * s) / 2.0,
        false => 10.0 * s,
    };
    typo.draw_text(pixmap, mot, x, y + haut, style);
}

/// **Les mots du témoin**, sa phrase entière puis sa forme courte : la courte garde le
/// signe de la coupure et le nombre en attente. Une seule fonction les dit toutes.
pub(crate) fn mots_du_temoin(synchro: Synchro) -> [String; 2] {
    let pareils = |m: &str| [m.to_string(), m.to_string()];
    match synchro {
        Synchro::Reliee => pareils("synchro"),
        Synchro::EnRoute => pareils("synchro…"),
        Synchro::Regarde => ["lecture seule : tu regardes".into(), "lecture seule".into()],
        Synchro::Coupee(0) => ["synchro coupée".into(), "coupée".into()],
        Synchro::Coupee(n) => [
            format!("synchro coupée · {n} en attente"),
            format!("coupée · {n}"),
        ],
        Synchro::Dehors => ["hors du partage".into(), "hors".into()],
        Synchro::Remplace => pareils("pas enregistré"),
        Synchro::Parti => ["n'est plus à sa place".into(), "déplacé".into()],
        Synchro::PasEcrit(n, _) => [
            format!("pas enregistré · {n} en attente"),
            "pas enregistré".into(),
        ],
    }
}

/// **Ce que dit le témoin quand on le touche** : sa phrase entière, et ce qu'elle veut dire. `ailleurs` : comment
/// l'enregistrer ailleurs, dit pour cet appareil.
pub(crate) fn phrase_du_temoin(synchro: Synchro, ailleurs: &str) -> String {
    let reste = "ce que tu écris reste ici, et partira au retour du lien";
    match synchro {
        Synchro::Reliee => "Synchro : ce canevas est partagé, et à jour.".into(),
        Synchro::EnRoute => "Synchro… : le lien se fait, ou le canevas arrive.".into(),
        Synchro::Regarde => {
            "Lecture seule : tu regardes ce canevas ; ce que tu écris ne part pas.".into()
        }
        Synchro::Coupee(0) => format!("Synchro coupée : {reste}."),
        Synchro::Coupee(n) => format!("Synchro coupée · {n} en attente : {reste}."),
        Synchro::Dehors => "Hors du partage : ce canevas a sa salle, et n'y est pas. Ce que tu écris reste ici, et \
             n'arrive à personne ; « Collaborer » l'y ramène."
            .into(),
        Synchro::Remplace => format!(
            "Pas enregistré : un autre programme a remplacé ou effacé ce fichier, une synchronisation peut-être. Ta version \
             n'est plus qu'ici : enregistre-la ailleurs ({ailleurs})."
        ),
        Synchro::Parti => "Ce document n'est plus à sa place : il a été déplacé, ou mis à la corbeille. Glucose l'écrit là où il \
             est maintenant ; une corbeille vidée l'emporterait. « Enregistrer » le remet à sa place."
            .into(),
        Synchro::PasEcrit(_, abri) => {
            let ou = match abri {
                true => "est à l'abri dans le dossier de Glucose, et s'écrira dès qu'il acceptera, même après une relance",
                false => "est gardé en mémoire, et s'écrira dès qu'il acceptera. Ne ferme pas Glucose d'ici là",
            };
            format!(
                "Pas enregistré : le disque refuse, plein ou débranché. Ce que tu fais {ou}. Tu peux aussi l'enregistrer \
                 ailleurs ({ailleurs})."
            )
        }
    }
}

/// Où le mot du témoin commence.
fn x_du_temoin(mot: &str, typo: &Typography, s: f32, largeur: f32) -> f32 {
    largeur - 14.0 * s - typo.measure_text(mot, onglets::CORPS * s, Face::Regular).0
}

/// **Où le fond du témoin commence**, quand il dit `mot`.
pub(crate) fn bord_du_mot(mot: &str, s: f32, typo: &Typography, largeur: f32) -> f32 {
    x_du_temoin(mot, typo, s, largeur) - 20.0 * s
}

/// **Le champ de renommage**, à la place du nom : le fond et le filet du champ de Glucose
/// Tauri, le texte tapé, et le curseur.
fn dessiner_le_champ(
    pixmap: &mut PixmapMut,
    typo: &Typography,
    theme: &Theme,
    tab: &TabButtonLayout,
    entree: &crate::interactions::text_entry::TextEntry,
    (s, y_start, tabs_h): (f32, f32, f32),
) {
    let (x, h) = (tab.x + 10.0 * s, tabs_h - 14.0 * s);
    let largeur = tab.width - 20.0 * s;
    if let Some(r) = Rect::from_xywh(x, y_start + 7.0 * s, largeur, h) {
        fill_crisp(pixmap, r, theme.bg_active);
    }
    for (bx, by, bw, bh) in [
        (x, y_start + 7.0 * s, largeur, 1.0),
        (x, y_start + 7.0 * s + h - 1.0, largeur, 1.0),
        (x, y_start + 7.0 * s, 1.0, h),
        (x + largeur - 1.0, y_start + 7.0 * s, 1.0, h),
    ] {
        if let Some(r) = Rect::from_xywh(bx, by, bw, bh) {
            fill_crisp(pixmap, r, theme.border_medium);
        }
    }
    let corps = onglets::CORPS * s;
    let style = TextStyle {
        size: corps,
        color: theme.text_primary,
        face: Face::Regular,
    };
    let mesure = |t: &str| typo.measure_text(t, corps, Face::Regular).0;
    let [avant, choisi, apres] = entree.ce_qui_se_voit(largeur - 8.0 * s, &mesure);
    let (gauche, haut) = (x + 4.0 * s, y_start + 10.0 * s);
    // Ce qui est choisi, ou le curseur.
    let (large, teinte) = match choisi {
        "" => (1.0, theme.text_primary),
        _ => (mesure(choisi), theme.text_selection),
    };
    if let Some(r) = Rect::from_xywh(gauche + mesure(avant), haut, large, corps * 1.2) {
        fill_crisp(pixmap, r, teinte);
    }
    let montre = [avant, choisi, apres].concat();
    typo.draw_text(pixmap, &montre, gauche, haut, style);
}

/// Un onglet nommé : son survol, son nom, et le trait de l'onglet actif.
fn dessiner_un_onglet(
    pixmap: &mut PixmapMut,
    typo: &Typography,
    theme: &Theme,
    tab: &TabButtonLayout,
    (is_hover, tenu): (bool, bool),
    (s, y_start, tabs_h): (f32, f32, f32),
) {
    if is_hover && !tab.is_active && !tenu {
        if let Some(rect) = Rect::from_xywh(tab.x, y_start + 4.0 * s, tab.width, tabs_h - 6.0 * s) {
            fill_crisp(pixmap, rect, theme.bg_hover);
        }
    }
    // L'onglet qu'on glisse s'efface à moitié, comme dans Glucose Tauri (`opacity: 0.5`).
    let text_color = if tenu {
        theme.text_muted
    } else if tab.is_active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    if let Some((cx, cy, cote)) = tab.fermer {
        typo.draw_text(
            pixmap,
            "×",
            cx + cote * 0.2,
            cy - cote * 0.05,
            TextStyle {
                size: cote,
                color: if is_hover {
                    theme.text_secondary
                } else {
                    theme.text_muted
                },
                face: Face::Regular,
            },
        );
    }
    typo.draw_text(
        pixmap,
        &tab.name,
        tab.x + 14.0 * s,
        y_start + 10.0 * s,
        TextStyle {
            size: 12.0 * s,
            color: text_color,
            face: if tab.is_active {
                Face::Bold
            } else {
                Face::Regular
            },
        },
    );
    // Fiche 06 § 10.2 : l'onglet actif porte une bordure inférieure de 2 px, blanc
    // pur — pas l'accent, qui n'est jamais décoratif.
    if tab.is_active {
        if let Some(rect) = Rect::from_xywh(tab.x, y_start + tabs_h - 2.0 * s, tab.width, 2.0 * s) {
            fill_crisp(pixmap, rect, theme.text_accent);
        }
    }
}
