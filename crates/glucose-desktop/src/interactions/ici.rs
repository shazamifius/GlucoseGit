//! **Ce que la main d'ici a posé** : un fichier du disque ne se lit que si cet appareil l'a posé,
//! jamais parce que le document le nomme. Le registre des objets ([`crate::persist::objets`]) le
//! tient pour les images ; deux listes de ce poste le retiennent d'un lancement à l'autre, pour ce
//! qui reste sur le disque : les vidéos gardées à côté, et les dossiers. **Posé ici veut dire posé
//! dans ce document** : un autre document qui nomme le même fichier n'en montre ni n'en sert rien.

use crate::app::collaborer::videos_posees::Registre;
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::miroir_disque::{images_par_tableau, reconcilier::vient_de, tableaux_du_disque};
use glucose_core::types::Project;
use std::collections::HashMap;
use std::path::{Component, Path};

/// Un dossier posé, dans son document : le tableau qui le montre, et son chemin.
fn dossier_de(tableau: &str, racine: &str) -> String {
    format!("{tableau}\t{racine}")
}

/// Ce dossier est-il l'un de ceux-là, ou dedans ? Un chemin qui remonte (`..`) ne l'est jamais.
fn est_dans(dossier: &str, racines: &[&str]) -> bool {
    let dossier = Path::new(dossier);
    !dossier.components().any(|c| c == Component::ParentDir)
        && racines.iter().any(|r| dossier.starts_with(r))
}

/// **Pourquoi ce chemin, écrit par un autre, ne s'ouvre pas** : rien, s'il peut se demander. Il ne se
/// regarde pas pour le savoir : un chemin de réseau donnerait déjà mon compte à son serveur.
fn refus_de_la_tuile(chemin: &str) -> Option<&'static str> {
    const PROGRAMMES: [&str; 32] = [
        "app", "appimage", "bash", "bat", "cmd", "com", "command", "cpl", "desktop", "exe", "fish",
        "hta", "jar", "js", "jse", "lnk", "mel", "msi", "pif", "pl", "ps1", "py", "pyw", "rb",
        "reg", "scr", "sh", "url", "vbe", "vbs", "wsf", "zsh",
    ];
    let reseau = chemin.starts_with(['/', '\\']) && chemin[1..].starts_with(['/', '\\']);
    if reseau || chemin.contains("://") {
        return Some("Elle mène à un autre ordinateur du réseau : Glucose ne l'ouvre pas.");
    }
    if chemin.contains(['"', '\n', '\r']) || !Path::new(chemin).is_absolute() {
        return Some("Ce n'est pas un chemin de cet ordinateur : Glucose ne l'ouvre pas.");
    }
    let nom = chemin.trim_end_matches(['.', ' ']).to_lowercase();
    let fin = nom.rsplit(['.', '/', '\\']).next().unwrap_or_default();
    PROGRAMMES
        .contains(&fin)
        .then_some("Elle mène à un programme posé par un autre : Glucose ne l'ouvre pas.")
}

impl GlucoseApp {
    /// **Le nom sous lequel ce poste retient ce document** : son fichier, ou son brouillon ; sans
    /// fichier encore, son identité.
    pub(crate) fn nom_du_document(&self) -> String {
        let Some(fichier) = self.disque.objets.document() else {
            return self.store.identite.clone();
        };
        let entier = std::path::absolute(&fichier).unwrap_or(fichier);
        entier.display().to_string()
    }

    /// L'une des deux listes de ce poste, pour ce document.
    pub(crate) fn registre(&self, fichier: &Path) -> Registre {
        Registre {
            fichier: fichier.to_path_buf(),
            document: self.nom_du_document(),
        }
    }

    /// **Le document a changé de fichier** : ce que la main d'ici y a posé le suit.
    pub(crate) fn ce_qui_est_pose_suit(&self, avant: &str, apres: &str) {
        if avant == apres {
            return;
        }
        crate::plateforme::accueil::suivre(avant, apres);
        let d = &self.disque;
        for fichier in [&d.videos_posees, &d.dossiers_poses, &d.scripts_poses] {
            let registre = Registre {
                fichier: fichier.clone(),
                document: avant.to_string(),
            };
            if let Err(e) = registre.suivre(apres) {
                crate::dire_erreur!("[Glucose] ce qui est posé ici ne suit pas : {e}");
            }
        }
    }

    /// **Les vidéos gardées à côté d'un document qu'on ajoute** : celles que la main d'ici y avait
    /// posées le sont ici aussi.
    pub(crate) fn reprendre_ses_videos(&self, projet: &Project, document: &Path) {
        let document = std::path::absolute(document).unwrap_or(document.to_path_buf());
        let la_bas = Registre {
            fichier: self.disque.videos_posees.clone(),
            document: document.display().to_string(),
        };
        for img in projet.toutes_les_images().filter(|i| i.video.a_cote) {
            if let Some(src) = img.src.as_deref().filter(|s| la_bas.est_posee(s)) {
                self.retenir_une_video_posee(src);
            }
        }
    }

