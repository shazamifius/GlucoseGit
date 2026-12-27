//! **Ce que ma suppression a emporté se voit un instant dans mon histoire** (🐞 399). Je supprime un onglet où un autre écrit, je
//! ferme Glucose, je le rends par la Time Machine : aucun moment de mon fichier ne portait ses derniers mots, arrivés après.
//!
//! La lettre qui les apporte repose donc ce que j'avais retiré, avec eux, et un geste à moi le retire aussitôt : l'écran ne bouge
//! pas, rien ne part. Un pas en arrière, l'onglet est là, complet. Aucun geste déjà écrit ne change.

use super::{y_est, Emporte, Emportes};
use crate::store::journal::partage::GestePartage;
use crate::store::journal::{Main, Transaction};
use crate::types::Project;

/// Ce qui se repose sous la lettre d'un autre, puis se retire de ma main.
pub(in crate::store) struct UnInstant {
    pub(in crate::store) repose: Transaction,
    pub(in crate::store) retire: Transaction,
    pub(in crate::store) main: Main,
}

impl Emporte {
    /// Un autre a tout remis : ses mots s'y voient déjà.
    fn tout_est_la(&self, projet: &Project) -> bool {
        let tableau = |id: &str| projet.boards.iter().find(|b| b.id == id);
        self.tableaux.iter().all(|t| tableau(t).is_some())
            && (self.noeuds.iter()).all(|(t, id)| tableau(t).is_some_and(|b| y_est(b, id)))
    }

    /// Le repose tel qu'il serait chez tous, sur ce qu'on voit.
    fn reposer(&self, projet: &mut Project) -> Transaction {
        let mut repose = self.defait.appliquer_sans_balai(projet).realisee;
        let ecart = Transaction {
            edits: self.ecart(projet),
        };
        let ecart = ecart.a_partager(projet).appliquer_sans_balai(projet);
        repose.edits.extend(ecart.realisee.edits);
        repose
    }
}

impl Emportes {
    /// **Au retour, ce que mes lettres d'avant avaient retiré** : Glucose fermé, plus rien ne le savait ici.
    pub(in crate::store) fn de_mes_lettres<'a>(
        lettres: impl Iterator<Item = (&'a Main, &'a GestePartage)>,
    ) -> Self {
        let mut tous = Self::default();
        for (main, geste) in lettres {
            tous.partir("", main, geste);
        }
        tous
    }

    /// Une lettre écrite pendant mon absence, où qu'elle soit dans la salle : son auteur ne savait rien de mes retraits.
    pub(in crate::store) fn recevoir(&mut self, geste: &GestePartage) {
        for e in self.0.iter_mut().filter(|e| e.repose.is_none()) {
            e.recevoir(geste);
        }
    }

    /// Ce geste touche-t-il quelque chose que j'ai retiré ?
    pub(in crate::store) fn touche(&self, geste: &GestePartage) -> bool {
        (self.0.iter())
            .filter(|e| e.repose.is_none())
            .any(|e| !e.sa_part(geste).editions.is_empty())
    }

    /// **Un instant pour chaque chose retirée où un autre vient d'écrire.** Le document finit tel qu'il était.
    pub(in crate::store) fn au_passe(&mut self, projet: &mut Project) -> Option<UnInstant> {
        let ramenes = projet.ramenes.clone();
        let (mut repose, mut main) = (Transaction::default(), None);
        // Le dernier retrait d'abord, comme on se reprendrait.
        for e in self.0.iter_mut().rev().filter(|e| e.repose.is_none()) {
            if std::mem::take(&mut e.a_montrer) && !e.tout_est_la(projet) {
                repose.edits.extend(e.reposer(projet).edits);
                main = Some(e.main.clone());
            }
        }
        let retire = repose.clone().inverse();
        let repris = retire.apply(projet);
        debug_assert!(repris, "ce qu'on vient de reposer se retire");
        projet.ramenes = ramenes;
        let main = main.filter(|_| !repose.is_empty())?;
        Some(UnInstant {
            repose,
            retire,
            main,
        })
    }
}
