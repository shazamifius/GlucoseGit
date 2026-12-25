//! **PARTAGE-4 — à qui son rideau est ouvert** : la languette sous « revenir », dans un canevas partagé, le demande. Les refus sont
//! au noyau ; ici, ce qu'on en dit. Le reprendre : [`super::reprendre`].

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::{Ouverture, Retenue};

/// Les deux réponses, dans l'ordre où elles s'affichent.
const CHOIX: [(Ouverture, &str); 2] = [
    (Ouverture::MoiSeul, "Moi seul"),
    (Ouverture::Montre, "Tout le monde le voit, moi seul y écris"),
];

/// Ce que les autres garderont, et ce que rien n'empêche : une lettre n'est pas signée, et un Glucose d'avant ne connaît pas la
/// règle.
const GARDE: &str = "Ce que les autres auront reçu, ils pourront le garder, même si tu reprends ton rideau. Toi seul y \
                     écris, depuis cet appareil ; mais quelqu'un qui a le code « écrire » et un Glucose trop ancien ou \
                     modifié peut passer outre.";

/// **Ce que dit la question** : fermé, combien d'éléments partiraient ; ouvert, ce que les autres garderont.
fn ce_qui_partira(ouvert: Ouverture, elements: usize) -> String {
    let part = match (ouvert, elements) {
        (Ouverture::Montre, _) | (_, 0) => String::new(),
        (_, 1) => "Si tu l'ouvres, l'élément qu'il contient part chez les autres. ".into(),
        (_, n) => {
            format!("Si tu l'ouvres, les {n} éléments qu'il contient partent chez les autres. ")
        }
    };
    part + GARDE
}

/// **Pourquoi ce rideau ne s'ouvre pas maintenant** ; `anciens` : les présents dont le Glucose ne connaît pas la règle.
fn ce_qui_retient(retenue: Retenue, anciens: &[String]) -> String {
    match retenue {
        Retenue::LoinDeLaSalle => {
            "Ton rideau ne s'ouvre qu'une fois relié au canevas partagé.".into()
        }
        Retenue::SansMarque => "Ton rideau ne peut pas s'ouvrir : Glucose n'a pas pu garder sur ce disque de quoi \
                                reconnaître cet appareil."
            .into(),
        Retenue::SansPorte => "Ton rideau ne peut pas s'ouvrir : sa membrane est elle-même dans un rideau fermé, que \
                               les autres ne voient pas."
            .into(),
        Retenue::PasQueDesNoeuds => "Ton rideau ne peut pas s'ouvrir : il contient un dossier ou un autre rideau. Sors-les \
                                     d'abord : un rideau ouvert ne contient que des nœuds."
            .into(),
        Retenue::RienQueDesNoeuds => "Rien n'a changé : un rideau ouvert ne contient que des nœuds, ni dossier ni autre \
                                      rideau. Reprends-le d'abord, ou pose-les ailleurs."
            .into(),
        Retenue::OuvertDansUnRideau => "Rien n'a changé : les autres voient ce rideau, et sa membrane ne peut pas aller dans \
                                        un rideau. Reprends-le d'abord."
            .into(),
        Retenue::TropAncien => format!(
            "Ton rideau reste fermé : {} a un Glucose qui ne sait pas garder les rideaux ouverts. Mets-le à jour, \
             puis recommence.",
            anciens.join(", ")
        ),
        Retenue::RepriseDemandee => "Ton rideau attend d'être repris : tu ne peux pas y écrire, et il se fermera dès que \
                                     le canevas partagé aura répondu."
            .into(),
        Retenue::ReprendreLoinDeLaSalle => "Tu pourras reprendre ton rideau une fois reconnecté. Les autres le voient encore."
            .into(),
    }
}

/// Ce que lit qui retrouve fermés des rideaux qu'il avait ouverts.
fn refermes(combien: usize) -> Option<String> {
    let quoi = match combien {
        0 => return None,
        1 => "Un rideau que tu avais ouvert s'est refermé".to_string(),
        n => format!("{n} rideaux que tu avais ouverts se sont refermés"),
    };
    Some(format!(
        "{quoi} : le canevas partagé ne les montre plus. Tout ce que tu y avais écrit est resté ici, à toi seul."
    ))
}

/// Ce que lit qui partage une copie où d'autres appareils avaient ouvert des rideaux : ils n'y sont plus.
fn laisses(mut noms: Vec<String>, moi: Option<&str>) -> Vec<String> {
    noms.sort();
    let phrase = |siens: &[String]| {
        let qui = siens[0].as_str();
        let (quoi, partent) = match siens.len() {
            1 => ("un rideau".to_string(), "il ne part pas"),
            n => (format!("{n} rideaux"), "ils ne partent pas"),
        };
        let le = if siens.len() == 1 { "le" } else { "les" };
        match (moi == Some(qui), qui) {
            (true, _) => format!(
                "Tu avais ouvert {quoi} depuis un autre de tes appareils : {partent} avec cette copie, et tu ne {le} \
                 verras plus ici."
            ),
            (_, "") => format!("Un autre avait ouvert {quoi} : {partent} avec ta copie, et tu ne {le} verras plus."),
            _ => format!("{qui} avait ouvert {quoi} : {partent} avec ta copie, et tu ne {le} verras plus."),
        }
    };
    noms.chunk_by(|a, b| a == b).map(phrase).collect()
}

