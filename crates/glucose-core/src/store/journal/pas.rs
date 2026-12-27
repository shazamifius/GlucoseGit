//! **Les pas d'un geste** : ce qui se fond en un seul Ctrl+Z.
//!
//! GLISSER-1 : les pas d'un glisser deviennent sa translation totale, dans le geste ouvert.
//!
//! FONDRE-145 (fiche 145) : les gestes courts d'une même saisie — la hauteur d'un texte qui gagne
//! une ligne, ce qu'elle écarte, puis la validation — se fondent en un seul **sur la pile
//! d'annulation**. Un geste resté ouvert toute la saisie aurait refusé les agents des minutes durant
//! (`Refus::GesteEnCours`) : chaque pas se ferme donc, et la pile les fond ensuite, par leur
//! étiquette — aucun délai, aucune constante. Si un autre geste s'intercale (un agent), la saisie en
//! fait deux, dans l'ordre vrai. Chaque pas est publié avec son étiquette : les pairs reçoivent
//! chaque pas, et le fichier les fond lui aussi en un geste (fiche 326,
//! [`Transaction::fondre_le_pas`]).
//!
//! La copie d'une image glissée, puis l'original qui prend sa place, suivent le même chemin (fiche 462).

use super::{Edit, Journal, Main, Transaction};

/// **Ce que des gestes courts ont en commun** : de quelle suite ils sont les pas. Des sortes jamais confondues,
/// même sous le même numéro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etiquette {
    /// Les pas d'une saisie de texte, par son numéro. Le fichier les attend pour n'en écrire qu'un geste : le texte
    /// tapé est gardé à côté.
    Saisie(u64),
    /// **La naissance du nœud où cette saisie écrit** (🐞 250) : poser une note et l'écrire se défont d'un seul
    /// `Ctrl+Z`. Le fichier ne l'attend pas : la saisie gardée à côté s'accroche à un nœud qui existe.
    Naissance(u64),
    /// Une image glissée et l'original qui la remplace, par le numéro de leur rapatriement (fiche 462). Le fichier
    /// n'attend pas : rien d'autre ne garde la copie si Glucose s'arrête avant l'original.
    Depot(u64),
    /// Une machine a posé des nœuds, et sait leur place : deux gestes de suite se défont en deux fois.
    Place(Placeur),
    /// **La salle l'a fait défaire ou refaire ici** : aucune main n'a rien décidé, et l'histoire n'en fait pas l'avis de l'humain.
    DeLaSalle,
}

/// **Qui donne une place, et non un pas** (🐞 380) : cette place ne vaut que pour ce qu'il a lu (`participation/rangements.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeur {
    Ranger,
    /// D'un « Ranger », par un geste neuf.
    Revenir,
    Trier,
    /// « Disposer en colonnes ».
    Colonnes,
    Aligner,
    Distribuer,
    Empiler,
    /// Une IA, qui donne à des nœuds la place qu'elle a calculée (🐞 382).
    Deplacer,
}

impl Placeur {
    /// **La main a-t-elle choisi où vont ses nœuds ?** Alignés, distribués, empilés, ils vont sur la ligne qu'elle a dite : c'est
    /// son avis sur leur place. Un rangement calcule la sienne.
    pub fn suit_la_main(self) -> bool {
        matches!(self, Self::Aligner | Self::Distribuer | Self::Empiler)
    }
}

impl Etiquette {
    /// Le geste qu'elle nomme est-il la suite de celui du sommet ? Une saisie l'est aussi de la naissance de
    /// son nœud, qui garde le sommet : rien n'y revient en arrière.
    pub(in crate::store) fn suit(self, sommet: Option<Self>) -> bool {
        match (self, sommet) {
            (Self::Saisie(n), Some(Self::Naissance(m))) => n == m,
            (Self::Naissance(_) | Self::Place(_), _) => false,
            (ici, sommet) => Some(ici) == sommet,
        }
    }
}

/// Les étiquettes de la pile : celle du geste qui se ferme, celle de son sommet.
#[derive(Debug, Clone, Default)]
pub(super) struct Etiquettes {
    prochaine: Option<Etiquette>,
    sommet: Option<Etiquette>,
}

impl Journal {
    /// Les gestes de la file que la table des poussées n'a pas encore suivis — et si chacun est un pas d'une saisie —, et ce que le geste ouvert a déjà écrit.
    pub(in crate::store) fn a_suivre(&self) -> (Vec<(&[Edit], bool)>, &[Edit]) {
        let gestes = (self.ecrits.iter().skip(self.suivis))
            .map(|e| {
                let saisie = matches!(e.etiquette, Some(Etiquette::Saisie(_)));
                (e.transaction.edits.as_slice(), saisie)
            })
            .collect();
        (gestes, self.en_cours().map_or(&[], |(_, e)| e))
    }

    pub(in crate::store) fn tout_est_suivi(&mut self) {
        self.suivis = self.ecrits.len();
    }

    /// Les `n` derniers gestes de la pile, du plus ancien au plus récent ; moins, si elle en a oublié.
    pub(in crate::store) fn derniers(&self, n: usize) -> &[Transaction] {
        &self.done[self.done.len().saturating_sub(n)..]
    }

