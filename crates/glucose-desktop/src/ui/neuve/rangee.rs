//! **La rangée du bas** : Annuler, Texte, Photo, Flèche, Entourer, Chercher. Le dessin et le clic lisent la même liste
//! ([`placer`]) : un mot ne peut pas se toucher ailleurs que là où il se lit.

use super::super::boutons::eteint;
use super::super::{ActiveTool, UiAction, UiState};
use super::{dans, Boite};
use crate::commandes::applique::s_applique;
use crate::commandes::Commande;
use crate::icons::IconType;
use glucose_core::store::Store;

/// La plaque large, en points : sa taille, et ce qui la sépare du bas de l'écran.
pub const LARGE: (f32, f32) = (660.0, 90.0);
const SOUS_ELLE: f32 = 14.0;
/// Une case large, et où la première commence dans la plaque.
const CASE: f32 = 104.0;
const MARGE: f32 = 18.0;
/// La hauteur de la rangée étroite ; chaque case en prend un sixième de la largeur.
const ETROITE: f32 = 66.0;
/// L'ombre de la plaque dépasse d'autant ; la minicarte se tient au-delà, plus un bord.
pub(super) const OMBRE: f32 = 15.0;

/// Ce que fait une case.
#[derive(Debug, Clone, PartialEq)]
pub enum Geste {
    /// Ce que faisait un bouton de la barre.
    Barre(UiAction),
    Commande(Commande),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub boite: Boite,
    pub icone: IconType,
    pub mot: &'static str,
    pub geste: Geste,
    /// L'outil qu'elle arme est en main.
    pub active: bool,
    pub eteinte: bool,
}

/// La rangée posée.
#[derive(Debug, Clone, PartialEq)]
pub struct Rangee {
    pub plaque: Boite,
    pub etroite: bool,
    pub cases: Vec<Case>,
}

/// **Ce qu'elle prend au bas de l'écran**, en pixels. Rien sans elle, ni quand le clavier du téléphone tient le bas.
pub fn prise_au_bas(ui: &UiState) -> f32 {
    let montree = !ui.sans_interface() && ui.marges.clavier <= 0.0;
    match ui.neuve.as_ref().filter(|_| montree) {
        Some(n) if n.etroite => ETROITE * ui.scale(),
        Some(_) => (LARGE.1 + SOUS_ELLE) * ui.scale(),
        None => 0.0,
    }
}

/// La plaque, dans une fenêtre de cette taille.
fn plaque(ui: &UiState, (l, h): (f32, f32)) -> Option<Boite> {
    let etroite = ui.neuve.as_ref()?.etroite;
    let prise = prise_au_bas(ui);
    if prise <= 0.0 {
        return None;
    }
    let (s, haut) = (ui.scale(), (h - ui.sous()).round());
    Some(if etroite {
        // Jusqu'au bas de l'écran, sous la barre du système, ou jusqu'à la frise qui y est déjà.
        let bas = if ui.frise.is_some() { haut + prise } else { h };
        (0.0, haut, l, bas - haut)
    } else {
        let x = ((l - ui.marges.droite - LARGE.0 * s) / 2.0).round();
        (x, haut, LARGE.0 * s, LARGE.1 * s)
    })
}

/// **Ce qui rend son coin à la minicarte** : la plaque est au milieu, elle garde sa place à côté si elle y tient, au-delà de
/// l'ombre et d'un peu d'air. Sinon elle monte avec tout ce qui se pose en bas. `carte` : sa largeur, et son bord droit.
pub(in crate::ui) fn coin_libre(ui: &UiState, ecran: (f32, f32), carte: (f32, f32)) -> f32 {
    const AIR: f32 = 8.0;
    let a_cote = plaque(ui, ecran).filter(|_| !ui.neuve_etroite());
    // Au pixel près : la plaque se pose sur la grille de l'écran, la minicarte non.
    let gauche = carte.1 - carte.0 + 1.0;
    let tient = a_cote.is_some_and(|(x, _, w, _)| x + w + (OMBRE + AIR) * ui.scale() < gauche);
    if tient {
        prise_au_bas(ui)
    } else {
        0.0
    }
}

/// **La rangée posée**, ou rien quand elle ne se montre pas.
pub fn placer(store: &Store, ui: &UiState, ecran: (f32, f32)) -> Option<Rangee> {
    let (neuve, plaque) = (ui.neuve.as_ref()?, plaque(ui, ecran)?);
    let s = ui.scale();
    let (debut, pas, haut) = if neuve.etroite {
        let (gauche, droite) = (ui.marges.gauche, ui.marges.droite);
        (gauche, (ecran.0 - gauche - droite) / 6.0, ETROITE * s)
    } else {
        (plaque.0 + MARGE * s, CASE * s, plaque.3)
    };
    let cases = les_six(store, ui, neuve.defaire).into_iter().enumerate();
    let cases = cases.map(|(i, (icone, mot, geste, eteinte))| Case {
        boite: (debut + i as f32 * pas, plaque.1, pas, haut),
        active: matches!(&geste, Geste::Barre(UiAction::SelectTool(o)) if *o == ui.active_tool),
        icone,
        mot,
        geste,
        eteinte: eteinte || ui.au_passe && mot != "Chercher",
    });
    Some(Rangee {
        plaque,
        etroite: neuve.etroite,
        cases: cases.collect(),
    })
}

type Dite = (IconType, &'static str, Geste, bool);

/// Les six, dans leur ordre : ce qu'elles montrent, ce qu'elles font, et si elles sont éteintes.
fn les_six(store: &Store, ui: &UiState, defaire: bool) -> [Dite; 6] {
    let barre = |icone, mot, action: UiAction| {
        let eteinte = eteint(ui, &action);
        (icone, mot, Geste::Barre(action), eteinte)
    };
    let outil = |icone, mot, o| barre(icone, mot, UiAction::SelectTool(o));
    let mut entourer = outil(IconType::Membrane, "Entourer", ActiveTool::Membrane);
    // Ce qui est choisi s'entoure tout de suite ; sinon, la main trace.
    if !entourer.3 && s_applique(store, ui, Commande::Grouper) {
        entourer.2 = Geste::Commande(Commande::Grouper);
    }
    let commande = |icone, mot, c, eteinte| (icone, mot, Geste::Commande(c), eteinte);
    [
        commande(IconType::Annuler, "Annuler", Commande::Annuler, !defaire),
        outil(IconType::Text, "Texte", ActiveTool::Text),
        barre(IconType::Photo, "Photo", UiAction::AddImages),
        outil(IconType::Arrow, "Flèche", ActiveTool::Arrow),
        entourer,
        commande(IconType::Chercher, "Chercher", Commande::Chercher, false),
    ]
}

/// Ce qu'un point de la rangée désigne : une case, ou la plaque entre elles.
pub fn sous(rangee: &Rangee, (x, y): (f32, f32)) -> Option<Option<usize>> {
    let case = rangee.cases.iter().position(|c| dans(c.boite, x, y));
    (case.is_some() || dans(rangee.plaque, x, y)).then_some(case)
}
