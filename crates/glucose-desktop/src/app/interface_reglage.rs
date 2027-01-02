//! **« L'interface neuve »** (fiche 708) : six mots en bas, deux coins en haut, au lieu de la barre. Éteinte d'origine, retenue
//! d'un lancement à l'autre ; elle s'allume et s'éteint d'un geste, et rien ne change dans le document.

use super::minicarte_reglage::retenir;
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::neuve::Neuve;
use crate::ui::onglets::MenuDesOnglets;
use std::path::Path;

mod proposer;

/// Le fichier du réglage, et le mot qui l'allume.
const FICHIER: &str = "interface";
const NEUVE: &str = "neuve";

/// Le choix retenu ; absent ou illisible, c'est l'ancienne.
pub(crate) fn neuve_retenue(reglages: &Path) -> bool {
    let lu = match reglages.as_os_str().is_empty() {
        true => None,
        false => std::fs::read_to_string(reglages.join(FICHIER)).ok(),
    };
    lu.is_some_and(|t| t.trim() == NEUVE)
}

/// **Personne n'a encore choisi ici** : ni allumée, ni éteinte, ni remise à plus tard. Sans dossier où le retenir, on ne demande pas.
pub(crate) fn jamais_choisie(reglages: &Path) -> bool {
    !reglages.as_os_str().is_empty() && matches!(reglages.join(FICHIER).try_exists(), Ok(false))
}

/// Le nom d'un document tel qu'on le lit en haut : son fichier, sans son dossier ni son extension. Un document sans fichier à
/// lui n'en a pas encore.
fn nom_court(fichier: Option<&Path>) -> String {
    (fichier.and_then(Path::file_stem))
        .map_or_else(|| "Document".into(), |n| n.to_string_lossy().into_owned())
}

impl GlucoseApp {
    /// Pose ce choix, tout de suite.
    pub(super) fn poser_l_interface(&mut self, neuve: bool) {
        self.ui.neuve = neuve.then(Neuve::default);
    }

    /// L'autre interface, et retenue. Rien à annoncer : elle change sous ses yeux.
    pub(crate) fn basculer_l_interface(&mut self) {
        let neuve = self.ui.neuve.is_none();
        self.poser_l_interface(neuve);
        self.retenir_l_interface(neuve);
        self.tout_repeindre();
    }

    /// Ce choix revient au lancement suivant, et la neuve ne se propose plus. Rend faux, et le dit, s'il n'a pas pu se retenir.
    fn retenir_l_interface(&mut self, neuve: bool) -> bool {
        self.lancement.interface_a_proposer = false;
        let mot = if neuve { NEUVE } else { "ancienne" };
        let retenu = retenir(&self.lancement.reglages, FICHIER, mot);
        if let Err(e) = &retenu {
            (self.ui).show_alerte(format!("Ce choix ne sera pas retenu : {e}"));
        }
        retenu.is_ok()
    }

    /// Ce que dit « Partager » : relu tant qu'il est ouvert, le lien et ceux qui sont là changent sans qu'on touche rien.
    pub(crate) fn suivre_le_panneau_de_partage(&mut self) {
        self.demander_qui_a_acces();
        let dit = match self.ui.onglets.menu {
            Some(MenuDesOnglets::Partager) => Some(self.dire_le_partage()),
            Some(MenuDesOnglets::Inviter(i)) => Some(self.dire_l_invitation(i)),
            _ => None,
        };
        if let Some(n) = &mut self.ui.neuve {
            n.partager = dit;
        }
    }

    /// **Avant chaque image**, ce que l'interface montre et que l'application seule sait : s'il y a un document à jeter ; et pour la
    /// neuve, le nom du document, et s'il y a quelque chose à défaire — un texte qu'on écrit se défait aussi.
    pub(crate) fn suivre_l_interface_neuve(&mut self) {
        self.ui.se_jette = !self.ui.au_passe && self.se_jette();
        if self.ui.neuve.is_none() {
            return;
        }
        self.suivre_le_panneau_de_partage();
        let sien = self.disque.ecriture.as_ref().filter(|e| !e.brouillon);
        let nom = nom_court(sien.map(|e| e.chemin.as_path()));
        let lieu = match sien.and_then(|e| e.chemin.parent()?.file_name()) {
            Some(dossier) => {
                let dossier = dossier.to_string_lossy();
                format!("Rangé dans « {dossier} »{}.", self.taille_dite())
            }
            None => "Glucose le garde. Il n'a pas encore de nom.".to_string(),
        };
        let defaire = !self.ui.au_passe && self.s_applique(Commande::Annuler);
        // Pendant qu'on écrit, la loi dit toujours oui : ce texte-là a sa propre histoire.
        let refaire = !self.ui.au_passe
            && match self.editing_session {
                Some(_) => self.historique_du_texte.a_refaire(),
                None => self.s_applique(Commande::Retablir),
            };
        let copiable = self.s_applique(Commande::Copier);
        let reponses = match self.disque.voyage {
            Some(_) => 0,
            None => self.non_lus.reponses(),
        };
        let tableau = self
            .ui
            .neuve_etroite()
            .then(|| self.tableau_a_nommer())
            .flatten();
        if let Some(n) = &mut self.ui.neuve {
            n.reponses = reponses;
            n.tableau = tableau;
            (n.nom, n.lieu, n.defaire) = (nom, lieu, defaire);
            (n.refaire, n.copiable) = (refaire, copiable);
        }
    }

    /// Le nom du tableau qu'on regarde, s'il y en a plusieurs : seul, il n'apprend rien.
    fn tableau_a_nommer(&self) -> Option<String> {
        let mut combien = 0;
        let mut actif = None;
        for (_, nom, ouvert) in self.vu().onglets() {
            combien += 1;
            actif = actif.or(ouvert.then_some(nom));
        }
        actif.filter(|_| combien > 1).map(str::to_string)
    }

    /// « , 290.3 Mio » : la taille du document sur le disque, quand le menu du nom est ouvert pour la dire.
    fn taille_dite(&self) -> String {
        let ouvert = matches!(self.ui.onglets.menu, Some(MenuDesOnglets::Document(_)));
        let ecriture = self.disque.ecriture.as_ref().filter(|_| ouvert);
        let taille = ecriture.and_then(|e| std::fs::metadata(&e.chemin).ok());
        taille.map_or_else(String::new, |m| {
            format!(", {}", crate::persist::human_size(m.len() as usize))
        })
    }
}

#[cfg(test)]
#[path = "interface_reglage_tests.rs"]
mod tests;