    /// Ferme le geste ouvert sous cette étiquette (FONDRE-145) : s'il suit sur la pile un geste de
    /// la même, il s'y fond. Rend `true` s'il publie.
    pub fn end_etiquete(&mut self, etiquette: Etiquette) -> bool {
        self.etiquettes.prochaine = Some(etiquette);
        let publie = self.end();
        self.etiquettes.prochaine = None;
        publie
    }

    /// Empile un geste validé — ou le fond dans le sommet, s'il porte son étiquette.
    pub(super) fn empiler(&mut self, tx: Transaction) {
        let etiquette = self.etiquettes.prochaine.take();
        let meme = etiquette.is_some_and(|e| e.suit(self.etiquettes.sommet));
        // Défaire efface l'étiquette du sommet (`oublier_le_sommet`) : rien de défait n'est refondu.
        if let Some(sommet) = self.done.last_mut().filter(|_| meme) {
            sommet.fondre_le_pas(tx);
            // Une saisie revenue à son point de départ ne laisse rien à défaire.
            if sommet.is_empty() {
                self.done.pop();
                self.etiquettes.sommet = None;
            }
            return;
        }
        self.etiquettes.sommet = etiquette;
        self.done.push(tx);
        if self.done.len() > self.max_depth {
            self.done.remove(0);
            self.oublies += 1;
        }
        self.undone.clear();
    }

    /// L'étiquette suit le geste publié : jusqu'à la pile de la participation sur un canevas
    /// partagé (`Participation::empiler`), jusqu'au fichier partout (fiche 326).
    pub(super) fn etiqueter_le_dernier_ecrit(&mut self) {
        if let Some(ecrit) = self.ecrits.last_mut() {
            ecrit.etiquette = self.etiquettes.prochaine;
        }
    }

    /// **Publie ce que la salle fait défaire ou refaire ici**, sous la main du geste d'origine.
    pub(crate) fn publier_de_la_salle(
        &mut self,
        transaction: Transaction,
        main: Main,
        nom: Option<String>,
    ) {
        if !transaction.is_empty() {
            self.publier_tel(transaction, main, nom);
            if let Some(ecrit) = self.ecrits.last_mut() {
                ecrit.etiquette = Some(Etiquette::DeLaSalle);
            }
        }
    }

    /// Combien de gestes attendent le fichier.
    pub(crate) fn a_ecrire(&self) -> usize {
        self.ecrits.len()
    }

    /// **Ceux d'après le `n`-ième viennent de la salle** : un retour la reprend, et aucune main n'a choisi ce qu'il change ici.
    pub(crate) fn sont_de_la_salle(&mut self, n: usize) {
        for ecrit in self.ecrits.iter_mut().skip(n) {
            ecrit.etiquette = Some(Etiquette::DeLaSalle);
        }
    }

    /// **Nomme le geste qui vient de se faire** : la pile et l'écrit, s'il n'est pas encore lu.
    pub fn etiqueter_le_dernier_geste(&mut self, etiquette: Etiquette) {
        self.etiquettes.sommet = (!self.done.is_empty()).then_some(etiquette);
        if let Some(ecrit) = self.ecrits.last_mut() {
            ecrit.etiquette = Some(etiquette);
        }
    }

    /// Combien de gestes sont sortis d'ici depuis le début, et ceux d'après le `n`-ième s'ils y sont encore.
    #[cfg(test)]
    pub(crate) fn ecrits_depuis(&self, n: usize) -> (usize, Option<Vec<Transaction>>) {
        let reste = n.checked_sub(self.pris).and_then(|k| self.ecrits.get(k..));
        let gestes = reste.map(|r| r.iter().map(|e| e.transaction.clone()).collect());
        (self.pris + self.ecrits.len(), gestes)
    }

    /// La pile a bougé sans geste (défaire, refaire) : son sommet n'a plus d'étiquette.
    pub(super) fn oublier_le_sommet(&mut self) {
        self.etiquettes.sommet = None;
    }

    /// **Remplace ces éditions du geste ouvert** par une seule, ou par rien (GLISSER-1) : les pas
    /// d'un glisser deviennent sa translation totale. Rend `false` hors geste, ou si les rangs
    /// sortent du geste — rien n'est alors touché.
    pub(crate) fn remplacer_dans_le_geste(
        &mut self,
        rangs: std::ops::Range<usize>,
        par: Option<Edit>,
    ) -> bool {
        let Some(tx) = self.open.as_mut() else {
            return false;
        };
        if rangs.start > rangs.end || rangs.end > tx.edits.len() {
            return false;
        }
        tx.edits.splice(rangs, par);
        true
    }
}

#[cfg(test)]
#[path = "pas_tests.rs"]
mod tests;

impl Transaction {
    /// **Fond un pas de plus d'une même saisie** dans ce geste (FONDRE-145) : la pile
    /// d'annulation, et le fichier depuis la fiche 326.
    pub fn fondre_le_pas(&mut self, pas: Transaction) {
        self.edits.extend(pas.edits);
        self.fondre_les_pas();
    }
}
