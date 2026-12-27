//! **LECTEUR-1 — un lecteur ne touche pas le canevas partagé** (sa Q17 : *« lecteur »*, le premier des
//! trois grades), **ni personne le rideau qu'un autre montre sans le prêter** (PARTAGE-4).
//!
//! Celui qui entre par le code « regarder » voyait chacun de ses gestes s'appliquer, puis se
//! défaire au moment de partir : un nœud glissé suivait la main, puis
//! revenait ; chaque refus laissait deux gestes dans son journal. Comme un lecteur chez Figma, il
//! regarde, choisit, cherche, change d'onglet — rien de ce qui partirait ne se fait.
//!
//! **Une seule porte** : toute édition locale passe par le journal (`record_edit`,
//! `record_as_one_gesture`, les pas d'un glisser) ; c'est là qu'elle est refusée — défaite sur-le-champ,
//! avant toute image, sans trace. Un glisser est refusé avant son premier pas : rien ne bouge
//! sous la main. Changer d'onglet n'est pas une édition du journal : il passe.
//!
//! **Le rideau qu'un autre appareil a ouvert** se refuse par la même porte ([`interdit`]) — loin de la salle aussi : ce qu'on y
//! écrirait serait écarté au retour.

use super::interdit::{interdit, mal_range, DeQui, Ecarte, Touche};
use super::journal::Edit;
use super::noms_de_tableaux::{ouvert_dit, ouvert_par};
use super::rideau_ouvert::{fiches_de, Retenue};
use super::Store;

impl Store {
    /// Ce canevas est-il partagé avec un code qui ne fait que regarder ?
    pub fn lecteur(&self) -> bool {
        self.partage.as_ref().is_some_and(|p| !p.ecrivain)
    }

    /// **Ne fait-on que regarder ce tableau ?** Tout le canevas pour un lecteur ; pour chacun, le rideau qu'un autre
    /// montre ou que je reprends, et ce qu'on ouvre depuis lui.
    pub fn lecteur_de(&self, tableau: &str) -> bool {
        self.lecteur()
            || self.reprise_demandee(tableau)
            || self.montre_par_un_autre(tableau).is_some()
    }

    /// **Qui montre ce tableau, ouvert depuis un autre appareil** : le nom de son propriétaire. `None` s'il est à tous, ou ouvert
    /// d'ici.
    pub fn montre_par_un_autre(&self, tableau: &str) -> Option<&str> {
        let rideau = ouvert_dit(tableau).filter(|r| !ouvert_par(r, &self.appareil))?;
        Some((self.fiche_du_rideau(rideau)).map_or("", |c| c.owner_name.as_str()))
    }

    /// **Les rideaux que ces notes emporteraient, ouverts depuis un autre appareil du même propriétaire**, et combien
    /// d'éléments ils contiennent. L'interface le demande avant ([`Store::en_l_emportant`]).
    pub fn rideaux_emportes(&self, tableau: &str, notes: &[String]) -> (usize, usize) {
        let notes = (self.board(tableau).into_iter())
            .flat_map(|b| &b.annotations)
            .filter(|a| notes.iter().any(|n| n == a.id()));
        let siens = notes.flat_map(fiches_de).filter_map(|c| {
            let r = c.board_id.as_deref().and_then(ouvert_dit)?;
            let sien = self.proprietaire.as_deref() == Some(&c.owner_id);
            (sien && !ouvert_par(r, &self.appareil)).then_some(r)
        });
        siens.fold((0, 0), |(n, e), r| (n + 1, e + self.elements_du_rideau(r)))
    }

    /// **Mes rideaux d'ici que ces notes emporteraient**, ouverts ou fermés : `Ctrl+Z` les rend.
    pub fn rideaux_d_ici_emportes(&self, tableau: &str, notes: &[String]) -> usize {
        let notes = (self.board(tableau).into_iter())
            .flat_map(|b| &b.annotations)
            .filter(|a| notes.iter().any(|n| n == a.id()));
        let tableaux = notes
            .flat_map(fiches_de)
            .filter_map(|c| c.board_id.as_deref());
        tableaux.filter(|t| self.mon_rideau(t).is_some()).count()
    }

