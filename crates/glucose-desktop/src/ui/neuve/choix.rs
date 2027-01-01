//! **Ce qu'on fait de ce qu'on a choisi** (fiche 708), sur une seule ligne, dans la rangée. Trois barres empilées couvraient le bas
//! du texte choisi, et au téléphone le texte entier.
//!
//! Large, la ligne se pose au-dessus des six mots, qui ne bougent pas : les gestes à gauche, les couleurs à droite. Étroite, les
//! gestes prennent les trois places du milieu ; Annuler, Entourer et Chercher restent où la main les sait. Rien n'est
//! décidé ici de ce qui s'offre : c'est la liste de la barre d'action ([`super::super::action_bar`]).
//!
//! **« Supprimer » a sa place à lui** (🐞 591), juste au-dessus d'« Annuler », qui le défait : aucun autre geste n'y vient jamais, sur
//! aucun écran. Le pouce qui cherche « Entourer » de mémoire ne peut pas tomber dessus.
//!
//! **Étroite, une seconde rangée au-dessus de la première** ([`du_dessus`]) : chaque place y a un seul sens, pour toujours, et ce
//! qui ne sert pas laisse un trou. Rien ne vient jamais au-dessus de « Texte » : « Copier » y toucherait « Supprimer », et l'on viserait ce
//! qui garde pour toucher ce qui retire. « Plusieurs » est au-dessus d'« Entourer » : on choisit plusieurs choses pour les entourer (🐞 594).
//!
//! **Un tiroir s'ouvre au-dessus** : les couleurs en grandes cases, puis les contours d'un texte, chacun dessiné et nommé.

use super::super::action_bar::{boutons_du_choix, ActionBarClick, RECADRAGE, RECADRER};
use super::super::couleurs::contours;
use super::super::{ActiveTool, UiAction, UiState};
use super::rangee::{Case, Forme, Geste, CASE, LARGE, MARGE};
use super::Boite;
use crate::commandes::applique::au_seul_choix;
use crate::commandes::Commande;
use crate::icons::IconType;
use crate::interactions::geste_de_photo::{arme, GesteDePhoto};
use crate::theme::DOMAIN_PALETTE;
use crate::typography::{Face, Typography};
use glucose_core::store::{Entourage, Store};
use glucose_core::types::Contour;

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

/// La rangée des contours : une forme, son mot dessous. Quatre formes et le halo.
const CONTOURS: f32 = 68.0;
const PAR_RANGEE_DE_CONTOURS: f32 = 5.0;

/// **Ce que le tiroir montre** pour ce choix : combien de rangées de couleurs, et les contours s'il y a un texte. Vide : rien à ouvrir.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Tiroir {
    couleurs: u8,
    contours: bool,
}

pub(super) fn tiroir(store: &Store, ui: &UiState, typo: &Typography) -> Tiroir {
    let Some(neuve) = ui.neuve.as_ref().filter(|n| n.choisi) else {
        return Tiroir::default();
    };
    let colore = !store.couleurs_choisies().is_empty();
    let couleurs = match neuve.etroite {
        _ if !colore => 0,
        true => 2,
        false => u8::from(!les_teintes_tiennent(store, ui, typo)),
    };
    Tiroir {
        couleurs,
        contours: !store.textes_choisis().is_empty(),
    }
}

