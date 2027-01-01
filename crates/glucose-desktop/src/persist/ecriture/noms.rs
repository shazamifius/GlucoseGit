//! **Le nom de chaque geste dans la salle** (fiche 269) : l'écrit d'une IA désigne son geste par
//! le rang qu'il a dans *ce* fichier ; sur un canevas partagé, chaque Glucose a ses propres rangs.
//! Ce qui voyage est donc le nom de la lettre qui a porté le geste (`<marque>-<compteur>`), le
//! même chez tous. L'écriture retient, pour les gestes qu'elle écrit pendant ce lancement, le nom
//! et le rang l'un de l'autre. Rien ne s'en écrit au disque : un geste d'un autre lancement n'a
//! plus de nom, et l'écrit qu'on attache à lui reste ici.
//!
//! Un écrit qui arrive peut précéder l'écriture de son geste (arrivé avec lui, il attend qu'il
//! s'applique) : il attend ici. Quand tout ce que la salle a donné s'est écrit et que son geste
//! n'a toujours pas de rang, ce geste précède notre entrée — il est dans la base reçue, sans
//! nom : l'écrit n'a rien où s'attacher, et s'oublie.

use glucose_core::store::journal::reste_ici::{peut_se_dire, tableaux_touches};
use glucose_core::store::journal::{Main, Transaction};
use glucose_core::types::Project;
use std::collections::HashMap;

/// Un écrit venu, attaché au geste de ce rang.
pub struct Pose {
    pub rang: usize,
    pub main: Main,
    pub texte: String,
}

/// Les deux sens : du nom au rang (un écrit qui arrive), du rang au nom (un écrit qui part).
#[derive(Debug, Clone, Default)]
pub(super) struct Noms {
    rangs: HashMap<String, usize>,
    noms: HashMap<usize, String>,
    /// Les tableaux que touchait chacun de ces gestes.
    touches: HashMap<usize, Vec<String>>,
    /// Les écrits arrivés dont le geste ne s'est pas encore écrit ici : sa main, son nom, le texte.
    en_route: Vec<(Main, String, String)>,
}

impl Noms {
    pub(super) fn retenir(&mut self, nom: String, rang: usize) {
        self.noms.insert(rang, nom.clone());
        self.rangs.insert(nom, rang);
    }

    /// Ce que touche le geste de ce rang, s'il a un nom.
    pub(super) fn retenir_ce_qu_il_touche(&mut self, rang: usize, geste: &Transaction) {
        if self.noms.contains_key(&rang) {
            self.touches.insert(rang, tableaux_touches(&geste.edits));
        }
    }
}

impl super::Ecriture {
    /// **Le nom dans la salle du geste de ce rang**, s'il en a un et qu'on peut en parler aux autres : un geste qui touchait aussi
    /// un rideau fermé, ou un rideau repris depuis, ne se commente qu'ici.
    pub fn nom_a_dire(&self, rang: usize, projet: &Project) -> Option<&str> {
        let nom = self.tenue.noms.noms.get(&rang)?;
        let touches = self.tenue.noms.touches.get(&rang)?;
        peut_se_dire(touches, projet).then_some(nom)
    }

    /// **L'écrit d'une IA d'un autre Glucose est arrivé** : il s'attache à son geste dès que ce
    /// geste s'est écrit ici ([`Self::poser_les_ecrits_venus`]).
    pub fn ecrit_venu(&mut self, main: Main, geste: String, texte: String) {
        self.tenue.noms.en_route.push((main, geste, texte));
    }

    /// **Attache les écrits venus à leur geste**, signés de leur main. `tout_est_ecrit` : ce que la
    /// salle a donné s'est écrit ici — un écrit encore sans geste n'en aura jamais. Rend ceux qui
    /// se sont attachés, chacun avec le rang de son geste.
    pub fn poser_les_ecrits_venus(&mut self, tout_est_ecrit: bool, instant: i64) -> Vec<Pose> {
        let mut poses = Vec::new();
        for (main, geste, texte) in std::mem::take(&mut self.tenue.noms.en_route) {
            match self.tenue.noms.rangs.get(&geste).copied() {
                Some(rang) => {
                    if self.noter(&main, (Some(rang), &texte), instant).is_ok() {
                        poses.push(Pose { rang, main, texte });
                    }
                }
                None if tout_est_ecrit => {}
                None => self.tenue.noms.en_route.push((main, geste, texte)),
            }
        }
        poses
    }
}
