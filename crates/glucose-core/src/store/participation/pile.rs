//! **Ma pile sur un canevas partagé** : ce qui défait mes gestes, et ce qui refait ce que j'ai défait.

use super::Participation;
use crate::store::journal::partage::GestePartage;
use crate::store::journal::{Etiquette, Signer};
use crate::store::Store;

impl Participation {
    /// Ce qui défait mon geste entre dans la pile — fondu dans le sommet s'il est un pas de la même
    /// saisie (FONDRE-145, fiche 145) : on défait alors le dernier pas d'abord, son inverse devant.
    pub(super) fn empiler(&mut self, inverse: GestePartage, etiquette: Option<Etiquette>) {
        let meme = etiquette.is_some_and(|e| e.suit(self.sommet));
        match self.defaire.last_mut().filter(|_| meme) {
            Some(sommet) => {
                let anciens = std::mem::replace(&mut sommet.editions, inverse.editions);
                sommet.editions.extend(anciens);
            }
            None => {
                self.defaire.push(inverse);
                self.sommet = etiquette;
            }
        }
        self.refaire.clear();
    }

    /// Chaque rideau que ma pile garde prend le nom neuf (`journal/signataires.rs`).
    pub(in crate::store) fn signer_les_rideaux(&mut self, signer: Signer<'_>) {
        for geste in self.defaire.iter_mut().chain(&mut self.refaire) {
            geste.signer_les_rideaux(signer);
        }
    }

    /// Ce que je pouvais refaire, pris avant un geste qui ne doit rien effacer.
    pub(in crate::store) fn prendre_le_refaisable(&mut self) -> Vec<GestePartage> {
        std::mem::take(&mut self.refaire)
    }

    /// Le geste du sommet, parti, sort de ma pile ; ce que je pouvais refaire revient.
    pub(in crate::store) fn sortir_de_la_pile(
        &mut self,
        ecrit: bool,
        refaisable: Vec<GestePartage>,
    ) {
        if ecrit {
            self.defaire.pop();
            self.sommet = None;
        }
        self.refaire = refaisable;
    }
}

impl Store {
    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(in crate::store) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}
