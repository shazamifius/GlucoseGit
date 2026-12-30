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
use super::oauth::{Guichet, Refus};
use crate::salle::lien::registre::{Lecture, Partage, Tenu};
use glucose_core::hash::{hex_of, sha256};
use glucose_core::salle::registre::{Etat, Permis, Reglage};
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

    pub fn est_du_canevas(&self) -> bool {
        self.canevas.is_some()
    }

    /// **Un accès peut-il se donner par ici, maintenant ?** Celui d'un canevas s'écrit dans son registre : s'il ne se lit pas en
    /// entier, ou s'il n'est pas à jour de la salle, l'accès donné n'ouvrirait rien.
    pub fn peut_donner(&self) -> bool {
        self.canevas.as_ref().is_none_or(|c| {
            let tenu = c.registre.lock().unwrap_or_else(PoisonError::into_inner);
            let a_jour = c.contient.is_some() && c.contient == tenu.connexion_a_jour();
            a_jour && tenu.lecture() == Lecture::Entiere
        })
    }

    /// **L'accord neuf s'inscrit** là où ce guichet lit les siens. Dans un canevas, la même IA peut venir de deux administrateurs,
    /// sous la même identité : l'accès de l'un ne chasse pas celui de l'autre.
    pub(super) fn inscrire_l_accord(&mut self, accord: &Accord, cle: &str) -> Result<(), Refus> {
        let Some(c) = &self.canevas else {
            self.etat.accorder(accord.clone());
            return Ok(());
        };
        let mut tenu = c.registre.lock().unwrap_or_else(PoisonError::into_inner);
        let cle = sha256(cle.as_bytes());
        let ecrit = reglage_de(accord).and_then(|r| tenu.regler(&cle, &r, &[]));
        match ecrit {
            None => Err(Refus {
                statut: 500,
                code: "server_error",
                description: "cet accès ne tient pas dans le registre du canevas".into(),
            }),
            Some(Ok(())) => Ok(()),
            // Il vaut ici, et part à la salle, qui le rendra.
            Some(Err(e)) => {
                crate::dire_erreur!("[Glucose] registre des accès : {e}");
                Ok(())
            }
        }
    }

    /// La demande à qui cette clé a été donnée ici, par son empreinte.
    pub fn demande_de(&self, empreinte: &str) -> Option<&str> {
        let donnee = self.donnees.iter().find(|(cle, _)| cle == empreinte)?;
        Some(&donnee.1)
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

/// Ce que le registre garde d'un accord : une membrane où écrire, d'autres à lire. Tout le canevas ne s'y donne pas.
fn reglage_de(a: &Accord) -> Option<Reglage> {
    let Droits::Membrane(chez) = &a.droits else {
        return None;
    };
    let permis = |membrane: &String, ecrire| Permis {
        tableau: chez.tableau.clone(),
        membrane: membrane.clone(),
        ecrire,
    };
    let lues = chez.lues.iter().map(|m| permis(m, false));
    Some(Reglage {
        client_id: a.client_id.clone(),
        nom: a.nom.clone(),
        hote: a.hote.clone(),
        depuis: a.depuis,
        membranes: std::iter::once(permis(&chez.membrane, true))
            .chain(lues)
            .collect(),
    })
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