impl GlucoseApp {
    /// **Un clic sur la languette** : à qui ce rideau est ouvert ; la réponse d'Entrée est celle d'aujourd'hui, elle ne change
    /// rien. S'il ne peut ni s'ouvrir ni se reprendre, pourquoi, sans question dont une réponse serait vaine.
    ///
    /// Ce qu'on y tapait se valide d'abord : dès la réponse, il ne se lit plus que, et rien ne s'y écrirait.
    pub(crate) fn demander_a_qui_est_le_rideau(&mut self) {
        self.commit_editing();
        let tableau = self.store.project.active_board_id.clone();
        let Some(ouvert) = self.store.mon_rideau(&tableau) else {
            return;
        };
        let vers = match ouvert {
            Ouverture::MoiSeul => Ouverture::Montre,
            Ouverture::Montre => Ouverture::MoiSeul,
        };
        if self.dire_ce_qui_le_retient(&tableau, vers) {
            return;
        }
        let question = Question {
            titre: "Qui voit ton rideau ?".into(),
            texte: ce_qui_partira(ouvert, self.store.elements_du_rideau(&tableau)),
            choix: (CHOIX.iter().enumerate())
                .map(|(i, (o, nom))| {
                    let ici = if *o == ouvert { " (en ce moment)" } else { "" };
                    (format!("{nom}{ici}"), Reponse::Choix(i))
                })
                .collect(),
            focus: CHOIX.iter().position(|c| c.0 == ouvert).unwrap_or(0),
            ..Default::default()
        };
        self.demander(question, Suite::OuvrirMonRideau(tableau));
    }

    /// **Tout ce qui s'est fait est sur le disque**, attendu ; ou pourquoi il n'y est pas.
    pub(in crate::app) fn tout_ecrire(&mut self) -> Result<(), String> {
        self.s_assurer_d_un_fichier()?;
        self.consigner();
        match &self.disque.ecriture {
            Some(e) => e.synchroniser(),
            None => Err("aucun fichier".into()),
        }
    }

    /// Rend `true` si quelque chose le retient de changer, et l'a dit.
    fn dire_ce_qui_le_retient(&mut self, tableau: &str, vers: Ouverture) -> bool {
        let anciens = self.compter_les_glucose_anciens();
        let retenue = match vers {
            Ouverture::Montre => self.store.ce_qui_le_retient(tableau),
            Ouverture::MoiSeul => self.store.ce_qui_retient_sa_reprise(tableau),
        };
        let Some(retenue) = retenue else {
            return false;
        };
        (self.ui).show_toast_a_lire(ce_qui_retient(retenue, &anciens));
        self.sonder();
        true
    }

    /// Sa réponse : la languette, enfoncée ou non, dit le reste. Pendant la question, la salle a pu changer.
    pub(crate) fn ouvrir_mon_rideau(&mut self, tableau: &str, reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        let Some((a_qui, _)) = CHOIX.get(i) else {
            return;
        };
        if self.store.mon_rideau(tableau) == Some(*a_qui)
            || self.dire_ce_qui_le_retient(tableau, *a_qui)
        {
            return;
        }
        match a_qui {
            Ouverture::MoiSeul => {
                self.store.reprendre_mon_rideau(tableau);
            }
            Ouverture::Montre => {
                if let Err(e) = self.tout_ecrire() {
                    self.ui.show_toast_a_lire(format!(
                        "Ton rideau reste fermé : il ne s'ouvre qu'une fois enregistré, et le disque refuse ({e})."
                    ));
                    self.sonder();
                    return;
                }
                self.store.ouvrir_mon_rideau(tableau);
                self.garder_les_rideaux_choisis();
            }
        }
        self.sonder();
    }

    /// **Un état du passé qui ne se restaure pas** : le code d'ici ne fait que regarder, il changerait le rideau ouvert d'un
    /// autre appareil, ou l'histoire elle-même ne se défait pas.
    pub(crate) fn pourquoi_pas_restaure(&mut self) -> String {
        let raison = match self.store.rideau_refuse.take() {
            Some(_) => "il changerait un rideau ouvert depuis un autre appareil, qui seul y écrit",
            None if self.store.lecteur() => "ton code ne fait que regarder",
            None if self.store.rideau_retenu.take().is_some() => {
                "il mettrait un rideau ou un dossier dans un rideau ouvert, ou l'inverse ; reprends ton rideau d'abord"
            }
            None => "un geste de l'histoire ne se défait pas",
        };
        format!("Cet état ne se restaure pas : {raison} — le document est inchangé")
    }

    /// Pourquoi ce geste, ou ce rideau, est retenu.
    pub(crate) fn pourquoi_retenu(&mut self, retenue: Retenue) -> String {
        let anciens = self.compter_les_glucose_anciens();
        ce_qui_retient(retenue, &anciens)
    }

