//! **Ce que la salle a apporté n'est pas à moi** (🐞 582, fiche 729). Un geste d'un autre entre dans mon fichier, et Glucose est tué
//! avant d'avoir noté qu'il l'avait. Au retour, le passé commun est plus vieux que mon document : ce que j'ai reçu passait pour écrit
//! de ma main, et se posait à côté sous mon nom.
//!
//! **Les lettres le disent, sans demander qui a écrit** : une valeur d'ici qu'une lettre d'après ce passé portait déjà, la salle l'a eue.
//! Le passé commun la prend, champ par champ, et ce qui la suit dans la salle l'emporte. Seul ce que ma main a changé depuis reste à
//! moi. Les déplacements ne se lisent pas : une place ne perd aucun mot.

use crate::store::journal::fusion_projet::vide;
use crate::store::journal::par_propriete::ParPropriete;
use crate::store::journal::partage::{EditionPartagee, GestePartage, Nomme};
use crate::store::journal::{Edit, Slot};
use crate::store::participation::mes_mots::{mots, mots_de_la_case, sont_neufs};
use crate::types::{
    Annotation, Board, BoardImage, CanvasFolder, Project, Storyboard, StoryboardPanel,
};
use std::collections::{HashMap, HashSet};

/// Ce qu'une lettre dit d'un élément : son tableau, et lui, avant et après.
type Dit<'a, T> = (&'a str, Option<&'a T>, Option<&'a T>);

/// **Tout ce que les lettres disent des éléments d'une sorte**, dans leur ordre.
struct Dits<'a, T>(HashMap<&'a str, Vec<Dit<'a, T>>>);

impl<T> Default for Dits<'_, T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

/// Une sorte d'éléments qu'un tableau porte.
trait Sorte: ParPropriete + Nomme {
    fn liste(b: &Board) -> &Vec<Self>;
    fn liste_mut(b: &mut Board) -> &mut Vec<Self>;
    fn case(e: &Edit) -> Option<(&str, &Slot<Self>)>;
    /// Ses mots, quand il en a.
    fn mots(&self) -> Option<String> {
        None
    }
}

macro_rules! sorte {
    ($t:ty, $liste:ident, $case:ident $(, $mots:expr)?) => {
        impl Sorte for $t {
            fn liste(b: &Board) -> &Vec<Self> {
                &b.$liste
            }
            fn liste_mut(b: &mut Board) -> &mut Vec<Self> {
                &mut b.$liste
            }
            fn case(e: &Edit) -> Option<(&str, &Slot<Self>)> {
                match e {
                    Edit::$case { board, slot } => Some((board, slot)),
                    _ => None,
                }
            }
            $(fn mots(&self) -> Option<String> {
                $mots(self)
            })?
        }
    };
}

sorte!(BoardImage, images, Image);
sorte!(Annotation, annotations, Annotation, mots);
sorte!(CanvasFolder, folders, Folder);
sorte!(StoryboardPanel, panels, Panel, |c| Some(mots_de_la_case(c)));
sorte!(Storyboard, storyboards, Storyboard);

/// **Le passé commun apprend ce que ces lettres ont apporté ici.**
pub(super) fn apprendre_ce_qui_est_venu<'a>(
    ancetre: &mut Project,
    ici: &Project,
    lettres: impl Iterator<Item = &'a GestePartage>,
) {
    let telles = lettres.flat_map(|g| &g.editions).filter_map(|e| match e {
        EditionPartagee::Telle(e) => Some(e),
        EditionPartagee::Deplacement(_) => None,
    });
    let editions: Vec<&Edit> = telles.collect();
    if editions.is_empty() {
        return;
    }
    les_tableaux(ancetre, ici, &editions);
    une_sorte::<BoardImage>(ancetre, ici, &editions);
    une_sorte::<Annotation>(ancetre, ici, &editions);
    une_sorte::<CanvasFolder>(ancetre, ici, &editions);
    une_sorte::<StoryboardPanel>(ancetre, ici, &editions);
    une_sorte::<Storyboard>(ancetre, ici, &editions);
}

/// Un tableau que la salle a posé y entre, encore vide ; un tableau qu'elle a retiré en part, s'il est parti d'ici aussi.
fn les_tableaux(ancetre: &mut Project, ici: &Project, editions: &[&Edit]) {
    for e in editions {
        let Edit::Board { slot } = e else { continue };
        let est_ici = |b: &Board| ici.boards.iter().any(|l| l.id == b.id);
        let connu = |a: &Project, b: &Board| a.boards.iter().any(|x| x.id == b.id);
        match (&slot.before, &slot.after) {
            (_, Some(pose)) if est_ici(pose) && !connu(ancetre, pose) => {
                ancetre.boards.push(vide(pose));
            }
            (Some(retire), None) if !est_ici(retire) => {
                ancetre.boards.retain(|b| b.id != retire.id);
            }
            _ => {}
        }
    }
}

