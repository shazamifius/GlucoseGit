//! **Reprendre un rideau ouvert se demande, et se fait quand la salle l'a reçu.** D'ici là il est toujours ouvert, et ne se lit
//! plus que : rien de secret ne s'écrit sous un nom que les autres voient.
//!
//! ```text
//! ouvert ── « Reprendre » ──▶ demandé ── la salle numérote la lettre ──▶ fermé
//!    ▲                          │
//!    └──── un second appui ─────┘   tant que la lettre n'est pas partie
//! ```
//!
//! **Un seul chemin, relié ou non.** La demande est une lettre qui retire le rideau de chez les autres, et ne fait rien ici.
//! Son retour ferme le rideau, comme le ferait celle d'un autre de mes appareils. Perdue, ou Glucose fermé avant : la demande
//! est sur le disque de cet appareil, et repart. Reçue, et son retour perdu : la salle n'a plus le rideau, et le retour le
//! ferme (`revenir/rideaux`). Il n'est donc jamais fermé ici et ouvert là-bas.

use super::journal::{difference, Main};
use super::noms_de_tableaux::{
    au_present, ferme_de, noms_sous, ouvert_dit, ouvert_par, renommer_partout, rideaux_dits,
};
use super::rideau_ouvert::{Ouverture, Retenue};
use super::Store;

impl Store {
    /// **Le bureau dit si l'on est relié à la salle.** Tant qu'il ne l'a pas dit, on ne l'est pas : aucun rideau ne s'ouvre.
    pub fn relier_a_la_salle(&mut self, relie: bool) {
        if let Some(p) = self.partage.as_mut() {
            p.relie = relie;
        }
        self.demander_les_reprises();
    }

    /// Le nom que mon rideau porte aujourd'hui, si ce n'est plus celui-ci.
    pub fn nom_d_aujourd_hui(&self, tableau: &str) -> Option<String> {
        au_present(&self.project, tableau, &self.appareil)
    }

    /// Ce rideau, ou celui d'où l'on ouvre ce tableau, attend d'être repris : il ne se lit plus que.
    pub fn reprise_demandee(&self, tableau: &str) -> bool {
        ouvert_dit(tableau).is_some_and(|r| self.reprises.contains(r))
    }

    /// **Demande la reprise de mon rideau ouvert, ou la retire** si elle n'est pas partie. Rend `true` si elle est demandée
    /// désormais.
    pub fn reprendre_mon_rideau(&mut self, tableau: &str) -> bool {
        if self.lecteur() || self.journal.is_open() {
            return false;
        }
        if self.retirer_la_demande(tableau) {
            return false;
        }
        self.partager_les_gestes();
        let demandee = self.demander_la_reprise(tableau);
        self.derniere_demande = demandee.then(|| (tableau.to_string(), self.rang_d_annulation()));
        demandee
    }

    /// La reprise se demande ; elle part si l'on est relié.
    pub(super) fn demander_la_reprise(&mut self, ouvert: &str) -> bool {
        let a_moi = self.mon_rideau(ouvert) == Some(Ouverture::Montre);
        if a_moi {
            self.reprises.insert(ouvert.to_string());
            self.demander_les_reprises();
        }
        a_moi
    }

    /// Une demande dont la lettre n'est pas partie se retire.
    fn retirer_la_demande(&mut self, tableau: &str) -> bool {
        let partie = (self.partage.as_ref()).is_some_and(|p| p.reprise_en_route(tableau));
        !partie && self.reprises.remove(tableau)
    }

    /// `Ctrl+Z`, quand rien d'autre n'est à défaire depuis la dernière demande, la retire. Trop tard, il ne rouvre pas le rideau,
    /// et l'interface le dit ([`Store::rideau_retenu`]) : l'ouvrir à d'autres passe toujours par sa question.
    pub(super) fn defaire_la_demande(&mut self) -> bool {
        let rang = self.rang_d_annulation();
        let ouverte = self.journal.is_open();
        let derniere = self
            .derniere_demande
            .take_if(|(_, r)| *r == rang && !ouverte);
        let Some((nom, _)) = derniere else {
            return false;
        };
        if !self.retirer_la_demande(&nom) {
            self.rideau_retenu = Some(match self.reprises.contains(&nom) {
                true => Retenue::RepriseDemandee,
                false => Retenue::DejaRepris,
            });
        }
        true
    }

    /// Chaque reprise demandée qui n'est pas en route part, si l'on est relié.
    pub(super) fn demander_les_reprises(&mut self) {
        let reliee = |p: &&super::Participation| p.relie && p.ecrivain;
        if self.reprises.is_empty() || self.partage.as_ref().filter(reliee).is_none() {
            return;
        }
        let la: Vec<String> = (self.project.boards.iter().map(|b| b.id.clone()))
            .filter(|id| self.reprises.contains(id))
            .collect();
        self.reprises.retain(|r| la.contains(r));
        for nom in la {
            // Son ouverture d'abord, numérotée : jamais deux états en route.
            if self.partage.as_ref().is_some_and(|p| p.dit_encore(&nom)) {
                continue;
            }
            // Ce que la reprise change, joué sur une copie : ici, rien ne bouge avant son retour.
            let neufs = self.noms_a_changer(Some(&nom));
            let mut apres = self.project.clone();
            renommer_partout(&mut apres, &neufs);
            let (Some(p), Some(tx)) = (&mut self.partage, difference(&self.project, &apres)) else {
                continue;
            };
            let moi = self.proprietaire.as_deref();
            p.envoyer_sans_rien_faire(Main::Humain, &tx.a_partager(&apres), (&apres, moi));
        }
    }

    /// **Ces rideaux que j'avais ouverts se ferment ici**, avec ceux que j'avais ouverts dedans, hors de ma pile et sans rien
    /// dire : la salle ne les a plus, ou n'en a jamais rien su.
    pub(super) fn refermer(&mut self, ouverts: &[String]) {
        for nom in ouverts.iter().filter(|n| ouvert_par(n, &self.appareil)) {
            self.reprises.remove(nom);
        }
        for nom in ouverts {
            if self.mon_rideau(nom) != Some(Ouverture::Montre) {
                continue;
            }
            let neufs = self.noms_a_changer(Some(nom));
            self.sans_le_dire(|s| s.changer_les_noms(&neufs));
            self.rideaux_refermes += 1;
        }
    }

    /// **Une salle neuve ne reçoit aucun rideau ouvert** : ce que j'avais montré à d'autres ne l'est pas à ceux-ci. Celui qu'un
    /// autre me montrait non plus : il se ferme ici, où je le lisais.
    pub(super) fn refermer_pour_une_salle_neuve(&mut self) {
        let ouverts: Vec<String> = (rideaux_dits(&self.project).filter_map(ouvert_dit))
            .map(str::to_string)
            .collect();
        self.refermer(&ouverts);
        for nom in &ouverts {
            // Les miens ont déjà leur nom d'ici : ils ne se trouvent plus sous celui-ci.
            if let Some(ferme) = ferme_de(nom) {
                let neufs = noms_sous(&self.project, nom, &ferme);
                self.changer_les_noms(&neufs);
            }
        }
    }

    /// Un geste d'ici que la salle n'apprend pas, et que ma pile ne garde pas.
    fn sans_le_dire(&mut self, ecrire: impl FnOnce(&mut Self)) {
        self.partager_les_gestes();
        let partage = self.partage.take();
        self.journal.partager(false);
        self.hors_de_la_pile(ecrire);
        self.journal.partager(partage.is_some());
        self.partage = partage;
    }
}
