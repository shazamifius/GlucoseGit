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

use super::interdit::{interdit, DeQui, Touche};
use super::journal::partage::GestePartage;
use super::journal::Edit;
use super::noms_de_tableaux::{ouvert_dit, ouvert_par};
use super::Store;

impl Store {
    /// Ce canevas est-il partagé avec un code qui ne fait que regarder ?
    pub fn lecteur(&self) -> bool {
        self.partage.as_ref().is_some_and(|p| !p.ecrivain)
    }

    /// **Ne fait-on que regarder ce tableau ?** Tout le canevas pour un lecteur ; pour chacun, le rideau qu'un autre
    /// montre, et ce qu'on ouvre depuis lui.
    pub fn lecteur_de(&self, tableau: &str) -> bool {
        self.lecteur() || self.montre_par_un_autre(tableau).is_some()
    }

    /// **Qui montre ce tableau, ouvert depuis un autre appareil** : le nom de son propriétaire. `None` s'il est à tous, ou ouvert
    /// d'ici.
    pub fn montre_par_un_autre(&self, tableau: &str) -> Option<&str> {
        let rideau = ouvert_dit(tableau).filter(|r| !ouvert_par(r, &self.appareil))?;
        Some((self.fiche_du_rideau(rideau)).map_or("", |c| c.owner_name.as_str()))
    }

    /// Qui fait les gestes d'ici.
    pub(super) fn de_qui(&self) -> DeQui<'_> {
        (&self.appareil, self.proprietaire.as_deref())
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
        let Some(nom) = self.montre_par_un_autre(tableau).map(str::to_string) else {
            return false;
        };
        self.rideau_refuse = Some(nom);
        true
    }

    /// **Les éditions qu'on n'a pas le droit de faire, défaites avant d'être vues** : le geste entier est retourné,
    /// dans l'ordre inverse, et rien n'entre au journal. Rend `true` s'il est refusé.
    pub(super) fn refuser_au_lecteur(&mut self, edits: &[Edit]) -> bool {
        if edits.iter().all(Edit::is_noop) {
            return false;
        }
        let rideau = match self.lecteur() {
            true => String::new(),
            false => {
                let touches = edits.iter().map(Touche::Telle);
                match interdit(touches, self.de_qui()).filter(|_| !self.revient) {
                    Some(rideau) => rideau.to_string(),
                    None => return false,
                }
            }
        };
        for edit in edits.iter().rev() {
            let mut inverse = edit.clone();
            inverse.flip();
            let defaite = inverse.apply(&mut self.project);
            debug_assert!(defaite, "un geste refusé est resté");
        }
        self.settle_navigation();
        self.refuse_un_geste_sur(&rideau)
    }

    /// Ce geste partagé — un `Ctrl+Z` — toucherait-il le rideau d'un autre ? Il est alors refusé, et se dit.
    pub(super) fn refuse_ce_pas(&mut self, geste: &GestePartage) -> bool {
        let rideau = interdit(geste.touches(), self.de_qui()).map(str::to_string);
        rideau.is_some_and(|r| self.refuse_un_geste_sur(&r))
    }
}
