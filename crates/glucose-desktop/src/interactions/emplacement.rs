//! **OUVRIR L'EMPLACEMENT DU DOCUMENT** (fiche 233 ; PureRef § 7) : le dossier du fichier de
//! l'utilisateur, dans l'explorateur du système. Un brouillon (un document sans nom) n'en a pas :
//! la commande ne s'offre pas.

use crate::app::GlucoseApp;
use crate::interactions::links::ouvrir_un_dossier;
use std::path::PathBuf;

impl GlucoseApp {
    /// Le dossier du fichier de l'utilisateur ; `None` pour un brouillon ou sans fichier.
    pub(crate) fn emplacement_du_document(&self) -> Option<PathBuf> {
        let e = self.disque.ecriture.as_ref().filter(|e| !e.brouillon)?;
        e.chemin.parent().map(PathBuf::from)
    }

    pub(crate) fn ouvrir_l_emplacement(&mut self) {
        let Some(dossier) = self.emplacement_du_document() else {
            return;
        };
        self.dire_si_rate(ouvrir_un_dossier(&dossier));
    }
}

#[cfg(test)]
mod tests {
    use crate::app::GlucoseApp;
    use crate::commandes::Commande;

    #[test]
    fn sans_fichier_a_lui_l_emplacement_ne_s_offre_pas() {
        let app = GlucoseApp::new();
        assert!(!app.s_applique(Commande::OuvrirLEmplacement));
    }

    /// Un document au fichier à lui offre son dossier ; un brouillon, non.
    #[test]
    fn emplacement_233_le_dossier_du_fichier_pas_celui_d_un_brouillon() {
        let dossier = std::env::temp_dir().join(format!("emplacement-233-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).expect("dossier");
        let mut brouillon = GlucoseApp::new();
        brouillon
            .naitre(dossier.join("b.glucose"), true, 1)
            .expect("naitre");
        assert_eq!(brouillon.emplacement_du_document(), None);
        assert!(!brouillon.s_applique(Commande::OuvrirLEmplacement));
        let mut app = GlucoseApp::new();
        app.naitre(dossier.join("doc.glucose"), false, 1)
            .expect("naitre");
        assert_eq!(
            app.emplacement_du_document().as_deref(),
            Some(dossier.as_path())
        );
        assert!(app.s_applique(Commande::OuvrirLEmplacement));
        let _ = std::fs::remove_dir_all(&dossier);
    }
}
