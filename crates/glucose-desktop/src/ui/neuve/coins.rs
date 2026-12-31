//! **Les deux coins du haut** : le nom du document, qui ouvre son menu, et « Partager ». Ils encadrent les onglets et le témoin
//! du partage, dans la même rangée : leur dessin se tient dans le tampon de la bande ([`super::super::bande`]).

use super::super::bande::mots_du_temoin;
use super::super::{cadre, onglets, UiState};
use super::dessin::remplir;
use super::{dans, Boite};
use crate::icons::{draw_icon_scaled, IconType};
use crate::params::ScaledRect;
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Un des deux coins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coin {
    Nom,
    /// « 2 réponses » : on y vole.
    Reponses,
    Partager,
}

/// Les mesures du haut, en points : large, puis étroit.
struct Mesures {
    /// Où le nom commence, son corps, sa ligne de base, le milieu du chevron.
    marge: f32,
    corps: f32,
    base: f32,
    chevron: f32,
}

/// Où le nom commence, au PC.
pub(super) const MARGE_DU_NOM: f32 = 14.0;
const LARGES: Mesures = Mesures {
    marge: MARGE_DU_NOM,
    corps: 12.0,
    base: 22.0,
    chevron: 18.0,
};
const ETROITES: Mesures = Mesures {
    marge: 16.0,
    corps: 14.0,
    base: 30.0,
    chevron: 25.0,
};
/// Étroites, avec le tableau dessous : le nom monte, le tableau se pose sur la ligne du mot « Partager ».
const A_DEUX_LIGNES: Mesures = Mesures {
    marge: 16.0,
    corps: 14.0,
    base: 23.0,
    chevron: 18.0,
};
const TABLEAU: (f32, f32) = (11.0, SOUS_L_ICONE);
/// La ligne de base du mot « Partager » sous son icône.
const SOUS_L_ICONE: f32 = 41.0;
/// Le chevron, et l'air entre le nom et lui.
const CHEVRON: (f32, f32) = (8.0, 4.0);
const AVANT_LE_CHEVRON: f32 = 6.0;
/// L'air de part et d'autre du trait qui sépare le nom des onglets.
const AUTOUR_DU_TRAIT: f32 = 14.0;
/// Un nom plus long se coupe ; étroit, il laisse sa place à ce qui n'est pas lui.
const NOM_LARGE: f32 = 240.0;
const PAS_LE_NOM: f32 = 142.0;
/// La case étroite de « Partager ».
const PARTAGER: f32 = 64.0;
/// Le point des réponses : ce qui le précède, son rayon, ce qui le sépare du mot.
const AVANT_LE_POINT: f32 = 6.0;
const POINT: f32 = 4.0;
const APRES_LE_POINT: f32 = 6.0;
/// Ce qu'il faut laisser au nom pour qu'il se reconnaisse.
const NOM_COURT: f32 = 70.0;
const PARTAGER_LARGE: (f32, f32) = (16.0, 6.0);

/// **Les coins posés.**
#[derive(Debug, Clone, PartialEq)]
pub struct Coins {
    /// Le nom tel qu'il se lit, sa boîte, et où son chevron commence. Rien pendant qu'on renomme un tableau, étroite : le
    /// champ prend sa place.
    pub nom: Option<(String, Boite, f32)>,
    /// Le tableau qu'on regarde, sous le nom, dans la même boîte.
    pub tableau: Option<String>,
    /// Les réponses qui l'attendent : leurs mots, leur boîte. Le point est à `AVANT_LE_POINT` de son bord.
    pub reponses: Option<(String, Boite)>,
    pub partager: Boite,
    /// Ce que le coin de gauche prend, et où celui de droite commence.
    pub debut: f32,
    pub fin: f32,
}

fn mesures(ui: &UiState) -> &'static Mesures {
    match &ui.neuve {
        Some(n) if n.etroite && n.tableau.is_some() => &A_DEUX_LIGNES,
        Some(n) if n.etroite => &ETROITES,
        _ => &LARGES,
    }
}

