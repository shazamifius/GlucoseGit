//! **Ce qu'un nœud a poussé revient quand il s'en va** (POUSSEES-1).
//!
//! Écrire dans un texte écarte ses voisins, et sa membrane grandit ([`super::pousser`]). Pendant la
//! saisie, effacer les fait revenir : leurs places d'avant sont connues. Ce module les retient
//! **après** la saisie, dans une table de liens qui ne se lit que contre le document :
//!
//! * un [`Lien`] dit qui a poussé qui, d'où, jusqu'où ;
//! * il ne vaut que si le poussé est encore exactement là où la poussée l'a mis : une main, une IA, un
//!   autre appareil qui le déplace le rompt, sans que personne ait à le noter ;
//! * il est **éteint** quand le pousseur n'est plus à la boîte d'où il poussait.
//!
//! Rien n'y dit « éteint » : le document le dit. `Ctrl+Z` rend donc un lien avec la place.
//!
//! La table n'est ni dans le document, ni dans le journal : elle se tire des gestes, un à un
//! ([`suivre`]), les siens comme ceux des autres. Vide, rien ne revient — comme avant elle.

use super::journal::UNDO_DEPTH;
use super::pousser::Deplace;
use crate::geometry::Rect;
use crate::monde::{meme_boite, meme_place};
use std::collections::{BTreeSet, HashMap};

mod hauteurs;
mod lire;
mod passe;
mod raccourcir;
mod regles;
mod rendre;
mod suivre;
mod vue;

/// **Une poussée** : `avant` et `apres` sont les boîtes du poussé, `pousseur` et sa boîte de quoi
/// savoir s'il pousse encore.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lien {
    pousseur: String,
    /// La boîte du pousseur avant qu'il ne grandisse, et celle d'où il pousse.
    pousseur_avant: Rect,
    pousseur_apres: Rect,
    avant: Rect,
    apres: Rect,
    /// La membrane du poussé : rangé ailleurs depuis, même sans bouger, il n'est plus à rendre.
    membrane: Option<String>,
    /// Le rang du geste, dans l'ordre où la table les a suivis.
    moment: u64,
    /// Le geste où il a quitté `avant` : une saisie pousse ligne après ligne, et n'en garde qu'un lien.
    depuis: u64,
    /// Un lien plus neuf dit la même poussée : celui-ci ne sert plus qu'à `Ctrl+Z`.
    remplace: Option<u64>,
}

/// Un nœud arrivé là sans qu'on l'y pousse : quand, et où. Déplacé depuis, la pose ne vaut plus.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    moment: u64,
    place: Rect,
    /// Le retour l'y a remis, et non une main : il tient sa place, il n'en suit pas un autre.
    rendu: bool,
}

/// Les poussées d'un tableau.
#[derive(Debug, Clone, Default)]
struct Tableau {
    /// Les liens de chaque poussé, du plus ancien au plus neuf.
    liens: HashMap<String, Vec<Lien>>,
    /// Qui chaque pousseur a poussé.
    pousses: HashMap<String, BTreeSet<String>>,
    poses: HashMap<String, Pose>,
    /// Les hauteurs de chaque texte, de la plus ancienne à la plus neuve.
    hauteurs: HashMap<String, Vec<hauteurs::Hauteur>>,
}

/// **La table des poussées** de tout le document.
#[derive(Debug, Clone, Default)]
pub struct Poussees {
    tableaux: HashMap<String, Tableau>,
    /// Combien de gestes elle a suivis.
    moment: u64,
    /// Le geste en cours ne rend rien : une IA qui ne voit pas tout ne déplace pas ce qu'elle ne voit pas.
    sans_retour: bool,
    /// Ce qui est revenu depuis la dernière image : `(tableau, qui a bougé)`.
    revenus: Vec<(String, Vec<Deplace>)>,
}

impl Tableau {
    /// Le lien le plus neuf qui a mis `id` dans cette boîte, parmi ceux d'avant `avant`.
    fn lien(&self, id: &str, ici: (Rect, Option<&str>), avant: u64) -> Option<&Lien> {
        (self.liens.get(id)?.iter().rev()).find(|l| {
            l.moment < avant && l.membrane.as_deref() == ici.1 && meme_boite(l.apres, ici.0)
        })
    }

    /// **D'où vient ce nœud**, de lien en lien : la place où il reviendrait. `None` si le dessus de
    /// sa pile pousse encore, ou s'il n'a pas été poussé jusqu'ici. Rend aussi le moment où il l'a quittée.
    fn origine(
        &self,
        id: &str,
        ici: (Rect, Option<&str>),
        pousse_encore: impl Fn(&Lien) -> bool,
    ) -> Option<(Rect, u64)> {
        let mut origine = None;
        let mut lien = self.lien(id, ici, u64::MAX);
        while let Some(l) = lien.filter(|l| !pousse_encore(l)) {
            origine = Some((l.avant, l.depuis));
            lien = self.lien(id, (l.avant, ici.1), l.moment);
        }
        origine
    }

    /// Range un lien neuf. Ceux de `remplaces` disaient la même poussée ; ceux que plus aucun
    /// `Ctrl+Z` ne peut atteindre s'oublient.
    fn lier(&mut self, id: &str, lien: Lien, remplaces: impl Fn(&Lien) -> bool) {
        let (pousseur, moment) = (lien.pousseur.clone(), lien.moment);
        let liens = self.liens.entry(id.to_string()).or_default();
        for l in liens.iter_mut().filter(|l| l.remplace.is_none()) {
            if remplaces(l) {
                l.remplace = Some(moment);
            }
        }
        liens.retain(|l| l.remplace.is_none_or(|r| r + UNDO_DEPTH as u64 >= moment));
        liens.push(lien);
        self.pousses
            .entry(pousseur)
            .or_default()
            .insert(id.to_string());
    }

    /// Le dernier geste qui l'a mis là où il est : sa main, ou une poussée.
    fn arrive(&self, n: &vue::Noeud<'_>) -> Option<u64> {
        let pousse = self.lien(n.id, (n.boite, n.membrane), u64::MAX);
        self.pose(n.id, n.boite).max(pousse.map(|l| l.moment))
    }

    /// Le moment où sa main l'a posé là, ou le retour, s'il y est encore.
    fn pose(&self, id: &str, ici: Rect) -> Option<u64> {
        let p = self.poses.get(id)?;
        meme_place(p.place, ici).then_some(p.moment)
    }

    /// Le retour l'a remis à sa place : ce n'est pas une main.
    fn rendu(&self, id: &str) -> bool {
        self.poses.get(id).is_some_and(|p| p.rendu)
    }
}

impl Poussees {
    /// Rien à rendre : aucun nœud n'a été poussé.
    fn vide(&self) -> bool {
        self.tableaux.values().all(|t| t.liens.is_empty())
    }

    /// Le geste en cours ne fera rien revenir.
    pub(super) fn se_taire(&mut self) {
        self.sans_retour = true;
    }
}

#[cfg(test)]
mod tests;