/// Ce que le tiroir ouvert prend au-dessus de la rangée, en points.
pub(super) fn hauteur_du_tiroir(neuve: &super::Neuve) -> f32 {
    if !neuve.couleurs {
        return 0.0;
    }
    let contours = if neuve.tiroir.contours { CONTOURS } else { 0.0 };
    f32::from(neuve.tiroir.couleurs) * CASE_OUVERTE + contours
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

/// **Les gestes de ce choix**, dans l'ordre de la barre d'action. L'origine d'un groupe reste dans la palette : un réglage qu'on
/// change une fois n'a pas sa place parmi des gestes. Deux ont la leur ailleurs : « Entourer » dans la rangée, et « Supprimer »
/// ([`supprimer`]).
fn gestes(store: &Store, ui: &UiState) -> Vec<Dite> {
    let a_part = [
        ActionBarClick::BasculerLOrigine,
        ActionBarClick::Faire(Commande::Grouper),
        ActionBarClick::Delete,
    ];
    let defs = boutons_du_choix(store, ui.origine_du_groupe).into_iter();
    let defs = defs.filter(|d| !a_part.contains(&d.0));
    let recadre = arme(store, ui) == Some(GesteDePhoto::Recadrer);
    defs.map(|(clic, icone, mot, active)| {
        let (icone, mot, active) = match clic {
            ActionBarClick::Faire(Commande::Repondre) => (IconType::Bulle, mot, active),
            RECADRER if recadre => (icone, RECADRAGE[1], true),
            _ => (icone, mot, active),
        };
        Dite {
            icone,
            mot,
            geste: Geste::Choix(clic),
            active,
            eteinte: !active && refuse_par_le_verrou(store, clic),
        }
    })
    .collect()
}

/// Verrouillées, les photos refusent qu'on les tourne et qu'on les recadre : le bouton garde sa place, pâle, et dit pourquoi si on le
/// presse, comme dans l'ancienne barre (fiche 744).
fn refuse_par_le_verrou(store: &Store, clic: ActionBarClick) -> bool {
    match clic {
        ActionBarClick::Faire(c @ (Commande::TournerDUnQuart | Commande::ArmerLaPhoto(_))) => {
            !au_seul_choix(store, c)
        }
        _ => false,
    }
}

/// Celui qui détruit. Il s'offre pour tout ce qui se choisit.
pub(super) fn supprimer() -> Dite {
    Dite {
        icone: IconType::Trash,
        mot: "Supprimer",
        geste: Geste::Choix(ActionBarClick::Delete),
        active: false,
        eteinte: false,
    }
}

/// **Les places du dessus**, étroite : leur colonne, et ce qui s'y montre. Un tiroir ouvert les prend toutes, sauf la première. « Plusieurs »
/// reste tant qu'il est allumé, même quand on a tout retiré : sans lui, rien ne dirait pourquoi un toucher ajoute.
pub(super) fn du_dessus(ui: &UiState) -> Vec<(usize, Dite)> {
    let Some(n) = ui.neuve.as_ref().filter(|n| n.etroite) else {
        return Vec::new();
    };
    let plusieurs = ui.active_tool == ActiveTool::Plusieurs && !ui.au_passe;
    let ferme = !n.couleurs;
    let places = [
        (n.choisi, 0, supprimer()),
        (
            ferme && n.choisi && n.copiable,
            2,
            commande(IconType::Copier, "Copier", Commande::Copier),
        ),
        (
            ferme && n.refaire,
            3,
            commande(IconType::Retablir, "Rétablir", Commande::Retablir),
        ),
        (
            ferme && (n.choisi || plusieurs),
            4,
            outil_plusieurs(plusieurs),
        ),
    ];
    let la = places.into_iter().filter(|p| p.0);
    la.map(|(_, place, dite)| (place, dite)).collect()
}

fn commande(icone: IconType, mot: &'static str, commande: Commande) -> Dite {
    Dite {
        icone,
        mot,
        geste: Geste::Commande(commande),
        active: false,
        eteinte: false,
    }
}

fn outil_plusieurs(active: bool) -> Dite {
    Dite {
        icone: ActiveTool::Plusieurs.icone(),
        mot: ActiveTool::Plusieurs.nom(),
        geste: Geste::Barre(UiAction::SelectTool(ActiveTool::Plusieurs)),
        active,
        eteinte: false,
    }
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

/// **Étroite : au plus trois gestes**, entre « Annuler » et « Entourer ». Ce qui n'y tient pas reste au menu de l'appui long.
pub(super) fn etroits(store: &Store, ui: &UiState) -> Vec<Dite> {
    let mut dites = gestes(store, ui);
    let tiroir = ui.neuve.as_ref().map(|n| n.tiroir);
    if tiroir.is_some_and(|t| t != Tiroir::default()) {
        dites.insert(dites.len().min(2), couleur(ui));
    } else {
        recadrer_au_milieu(&mut dites);
    }
    dites.truncate(3);
    dites
}

/// **Des photos : « Recadrer » au milieu, « Tourner » à sa droite**, une ou plusieurs (fiche 741). Une seule se recadre plus
/// souvent qu'elle ne se verrouille : le verrou lui laisse sa place et garde le menu, sauf déjà fermé, où c'est lui qui sert.
fn recadrer_au_milieu(dites: &mut Vec<Dite>) {
    let ou = |voulu| dites.iter().position(|d| d.geste == Geste::Choix(voulu));
    let (Some(verrou), Some(recadrer)) = (ou(ActionBarClick::ToggleLock), ou(RECADRER)) else {
        return;
    };
    let recadrer = dites.remove(recadrer);
    let ferme = std::mem::take(&mut dites[verrou].active);
    if ferme {
        // Le mot dit ce que le toucher fera.
        dites[verrou].mot = "Déverrouiller";
    }
    if verrou == 0 {
        dites.insert(1, recadrer);
    } else if !ferme {
        dites[verrou] = recadrer;
    }
}

/// Un geste de la ligne large : son icône, son mot, l'air autour.
fn largeur(typo: &Typography, s: f32, d: &Dite) -> f32 {
    (2.0 * AIR + ICONE + ENTRE) * s + typo.measure_text(d.mot, CORPS * s, Face::Regular).0
}

/// Ce que prennent à droite de la ligne les huit teintes, celle d'origine et la roue ; et, pour un texte, la case des contours.
fn largeur_des_teintes(store: &Store, s: f32) -> f32 {
    let contours = usize::from(!store.textes_choisis().is_empty());
    (DOMAIN_PALETTE.len() + 2 + contours) as f32 * TEINTE * s
}

/// Les gestes et les teintes tiennent-ils sur la ligne large ?
fn les_teintes_tiennent(store: &Store, ui: &UiState, typo: &Typography) -> bool {
    let s = ui.scale();
    let gestes = gestes(store, ui);
    let des_gestes = gestes.iter().map(|d| largeur(typo, s, d)).sum::<f32>() + CASE * s;
    let prises = AVANT_LES_TEINTES * s + largeur_des_teintes(store, s);
    des_gestes + prises <= (LARGE.0 - 2.0 * MARGE) * s
}

/// **La ligne large**, dans cette boîte : « Supprimer » d'abord, toujours de la même largeur, au-dessus d'« Annuler » ; les autres
/// gestes, puis les teintes à droite. Si tout ne tient pas, les teintes passent derrière « Couleur », et la ligne garde ce qui tient.
pub(super) fn larges(
    store: &Store,
    ui: &UiState,
    typo: &Typography,
    (x, y, l, h): Boite,
) -> Vec<Case> {
    let s = ui.scale();
    let mut dites = gestes(store, ui);
    let large = |d: &Dite| largeur(typo, s, d);
    let somme = |d: &[Dite]| d.iter().map(large).sum::<f32>();
    let colore = !store.couleurs_choisies().is_empty();
    let en_ligne = colore && les_teintes_tiennent(store, ui, typo);
    if colore && !en_ligne {
        dites.push(couleur(ui));
    }
    while dites.len() > 1 && somme(&dites) > l - CASE * s {
        dites.remove(dites.len() - 2);
    }
    let mut cases = vec![Case::dite(supprimer(), (x, y, CASE * s, h), Forme::Ligne)];
    let mut ici = x + CASE * s;
    cases.extend(dites.into_iter().map(|d| {
        let w = large(&d);
        ici += w;
        Case::dite(d, (ici - w, y, w, h), Forme::Ligne)
    }));
    if en_ligne {
        let premiere = (x + l - largeur_des_teintes(store, s), y, TEINTE * s, h);
        cases.extend(les_teintes(store, premiere, usize::MAX));
        if !store.textes_choisis().is_empty() {
            let boite = (x + l - TEINTE * s, y, TEINTE * s, h);
            cases.push(les_contours_fermes(store, ui, boite));
        }
    }
    cases
}

/// La petite case qui ouvre les contours : elle dessine celui du choix.
fn les_contours_fermes(store: &Store, ui: &UiState, boite: Boite) -> Case {
    let dite = Dite {
        mot: "Contour",
        ..couleur(ui)
    };
    Case::dite(dite, boite, Forme::Contours(contours::commun(store)))
}

/// **Les contours, puis le halo** : ce que la barre de couleur de l'ancienne interface offre aussi, dans le même ordre. Toucher celui
/// qui est allumé le rend au réglage.
fn les_contours(store: &Store, (x, y, w, h): Boite) -> Vec<Case> {
    let offerts = contours::choix(store).into_iter().enumerate();
    let case = |(i, (voulu, allume)): (usize, (Entourage, bool))| {
        let mot = match voulu {
            Entourage::Contour(Contour::Rond) | Entourage::Libre => "Rond",
            Entourage::Contour(Contour::Carre) => "Carré",
            Entourage::Contour(Contour::Pointille) => "Pointillé",
            Entourage::Contour(Contour::Nu) => "Nu",
            Entourage::Halo(_) => "Halo",
        };
        let dite = Dite {
            icone: IconType::Couleur,
            mot,
            geste: Geste::Commande(Commande::Entourer(contours::au_toucher(voulu, allume))),
            active: allume,
            eteinte: false,
        };
        Case::dite(dite, (x + i as f32 * w, y, w, h), Forme::Contour(voulu))
    };
    offerts.map(case).collect()
}

/// **Le tiroir ouvert**, dans cette boîte : les couleurs en grandes cases, puis les contours.
pub(super) fn ouvert(store: &Store, ui: &UiState, (x, y, l, _): Boite) -> Vec<Case> {
    let (s, tiroir) = (ui.scale(), ui.neuve.as_ref().map(|n| n.tiroir));
    let Tiroir { couleurs, contours } = tiroir.unwrap_or_default();
    let mut cases = Vec::new();
    if couleurs > 0 {
        cases = ouvertes(store, ui, (x, y, l, 0.0));
    }
    if contours {
        let y = y + f32::from(couleurs) * CASE_OUVERTE * s;
        let boite = (x, y, l / PAR_RANGEE_DE_CONTOURS, CONTOURS * s);
        cases.extend(les_contours(store, boite));
    }
    cases
}

fn ouvertes(store: &Store, ui: &UiState, (x, y, l, _): Boite) -> Vec<Case> {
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