/// **Où sont les coins**, dans une fenêtre large de `largeur` ; rien si l'interface neuve est éteinte.
pub fn placer(ui: &UiState, typo: &Typography, largeur: f32) -> Option<Coins> {
    let neuve = ui.neuve.as_ref()?;
    let (s, m, y, h) = (
        ui.scale(),
        mesures(ui),
        ui.topbar_height(),
        ui.tabs_height(),
    );
    let bout = largeur - ui.marges.droite - cadre::largeur_reservee(ui);
    let mot = typo
        .measure_text("Partager", onglets::CORPS * s, Face::Regular)
        .0;
    let large = match neuve.etroite {
        true => PARTAGER * s,
        false => (2.0 * LARGES.marge + PARTAGER_LARGE.0 + PARTAGER_LARGE.1) * s + mot,
    };
    let partager = (bout - large, y, large, h);
    let dire = |mot: String| {
        let large = typo.measure_text(&mot, onglets::CORPS * s, Face::Regular).0;
        let autour = 2.0 * AVANT_LE_POINT + 2.0 * POINT + APRES_LE_POINT;
        (mot, large + autour * s)
    };
    let pour_tous = bout - ui.marges.gauche - PAS_LE_NOM * s - temoin_court(ui, typo);
    let mut dites = crate::app::non_lus::mots(neuve.reponses).map(dire);
    if neuve.etroite
        && dites
            .as_ref()
            .is_some_and(|d| pour_tous - d.1 < NOM_COURT * s)
    {
        // Le nom d'abord : à côté d'un lien coupé, sur un petit téléphone, le nombre seul.
        dites = Some(dire(neuve.reponses.to_string()));
    }
    let pour_elles = dites.as_ref().map_or(0.0, |d| d.1);
    let place = match neuve.etroite {
        true => pour_tous - pour_elles,
        false => NOM_LARGE * s,
    };
    let sous_le_nom = |c| typo.advance(c, TABLEAU.0 * s, Face::Regular);
    let tableau = (neuve.tableau.as_ref())
        .filter(|_| neuve.etroite && ui.onglets.renomme.is_none())
        .map(|t| crate::renderer::wrap::tronquer(t, place.max(0.0), sous_le_nom));
    let nom = (!neuve.etroite || ui.onglets.renomme.is_none()).then(|| {
        let x = ui.marges.gauche + m.marge * s;
        let avance = |c| typo.advance(c, m.corps * s, Face::Bold);
        let nom = crate::renderer::wrap::tronquer(&neuve.nom, place.max(0.0), avance);
        let chevron = x + typo.measure_text(&nom, m.corps * s, Face::Bold).0 + AVANT_LE_CHEVRON * s;
        let dessous = tableau.as_ref().map_or(0.0, |t| {
            typo.measure_text(t, TABLEAU.0 * s, Face::Regular).0
        });
        let fin = (chevron + CHEVRON.0 * s).max(x + dessous) + AUTOUR_DU_TRAIT * s;
        (nom, (0.0, y, fin, h), chevron)
    });
    let bord = nom.as_ref().map_or(0.0, |(_, b, _)| b.2);
    let reponses = dites
        .filter(|_| nom.is_some())
        .map(|(mot, large)| (mot, (bord, y, large, h)));
    let bord = reponses.as_ref().map_or(bord, |(_, b)| b.0 + b.2);
    Some(Coins {
        debut: nom.as_ref().map_or(0.0, |_| bord + s),
        reponses,
        fin: partager.0,
        nom,
        tableau,
        partager,
    })
}

/// Ce que prend le témoin du partage dans sa forme courte, la seule d'une bande étroite.
fn temoin_court(ui: &UiState, typo: &Typography) -> f32 {
    ui.synchro.map_or(0.0, |t| {
        let [_, court] = mots_du_temoin(t);
        -super::super::bande::bord_du_mot(&court, ui.scale(), typo, 0.0)
    })
}

/// **Où s'arrête ce qui se pose à droite des onglets** : avant « Partager », ou au bord de la fenêtre.
pub fn fin(ui: &UiState, typo: &Typography, largeur: f32) -> f32 {
    placer(ui, typo, largeur).map_or(largeur, |c| c.fin)
}

/// Le coin sous ce point.
pub fn sous(coins: &Coins, (x, y): (f32, f32)) -> Option<Coin> {
    if coins.nom.as_ref().is_some_and(|(_, b, _)| dans(*b, x, y)) {
        return Some(Coin::Nom);
    }
    if coins.reponses.as_ref().is_some_and(|(_, b)| dans(*b, x, y)) {
        return Some(Coin::Reponses);
    }
    dans(coins.partager, x, y).then_some(Coin::Partager)
}

