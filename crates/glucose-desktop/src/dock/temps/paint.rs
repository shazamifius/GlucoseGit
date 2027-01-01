//! Le dessin du panneau TIME MACHINE : l'en-tête et son badge, la réglette, les boutons de
//! l'aperçu, le détail du geste regardé, les jalons ou les écrits des IA, le pied.
//!
//! Deux couleurs seulement disent l'état, comme chez Glucose Tauri : le **vert** du présent
//! (le succès du thème) et l'**ambre** du passé (les jalons de la Time
//! Machine). Pas d'émoji : la police n'en a pas (R-51).

use super::{
    il_y_a, layout_temps_panel, perte, rendre, EcritVu, JalonVu, Rangee, TempsLayout, TempsUi,
    RETRAIT,
};
use crate::dock::paint::{Brush, ButtonLook};
use crate::dock::WidgetRect;
use crate::params::ScaledRect;
use crate::typography::Face;
use tiny_skia::PixmapMut;

pub fn render_temps_panel(pixmap: &mut PixmapMut, brush: &Brush, frame: ScaledRect, ui: &TempsUi) {
    let layout = layout_temps_panel(frame, ui);
    let marge = brush.px(14.0);
    brush.text(
        pixmap,
        "TIME MACHINE",
        (frame.x + marge, frame.y + brush.px(22.0)),
        10.0,
        brush.theme.text_muted,
        Face::Bold,
    );
    badge(pixmap, brush, &layout, ui);
    compte(pixmap, brush, frame, &layout, ui);
    reglette(pixmap, brush, layout.reglette, ui);
    if let Some((maintenant, restaurer)) = layout.boutons {
        brush.button(
            pixmap,
            maintenant,
            "← Maintenant",
            10.5,
            ButtonLook::default(),
        );
        let quoi = restaurer_quoi(ui);
        if ui.pour_tous() {
            // Sans l'ambre qu'on clique par habitude : ce que les autres ont lu, `Ctrl+Z` ne le reprend pas.
            brush.button(pixmap, restaurer, quoi, 11.0, ButtonLook::default());
        } else if ui.lit_encore() {
            let eteint = ButtonLook {
                disabled: true,
                ..ButtonLook::default()
            };
            brush.button(pixmap, restaurer, quoi, 11.0, eteint);
        } else if ui.bouton_ambre() {
            brush.fill(pixmap, restaurer, brush.px(3.0), brush.theme.temps.ambre);
            let encre = brush.theme.bg_panel;
            brush.text_centered(pixmap, restaurer, quoi, 11.0, encre, Face::Bold);
        }
    }
    if let Some(ligne) = layout.du_noeud {
        rendre::peindre(pixmap, brush, ligne, ui);
    }
    if let Some(ligne) = layout.perte {
        perte::peindre(pixmap, brush, ligne, ui);
    }
    detail(pixmap, brush, &layout, ui);
    liste(pixmap, brush, &layout, ui);
    pied(pixmap, brush, layout.pied, ui);
    brush.button(
        pixmap,
        layout.alleger,
        "Alléger",
        9.5,
        ButtonLook::default(),
    );
}

/// **Le geste regardé** (MAIN-1, NOTE-1) : qui l'a fait, puis ses écrits, une ligne chacun, sous
/// les boutons — coupée de « … » quand elle déborde du panneau.
fn detail(pixmap: &mut PixmapMut, brush: &Brush, layout: &TempsLayout, ui: &TempsUi) {
    let theme = brush.theme;
    let (x, largeur) = (layout.reglette.x, layout.reglette.w);
    let mut y = layout.detail_y;
    let ecrits: Vec<&EcritVu> = ui.ecrits_du_geste().map(|i| &ui.ecrits[i]).collect();
    for (i, ligne) in ui.detail().iter().enumerate() {
        // Un écrit laisse la place de « Retirer » au bout de sa ligne ; retiré, il s'éteint.
        let (corps, couleur, place) = match i.checked_sub(1).and_then(|j| ecrits.get(j)) {
            None => (9.5, theme.text_secondary, largeur),
            Some(e) => (
                10.0,
                if e.retire {
                    theme.text_muted
                } else {
                    theme.text_primary
                },
                largeur - brush.px(RETRAIT + 6.0),
            ),
        };
        let texte = tenir_dans(brush, ligne, corps, place);
        brush.text(pixmap, &texte, (x, y), corps, couleur, Face::Regular);
        y += brush.px(super::LIGNE_DU_DETAIL);
    }
    for (bouton, i) in &layout.retraits {
        let libelle = retrait(&ui.ecrits[*i]);
        brush.button(pixmap, *bouton, libelle, 9.0, ButtonLook::default());
    }
}

