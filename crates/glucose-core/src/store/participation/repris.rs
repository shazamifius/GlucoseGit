//! **Un rideau repris reste là tant que ce que j'y ai écrit n'est pas arrivé.** Retiré avant, mes mots ne seraient plus que dans
//! une lettre : Glucose fermé à cet instant, son propriétaire ne les aurait jamais.

use super::Participation;
use crate::store::journal::noms_morts::dans_quel_tableau;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::tableau_sans_ces_noms;
use crate::store::journal::{difference, Edit, Main};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches;
use crate::store::{Envoi, Sortant, Store};
use crate::types::{Annotation, Project};
use std::collections::HashSet;

impl Participation {
    /// **Une lettre sans effet ici** : un rideau que j'ai repris loin de la salle, un mot pour un rideau repris.
    pub(in crate::store) fn dire(&mut self, geste: GestePartage) {
        if geste.editions.is_empty() || !self.ecrivain {
            return;
        }
        let repris = self.morts.apprendre(&geste);
        self.mes_reprises.extend(repris);
        let (id, main) = (self.nouvel_id(), Main::Humain);
        let rien = Some(GestePartage::default());
        self.en_attente
            .push_back((id.clone(), main.clone(), rien, geste.clone()));
        let envoi = Envoi::Geste(geste);
        self.sortants.push(Sortant { id, main, envoi });
    }

    /// Une de mes lettres dit quelque chose dans ce rideau, et n'est pas encore numérotée.
    fn attend_d_arriver(&self, rideau: &str) -> bool {
        let y_dit = |e| dans_quel_tableau(e).and_then(ouvert_dit) == Some(rideau);
        (self.en_attente.iter()).any(|(.., part)| part.editions.iter().any(y_dit))
    }

    /// La reprise de ces rideaux, sans retirer ceux où mes mots attendent encore.
    pub(super) fn tenir(
        &self,
        mut geste: GestePartage,
        repris: &[String],
        projet: &Project,
    ) -> GestePartage {
        let tenus: HashSet<&String> = (repris.iter())
            .filter(|r| self.attend_d_arriver(r))
            .collect();
        if tenus.is_empty() {
            return geste;
        }
        let tenu = |nom: &str| ouvert_dit(nom).is_some_and(|r| tenus.iter().any(|t| *t == r));
        let siennes: HashSet<&str> = (fiches(projet))
            .filter(|c| c.board_id.as_deref().is_some_and(tenu))
            .map(|c| c.id.as_str())
            .collect();
        geste.editions.retain_mut(|e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => {
                slot.after.is_some() || !slot.before.as_ref().is_some_and(|b| tenu(&b.id))
            }
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => {
                if let Some(Annotation::Membrane { curtains, .. }) = slot.before.as_deref_mut() {
                    curtains.retain(|c| !siennes.contains(c.id.as_str()));
                }
                slot.before != slot.after
            }
            _ => true,
        });
        geste
    }
}

impl Store {
    /// Ce qui se fait ici n'est pas de ma main maintenant : aucun rideau montré ne le refuse.
    pub(in crate::store) fn comme_au_retour(&mut self, faire: impl FnOnce(&mut Self)) {
        let revient = |s: &mut Self, oui| {
            if let Some(p) = s.partage.as_mut() {
                p.revient = oui;
            }
        };
        revient(self, true);
        faire(self);
        self.partager_les_gestes();
        revient(self, false);
    }

    /// Les rideaux repris où plus rien de moi n'attend s'en vont, avec leur fiche.
    pub(in crate::store) fn retirer_les_repris(&mut self) {
        let Some(p) = self.partage.as_ref().filter(|_| !self.journal.is_open()) else {
            return;
        };
        let partis: HashSet<String> = (self.project.boards.iter())
            .filter_map(|b| ouvert_dit(&b.id))
            .filter(|r| p.morts.est_mort(r) && !p.attend_d_arriver(r))
            .map(str::to_string)
            .collect();
        if partis.is_empty() {
            return;
        }
        let parti = |nom: &str| ouvert_dit(nom).is_some_and(|r| partis.contains(r));
        let mut apres = self.project.clone();
        apres.boards.retain(|b| !parti(&b.id));
        for b in &mut apres.boards {
            tableau_sans_ces_noms(b, &parti, false);
        }
        let Some(tx) = difference(&self.project, &apres) else {
            return;
        };
        self.project = apres;
        crate::store::undo::oublier_les_retires(self, &tx);
        self.journal.publier_tel(tx, Main::Humain, None);
        self.settle_navigation();
        self.bump_version();
    }
}