/// **Dessine les deux coins** dans la rangée ; `suivi` : des onglets suivent le nom, un trait les en sépare.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    coins: &Coins,
    (survol, suivi): (Option<Coin>, bool),
) {
    let (s, m, y) = (ui.scale(), mesures(ui), ui.topbar_height());
    let encre = |coin, allume| match (allume, survol == Some(coin)) {
        (true, _) => theme.text_accent,
        (_, true) => theme.text_primary,
        _ => theme.text_secondary,
    };
    if let Some((mot, (rx, ..))) = &coins.reponses {
        let (centre, r) = (rx + (AVANT_LE_POINT + POINT) * s, POINT * s);
        let milieu = y + m.chevron * s;
        remplir(
            pixmap,
            (centre - r, milieu - r, 2.0 * r, 2.0 * r),
            r,
            theme.link,
        );
        let style = TextStyle {
            size: onglets::CORPS * s,
            color: match survol == Some(Coin::Reponses) {
                true => theme.text_accent,
                false => theme.text_primary,
            },
            face: Face::Regular,
        };
        let haut = y + (m.base - onglets::CORPS) * s - if ui.neuve_etroite() { s } else { 0.0 };
        typo.draw_text(pixmap, mot, centre + r + APRES_LE_POINT * s, haut, style);
    }
    if let Some((nom, _, chevron)) = &coins.nom {
        let style = TextStyle {
            size: m.corps * s,
            color: encre(Coin::Nom, false),
            face: Face::Bold,
        };
        let x = ui.marges.gauche + m.marge * s;
        typo.draw_text(pixmap, nom, x, y + (m.base - m.corps) * s, style);
        if let Some(tableau) = &coins.tableau {
            let (corps, base) = TABLEAU;
            let style = TextStyle {
                size: corps * s,
                color: theme.text_secondary,
                face: Face::Regular,
            };
            typo.draw_text(pixmap, tableau, x, y + (base - corps) * s, style);
        }
        dessiner_le_chevron(pixmap, (*chevron, y + m.chevron * s), theme, s);
        if ui.neuve_etroite() && ui.mise_a_jour.is_some() {
            // La ligne de la mise à jour n'a pas la place : un point dit qu'elle est dans le menu.
            let d = 5.0 * s;
            let (px, py) = (chevron + (CHEVRON.0 + 5.0) * s, y + m.chevron * s - d / 2.0);
            remplir(pixmap, (px, py, d, d), d / 2.0, theme.text_primary);
        }
        if suivi {
            let trait_ = (
                (coins.debut - s).round(),
                (y + 9.0 * s).round(),
                1.0,
                16.0 * s,
            );
            remplir(pixmap, trait_, 0.0, theme.border_medium);
        }
    }
    dessiner_partager(
        pixmap,
        (ui, typo, theme),
        coins,
        encre(Coin::Partager, ui.porte_ouverte),
    );
}

fn dessiner_le_chevron(pixmap: &mut PixmapMut, (x, cy): (f32, f32), theme: &Theme, s: f32) {
    let (l, h) = (CHEVRON.0 * s, CHEVRON.1 * s);
    let mut pb = PathBuilder::new();
    pb.move_to(x, cy - h / 2.0);
    pb.line_to(x + l / 2.0, cy + h / 2.0);
    pb.line_to(x + l, cy - h / 2.0);
    let mut peinture = Paint::default();
    peinture.set_color(theme.text_muted);
    peinture.anti_alias = true;
    let trait_ = Stroke {
        width: 1.4 * s,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    if let Some(chemin) = pb.finish() {
        pixmap.tracer(&chemin, &peinture, &trait_, Transform::identity());
    }
}

/// L'icône, puis le mot à côté ; étroite, le mot dessous. La pastille : des demandes attendent une réponse.
fn dessiner_partager(
    pixmap: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    coins: &Coins,
    encre: tiny_skia::Color,
) {
    let (x, y, w, _) = coins.partager;
    let s = ui.scale();
    let (cote, trait_, corps) = match ui.neuve_etroite() {
        true => (20.0 * s, 1.5 * s, 11.0 * s),
        false => (PARTAGER_LARGE.0 * s, 1.4 * s, onglets::CORPS * s),
    };
    let mot = typo.measure_text("Partager", corps, Face::Regular).0;
    let ((ix, milieu), (mx, base)) = if ui.neuve_etroite() {
        let centre = x + w / 2.0;
        (
            (centre - cote / 2.0, 16.0),
            (centre - mot / 2.0, SOUS_L_ICONE),
        )
    } else {
        let ix = x + LARGES.marge * s;
        (
            (ix, LARGES.chevron),
            (ix + cote + PARTAGER_LARGE.1 * s, LARGES.base),
        )
    };
    let iy = y + milieu * s - cote / 2.0;
    draw_icon_scaled(pixmap, IconType::Partager, ix, iy, cote, encre, trait_);
    let style = TextStyle {
        size: corps,
        color: encre,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, "Partager", mx, y + base * s - corps, style);
    let icone = ScaledRect {
        x: ix,
        y: iy,
        w: cote,
        h: cote,
        scale: s,
    };
    super::super::boutons::draw_pastille(pixmap, typo, theme, icone, ui.agent_attend);
}
