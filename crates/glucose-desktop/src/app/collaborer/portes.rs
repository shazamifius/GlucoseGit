//! **Collaborer, une seule fenêtre** (demande du 26/11 : « interface
//! vraiment bordélique […] il faut que ce soit compréhensible » ; fiche 192). Les trois portes de
//! la fiche 154 faisaient un labyrinthe de trois étages, chacun avec « Retour » et « Fermer », et
//! Sécurité répétait les deux autres. Comme la fenêtre Partager de Figma, Miro ou Notion, tout ce
//! qui touche aux humains tient désormais dans une seule fenêtre : où en est le partage, qui est
//! là, les codes, son nom, l'accord des programmes de cette machine. Les IA du nuage ont leur
//! étage, un seul, dont le titre dit le chemin (« Collaborer › IA »). Toutes ses réponses passent
//! par [`GlucoseApp::repondre_a_collaborer`], « Retour » remonte.

use super::{
    acces, appareils, changer, donner, effacer, limiter, photos, photos_discretes, sautees,
    CanevasPartage, COPIER_ADMIN, COPIER_ECRIRE, COPIER_LIRE, NOMMER, PORTE, QUITTER,
};
use crate::app::GlucoseApp;
use crate::commandes::dire::majuscule;
use crate::ui::question::{Question, Reponse, Suite};

const IA: Reponse = Reponse::Choix(8);
const RETOUR: Reponse = Reponse::Choix(15);
const LES_IA_DU_NUAGE: Reponse = Reponse::Choix(16);
const LES_PROGRAMMES: Reponse = Reponse::Choix(17);

type Choix = (String, Reponse);

fn choix(libelle: &str, reponse: Reponse) -> Choix {
    (libelle.into(), reponse)
}

impl GlucoseApp {
    /// **« Collaborer »**, sa fenêtre.
    pub(crate) fn montrer_collaborer(&mut self) {
        self.montrer_collaborer_avec(None);
    }