/// Ce que le bouton d'un écrit propose : le retirer, ou le remettre.
fn retrait(e: &EcritVu) -> &'static str {
    if e.retire {
        "Remettre"
    } else {
        "Retirer"
    }
}

/// Le texte, coupé de « … » s'il dépasse cette largeur — la loi de TRONQUER-1.
fn tenir_dans(brush: &Brush, texte: &str, corps: f32, largeur: f32) -> String {
    let taille = brush.px(corps);
    crate::renderer::wrap::tronquer(texte, largeur, |c| {
        brush.typo.advance(c, taille, Face::Regular)
    })
}

/// **Les deux onglets de la liste** — « JALONS », « ÉCRITS » et leur nombre —, puis ce
/// que montre le choisi (RETRAIT-1).
fn liste(pixmap: &mut PixmapMut, brush: &Brush, layout: &TempsLayout, ui: &TempsUi) {
    let theme = brush.theme;
    let (jalons_, ecrits_) = layout.onglets;
    let des_ecrits = format!("ÉCRITS · {}", ui.ecrits.len());
    for (r, texte, actif) in [
        (jalons_, "JALONS", !ui.liste_des_ecrits),
        (ecrits_, des_ecrits.as_str(), ui.liste_des_ecrits),
    ] {
        if brush.hovered(r) {
            brush.fill(pixmap, r, brush.px(3.0), theme.bg_hover);
        }
        let couleur = if actif {
            theme.text_primary
        } else {
            theme.text_muted
        };
        let at = (r.x + brush.px(4.0), layout.liste_y);
        brush.text(pixmap, texte, at, 9.5, couleur, Face::Bold);
    }
    if layout.cachees > 0 {
        // Ce que la liste cache se dit, et la molette le montre.
        let at = (ecrits_.x + ecrits_.w + brush.px(4.0), layout.liste_y);
        let plus = format!("{} de plus", layout.cachees);
        brush.text(pixmap, &plus, at, 9.5, theme.text_muted, Face::Regular);
    }
    if ui.liste_des_ecrits {
        ecrits(pixmap, brush, layout, ui);
    } else {
        jalons(pixmap, brush, layout, ui);
    }
}

/// **Les écrits, tous** — ceux des IA et les siens (RETRAIT-1) : qui, sur quel geste, ce qu'il dit, et « Retirer »
/// — un clic sur la ligne regarde son geste.
fn ecrits(pixmap: &mut PixmapMut, brush: &Brush, layout: &TempsLayout, ui: &TempsUi) {
    let theme = brush.theme;
    if ui.ecrits.is_empty() {
        let at = (layout.reglette.x, layout.liste_y + brush.px(20.0));
        let vide = "Aucun écrit d'une IA dans ce document.";
        brush.text(pixmap, vide, at, 9.5, theme.text_muted, Face::Regular);
        return;
    }
    for (ligne, bouton, i) in &layout.ecrits {
        let e = &ui.ecrits[*i];
        if ui.regarde == Some(e.geste + 1) || brush.hovered(*ligne) {
            brush.fill(pixmap, *ligne, brush.px(4.0), theme.bg_hover);
        }
        let (titre, corps) = if e.retire {
            (theme.text_muted, theme.text_muted)
        } else {
            (theme.text_primary, theme.text_secondary)
        };
        let largeur = bouton.x - ligne.x - brush.px(8.0);
        let retire = if e.retire { "retiré · " } else { "" };
        let entete = format!("{retire}{} · geste {}", e.auteur, e.geste + 1);
        let entete = tenir_dans(brush, &entete, 11.0, largeur);
        let at = (ligne.x, ligne.y + brush.px(2.0));
        brush.text(pixmap, &entete, at, 11.0, titre, Face::Bold);
        let texte = tenir_dans(brush, &e.texte, 9.0, largeur);
        let at = (ligne.x, ligne.y + brush.px(17.0));
        brush.text(pixmap, &texte, at, 9.0, corps, Face::Regular);
        brush.button(pixmap, *bouton, retrait(e), 9.5, ButtonLook::default());
    }
}