    /// **À qui est le rideau d'un geste refusé** (`qui` : son propriétaire, vide s'il ne se sait plus).
    pub(crate) fn seul_y_ecrit(&self, qui: &str) -> String {
        if qui.is_empty() {
            return "un rideau ouvert ne s'écrit que depuis l'appareil qui l'a ouvert".into();
        }
        match self.store.proprietaire.as_deref() == Some(qui) {
            true => "tu as ouvert ce rideau depuis un autre de tes appareils, et c'est là-bas qu'il s'écrit".into(),
            false => format!(
                "{qui} a ouvert ce rideau, et seul son appareil y écrit ou en retire la membrane"
            ),
        }
    }

    /// **Ce qu'il reste à dire des rideaux** : un geste refusé dans celui d'un autre appareil, les miens qui ont dû rester
    /// fermés ou se fermer, ceux que leur propriétaire a repris.
    pub(crate) fn dire_les_rideaux(&mut self) -> Option<String> {
        let refuse = self.store.rideau_refuse.take();
        let refuse = refuse.map(|qui| format!("Rien n'a changé : {}.", self.seul_y_ecrit(&qui)));
        let retenu = self.store.rideau_retenu.take();
        let retenu = retenu.map(|r| self.pourquoi_retenu(r));
        let reprises = self.suivre_les_reprises();
        let combien = std::mem::take(&mut self.store.rideaux_refermes);
        self.garder_les_rideaux_choisis();
        let refermes = refermes(combien.saturating_sub(reprises.faites));
        let laisses = laisses(
            std::mem::take(&mut self.store.rideaux_laisses),
            self.store.proprietaire.as_deref(),
        );
        let mut repris = (self.store.partage.as_mut())
            .map_or_else(Vec::new, |p| std::mem::take(&mut p.rideaux_repris));
        repris.sort();
        repris.dedup();
        let repris =
            (repris.iter()).map(|qui| format!("{qui} a repris son rideau : tu ne le vois plus."));
        let agents = &self.lancement.agents;
        let garde = (agents.partage.as_ref()).and_then(|cp| cp.dire_ce_qui_est_retenu());
        let phrases: Vec<String> = (garde.into_iter().chain(refuse).chain(retenu))
            .chain(reprises.phrase.map(str::to_string))
            .chain(refermes)
            .chain(laisses)
            .chain(repris)
            .collect();
        (!phrases.is_empty()).then(|| phrases.join("\n"))
    }

    /// Hors d'un canevas partagé : un rideau ouvert ailleurs y refuse encore, et le dit.
    pub(crate) fn dire_les_rideaux_d_ici(&mut self) {
        if let Some(phrase) = self.dire_les_rideaux() {
            self.ui.show_toast_a_lire(phrase);
            self.sonder();
        }
    }

    /// **Supprimer une membrane où un autre de mes appareils a ouvert un rideau** le demande d'abord : c'est peut-être un appareil
    /// perdu, c'est peut-être une erreur. Rend `true` si la question est posée.
    pub(crate) fn demander_avant_d_emporter(&mut self, tableau: &str) -> bool {
        let notes = self.store.selected_annotation_ids.clone();
        let (rideaux, elements) = self.store.rideaux_emportes(tableau, &notes);
        if rideaux == 0 {
            return false;
        }
        let quoi = match rideaux {
            1 => "un rideau ouvert".to_string(),
            n => format!("{n} rideaux ouverts"),
        };
        let contient = match elements {
            0 => "rien".to_string(),
            1 => "un élément".to_string(),
            n => format!("{n} éléments"),
        };
        let annuler = self.dire_annuler();
        let d_ici = match self.store.rideaux_d_ici_emportes(tableau, &notes) {
            0 => String::new(),
            1 => format!(" Ton rideau d'ici part aussi ; lui, {annuler} le rend."),
            n => format!(" Tes {n} rideaux d'ici partent aussi ; eux, {annuler} les rend."),
        };
        let question = Question {
            titre: "Retirer aussi le rideau de ton autre appareil ?".into(),
            texte: format!(
                "Cette suppression emporte {quoi} depuis un autre de tes appareils : {contient}, que plus personne ne \
                 verra ici : {annuler} ne le rendra pas. Si cet appareil revient, il le retrouve chez lui, fermé, avec tout \
                 ce qu'il y avait écrit.{d_ici}"
            ),
            choix: vec![
                ("Garder".into(), Reponse::Annuler),
                ("Retirer".into(), Reponse::Oui),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::EmporterUnRideau(tableau.to_string()));
        true
    }

    /// Sa réponse : oui, la sélection part, le rideau avec elle.
    pub(crate) fn emporter_un_rideau(&mut self, tableau: &str, oui: bool) {
        if oui {
            (self.store).en_l_emportant(|s| s.delete_selected(tableau));
        }
        self.sonder();
    }
}
#[cfg(test)]
#[path = "arrive_tard_tests.rs"]
mod arrive_tard_tests;
