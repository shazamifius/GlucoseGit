//! **Ce que « Restaurer cet état » retirerait aux autres** (🐞 420, fiche 618), une IA comprise, même quand on est seul (🐞 516) : une ligne
//! rouge le dit sous le bouton avant le clic, et le bouton d'à côté propose de ne rendre qu'un bloc.

use super::{TempsUi, WidgetRect};
use crate::dock::paint::Brush;
use crate::dock::TabId;
use crate::typography::{Face, Typography};
use crate::ui::mise_en_lignes;
use glucose_core::persist::histoire::{Perdus, Qui};
use tiny_skia::PixmapMut;

/// Le corps de la phrase, et le pas d'une de ses lignes.
pub(super) const CORPS: f32 = 9.5;
const PAS: f32 = 13.0;
/// Ce qui la sépare des boutons, et ce que prend le bouton qui la suit, son écart compris.
const ECART: f32 = 6.0;
const BLOC: f32 = 30.0;
/// Le vide de chaque côté du panneau.
const MARGE: f32 = 14.0;
/// Au-delà, un nom se coupe : la phrase reste courte.
const NOM: usize = 24;

const JE_REGARDE: &str = "Je regarde ce qui partirait…";
const PAS_LU: &str = "Je n'ai pas pu lire ce que les autres y perdraient.";
const CLIQUE_LE: &str = "Pour un seul bloc, clique-le.";

/// **Le bloc à rendre seul** : celui qu'on a choisi, ou le seul qui a disparu depuis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlocSeul {
    pub id: String,
    pub libelle: String,
}

/// **Ce qu'on sait de la perte.** Ne pas avoir pu lire n'est pas « personne » : l'écran le dit.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Reponse {
    #[default]
    Lit,
    /// Ce que les autres perdraient, et combien de gestes de l'histoire on a relus pour le dire.
    Sait(Perdus, usize),
    Illisible,
}

/// La réponse, pour l'état regardé.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PerteVue {
    /// L'état, et le nombre de gestes du document quand on l'a demandée.
    pub pour: (usize, usize),
    pub reponse: Reponse,
    /// La phrase, coupée à la largeur du panneau. Vide : personne n'y perd, et l'écran est celui de toujours.
    pub lignes: Vec<String>,
    pub bloc: Option<BlocSeul>,
    /// D'autres lisent ce document : le clic vaudrait pour eux aussi.
    pub partage: bool,
}

impl PerteVue {
    /// On lit encore ce qui partirait de l'état `pour`.
    pub fn a_lire(pour: (usize, usize), typo: &Typography) -> Self {
        Self {
            pour,
            lignes: couper(JE_REGARDE, typo),
            ..Self::default()
        }
    }

    /// Personne d'autre n'est là : rien à lire, rien à dire.
    pub fn sans_personne(pour: (usize, usize)) -> Self {
        Self {
            pour,
            reponse: Reponse::Sait(Perdus::default(), 0),
            ..Self::default()
        }
    }

    /// On n'a pas pu lire ce qui partirait.
    pub fn illisible(pour: (usize, usize), partage: bool, typo: &Typography) -> Self {
        Self {
            pour,
            reponse: Reponse::Illisible,
            lignes: couper(PAS_LU, typo),
            bloc: None,
            partage,
        }
    }

    /// Voici ce qui partirait, lu sur `sur` gestes, chez tous dans un canevas partagé, et le bloc qu'on peut rendre seul.
    pub fn lue(
        pour: (usize, usize),
        (perdus, sur, partage): (Perdus, usize, bool),
        bloc: Option<BlocSeul>,
        typo: &Typography,
    ) -> Self {
        if perdus.aucun() {
            return Self {
                reponse: Reponse::Sait(perdus, sur),
                ..Self::sans_personne(pour)
            };
        }
        let chez_tous = if partage { ", chez tous" } else { "" };
        let mut lignes = couper(&format!("{}{chez_tous}", en_mots(&perdus)), typo);
        if bloc.is_none() {
            lignes.extend(couper(CLIQUE_LE, typo));
        }
        Self {
            pour,
            reponse: Reponse::Sait(perdus, sur),
            lignes,
            bloc,
            partage,
        }
    }
}

fn couper(phrase: &str, typo: &Typography) -> Vec<String> {
    let largeur = TabId::Temps.default_width() - 2.0 * MARGE;
    mise_en_lignes::lignes(typo, phrase, (CORPS, Face::Regular), largeur)
}

/// Où elle se pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LigneDeLaPerte {
    pub phrase: WidgetRect,
    pub bloc: Option<WidgetRect>,
}

impl TempsUi {
    /// Ce qu'il y a à dire de tout le document ; rien quand la réglette est à un nœud, ou au présent.
    fn a_dire(&self) -> Option<&PerteVue> {
        self.perte
            .as_ref()
            .filter(|p| self.regarde.is_some() && !self.restaure_un_noeud() && !p.lignes.is_empty())
    }

    /// Le clic retirerait à ceux qui lisent ce document ce qu'ils ont fait, ou l'on n'a pas pu le savoir. Seul, avec une IA, il ne
    /// vaut que pour soi (516).
    pub(super) fn retire_aux_autres(&self) -> bool {
        (self.a_dire()).is_some_and(|p| p.partage && p.reponse != Reponse::Lit)
    }

    /// On ne sait pas encore ce que le clic retirerait : il attend.
    pub(super) fn lit_encore(&self) -> bool {
        self.a_dire().is_some_and(|p| p.reponse == Reponse::Lit)
    }

