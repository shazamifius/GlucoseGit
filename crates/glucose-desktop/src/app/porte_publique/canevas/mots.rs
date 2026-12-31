//! **Ce qu'une IA du canevas peut faire**, en mots.

use super::ias::Ia;
use crate::app::porte_publique::acces::EnCours;
use crate::app::GlucoseApp;
use glucose_core::salle::registre::Permis;
use glucose_core::store::enclos::Ouvre;
use glucose_core::types::Id;
use std::collections::HashSet;

/// Hors ligne, un accès repris ou réduit ne l'est qu'ici.
const HORS_LIGNE: &str = "Tu es hors ligne : un autre de tes appareils peut encore lui répondre, jusqu'à ce que celui-ci se relie.";

/// Administrer se partage par un code : l'accès n'est donc pas qu'entre les appareils d'une même personne.
const UN_ACCES_DU_CANEVAS: &str =
    "Cet accès vaudra pour ce canevas, jusqu'à ce qu'il soit repris. Toute personne qui a son code d'administrateur pourra le voir, \
     le changer, et répondre à cette IA depuis son appareil.";

/// À qui la phrase parle : « elle lit », ou « lire ».
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Elle,
    Infinitif,
}

fn enumerer(noms: &[String]) -> String {
    match noms {
        [] => String::new(),
        [seul] => seul.clone(),
        [debut @ .., dernier] => format!("{} et {dernier}", debut.join(", ")),
    }
}

impl GlucoseApp {
    /// Le titre d'une membrane, ou ce qu'elle est devenue.
    pub(super) fn nommer_la_membrane(&self, tableau: &str, membrane: &str) -> String {
        match self.est_une_membrane(tableau, membrane) {
            true => self.titre_de(tableau, membrane),
            false => "une membrane effacée".into(),
        }
    }

    /// « lit et écrit dans « Missions » et « Hôtels », lit « Vols » ».
    pub(super) fn dire_les_permis(&self, permis: &[Permis], mode: Mode) -> String {
        let (ecrit, lit, rien) = match mode {
            Mode::Elle => ("lit et écrit dans", "lit", "n'a rien"),
            Mode::Infinitif => ("lire et écrire dans", "lire", "rien"),
        };
        let celles = |ecrire: bool| -> Vec<String> {
            (permis.iter().filter(|p| p.ecrire == ecrire))
                .map(|p| self.nommer_la_membrane(&p.tableau, &p.membrane))
                .collect()
        };
        let parts = [(ecrit, celles(true)), (lit, celles(false))];
        let parts: Vec<String> = (parts.iter().filter(|(_, noms)| !noms.is_empty()))
            .map(|(verbe, noms)| format!("{verbe} {}", enumerer(noms)))
            .collect();
        match parts.is_empty() {
            true => rien.into(),
            false => parts.join(", "),
        }
    }

    /// **Ce que tous ses réglages permettent à la fois** : c'est tout ce qu'elle a. Une membrane rangée dans une autre compte.
    pub(super) fn ce_que_tous_permettent(&self, ia: &Ia) -> Vec<Permis> {
        let porte = |r: &[Permis], tableau: &str, ecrire: bool| -> HashSet<Id> {
            let reglage = Ouvre::sur(tableau, r);
            match ecrire {
                true => self.store.ecrits_par(tableau, &reglage),
                false => self.lus_par(tableau, &reglage),
            }
        };
        let partout = |p: &Permis, ecrire: bool| {
            let mut reglages = ia.reglages.iter();
            reglages.all(|(_, r)| porte(&r.membranes, &p.tableau, ecrire).contains(&p.membrane))
        };
        let mut communs: Vec<Permis> = Vec::new();
        for p in ia.reglages.iter().flat_map(|(_, r)| &r.membranes) {
            if communs.iter().any(|c| c.membrane == p.membrane) || !partout(p, false) {
                continue;
            }
            communs.push(Permis {
                ecrire: partout(p, true),
                ..p.clone()
            });
        }
        communs
    }

    /// **Ce que donner par la porte du canevas a de plus** que par celle de cet appareil.
    pub(in crate::app::porte_publique) fn ce_que_vaut_un_acces_du_canevas(
        &self,
        e: &EnCours,
    ) -> Option<String> {
        if !e.du_canevas() {
            return None;
        }
        let deja = (self.les_ia_du_canevas().iter()).any(|ia| ia.client_id() == Some(&e.client.id));
        let deja = match deja {
            true => format!(
                " {} y a déjà un accès, donné par toi ou par un autre administrateur : il reste, et se reprend dans « La porte \
                 de ce canevas ».",
                e.signature()
            ),
            false => String::new(),
        };
        Some(format!("{UN_ACCES_DU_CANEVAS}{deja}"))
    }

    /// La phrase de plus, quand ce changement ne peut pas encore atteindre les autres appareils.
    pub(super) fn si_hors_ligne(&self) -> String {
        match self.canevas_relie() {
            true => String::new(),
            false => format!("\n\n{HORS_LIGNE}"),
        }
    }

    pub(super) fn canevas_relie(&self) -> bool {
        use crate::agents::publique::lien::EtatDuLien;
        let partage = self.lancement.agents.partage.as_ref();
        partage.is_some_and(|cp| cp.lien.etat() == EtatDuLien::Relie)
    }
}

#[cfg(test)]
#[path = "mots_tests.rs"]
mod tests;