    /// **Ce geste, avec l'accord de retirer le rideau d'un autre de mes appareils.** Sans lui, il est refusé comme celui d'un
    /// autre : l'appareil est peut-être là, et rien ne le rendrait à ceux qui le lisent.
    pub fn en_l_emportant<R>(&mut self, geste: impl FnOnce(&mut Self) -> R) -> R {
        self.emporte = true;
        let rendu = geste(self);
        self.emporte = false;
        rendu
    }

    /// Qui fait les gestes d'ici.
    pub(super) fn de_qui(&self) -> DeQui<'_> {
        (&self.appareil, self.proprietaire.as_deref())
    }

    /// Mon geste vient de se défaire, tous l'auraient écarté : ce que l'interface en dira.
    pub(super) fn dire_l_ecarte(&mut self, ecarte: Option<Ecarte>) {
        match ecarte {
            Some(Ecarte::Rideau(r)) => self.rideau_refuse = Some(r),
            Some(Ecarte::Regle(r)) => self.rideau_retenu = Some(r),
            None => {}
        }
    }

    /// **Un geste refusé sur ce tableau**, avant qu'il ne fasse rien : rend `true`, et retient ce que l'interface en
    /// dira — au lecteur, qu'il regarde ; à qui touche le rideau d'un autre, de qui il est.
    pub fn refuse_un_geste_sur(&mut self, tableau: &str) -> bool {
        if self.lecteur() {
            if let Some(p) = self.partage.as_mut() {
                p.defaits_au_lecteur += 1;
            }
            return true;
        }
        if self.reprise_demandee(tableau) {
            self.rideau_retenu = Some(Retenue::RepriseDemandee);
            return true;
        }
        let Some(nom) = self.montre_par_un_autre(tableau).map(str::to_string) else {
            return false;
        };
        self.rideau_refuse = Some(nom);
        true
    }

    /// Mes rideaux ouverts que ces éditions retirent ([`Store::rideaux_retires`]).
    fn retenir_ceux_que_je_retire(&mut self, edits: &[Edit]) {
        let retires = edits.iter().filter_map(|e| match e {
            Edit::Board { slot } if slot.after.is_none() => slot.before.as_deref(),
            _ => None,
        });
        let miens = retires
            .filter(|b| ouvert_dit(&b.id) == Some(&b.id) && ouvert_par(&b.id, &self.appareil));
        self.rideaux_retires.extend(miens.map(|b| b.id.clone()));
    }

    /// **Ce qui interdit ces éditions** : le rideau d'un autre (vide : on ne fait que lire), ou un nœud mal rangé.
    fn ce_qui_refuse(&self, edits: &[Edit]) -> (Option<String>, Option<Retenue>) {
        let touches = || edits.iter().map(Touche::Telle);
        let (appareil, nom) = self.de_qui();
        let de_qui = (appareil, nom.filter(|_| self.emporte));
        let repris = |r: &str| self.reprise_demandee(r);
        let rideau = match self.lecteur() {
            true => Some(String::new()),
            false if self.revient => None,
            false => interdit(touches(), de_qui, &repris).map(str::to_string),
        };
        let mal_range = mal_range(touches()).filter(|_| rideau.is_none() && !self.revient);
        (rideau, mal_range)
    }

    /// Ces éditions seraient-elles refusées ? Rien ne se dit, rien ne change.
    pub(super) fn serait_refuse(&self, edits: &[Edit]) -> bool {
        let (rideau, mal_range) = self.ce_qui_refuse(edits);
        rideau.is_some() || mal_range.is_some()
    }

    /// **Les éditions qu'on n'a pas le droit de faire, défaites avant d'être vues** : le geste entier est retourné,
    /// dans l'ordre inverse, et rien n'entre au journal. Rend `true` s'il est refusé.
    pub(super) fn refuser_au_lecteur(&mut self, edits: &[Edit]) -> bool {
        if edits.iter().all(Edit::is_noop) {
            return false;
        }
        let (rideau, mal_range) = self.ce_qui_refuse(edits);
        if rideau.is_none() && mal_range.is_none() {
            self.retenir_ceux_que_je_retire(edits);
            return false;
        }
        for edit in edits.iter().rev() {
            let mut inverse = edit.clone();
            inverse.flip();
            let defaite = inverse.apply(&mut self.project);
            debug_assert!(defaite, "un geste refusé est resté");
        }
        self.settle_navigation();
        self.rideau_retenu = mal_range.or(self.rideau_retenu);
        rideau.is_none_or(|r| self.refuse_un_geste_sur(&r))
    }
}
