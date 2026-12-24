//! **Ma pile sur un canevas partagé** : ce qui défait mes gestes, et ce qui refait ce que j'ai défait.

use super::Participation;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Etiquette, Signer};
use crate::store::noms_de_tableaux::{
    au_present as nom_present, est_d_ici, renommer_l_edition, rideau_dit,
};
use crate::store::Store;
use crate::types::{Board, Project};
use std::cell::Cell;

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

/// **Ce pas, au nom que ses rideaux portent aujourd'hui** : ouvert ou repris depuis, un rideau en a changé. Rien n'est à tenir
/// à jour dans la pile : la racine retrouve le vivant.
///
/// Rien s'il rendait, dans un rideau rouvert d'un autre appareil, ce qui a été écrit pendant qu'il était fermé. Et un rideau qui
/// a changé de nom ne se retire plus en défaisant sa naissance : d'autres ont pu y écrire.
pub(super) fn au_present(mut geste: GestePartage, projet: &Project) -> Option<GestePartage> {
    let fuit = Cell::new(false);
    let present = |nom: &str| {
        let neuf = nom_present(projet, nom)?;
        fuit.set(fuit.get() || est_d_ici(nom) && !est_d_ici(&neuf));
        Some(neuf)
    };
    geste.editions.retain(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => {
            let b = slot.after.as_deref().or(slot.before.as_deref());
            let ne = slot.before.is_some() != slot.after.is_some();
            let rideau = |b: &&Board| rideau_dit(&b.id) == Some(&b.id);
            (b.filter(rideau)).is_none_or(|b| !(ne && nom_present(projet, &b.id).is_some()))
        }
        _ => true,
    });
    for e in &mut geste.editions {
        renommer_l_edition(e, &present);
    }
    (!fuit.get()).then_some(geste)
}

impl Store {
    /// **Défaire une ouverture est une reprise, la refaire une réouverture** ([`Store::refaire_une_ouverture`]). Son pas reste
    /// dans la pile, à sa place : c'est lui qui empêche `Ctrl+Z` de rendre dans un rideau ouvert un mot effacé pendant
    /// qu'il était fermé.
    pub(super) fn refaire_l_ouverture(
        &mut self,
        geste: &GestePartage,
        en_arriere: bool,
    ) -> Option<bool> {
        let refaisable = self.partage.as_mut()?.prendre_le_refaisable();
        let avant = self.partage.as_ref()?.defaire.len();
        let fait = self.refaire_une_ouverture(geste);
        self.partager_les_gestes();
        let p = self.partage.as_mut()?;
        p.refaire = refaisable;
        if p.defaire.len() > avant {
            p.sommet = None;
            if en_arriere {
                let retour = p.defaire.pop()?;
                p.refaire.push(retour);
            }
        }
        fait
    }

    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(in crate::store) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}