/// « EN DIRECT » au présent, « APERÇU » dans le passé.
fn badge(pixmap: &mut PixmapMut, brush: &Brush, layout: &TempsLayout, ui: &TempsUi) {
    let (texte, couleur) = match ui.regarde {
        Some(_) => ("APERÇU", brush.theme.temps.ambre),
        None => ("EN DIRECT", brush.theme.success),
    };
    brush.stroke(pixmap, layout.badge, brush.px(8.0), couleur, brush.px(1.0));
    brush.text_centered(pixmap, layout.badge, texte, 8.5, couleur, Face::Bold);
}

/// Le bouton dit ce qu'il fait.
pub(super) fn restaurer_quoi(ui: &TempsUi) -> &'static str {
    match ui.du_noeud() {
        _ if ui.pour_tous() => "Restaurer pour tous",
        Some(_) => "Restaurer seulement ceci",
        None => "Restaurer cet état",
    }
}

/// « N GESTES », « CE NŒUD · 12 » s'il y en a un, et où l'on est : « k/N · il y a … ».
fn compte(
    pixmap: &mut PixmapMut,
    brush: &Brush,
    frame: ScaledRect,
    layout: &TempsLayout,
    ui: &TempsUi,
) {
    let theme = brush.theme;
    let n = ui.gestes.len();
    let y = frame.y + brush.px(46.0);
    let gauche = format!("{n} GESTE{}", if n > 1 { "S" } else { "" });
    let mut debut = frame.x + brush.px(14.0);
    if let (Some(o), Some(noeud)) = (layout.noeud, &ui.noeud) {
        let lui = format!("CECI · {}", noeud.points.len());
        for (r, texte, actif) in [(o.tout, &gauche, !noeud.seul), (o.lui, &lui, noeud.seul)] {
            if brush.hovered(r) {
                brush.fill(pixmap, r, brush.px(3.0), theme.bg_hover);
            }
            let couleur = if actif {
                theme.text_primary
            } else {
                theme.text_muted
            };
            let at = (r.x + brush.px(4.0), y);
            brush.text(pixmap, texte, at, 9.0, couleur, Face::Bold);
        }
        debut = o.lui.x + o.lui.w;
    } else {
        brush.text(
            pixmap,
            &gauche,
            (debut, y),
            9.0,
            theme.text_muted,
            Face::Bold,
        );
        debut += brush
            .typo
            .measure_text(&gauche, brush.px(9.0), Face::Bold)
            .0;
    }
    let quand = ui.de_quand();
    let rang = match (ui.du_noeud(), ui.regarde) {
        (None, _) => format!("{}/{n} · ", ui.point()),
        (Some(points), Some(_)) => format!("{}/{} · ", ui.cran() + 1, points.len()),
        (Some(_), None) => String::new(),
    };
    let large = |t: &str| brush.typo.measure_text(t, brush.px(10.0), Face::Regular).0;
    // Le rang cède la place le premier : le détail du geste le redit.
    let place = frame.x + frame.w - brush.px(18.0) - debut;
    let entier = format!("{rang}{quand}");
    let droite = if large(&entier) <= place {
        entier
    } else {
        quand
    };
    let w = large(&droite);
    brush.text(
        pixmap,
        &droite,
        (frame.x + frame.w - brush.px(14.0) - w, y),
        10.0,
        brush.theme.text_secondary,
        Face::Regular,
    );
}

/// L'abscisse d'un point de la réglette, de 0 (le début) à `n` (le présent).
fn abscisse(r: WidgetRect, n: usize, point: usize) -> f32 {
    if n == 0 {
        return r.x + r.w;
    }
    r.x + r.w * point as f32 / n as f32
}

