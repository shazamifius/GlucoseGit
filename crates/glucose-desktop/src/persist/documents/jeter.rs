//! **« Jeter ce document »** (fiche 732) : il va à la corbeille du système, sans question, et se reprend du même endroit. Au
//! téléphone, qui n'en a pas, il va parmi les « Jetés » de Glucose, au bas de la liste.
//!
//! **Quitter garde, jeter jette** : c'est le seul geste qui retire un document. Il refuse plutôt que de perdre — un disque sans
//! corbeille, une autre fenêtre qui y écrit, des changements que le disque n'a pas encore pris.

use super::{nom_de, MONTRES};
use crate::app::collaborer::reprise::Laisse;
use crate::app::GlucoseApp;
use crate::commandes::palette::PARCOURIR;
use crate::persist::scribe::{abri, chemin_de_saisie};
use crate::plateforme::corbeille::{self, Jete};
use crate::ui::question::{Question, Reponse, Suite};
use std::path::{Path, PathBuf};

/// « Reprendre « Vacances » », au bas de la liste des documents.
pub(crate) const REPRENDRE: Reponse = Reponse::Choix(1_000_000);
/// « Jetés… », au téléphone.
pub(crate) const LES_JETES: Reponse = Reponse::Choix(1_000_001);
/// « Les effacer pour de bon… », dans leur fenêtre.
pub(crate) const VIDER: Reponse = Reponse::Choix(1_000_002);

const DEHORS: &str = "il est ouvert dans une autre fenêtre de Glucose";
const EN_ATTENTE: &str = "des changements attendent que son disque les prenne";
const OUVRE_LE: &str = ". Ouvre-le d'abord";
const LE_PARTAGE_CONTINUE: &str = " Son partage continue sans toi.";
const POUR_L_ARRETER: &str = " Son partage continue sans toi. Pour l'arrêter, reprends-le.";
const A_COTE: &str =
    " Tes derniers changements n'ont pas pu s'y écrire : Glucose les rouvrira à son prochain lancement.";

/// **Le dernier document jeté**, tant que Glucose est ouvert ; `regarde` : on l'avait sous les yeux.
pub struct DernierJete {
    jete: Jete,
    regarde: bool,
}

impl GlucoseApp {
    /// Y a-t-il ici quelque chose à jeter : un document, ou un travail qui n'a pas encore de nom ?
    pub(crate) fn se_jette(&self) -> bool {
        self.project_path.is_some() || self.disque.ecriture.is_some() || self.is_dirty()
    }

    /// **« Jeter ce document »**, celui qu'on regarde. Sans nom, il en prend un d'abord : c'est sous lui qu'on le retrouvera.
    pub(crate) fn jeter_ce_document(&mut self) {
        self.terminer_les_gestes_en_cours();
        self.consigner();
        if !self.se_jette() {
            return;
        }
        if self.project_path.is_none() && !self.ranger_dans_les_documents() {
            return;
        }
        if let Some(chemin) = self.project_path.clone() {
            self.jeter_le_document(&chemin);
        }
    }

    /// **Jette ce document**, et rend la liste, qui le dit et offre de le reprendre.
    pub(crate) fn jeter_le_document(&mut self, chemin: &Path) {
        let nom = nom_de(chemin);
        let ou = self.ou_vont_les_jetes();
        let regarde = self.project_path.as_deref() == Some(chemin);
        let pret = if regarde {
            self.fermer_pour_jeter()
        } else if crate::persist::verrou::ecrit_ailleurs(chemin) {
            Err(DEHORS.into())
        } else {
            Ok("")
        };
        let reste = *pret.as_ref().unwrap_or(&"");
        let fait = pret.and_then(|_| self.mettre_a_la_corbeille(chemin, regarde));
        let dit = match fait {
            Ok(partage) => {
                let suite = match partage {
                    None => "",
                    Some(Laisse::Continue) => LE_PARTAGE_CONTINUE,
                    Some(Laisse::EtJePeuxLArreter) => POUR_L_ARRETER,
                };
                format!("« {nom} » est {ou}.{suite}")
            }
            Err(e) => format!("« {nom} » n'est pas jeté : {e}."),
        };
        self.montrer_les_documents(Some(format!("{dit}{reste}")));
    }