    /// **Ce que l'écran annonce de l'état `k`**, et sur combien de gestes il l'a lu : rien, s'il en montre un autre, ou le
    /// restaurer d'un seul nœud.
    pub fn annonce(&self, k: usize) -> Option<(&Perdus, usize)> {
        let montre = self.regarde == Some(k) && !self.restaure_un_noeud();
        let p = self.perte.as_ref().filter(|p| montre && p.pour.0 == k)?;
        match &p.reponse {
            Reponse::Sait(perdus, sur) => Some((perdus, *sur)),
            _ => None,
        }
    }

    /// Ce que la ligne ajoute à la hauteur du panneau.
    pub(super) fn hauteur_de_la_perte(&self) -> f32 {
        let bloc = |p: &PerteVue| if p.bloc.is_some() { BLOC } else { 0.0 };
        self.a_dire()
            .map_or(0.0, |p| p.lignes.len() as f32 * PAS + bloc(p))
    }
}

/// Où elle se pose, sous des boutons qui finissent à `y`.
pub(super) fn ligne(
    ui: &TempsUi,
    (x, y, largeur): (f32, f32, f32),
    s: f32,
) -> Option<LigneDeLaPerte> {
    let p = ui.a_dire()?;
    let phrase = WidgetRect::new(x, y + ECART * s, largeur, p.lignes.len() as f32 * PAS * s);
    let sous = phrase.y + phrase.h + (BLOC - 24.0) / 2.0 * s;
    Some(LigneDeLaPerte {
        phrase,
        bloc: (p.bloc.is_some()).then(|| WidgetRect::new(x, sous, largeur, 24.0 * s)),
    })
}

pub(super) fn peindre(pixmap: &mut PixmapMut, brush: &Brush, l: LigneDeLaPerte, ui: &TempsUi) {
    let Some(p) = ui.a_dire() else {
        return;
    };
    let couleur = match p.reponse {
        Reponse::Lit => brush.theme.text_secondary,
        _ => brush.theme.danger,
    };
    for (i, texte) in p.lignes.iter().enumerate() {
        let at = (l.phrase.x, l.phrase.y + i as f32 * brush.px(PAS));
        brush.text(pixmap, texte, at, CORPS, couleur, Face::Regular);
    }
    if let (Some(r), Some(bloc)) = (l.bloc, &p.bloc) {
        brush.fill(pixmap, r, brush.px(3.0), brush.theme.temps.ambre);
        let encre = brush.theme.bg_panel;
        brush.text_centered(pixmap, r, &bloc.libelle, 11.0, encre, Face::Bold);
    }
}

/// « de Bob », « d'Alice ».
fn de(nom: &str) -> String {
    let voyelle = nom
        .chars()
        .next()
        .is_some_and(|c| "aeiouyàâäéèêëîïôöùûü".contains(c.to_lowercase().next().unwrap_or(c)));
    match voyelle {
        true => format!("d'{nom}"),
        false => format!("de {nom}"),
    }
}

fn nom_court(nom: &str) -> String {
    match nom.chars().count() > NOM {
        true => nom.chars().take(NOM - 1).chain(['…']).collect(),
        false => nom.to_string(),
    }
}

/// « de Bob et de Nina », « de Bob, de Nina et de 3 autres ».
fn de_qui(noms: &[String]) -> String {
    match noms {
        [un] => de(un),
        [un, deux] => format!("{} et {}", de(un), de(deux)),
        [un, deux, autres @ ..] => {
            let combien = match autres.len() {
                1 => "d'un autre".to_string(),
                n => format!("de {n} autres"),
            };
            format!("{}, {} et {combien}", de(un), de(deux))
        }
        [] => String::new(),
    }
}

/// **La phrase** : « Retire aussi 12 gestes de Bob et de Nina, et 4 de l'IA claude-code ». Chaque compte est à
/// ceux qui le suivent : rien ne dit de qui est une IA.
pub(super) fn en_mots(p: &Perdus) -> String {
    let (mut noms, mut ias, mut inconnus) = (Vec::new(), Vec::new(), 0);
    let (mut des_personnes, mut des_ias) = (0, 0);
    let mut rangs: Vec<_> = p.gestes.iter().collect();
    // Qui y perd le plus se nomme d'abord.
    rangs.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for (qui, n) in rangs {
        match qui {
            Qui::Personne(nom) => {
                noms.push(nom_court(nom));
                des_personnes += n;
            }
            Qui::Ia(nom) => {
                ias.push(nom_court(nom));
                des_ias += n;
            }
            Qui::Inconnu => inconnus += n,
        }
    }
    let des_ias_de = match ias.as_slice() {
        [une] => format!("de l'IA {une}"),
        plusieurs => format!("de {} IA", plusieurs.len()),
    };
    let parts = [
        (des_personnes, de_qui(&noms)),
        (des_ias, des_ias_de),
        (inconnus, "dont l'auteur n'est pas connu".to_string()),
    ];
    let mut dites: Vec<String> = Vec::new();
    for (n, qui) in parts.iter().filter(|(n, _)| *n > 0) {
        dites.push(match (dites.is_empty(), n) {
            (true, 1) => format!("1 geste {qui}"),
            (true, n) => format!("{n} gestes {qui}"),
            (false, n) => format!("{n} {qui}"),
        });
    }
    let derniere = dites.pop().unwrap_or_default();
    let liste = match dites.is_empty() {
        true => derniere,
        false => format!("{}, et {derniere}", dites.join(", ")),
    };
    format!("Retire aussi {liste}")
}

#[cfg(test)]
#[path = "perte_tests.rs"]
mod tests;
