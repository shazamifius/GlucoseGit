//! **Ce qu'on fait de ce qu'on a choisi** (fiche 708), sur une seule ligne, dans la rangée. Trois barres empilées couvraient le bas
//! du texte choisi, et au téléphone le texte entier.
//!
//! Large, la ligne se pose au-dessus des six mots, qui ne bougent pas : les gestes à gauche, les couleurs à droite. Étroite, les
//! gestes prennent les places du milieu, « Supprimer » au bout ; Annuler et Chercher restent où la main les sait. Rien n'est
//! décidé ici de ce qui s'offre : c'est la liste de la barre d'action ([`super::super::action_bar`]).

use super::super::action_bar::{boutons_du_choix, ActionBarClick};
use super::super::UiState;
use super::rangee::{Case, Forme, Geste};
use super::Boite;
use crate::commandes::Commande;
use crate::icons::IconType;
use crate::theme::DOMAIN_PALETTE;
use crate::typography::{Face, Typography};
use glucose_core::store::Store;

/// La hauteur de la ligne large, en points.
pub const LIGNE: f32 = 50.0;
/// Le corps de ses mots, le côté d'une icône, l'air entre les deux et de part et d'autre.
pub(super) const CORPS: f32 = 13.0;
pub(super) const ICONE: f32 = 16.0;
pub(super) const ENTRE: f32 = 6.0;
const AIR: f32 = 9.0;
/// Les couleurs ouvertes : de grandes cases, sur deux rangées de cinq au téléphone, sur une seule ailleurs.
const CASE_OUVERTE: f32 = 56.0;
const PAR_RANGEE: (usize, usize) = (5, 10);
/// Ce que prend une teinte, et ce qui sépare les gestes des couleurs.
const TEINTE: f32 = 26.0;
const AVANT_LES_TEINTES: f32 = 12.0;

/// Ce que les couleurs ouvertes prennent au-dessus de la rangée, en points.
pub(super) fn hauteur_des_couleurs(neuve: &super::Neuve) -> f32 {
    match (neuve.couleurs, neuve.etroite) {
        (false, _) => 0.0,
        (_, true) => CASE_OUVERTE * 2.0,
        _ => CASE_OUVERTE,
    }
}

/// Une action telle qu'elle se dit, avant d'avoir sa place.
#[derive(Clone)]
pub(super) struct Dite {
    pub icone: IconType,
    pub mot: &'static str,
    pub geste: Geste,
    pub active: bool,
    pub eteinte: bool,
}

/// **Les gestes de ce choix**, dans l'ordre de la barre d'action, « Supprimer » au bout. L'origine d'un groupe reste dans la
/// palette : un réglage qu'on change une fois n'a pas sa place parmi des gestes.
fn gestes(store: &Store, ui: &UiState) -> Vec<Dite> {
    let defs = boutons_du_choix(store, ui.origine_du_groupe).into_iter();
    let defs = defs.filter(|d| d.0 != ActionBarClick::BasculerLOrigine);
    defs.map(|(clic, icone, mot, active)| {
        let (icone, mot) = match clic {
            ActionBarClick::Faire(Commande::Grouper) => (IconType::Membrane, "Entourer"),
            ActionBarClick::Faire(Commande::Repondre) => (IconType::Bulle, mot),
            _ => (icone, mot),
        };
        Dite {
            icone,
            mot,
            geste: Geste::Choix(clic),
            active,
            eteinte: false,
        }
    })
    .collect()
}

fn entoure(d: &Dite) -> bool {
    d.geste == Geste::Choix(ActionBarClick::Faire(Commande::Grouper))
}

/// « Couleur » : ouvre les couleurs au-dessus de la rangée, ou les referme.
fn couleur(ui: &UiState) -> Dite {
    Dite {
        icone: IconType::Couleur,
        mot: "Couleur",
        geste: Geste::Couleurs,
        active: ui.neuve.as_ref().is_some_and(|n| n.couleurs),
        eteinte: false,
    }
}

/// **Étroite : au plus quatre gestes**, « Supprimer » au bout. Plusieurs nœuds : les entourer d'abord. Ce qui n'y tient pas reste au
/// menu de l'appui long.
pub(super) fn etroits(store: &Store, ui: &UiState) -> Vec<Dite> {
    let mut dites = gestes(store, ui);
    let Some(supprimer) = dites.pop() else {
        return dites;
    };
    if store.compte_de_la_selection() > 1 {
        dites.sort_by_key(|d| !entoure(d));
    }
    if !store.couleurs_choisies().is_empty() {
        dites.insert(dites.len().min(2), couleur(ui));
    }
    dites.truncate(3);
    dites.push(supprimer);
    dites
}