    /// **Le document qu'on regarde se ferme d'abord**, tout écrit ; rend ce qu'il faut dire de ce qui reste à côté. Ce que ni son
    /// fichier ni un brouillon n'ont pris n'est qu'à l'écran : il reste ouvert.
    fn fermer_pour_jeter(&mut self) -> Result<&'static str, String> {
        self.terminer_les_gestes_en_cours();
        self.consigner();
        let reste = match &self.disque.ecriture {
            None if self.is_dirty() => return Err(EN_ATTENTE.into()),
            None => "",
            Some(e) => {
                e.synchroniser()?;
                if e.brouillon {
                    A_COTE
                } else {
                    ""
                }
            }
        };
        self.adopter_un_document_vierge();
        Ok(reste)
    }

    fn ou_vont_les_jetes(&self) -> &'static str {
        match self.ui.documents_ranges {
            true => "parmi les jetés",
            false => "à la corbeille de l'ordinateur",
        }
    }

    /// Rend le partage qu'il laisse. Refusé, celui qu'on regardait se rouvre.
    fn mettre_a_la_corbeille(
        &mut self,
        chemin: &Path,
        regarde: bool,
    ) -> Result<Option<Laisse>, String> {
        let attend = chemin_de_saisie(&self.disque.brouillons, chemin);
        let retenu =
            abri::chemin_des_textes(&attend).exists() || !abri::images_a_l_abri(&attend).is_empty();
        let fait = match retenu {
            true => Err(format!("{EN_ATTENTE}{OUVRE_LE}")),
            false if self.ui.documents_ranges => corbeille::ranger_parmi_les_jetes(chemin),
            false => corbeille::jeter(chemin),
        };
        let jete = match fait {
            Ok(jete) => jete,
            Err(e) => {
                if regarde {
                    self.open_from(chemin.to_path_buf());
                }
                return Err(e);
            }
        };
        self.disque.recents.oublier(chemin);
        self.retirer_de_la_liste(chemin);
        let partage = self.sa_salle_attend_a_cote(chemin, &jete.ou);
        self.disque.jete = Some(DernierJete { jete, regarde });
        Ok(partage)
    }

    /// Il ne se dit pas « introuvable » : on sait où il est.
    pub(crate) fn retirer_de_la_liste(&mut self, chemin: &Path) {
        if let Ok(mut liste) = self.disque.recenseur.la_liste() {
            liste.retain(|c| c.chemin != chemin);
            self.disque.recenseur.ecrire_la_liste(&liste);
        }
    }

    /// **Les dernières rangées de la liste des documents** : reprendre ce qu'on vient de jeter, puis sa fin de toujours.
    pub(crate) fn au_bas_de_la_liste(&self) -> Vec<(String, Reponse)> {
        let mut rangees = Vec::new();
        if self.ui.documents_ranges {
            match corbeille::les_jetes(&self.disque.documents).len() {
                0 => {}
                1 => rangees.push(("Un document jeté…".into(), LES_JETES)),
                n => rangees.push((format!("{n} documents jetés…"), LES_JETES)),
            }
            rangees.push(("Annuler".into(), Reponse::Annuler));
            return rangees;
        }
        if let Some(d) = &self.disque.jete {
            let nom = nom_de(&d.jete.dou);
            rangees.push((format!("Reprendre « {nom} »"), REPRENDRE));
        }
        rangees.push(("Parcourir ce PC…".into(), PARCOURIR));
        rangees
    }

    /// Une de ces rangées ; `false` si ce n'en est pas une.
    pub(crate) fn repondre_au_bas_de_la_liste(&mut self, reponse: Reponse) -> bool {
        match reponse {
            REPRENDRE => {
                if let Some(DernierJete { jete, regarde }) = self.disque.jete.take() {
                    self.reprendre_un_jete(jete, regarde);
                }
            }
            LES_JETES => self.montrer_les_jetes(),
            _ => return false,
        }
        true
    }

    /// **Le rend à sa place.** On l'avait sous les yeux, et rien ne l'a remplacé : on l'y revoit.
    fn reprendre_un_jete(&mut self, jete: Jete, regarde: bool) {
        let nom = nom_de(&jete.dou);
        let place = match jete.reprendre() {
            Ok(place) => place,
            Err(e) => {
                self.disque.jete = Some(DernierJete { jete, regarde });
                let ou = self.ou_vont_les_jetes();
                let dit = format!("« {nom} » n'a pas pu revenir, il est toujours {ou} : {e}.");
                return self.montrer_les_documents(Some(dit));
            }
        };
        self.sa_salle_revient(&jete.ou, &place);
        self.disque.recenseur.connaitre(&place);
        let rien_ici = self.project_path.is_none() && !self.is_dirty();
        if regarde && rien_ici {
            return self.open_from(place);
        }
        let dit = match place == jete.dou {
            true => format!("« {nom} » est revenu à sa place."),
            false => format!(
                "Son nom était pris : il est revenu, et s'appelle « {} ».",
                nom_de(&place)
            ),
        };
        self.montrer_les_documents(Some(dit));
    }

    /// **Les documents jetés**, au téléphone : toucher en reprend un.
    fn montrer_les_jetes(&mut self) {
        let mut jetes = corbeille::les_jetes(&self.disque.documents);
        let tous = jetes.len();
        jetes.truncate(MONTRES);
        let mut choix: Vec<(String, Reponse)> = jetes
            .iter()
            .enumerate()
            .map(|(i, j)| (nom_de(&j.dou), Reponse::Choix(i)))
            .collect();
        choix.push(("Les effacer pour de bon…".into(), VIDER));
        choix.push(("Retour".into(), Reponse::Annuler));
        let texte = match tous > MONTRES {
            true => {
                format!("Touche celui que tu veux reprendre. Les {MONTRES} derniers sur {tous}.")
            }
            false => "Touche celui que tu veux reprendre.".into(),
        };
        let question = Question {
            titre: "Jetés".into(),
            texte,
            choix,
            ..Default::default()
        };
        let ou = jetes.into_iter().map(|j| j.ou).collect();
        self.demander(question, Suite::Jetes(ou));
    }

    /// La réponse à leur fenêtre, ou à la question qui les efface.
    pub(crate) fn suivre_les_jetes(&mut self, suite: Suite, reponse: Reponse) {
        match (suite, reponse) {
            (Suite::Jetes(montres), r) => self.repondre_aux_jetes(&montres, r),
            (_, Reponse::Oui) => self.vider_les_jetes(),
            _ => self.choisir_un_document(),
        }
    }

    /// Sa réponse : celui qu'il reprend, tout effacer, ou la liste.
    pub(crate) fn repondre_aux_jetes(&mut self, montres: &[PathBuf], reponse: Reponse) {
        match reponse {
            VIDER => self.demander_de_vider(),
            Reponse::Choix(i) => {
                let tous = corbeille::les_jetes(&self.disque.documents);
                let vise = montres.get(i);
                match tous.into_iter().find(|j| Some(&j.ou) == vise) {
                    Some(jete) => self.reprendre_un_jete(jete, false),
                    None => self.choisir_un_document(),
                }
            }
            _ => self.choisir_un_document(),
        }
    }

    /// Le seul geste qui efface : il le dit, et Entrée ne le fait pas (POPUP-1).
    fn demander_de_vider(&mut self) {
        let jetes = corbeille::les_jetes(&self.disque.documents);
        let partages = match self.partages_a_arreter(jetes.iter().map(|j| &*j.ou)) {
            0 => String::new(),
            1 => "\n\nL'un d'eux est encore partagé : tu ne pourras plus l'arrêter.".into(),
            n => format!(
                "\n\n{n} d'entre eux sont encore partagés : tu ne pourras plus les arrêter."
            ),
        };
        let question = Question {
            titre: "Effacer les documents jetés ?".into(),
            texte: format!(
                "C'est définitif : eux, leur histoire et leurs images disparaissent de ce \
                 téléphone.{partages}"
            ),
            choix: vec![
                ("Effacer".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::ViderLesJetes);
    }

    fn vider_les_jetes(&mut self) {
        let jetes = corbeille::les_jetes(&self.disque.documents);
        let combien = jetes.len();
        let mut restent = 0;
        for j in &jetes {
            match std::fs::remove_file(&j.ou) {
                Ok(()) => self.oublier_la_salle_de_cote(&j.ou),
                Err(_) => restent += 1,
            }
        }
        let dit = match restent {
            0 => "Les documents jetés sont effacés.".to_string(),
            n => format!("{n} documents jetés sur {combien} n'ont pas pu s'effacer."),
        };
        self.montrer_les_documents(Some(dit));
    }
}

#[cfg(test)]
mod singe_tests;
#[cfg(test)]
pub(crate) mod tests;
