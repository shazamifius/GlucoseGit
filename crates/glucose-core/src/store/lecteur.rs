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
//! **Le refus est à la main qui fait, jamais à l'arrivée** : ce qu'un autre a écrit avant de savoir qu'il ne le pouvait plus
//! entre chez tous, et les documents restent les mêmes partout. Son propriétaire se reconnaît à son nom, que chacun
//! choisit : cela garde d'une erreur, pas d'une malveillance.

use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::Edit;
use super::noms_de_tableaux::ouvert_dit;
use super::{Ouverture, Store};
use crate::types::Annotation;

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

    /// **Qui montre ce tableau sans qu'on puisse y écrire** : le nom du propriétaire de son rideau — `None` si c'est
    /// moi, si chacun y écrit, ou si l'on ne sait pas qui je suis. Repris, il n'est là que le temps que mes mots en partent :
    /// plus personne n'y écrit, moi compris.
    pub fn montre_par_un_autre(&self, tableau: &str) -> Option<&str> {
        let p = self.partage.as_ref().filter(|p| !p.revient)?;
        let moi = self.proprietaire.as_deref()?;
        let rideau = ouvert_dit(tableau)?;
        let c = self.fiche_du_rideau(rideau)?;
        let montre = Ouverture::de(c) == Ouverture::Montre && c.owner_id != moi;
        (montre || p.morts.est_mort(rideau)).then_some(&*c.owner_name)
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
        if let Some(p) = self.partage.as_mut() {
            p.rideau_refuse = Some(nom);
        }
        true
    }

    /// **Les éditions qu'on n'a pas le droit de faire, défaites avant d'être vues** : le geste entier est retourné,
    /// dans l'ordre inverse, et rien n'entre au journal. Rend `true` s'il est refusé.
    pub(super) fn refuser_au_lecteur(&mut self, edits: &[Edit]) -> bool {
        if self.partage.is_none() || edits.iter().all(Edit::is_noop) {
            return false;
        }
        // Un geste qui retire emporterait avec lui ce qui dit à qui est un rideau : il se juge dans le document d'avant.
        let retire = edits.iter().any(retire_un_cadre);
        if retire {
            self.retourner(edits);
        }
        let refuse = match self.lecteur() {
            true => Some(String::new()),
            false => (edits.iter())
                .flat_map(|e| self.tableaux_touches(e))
                .find(|t| self.montre_par_un_autre(t).is_some()),
        };
        let Some(tableau) = refuse else {
            if retire {
                for edit in edits {
                    let refait = edit.apply(&mut self.project);
                    debug_assert!(refait, "un geste permis n'est pas revenu");
                }
            }
            return false;
        };
        if !retire {
            self.retourner(edits);
        }
        self.settle_navigation();
        self.refuse_un_geste_sur(&tableau)
    }

    /// Le document tel qu'il était avant ces éditions.
    fn retourner(&mut self, edits: &[Edit]) {
        for edit in edits.iter().rev() {
            let mut inverse = edit.clone();
            inverse.flip();
            let defaite = inverse.apply(&mut self.project);
            debug_assert!(defaite, "un geste de lecteur est resté");
        }
    }

    /// **Les tableaux que cette édition touche**, lus avant elle : celui qu'elle change ; les rideaux de la membrane
    /// qu'elle retire.
    fn tableaux_touches(&self, edit: &Edit) -> Vec<String> {
        let mut tableaux: Vec<String> = tableau_touche(edit)
            .map(str::to_string)
            .into_iter()
            .collect();
        if let (Edit::Annotation { slot, .. }, true) = (edit, retire_un_cadre(edit)) {
            let retiree = slot.before.as_ref().map(|a| a.id());
            let fiches = retiree.into_iter().flat_map(|id| self.rideaux_de(id));
            tableaux.extend(fiches.filter_map(|c| c.board_id.clone()));
        }
        tableaux
    }

    /// Ce geste partagé — un `Ctrl+Z` — toucherait-il le rideau d'un autre ? Il est alors refusé, et se dit.
    pub(super) fn refuse_ce_pas(&mut self, geste: &GestePartage) -> bool {
        let tableaux: Vec<String> = (geste.editions.iter())
            .flat_map(|e| match e {
                EditionPartagee::Telle(e) => self.tableaux_touches(e),
                EditionPartagee::Deplacement(d) => vec![d.board.clone()],
            })
            .collect();
        tableaux.iter().any(|t| self.refuse_un_geste_sur(t))
    }
}

/// Cette édition retire-t-elle une membrane ou un tableau — ce qui porte des rideaux ?
fn retire_un_cadre(edit: &Edit) -> bool {
    match edit {
        Edit::Annotation { slot, .. } => {
            slot.after.is_none()
                && matches!(slot.before.as_deref(), Some(Annotation::Membrane { .. }))
        }
        Edit::Board { slot } => slot.after.is_none(),
        _ => false,
    }
}

/// Le tableau dont cette édition change le contenu, ou qu'elle pose ou retire ; aucun si elle regarde tout le document.
fn tableau_touche(edit: &Edit) -> Option<&str> {
    match edit {
        Edit::Image { board, .. }
        | Edit::Annotation { board, .. }
        | Edit::Folder { board, .. }
        | Edit::Panel { board, .. }
        | Edit::Zones { board, .. }
        | Edit::BoardName { board, .. }
        | Edit::Storyboard { board, .. }
        | Edit::Translation { board, .. } => Some(board),
        Edit::Board { slot } => (slot.before.as_ref().or(slot.after.as_ref())).map(|b| &*b.id),
        Edit::BoardOrder { .. }
        | Edit::Domain { .. }
        | Edit::Preset { .. }
        | Edit::ProjectName { .. }
        | Edit::ActiveBoard { .. } => None,
    }
}