/// **La ligne large**, dans cette boîte : les gestes, puis les teintes à droite. Si tout ne tient pas, les teintes passent derrière
/// « Couleur », et la ligne garde ce qui tient, « Supprimer » compris. « Entourer » est déjà dessous, à sa place.
pub(super) fn larges(
    store: &Store,
    ui: &UiState,
    typo: &Typography,
    (x, y, l, h): Boite,
) -> Vec<Case> {
    let s = ui.scale();
    let mut dites = gestes(store, ui);
    dites.retain(|d| !entoure(d));
    let large = |d: &Dite| {
        let mot = typo.measure_text(d.mot, CORPS * s, Face::Regular).0;
        (2.0 * AIR + ICONE + ENTRE) * s + mot
    };
    let somme = |d: &[Dite]| d.iter().map(large).sum::<f32>();
    let colore = !store.couleurs_choisies().is_empty();
    // Les huit teintes, celle d'origine et la roue.
    let teintes = (DOMAIN_PALETTE.len() + 2) as f32 * TEINTE * s;
    let en_ligne = colore && somme(&dites) + AVANT_LES_TEINTES * s + teintes <= l;
    if colore && !en_ligne {
        dites.insert(dites.len().saturating_sub(1), couleur(ui));
    }
    while dites.len() > 1 && somme(&dites) > l {
        dites.remove(dites.len() - 2);
    }
    let mut ici = x;
    let mut cases: Vec<Case> = (dites.into_iter())
        .map(|d| {
            let w = large(&d);
            ici += w;
            Case::dite(d, (ici - w, y, w, h), Forme::Ligne)
        })
        .collect();
    if en_ligne {
        cases.extend(les_teintes(
            store,
            (x + l - teintes, y, TEINTE * s, h),
            usize::MAX,
        ));
    }
    cases
}

/// **Les couleurs ouvertes**, en grandes cases, dans cette boîte.
pub(super) fn ouvertes(store: &Store, ui: &UiState, (x, y, l, _): Boite) -> Vec<Case> {
    let par_rangee = match ui.neuve_etroite() {
        true => PAR_RANGEE.0,
        false => PAR_RANGEE.1,
    };
    let case = (x, y, l / par_rangee as f32, CASE_OUVERTE * ui.scale());
    les_teintes(store, case, par_rangee)
}

/// « Par défaut », les huit teintes, et la roue pour toutes les autres, par rangées ; `(x, y, w, h)` : la boîte de la première.
fn les_teintes(store: &Store, (x, y, w, h): Boite, par_rangee: usize) -> Vec<Case> {
    let couleurs = store.couleurs_choisies();
    let commune = couleurs
        .first()
        .filter(|c| couleurs.iter().all(|d| d == *c));
    let rang = |c: &str| {
        DOMAIN_PALETTE
            .iter()
            .position(|t| t.eq_ignore_ascii_case(c))
    };
    let n = DOMAIN_PALETTE.len();
    let allumee = commune.map(|c| match c {
        None => 0,
        Some(c) => rang(c).map_or(n + 1, |r| r + 1),
    });
    let teinte = |i: usize| {
        let (forme, commande, mot) = match i.checked_sub(1) {
            None => (Forme::Teinte(None), Commande::Couleur(None), "Par défaut"),
            Some(r) if r < n => {
                let r = r as u8;
                (Forme::Teinte(Some(r)), Commande::Couleur(Some(r)), "Teinte")
            }
            Some(_) => (Forme::Roue, Commande::RoueDeCouleur, "Une autre couleur"),
        };
        let dite = Dite {
            icone: IconType::Couleur,
            mot,
            geste: Geste::Commande(commande),
            active: allumee == Some(i),
            eteinte: false,
        };
        let (rang, colonne) = (i / par_rangee, i % par_rangee);
        let boite = (x + colonne as f32 * w, y + rang as f32 * h, w, h);
        Case::dite(dite, boite, forme)
    };
    (0..n + 2).map(teinte).collect()
}