    /// **La main d'ici a posé cette vidéo à côté** : elle se montre ici, et elle seule se servira
    /// entière à un autre appareil (fiche 239).
    pub(crate) fn retenir_une_video_posee(&self, src: &str) {
        self.disque.objets.laisser_dehors(src);
        if let Err(e) = self.registre(&self.disque.videos_posees).retenir(src) {
            crate::dire_erreur!("[Glucose] le registre des vidéos posées ne s'écrit pas : {e}");
        }
    }

    /// **La main d'ici a posé ce dossier du disque**, que ce tableau montre.
    pub(crate) fn retenir_un_dossier_pose(&self, tableau: &str, racine: &str) {
        self.disque.objets.retenir_des_dossiers([tableau]);
        let registre = self.registre(&self.disque.dossiers_poses);
        if let Err(e) = registre.retenir(&dossier_de(tableau, racine)) {
            crate::dire_erreur!("[Glucose] le registre des dossiers posés ne s'écrit pas : {e}");
        }
    }

    /// **La main d'ici a posé cette tuile** : son double-clic mène au fichier.
    pub(crate) fn retenir_une_tuile_posee(&self, chemin: &str) {
        self.retenir_un_dossier_pose("", chemin);
    }

    /// **Le double-clic d'une tuile** montre son fichier si ce poste l'a posée, ou si elle est d'un
    /// dossier qu'il a posé. Sinon, la question d'abord, avec le chemin entier.
    pub(crate) fn ouvrir_la_tuile(&mut self, chemin: &str) {
        let poses = self.registre(&self.disque.dossiers_poses);
        let d_ici = poses.est_posee(&dossier_de("", chemin))
            || (self.dossiers_d_ici().values()).any(|r| vient_de(chemin, r));
        if d_ici {
            return self.montrer_dans_l_explorateur(chemin);
        }
        let refus = refus_de_la_tuile(chemin);
        let mut choix = vec![("Annuler".into(), Reponse::Annuler)];
        if refus.is_none() {
            choix.push(("Montrer ce fichier".into(), Reponse::Oui));
        }
        let suite = refus.unwrap_or("Montrer ce fichier dans son dossier ?");
        let question = Question {
            titre: "Cette tuile n'a pas été posée ici".into(),
            texte: format!("{chemin}\n\n{suite}"),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::OuvrirLaTuile(chemin.to_string()));
    }

    /// **La réponse** : oui, c'est la main d'ici qui le demande, et elle ne se redemande pas.
    pub(crate) fn repondre_a_la_tuile(&mut self, chemin: &str, reponse: Reponse) {
        if reponse == Reponse::Oui && refus_de_la_tuile(chemin).is_none() {
            self.retenir_une_tuile_posee(chemin);
            self.montrer_dans_l_explorateur(chemin);
        }
    }

    /// Les dossiers du disque de ce document qui se lisent ici, par tableau : ceux qu'on a posés, et
    /// leurs sous-dossiers.
    fn dossiers_d_ici(&self) -> HashMap<&str, &str> {
        let mut dossiers = tableaux_du_disque(&self.store.project);
        let registre = self.registre(&self.disque.dossiers_poses);
        let poses: Vec<&str> = (dossiers.iter())
            .filter(|(t, r)| registre.est_posee(&dossier_de(t, r)))
            .map(|(_, r)| *r)
            .collect();
        dossiers.retain(|_, racine| est_dans(racine, &poses));
        dossiers
    }

    /// Le dossier que ce tableau montre se lit-il ici ?
    pub(crate) fn est_un_dossier_d_ici(&self, tableau: &str) -> bool {
        self.dossiers_d_ici().contains_key(tableau)
    }

    /// **Rend au registre ce qui vit sur ce disque et que ce poste a posé** : à l'ouverture d'un
    /// document, et quand un dossier vient d'être lu. Rien de tout cela ne se scelle ni ne part.
    pub(crate) fn reconnaitre_ce_qui_est_d_ici(&mut self) {
        let dossiers = self.dossiers_d_ici();
        self.disque
            .objets
            .retenir_des_dossiers(dossiers.keys().copied());
        let videos = self.registre(&self.disque.videos_posees);
        let mut d_ici = Vec::new();
        for (tableau, img) in images_par_tableau(&self.store.project) {
            let Some(src) = img.src.as_deref() else {
                continue;
            };
            let du_dossier = dossiers.get(tableau).is_some_and(|r| vient_de(src, r));
            if du_dossier || (img.video.a_cote && videos.est_posee(src)) {
                d_ici.push(src.to_string());
            }
        }
        for src in d_ici {
            if self.disque.objets.source(&src).is_none() {
                self.disque.objets.laisser_dehors(&src);
                self.renderer.magasin.octets_arrives(&src);
            }
        }
    }
}

#[cfg(test)]
mod tests;