/// **Les gestes qui portent un écrit**, par leur point sur la réglette (l'état qui suit le geste),
/// une fois chacun : vivant si l'un de ses écrits n'est pas retiré.
pub(super) fn ecrits_sur_la_reglette(ui: &TempsUi) -> Vec<(usize, bool)> {
    let mut marques = std::collections::BTreeMap::<usize, bool>::new();
    for e in &ui.ecrits {
        *marques.entry(e.geste + 1).or_default() |= !e.retire;
    }
    let Some(points) = ui.du_noeud() else {
        return marques.into_iter().collect();
    };
    let au_cran = |(point, vivant)| Some((points.binary_search(&point).ok()?, vivant));
    marques.into_iter().filter_map(au_cran).collect()
}

/// Un trait par geste, les jalons en ambre, les gestes qui portent un écrit, et le curseur.
fn reglette(pixmap: &mut PixmapMut, brush: &Brush, r: WidgetRect, ui: &TempsUi) {
    let theme = brush.theme;
    brush.fill(pixmap, r, brush.px(4.0), theme.bg_hover);
    brush.stroke(pixmap, r, brush.px(4.0), theme.border_subtle, brush.px(1.0));
    let n = ui.crans();
    let (haut, h) = (r.y + brush.px(4.0), r.h - brush.px(8.0));
    // Un trait par pixel au plus : dix mille gestes sur trois cents pixels ne font pas dix
    // mille tracés.
    let mut dernier = f32::NEG_INFINITY;
    // Le premier cran du document est l'état d'avant tout geste ; celui d'un nœud est déjà un geste.
    for point in usize::from(ui.du_noeud().is_none())..=n {
        let x = abscisse(r, n, point);
        if x - dernier < 1.0 {
            continue;
        }
        dernier = x;
        brush.fill(
            pixmap,
            WidgetRect::new(x - 0.5, haut, 1.0, h),
            0.0,
            theme.border_medium,
        );
    }
    // Les jalons, plus épais qu'un geste : ambre s'ils sont nommés, gris s'ils viennent de
    // Ctrl+S — la même couleur que leur pastille dans la liste.
    // La réglette d'un nœud n'a pas de place pour eux : ses crans sont ses gestes à lui.
    let jalons = if ui.du_noeud().is_some() {
        &[][..]
    } else {
        &ui.jalons
    };
    for j in jalons {
        let x = abscisse(r, n, j.apres.min(n));
        let couleur = if j.nomme {
            theme.temps.ambre
        } else {
            theme.text_muted
        };
        brush.fill(pixmap, WidgetRect::new(x - 1.0, haut, 2.0, h), 0.0, couleur);
    }
    // Les gestes qui portent un écrit — d'une IA, le sien, venu d'un autre Glucose :
    // un point en tête de leur trait, éteint quand tous leurs écrits sont retirés.
    let c = brush.px(4.0);
    for (point, vivant) in ecrits_sur_la_reglette(ui) {
        let x = abscisse(r, n, point.min(n));
        let couleur = if vivant {
            theme.text_primary
        } else {
            theme.text_muted
        };
        let tete = WidgetRect::new(x - c / 2.0, r.y + brush.px(1.0), c, c);
        brush.fill(pixmap, tete, c / 2.0, couleur);
    }
    let couleur = if ui.regarde.is_some() {
        theme.temps.ambre
    } else {
        theme.success
    };
    let x = abscisse(r, n, ui.cran());
    let curseur = WidgetRect::new(
        x - brush.px(1.5),
        r.y - brush.px(3.0),
        brush.px(3.0),
        r.h + brush.px(6.0),
    );
    brush.fill(pixmap, curseur, brush.px(1.5), couleur);
}

/// Ce que dit la liste sans jalon ; elle tient sur une ligne du tiroir.
pub(super) const AUCUN_JALON: &str = "Aucun jalon : enregistrer en pose un, le bouton aussi.";

