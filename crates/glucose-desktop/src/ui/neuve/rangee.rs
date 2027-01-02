//! **La rangée du bas** : Annuler, Texte, Photo, Flèche, Entourer, Chercher. Le dessin et le clic lisent la même liste
//! ([`placer`]) : un mot ne peut pas se toucher ailleurs que là où il se lit.

use super::super::action_bar::ActionBarClick;
use super::super::boutons::eteint;
use super::super::{ActiveTool, UiAction, UiState};
use super::choix::{self, Dite, LIGNE};
use super::{dans, Boite};
use crate::commandes::applique::s_applique;
use crate::commandes::Commande;
use crate::icons::IconType;
use crate::typography::Typography;
use glucose_core::store::{Entourage, Store};
use glucose_core::types::Contour;

/// La plaque large, en points : sa taille, et ce qui la sépare du bas de l'écran.
pub const LARGE: (f32, f32) = (660.0, 90.0);
const SOUS_ELLE: f32 = 14.0;
/// Une case large, et où la première commence dans la plaque.
pub(super) const CASE: f32 = 104.0;
pub(super) const MARGE: f32 = 18.0;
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
    /// Ce que faisait un bouton de la barre d'action.
    Choix(ActionBarClick),
    /// Ouvrir le tiroir des couleurs et des contours, ou le refermer.
    Couleurs,
}

/// Comment une case se dessine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Forme {
    /// L'icône, le mot dessous.
    Haute,
    /// L'icône, le mot à côté.
    Ligne,
    /// Une teinte du nuancier, ou celle d'origine.
    Teinte(Option<u8>),
    /// Toutes les autres.
    Roue,
    /// Un contour ou le halo, dessiné, son mot dessous.
    Contour(Entourage),
    /// La petite case qui les ouvre.
    Contours(Contour),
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
    pub forme: Forme,
}

impl Case {
    pub(super) fn dite(d: Dite, boite: Boite, forme: Forme) -> Self {
        Self {
            boite,
            icone: d.icone,
            mot: d.mot,
            geste: d.geste,
            active: d.active,
            eteinte: d.eteinte,
            forme,
        }
    }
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
    let Some(n) = ui.neuve.as_ref().filter(|_| montree) else {
        return 0.0;
    };
    let couleurs = choix::hauteur_du_tiroir(n);
    let points = match (n.etroite, n.choisi) {
        (true, _) => ETROITE,
        (_, true) => LARGE.1 + LIGNE + SOUS_ELLE,
        _ => LARGE.1 + SOUS_ELLE,
    };
    (points + couleurs) * ui.scale()
}