fn une_sorte<T: Sorte>(ancetre: &mut Project, ici: &Project, editions: &[&Edit]) {
    let dits = Dits::<T>::des(editions);
    if dits.0.is_empty() {
        return;
    }
    let d_ici: HashMap<&str, &T> = (ici.boards.iter().flat_map(T::liste))
        .map(|x| (x.nom(), x))
        .collect();
    let mut connus = HashSet::new();
    for b in &mut ancetre.boards {
        T::liste_mut(b).retain_mut(|a| {
            connus.insert(a.nom().to_string());
            match d_ici.get(a.nom()) {
                Some(l) => {
                    dits.apprendre(a, l);
                    true
                }
                None => !dits.retire(a.nom()),
            }
        });
    }
    for b in &mut ancetre.boards {
        let Some(l) = ici.boards.iter().find(|l| l.id == b.id) else {
            continue;
        };
        for (rang, x) in T::liste(l).iter().enumerate() {
            if connus.contains(x.nom()) {
                continue;
            }
            if let Some(ne) = dits.ne_de_la_salle(&b.id, x) {
                // Après son voisin d'ici : l'ordre n'est pas un changement.
                let avant = T::liste(l)[..rang].last().map(Nomme::nom);
                let liste = T::liste_mut(b);
                let place = avant.and_then(|v| liste.iter().position(|a| a.nom() == v));
                liste.insert(place.map_or(0, |p| p + 1), ne);
            }
        }
    }
}

impl<'a, T: Sorte> Dits<'a, T> {
    fn des(editions: &[&'a Edit]) -> Self {
        let mut dits = Self::default();
        for e in editions {
            if let Some((tableau, slot)) = T::case(e) {
                dits.un_de_plus((tableau, slot.before.as_deref(), slot.after.as_deref()));
            } else if let Edit::Board { slot } = e {
                // Un tableau arrive ou part avec tout ce qu'il porte.
                if let Some(b) = &slot.before {
                    (T::liste(b).iter()).for_each(|x| dits.un_de_plus((&b.id, Some(x), None)));
                }
                if let Some(b) = &slot.after {
                    (T::liste(b).iter()).for_each(|x| dits.un_de_plus((&b.id, None, Some(x))));
                }
            }
        }
        dits
    }

    fn un_de_plus(&mut self, dit: Dit<'a, T>) {
        if let Some(x) = dit.2.or(dit.1) {
            self.0.entry(x.nom()).or_default().push(dit);
        }
    }

    fn de(&self, nom: &str) -> &[Dit<'a, T>] {
        self.0.get(nom).map_or(&[], Vec::as_slice)
    }

    fn retire(&self, nom: &str) -> bool {
        self.de(nom).iter().any(|d| d.2.is_none())
    }

    /// **Retiré sans avoir lu ce qu'il disait ici** : ses mots doivent encore le faire revenir (🐞 410).
    fn retire_sans_le_lire(&self, ici: &T) -> bool {
        let dernier = self.de(ici.nom()).last();
        let lu = dernier.and_then(|d| d.1.filter(|_| d.2.is_none()));
        lu.is_some_and(|lu| sont_neufs(&ici.mots(), &lu.mots()))
    }

    /// Chaque champ d'ici qu'une de ces lettres portait déjà, le passé commun le prend.
    fn apprendre(&self, ancetre: &mut T, ici: &T) {
        if ancetre == ici || self.retire_sans_le_lire(ici) {
            return;
        }
        for venu in self.de(ici.nom()).iter().filter_map(|d| d.2) {
            // Mes champs, là où la lettre et moi disons pareil : ce que j'ai changé depuis elle, ôté de ce que je dis.
            let (sans, _) = T::fondre(ancetre, venu, ici);
            *ancetre = T::fondre(ici, &sans, ancetre).0;
        }
    }

    /// Né d'une lettre, sur ce tableau, avec les mots qu'il a encore ici : tel qu'elle l'a posé.
    fn ne_de_la_salle(&self, tableau: &str, ici: &T) -> Option<T> {
        if self.retire_sans_le_lire(ici) {
            return None;
        }
        let poses = self.de(ici.nom()).iter().filter(|d| d.0 == tableau);
        let mut poses = poses.filter_map(|d| d.2);
        let mut ne = (poses.rfind(|x| !sont_neufs(&ici.mots(), &x.mots())))?.clone();
        self.apprendre(&mut ne, ici);
        Some(ne)
    }
}