/// Les jalons, du plus récent au plus ancien.
fn jalons(pixmap: &mut PixmapMut, brush: &Brush, layout: &TempsLayout, ui: &TempsUi) {
    let theme = brush.theme;
    let x = layout.reglette.x;
    if ui.jalons.is_empty() {
        brush.text(
            pixmap,
            AUCUN_JALON,
            (x, layout.liste_y + brush.px(20.0)),
            9.5,
            theme.text_muted,
            Face::Regular,
        );
        return;
    }
    for (ligne, bouton, rangee) in &layout.lignes {
        let regarde = |rangs: std::ops::RangeInclusive<usize>| {
            ui.jalons[rangs].iter().any(|j| ui.regarde == Some(j.apres))
        };
        let (choisie, titre, detail, geste) = match *rangee {
            Rangee::Jalon(rang) => {
                let j = &ui.jalons[rang];
                let detail = detail_du_jalon(j, ui.maintenant);
                (regarde(rang..=rang), nom_du_jalon(j), detail, "Restaurer")
            }
            Rangee::Suite {
                premier,
                dernier,
                ouverte,
            } => {
                let detail = format!("le dernier : {}", quand(&ui.jalons[dernier], ui.maintenant));
                // Repliée, elle dit aussi que le point regardé est dedans.
                let choisie = !ouverte && regarde(premier..=dernier);
                let geste = if ouverte { "Replier" } else { "Déplier" };
                let titre = format!("{} enregistrements avant", dernier - premier + 1);
                (choisie, titre, detail, geste)
            }
        };
        if choisie || brush.hovered(*ligne) {
            brush.fill(pixmap, *ligne, brush.px(4.0), theme.bg_hover);
        }
        let pastille = (ligne.x + brush.px(6.0), ligne.y + brush.px(10.0));
        let nomme = matches!(rangee, Rangee::Jalon(rang) if ui.jalons[*rang].nomme);
        let couleur = if nomme {
            theme.temps.ambre
        } else {
            theme.text_muted
        };
        brush.circle(pixmap, pastille, brush.px(3.5), couleur);
        for (texte, haut, corps, encre, face) in [
            (&titre, 2.0, 11.0, theme.text_primary, Face::Bold),
            (&detail, 17.0, 9.0, theme.text_muted, Face::Regular),
        ] {
            let at = (ligne.x + brush.px(16.0), ligne.y + brush.px(haut));
            brush.text(pixmap, texte, at, corps, encre, face);
        }
        brush.button(pixmap, *bouton, geste, 9.5, ButtonLook::default());
    }
}

/// Le nom qu'il porte, ou ce qui l'a posé.
fn nom_du_jalon(j: &JalonVu) -> String {
    match j.libelle.is_empty() {
        true => "Enregistré".to_string(),
        false => j.libelle.clone(),
    }
}

/// Ce qu'une ligne de jalon dit sous son nom : qui l'a posé, **quand** — la date exacte
/// (registre de Tauri, 12), la durée relative seulement quand le système ne donne pas l'heure
/// locale —, et le geste qu'il désigne.
pub(super) fn detail_du_jalon(j: &JalonVu, maintenant: i64) -> String {
    // Un jalon que pose l'enregistrement, et non une touche : au doigt, il n'y en a pas.
    let genre = if j.nomme { "nommé" } else { "enregistré" };
    format!("{genre} · {} · geste {}", quand(j, maintenant), j.apres)
}

fn quand(j: &JalonVu, maintenant: i64) -> String {
    j.date
        .map_or_else(|| il_y_a(maintenant, j.instant), |d| d.to_string())
}

/// « + Marquer un jalon » — ou, sur un geste du passé, « + Noter ce geste » —, ou le
/// champ où son nom, sa note, se tape.
fn pied(pixmap: &mut PixmapMut, brush: &Brush, r: WidgetRect, ui: &TempsUi) {
    let (bouton, aide) = ui.ce_que_dit_le_pied();
    match &ui.nom {
        Some(entree) => {
            brush.fill(pixmap, r, brush.px(3.0), brush.theme.input_bg);
            brush.saisie(pixmap, r, entree);
            brush.stroke(
                pixmap,
                r,
                brush.px(3.0),
                brush.theme.temps.ambre,
                brush.px(1.0),
            );
            brush.text(
                pixmap,
                aide,
                (r.x, r.y - brush.px(15.0)),
                9.0,
                brush.theme.text_muted,
                Face::Regular,
            );
        }
        None => brush.button(pixmap, r, bouton, 11.5, ButtonLook::default()),
    }
}
