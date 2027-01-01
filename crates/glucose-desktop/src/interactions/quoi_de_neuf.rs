//! **Quoi de neuf, à sa main** (fiche 203 ; la note 19, « les mêmes droits » : `relais-parite-19`).
//!
//! Une IA qui revient demande `glucose_quoi_de_neuf` : ce que les autres ont changé depuis son
//! dernier geste, nœud par nœud. Lui avait la Time Machine — l'histoire entière, geste par geste,
//! sans marque de là où il s'était arrêté. Google Docs n'en fait pas plus (un point bleu « modifié
//! depuis votre dernière visite », puis l'historique) ; c'est ce qu'on demande à Confluence et à
//! ClickUp depuis des années.
//!
//! La commande « Quoi de neuf » (la palette) lit **la même chose que l'outil des IA**
//! ([`GlucoseApp::ce_qui_est_neuf`]) — depuis son dernier geste à lui, sur cet ordinateur —, en
//! **choisit** ce qui est encore sur ce tableau, le **cadre**, et dit en une phrase combien, par
//! qui, et ce qui est ailleurs ou retiré. Rien ne s'écrit : c'est un regard. Choisis, les nœuds
//! se suivent ensuite par les gestes ordinaires (F cadre, Échap rend la vue).

use crate::agents::executer::neuf::Nouvelles;
use crate::app::GlucoseApp;
use crate::commandes::Commande;

/// Ce qu'une lecture a trouvé, compté pour la phrase.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Compte {
    pub ici: usize,
    pub ailleurs: usize,
    pub retires: usize,
    pub qui: Vec<String>,
}

impl GlucoseApp {
    /// Ce que les autres ont changé, ou la plus ancienne réponse qu'il n'a pas lue.
    pub(crate) fn montrer_du_neuf(&mut self, commande: Commande) {
        match commande {
            Commande::ReponseSuivante => {
                self.aller_a_la_reponse_suivante();
            }
            _ => self.montrer_ce_qui_est_neuf(),
        }
    }

    /// **« Quoi de neuf »** : choisit et cadre ce que les autres ont changé sur ce tableau depuis
    /// son dernier geste, et le dit.
    pub(crate) fn montrer_ce_qui_est_neuf(&mut self) {
        // Sans fichier, pas d'histoire : la commande ne s'offre pas, et ne fait rien.
        if self.disque.ecriture.is_none() {
            return;
        }
        let phrase = match self.ce_qui_est_neuf(None) {
            Ok(nouvelles) => self.choisir_ce_qui_est_neuf(&nouvelles),
            Err(raison) => format!("Quoi de neuf : {raison}"),
        };
        self.ui.show_toast(phrase);
        self.sonder();
    }

    /// Choisit et cadre ce qui est neuf sur ce tableau ; rend la phrase qui le dit.
    fn choisir_ce_qui_est_neuf(&mut self, nouvelles: &Nouvelles) -> String {
        let board = self.store.project.active_board_id.clone();
        let (mut images, mut annotations, mut dossiers) = (Vec::new(), Vec::new(), Vec::new());
        let mut compte = Compte::default();
        for neuf in &nouvelles.neufs {
            for main in &neuf.par {
                let nom = main.strip_prefix("agent ").unwrap_or(main).to_string();
                if !compte.qui.contains(&nom) {
                    compte.qui.push(nom);
                }
            }
            if !neuf.apres {
                compte.retires += 1;
            } else if neuf.board != board {
                compte.ailleurs += 1;
            } else if self.store.image(&board, &neuf.id).is_some() {
                images.push(neuf.id.clone());
            } else if self.store.project.annotation(&board, &neuf.id).is_some() {
                annotations.push(neuf.id.clone());
            } else if self.store.id_exists(&neuf.id) {
                dossiers.push(neuf.id.clone());
            }
        }
        compte.ici = images.len() + annotations.len() + dossiers.len();
        if compte.ici > 0 {
            self.store.selected_image_ids = images.into();
            self.store.selected_annotation_ids = annotations.into();
            self.store.selected_folder_ids = dossiers.into();
            self.cadrer(true);
        }
        let depuis = (nouvelles.mon_dernier_geste)
            .and_then(crate::plateforme::heure::heure_locale)
            .map(|d| d.to_string());
        phrase(&compte, depuis)
    }
}

/// **La phrase qui le dit** : depuis quand, combien ici et par qui, puis ailleurs et retirés.
pub(crate) fn phrase(c: &Compte, depuis: Option<String>) -> String {
    let quand = depuis.map_or_else(
        || "Dans les derniers gestes".to_string(),
        |d| format!("Depuis ton dernier geste ({d})"),
    );
    if c.ici + c.ailleurs + c.retires == 0 {
        return format!("{quand} : rien de neuf");
    }
    let mut s = format!("{quand} : {} ici", changements(c.ici));
    if !c.qui.is_empty() {
        s.push_str(&format!(", par {}", c.qui.join(", ")));
    }
    if c.ailleurs > 0 {
        s.push_str(&format!(
            " ; {} sur d'autres tableaux",
            changements(c.ailleurs)
        ));
    }
    if c.retires > 0 {
        let r = if c.retires > 1 { "retirés" } else { "retiré" };
        s.push_str(&format!(
            " ; {} {r} (la Time Machine les montre)",
            c.retires
        ));
    }
    s
}

fn changements(n: usize) -> String {
    match n {
        0 => "aucun changement".to_string(),
        1 => "1 changement".to_string(),
        n => format!("{n} changements"),
    }
}

#[cfg(test)]
#[path = "quoi_de_neuf_tests.rs"]
mod tests;