/// **Ce que les places du dessus prennent au-dessus de la rangée étroite**, en pixels : les barres qui se posent là montent
/// au-dessus d'elles. Un tiroir ouvert les englobe.
pub(in crate::ui) fn au_dessus(ui: &UiState) -> f32 {
    let ferme = ui.neuve.as_ref().is_some_and(|n| n.etroite && !n.couleurs);
    if ferme && prise_au_bas(ui) > 0.0 && !choix::du_dessus(ui).is_empty() {
        ETROITE * ui.scale()
    } else {
        0.0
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
        (x, haut, LARGE.0 * s, prise - SOUS_ELLE * s)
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
pub fn placer(store: &Store, ui: &UiState, typo: &Typography, ecran: (f32, f32)) -> Option<Rangee> {
    let (neuve, plaque) = (ui.neuve.as_ref()?, plaque(ui, ecran)?);
    let s = ui.scale();
    let mut six = les_six(store, ui, neuve.defaire);
    let mut cases = Vec::with_capacity(30);
    let couleurs = choix::hauteur_du_tiroir(neuve) * s;
    let bord = if neuve.etroite {
        ui.marges.gauche
    } else {
        MARGE * s
    };
    // Étroite, la première colonne est à « Supprimer », jusque sous le tiroir.
    let colonne = if neuve.etroite {
        (ecran.0 - ui.marges.gauche - ui.marges.droite) / 6.0
    } else {
        0.0
    };
    if neuve.couleurs {
        let (x, droite) = (
            plaque.0 + bord + colonne,
            if neuve.etroite {
                ui.marges.droite
            } else {
                bord
            },
        );
        let l = plaque.0 + plaque.2 - droite - x;
        cases.extend(choix::ouvert(store, ui, (x, plaque.1, l, couleurs)));
    }
    let (debut, pas, haut, hauteur) = if neuve.etroite {
        let (gauche, haut, hauteur) = (ui.marges.gauche, plaque.1 + couleurs, ETROITE * s);
        if neuve.choisi {
            // Les gestes du choix prennent les places du milieu, par la droite ; « Entourer » garde la sienne.
            let gestes = choix::etroits(store, ui).into_iter().rev();
            for (place, dite) in (1..4).rev().zip(gestes) {
                six[place] = dite;
            }
        }
        for (place, dite) in choix::du_dessus(ui) {
            let x = gauche + place as f32 * colonne;
            let boite = (x, haut - hauteur, colonne, hauteur);
            cases.push(Case::dite(dite, boite, Forme::Haute));
        }
        (gauche, colonne, haut, hauteur)
    } else {
        let (x, y) = (plaque.0 + bord, plaque.1 + couleurs);
        let ligne = if neuve.choisi { LIGNE * s } else { 0.0 };
        if neuve.choisi {
            let boite = (x, y, plaque.2 - 2.0 * MARGE * s, ligne);
            cases.extend(choix::larges(store, ui, typo, boite));
        }
        (x, CASE * s, y + ligne, LARGE.1 * s)
    };
    cases.extend(six.into_iter().enumerate().map(|(i, d)| {
        let boite = (debut + i as f32 * pas, haut, pas, hauteur);
        Case::dite(d, boite, Forme::Haute)
    }));
    Some(Rangee {
        plaque,
        etroite: neuve.etroite,
        cases,
    })
}

/// Les six, dans leur ordre : ce qu'elles montrent, ce qu'elles font, et si elles sont éteintes.
fn les_six(store: &Store, ui: &UiState, defaire: bool) -> [Dite; 6] {
    let dite = |icone, mot, geste, eteinte| Dite {
        active: matches!(&geste, Geste::Barre(UiAction::SelectTool(o)) if *o == ui.active_tool),
        icone,
        mot,
        geste,
        eteinte: eteinte || ui.au_passe && mot != "Chercher",
    };
    let barre = |icone, mot, action: UiAction| {
        let eteinte = eteint(ui, &action);
        dite(icone, mot, Geste::Barre(action), eteinte)
    };
    let outil = |icone, mot, o| barre(icone, mot, UiAction::SelectTool(o));
    let mut entourer = outil(IconType::Membrane, "Entourer", ActiveTool::Membrane);
    // Ce qui est choisi s'entoure tout de suite ; sinon, la main trace.
    if !entourer.eteinte && s_applique(store, ui, Commande::Grouper) {
        entourer.geste = Geste::Commande(Commande::Grouper);
    }
    let annuler = Geste::Commande(Commande::Annuler);
    let chercher = Geste::Commande(Commande::Chercher);
    [
        dite(IconType::Annuler, "Annuler", annuler, !defaire),
        outil(IconType::Text, "Texte", ActiveTool::Text),
        barre(IconType::Photo, "Photo", UiAction::AddImages),
        outil(IconType::Arrow, "Flèche", ActiveTool::Arrow),
        entourer,
        dite(IconType::Chercher, "Chercher", chercher, false),
    ]
}

/// Ce qu'un point de la rangée désigne : une case, ou la plaque entre elles.
pub fn sous(rangee: &Rangee, (x, y): (f32, f32)) -> Option<Option<usize>> {
    let case = rangee.cases.iter().position(|c| dans(c.boite, x, y));
    (case.is_some() || dans(rangee.plaque, x, y)).then_some(case)
}