    /// **La fenêtre de Collaborer** : seul, partager ou rejoindre ; partagé, où en est la salle,
    /// qui est là, les codes, quitter — puis son nom, les IA, les programmes de cette machine.
    /// Avec ce qui vient d'avoir lieu en tête (un code copié, un partage qui n'a pas pu se
    /// faire) : ce qu'on a fait se dit là où on l'a fait.
    pub(crate) fn montrer_collaborer_avec(&mut self, note: Option<String>) {
        let seul = (self.lancement.agents.partage.is_none()).then(|| self.seul());
        let (partage, mut liste) = match &self.lancement.agents.partage {
            None => seul.unwrap_or_default(),
            Some(cp) => {
                let mut liste = Vec::new();
                let existe = donner::la_salle_existe(cp);
                if existe && cp.code.peut_administrer() {
                    liste.push(choix("Copier le code pour administrer", COPIER_ADMIN));
                }
                if existe && appareils::gere_les_codes(cp) {
                    if cp.code.peut_ecrire() {
                        liste.push(choix("Copier le code pour y travailler", COPIER_ECRIRE));
                    }
                    liste.push(choix("Copier le code pour regarder", COPIER_LIRE));
                    if cp.code.peut_ecrire() {
                        liste.push(choix("Changer les codes…", changer::CHANGER));
                    }
                }
                if cp.code.peut_administrer() {
                    liste.push(choix("Limiter le lien…", limiter::LIMITER));
                }
                if effacer::peut_effacer(cp) {
                    liste.push(choix(
                        "Effacer ce partage de notre serveur…",
                        effacer::EFFACER,
                    ));
                }
                liste.push(choix("Quitter le partage", QUITTER));
                (self.etat_du_partage(cp), liste)
            }
        };
        liste.extend([
            choix("Ton nom et ta couleur…", NOMMER),
            choix("Les accès à ce document…", acces::ACCES),
            choix("Ce que disent tes photos…", photos_discretes::PHOTOS),
            choix("IA…", IA),
            choix("Les programmes de cette machine…", LES_PROGRAMMES),
            choix("Fermer", Reponse::Annuler),
        ]);
        // Le téléphone n'a pas de porte aux programmes : ni sa phrase ni son bouton (🐞 45).
        let porte = !cfg!(target_os = "android");
        liste.retain(|(_, r)| porte || *r != LES_PROGRAMMES);
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.etat_affiche.clone_from(&partage);
        }
        let mut texte = format!("{partage}\n\nIA : {}.", self.etat_des_ia());
        if porte {
            texte.push_str(&format!(
                "\n\nProgrammes de cette machine (Claude Code, par glucose --mcp) : {}",
                self.les_programmes()
            ));
        }
        if let Some(n) = note {
            texte = format!("{n}\n\n{texte}");
        }
        let question = Question {
            titre: "Collaborer".into(),
            texte,
            choix: liste,
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// **La fenêtre ouverte dit toujours l'état d'à présent** (🐞 43) : « Il se relie… » devient
    /// « Relié. » sans qu'on la ferme et la rouvre. Seule la page principale du partage se récrit ;
    /// ce qu'on y a lu en tête (un code copié) reste.
    pub(super) fn rafraichir_la_fenetre_collaborer(&mut self) {
        let Some((q, Suite::Collaborer)) = &self.ui.question else {
            return;
        };
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return;
        };
        if !q.choix.iter().any(|(_, r)| *r == QUITTER) {
            return;
        }
        let nouveau = self.etat_du_partage(cp);
        if nouveau == cp.etat_affiche || !q.texte.contains(&cp.etat_affiche) {
            return;
        }
        let texte = q.texte.replacen(&cp.etat_affiche, &nouveau, 1);
        if let Some((q, _)) = self.ui.question.as_mut() {
            q.texte = texte;
        }
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.etat_affiche = nouveau;
        }
        self.sonder();
    }

    /// **Collaborer › IA** : la porte MCP du nuage et l'API publique, chacune ouvrant sa fenêtre
    /// — et sa mise en garde —, et qui a la porte, à qui la retirer.
    pub(super) fn montrer_les_ia_de_collaborer(&mut self) {
        let texte = format!(
            "{}.\n\nL'accès d'une IA : Claude.ai, ou une autre IA de l'extérieur (MCP), entre après ton accord ; elle ne voit que le document ouvert. {}\n\nGemini, l'IA de Google : elle te répond dans un tiroir et travaille dans ce document, avec ta propre clé.\n\nChaque geste d'une IA est signé de son nom et s'annule par {}.",
            majuscule(&self.etat_des_ia()),
            self.qui_a_la_porte(),
            self.dire_annuler()
        );
        let question = Question {
            titre: "Collaborer › IA".into(),
            texte,
            choix: vec![
                choix("L'accès d'une IA…", PORTE),
                choix("Parler à Gemini, avec ta clé…", super::api::MENU),
                choix("Les IA en ligne…", LES_IA_DU_NUAGE),
                choix("Retour", RETOUR),
                choix("Fermer", Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// Les réponses de la fenêtre et de son étage IA ; les autres,
    /// [`GlucoseApp::repondre_a_collaborer`] les a déjà prises.
    pub(super) fn repondre_aux_portes(&mut self, reponse: Reponse) {
        match reponse {
            IA => self.montrer_les_ia_de_collaborer(),
            acces::ACCES => self.montrer_les_acces(),
            acces::LA_PORTE_DU_CANEVAS => self.montrer_la_porte_du_canevas(""),
            autre if self.repondre_a_qui_entre(autre) => {}
            autre if self.retirer_l_ia_des_acces(autre) => {}
            changer::CHANGER => self.demander_de_changer_les_codes(),
            changer::CHANGER_VRAIMENT => self.changer_les_codes(),
            limiter::LIMITER => self.demander_de_limiter_le_lien(),
            autre if self.limiter_le_lien(autre) => {}
            autre if self.regler_les_photos(autre) => {}
            autre if self.effacer_du_relais(autre) => {}
            RETOUR => self.montrer_collaborer(),
            LES_IA_DU_NUAGE => self.montrer_les_ia(),
            LES_PROGRAMMES => self.demander_a_oublier_les_agents(),
            _ => {}
        }
    }

    /// Les programmes de cette machine qui ont son accord, en une phrase.
    fn les_programmes(&self) -> String {
        let accord = self.qui_a_ton_accord();
        let mut dit = if accord.is_empty() {
            "aucun n'a ton accord.".to_string()
        } else {
            format!("ont ton accord : {}.", accord.join(", "))
        };
        if let Some(attente) = self.qui_attend_ta_reponse() {
            dit.push_str(&format!(" {attente} attend ta réponse."));
        }
        dit
    }

    /// Le lien, en une phrase.
    pub(super) fn ou_en_est_le_lien(&self, cp: &CanevasPartage) -> String {
        use crate::agents::publique::lien::EtatDuLien;
        match cp.lien.etat() {
            EtatDuLien::Relie if cp.entree.attend() => "Relié ; le document arrive…".into(),
            EtatDuLien::Relie => "Relié.".to_string(),
            EtatDuLien::EnRoute => "Il se relie…".to_string(),
            EtatDuLien::Hors(r) => dire_hors_ligne(&r),
        }
    }

    /// Le canevas partagé : le lien, son nom, qui est là, les photos qui attendent, ce que son
    /// code permet.
    fn etat_du_partage(&self, cp: &CanevasPartage) -> String {
        let lien = self.ou_en_est_le_lien(cp);
        let pouvoir = if cp.code.peut_ecrire() {
            ""
        } else {
            "\n\nTon code ne fait que regarder : tu vois tout, tu ne modifies rien."
        };
        let bientot = match donner::la_salle_existe(cp) {
            true => String::new(),
            false => format!("\n\n{}", donner::BIENTOT),
        };
        let pleine = match cp.pleine {
            true => format!("\n\n{}", sautees::plein(cp)),
            false => String::new(),
        };
        let photos = self.photos_en_attente();
        let avec = avec(cp);
        format!(
            "{lien} Tu es « {} ».{bientot}{pleine}\n\n{avec}{photos}{pouvoir}",
            cp.qui.nom
        )
    }

    fn photos_en_attente(&self) -> String {
        photos::en_attente(&self.store.project, &self.disque.objets)
            .map_or_else(String::new, |p| format!("\n\n{p}"))
    }

    /// La porte du nuage et la clé Google, en une ligne.
    fn etat_des_ia(&self) -> String {
        let porte = match self.lancement.agents.publique {
            Some(_) => "l'accès des IA est ouvert",
            None => "l'accès des IA est fermé",
        };
        let cle = match self.cle_google() {
            Some(_) => "ta clé Google est branchée",
            None => "aucune clé Google n'est branchée",
        };
        format!("{porte} ; {cle}")
    }
}

/// Qui est là avec soi.
fn avec(cp: &CanevasPartage) -> String {
    let noms: Vec<&str> = cp.presents().iter().map(|p| p.nom.as_str()).collect();
    if noms.is_empty() {
        "Personne d'autre pour l'instant.".to_string()
    } else {
        format!("Avec : {}.", noms.join(", "))
    }
}

#[cfg(test)]
mod tests;

/// **Pas relié, et ce qu'on peut y faire.** Un refus de la salle (403) ne se répare pas en
/// attendant : elle est fermée, son lien a expiré (fiche 255), ou le code n'est pas le bon.
fn dire_hors_ligne(raison: &str) -> String {
    if raison.contains(" 403") {
        return "Ce code n'ouvre plus ce document : le partage est arrêté, le code a expiré, ton accès a été \
                retiré, ou il manque une lettre. « Quitter le partage », puis demande un code neuf."
            .to_string();
    }
    crate::plateforme::websocket::plein::dire(raison, crate::app::agents::a_present())
        .unwrap_or_else(|| format!("Pas relié ({raison}). Ce que tu écris reste ici, et partira dès que le lien revient."))
}
