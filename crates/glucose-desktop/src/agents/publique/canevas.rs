//! **Le guichet d'un canevas partagé** (PORTE-CANEVAS-1, fiche 641) : la même porte que celle d'un appareil, dont les accès vivent
//! dans le registre du canevas ([`crate::salle::lien::registre`]). Chacun de ses administrateurs peut donc répondre à ses IA.
//!
//! # Rien ne se garde ici
//!
//! Un accès se lit dans le registre au moment de s'en servir : repris ou réduit chez un autre administrateur, il l'est ici dès que
//! la salle l'a dit.
//!
//! # Une panne n'élargit jamais, et ne tue pas une clé
//!
//! * **`401`** : la clé est reprise, ou personne ne l'a jamais donnée. L'IA la jette, et redemande.
//! * **`503`** : Glucose ne sait pas ce qu'elle vaut maintenant — la salle est coupée, elle n'a pas tout dit, le registre ne se lit
//!   pas. Un `401` ferait jeter une clé qui est peut-être bonne ; l'IA attend.

use super::accords::{Accord, Droits, Duree, Passage};
use super::oauth::Guichet;
use crate::salle::lien::registre::{Partage, Tenu};
use glucose_core::hash::hex_of;
use glucose_core::salle::registre::Etat;
use glucose_core::store::enclos::Acces;
use std::sync::PoisonError;

/// **Ce que vaut une clé**, à cet instant.
#[derive(Debug, Clone, PartialEq)]
pub enum Cle {
    Vaut(Box<Accord>),
    /// Reprise, ou jamais donnée.
    Refusee,
    /// On ne le sait pas maintenant.
    PasMaintenant,
}

/// **Là où ce guichet lit ses accès.**
pub struct DuCanevas {
    registre: Partage,
    /// La connexion à la salle dont ce document contient tout ([`Tenu::connexion_a_jour`]).
    contient: Option<u64>,
}

impl Guichet {
    /// Le guichet de ce canevas : aucun accès n'est à lui.
    pub fn du_canevas(registre: Partage, etat: super::accords::Etat) -> Self {
        let mut g = Self::nouveau(etat);
        g.canevas = Some(DuCanevas {
            registre,
            contient: None,
        });
        g
    }

    /// Ce document contient tout ce que la salle a dit par cette connexion ; aucune : il n'est pas à jour.
    pub fn contient(&mut self, connexion: Option<u64>) {
        if let Some(c) = &mut self.canevas {
            c.contient = connexion;
        }
    }

    /// Le registre de ce canevas parle-t-il de cette clé ?
    pub fn la_connait(&self, empreinte: &str) -> bool {
        self.canevas.as_ref().is_some_and(|c| {
            let tenu = c.registre.lock().unwrap_or_else(PoisonError::into_inner);
            (tenu.registre().cles().iter()).any(|c| hex_of(c) == empreinte)
        })
    }

    /// **Ce que vaut cette clé**, par son empreinte.
    pub fn vaut(&self, empreinte: &str) -> Cle {
        match &self.canevas {
            Some(c) => {
                let tenu = c.registre.lock().unwrap_or_else(PoisonError::into_inner);
                selon_le_registre(&tenu, c.contient, empreinte)
            }
            None => (self.etat.accord_de(empreinte))
                .map_or(Cle::Refusee, |a| Cle::Vaut(Box::new(a.clone()))),
        }
    }
}

fn selon_le_registre(tenu: &Tenu, contient: Option<u64>, empreinte: &str) -> Cle {
    let registre = tenu.registre();
    let cle = (registre.cles().into_iter()).find(|c| hex_of(c) == empreinte);
    // Reprise ici, elle l'est pour toujours, relié ou non.
    if cle.is_some_and(|c| registre.etat(&c) == Etat::Reprise) {
        return Cle::Refusee;
    }
    if contient.is_none() || contient != tenu.connexion_a_jour() {
        return Cle::PasMaintenant;
    }
    let Some(cle) = cle else {
        // Un registre qui ne se lit pas tout entier parlait peut-être d'elle.
        return match registre.etat(&[0; 32]) {
            Etat::Illisible => Cle::PasMaintenant,
            _ => Cle::Refusee,
        };
    };
    let Etat::Vaut(reglages) = registre.etat(&cle) else {
        return Cle::PasMaintenant;
    };
    let (Some(acces), Some((_, premier))) = (Acces::du_registre(&cle, &reglages), reglages.first())
    else {
        // Deux réglages croisés qui ne se rejoignent nulle part : elle n'a rien, et sa clé reste bonne.
        return Cle::PasMaintenant;
    };
    Cle::Vaut(Box::new(Accord {
        client_id: premier.client_id.clone(),
        nom: premier.nom.clone(),
        hote: premier.hote.clone(),
        droits: Droits::Canevas(acces),
        empreinte: empreinte.to_string(),
        depuis: premier.depuis,
        duree: Duree::JusquAuRetrait,
        servi: Passage::Inconnu,
        // Il monte à chaque changement : une réponse préparée avant ne part plus.
        retraits: registre.changements(&cle) as u32,
    }))
}

#[cfg(test)]
mod tests;
