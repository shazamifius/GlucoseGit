//! **Un code se donne quand sa salle existe** (PARTAGE-6). Le code se tire ici, avant tout réseau ; la salle, elle, naît quand son
//! créateur s'y relie. Donné plus tôt, il mènerait à un canevas qui n'est pas encore là.
//!
//! **Une salle connue garde ses codes hors ligne** : son existence ne dépend plus du réseau.

use super::{CanevasPartage, Entree, COPIER_ADMIN, COPIER_ECRIRE, COPIER_LIRE};
use super::{PARTAGER_ADMIN, PARTAGER_LIRE};
use crate::app::GlucoseApp;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{Reponse, Suite};

/// Ce que la fenêtre dit tant que la salle n'existe pas.
pub(super) const BIENTOT: &str =
    "Le code à donner paraîtra ici dès que ce Glucose sera relié : c'est la connexion qui crée le document partagé.";
/// Le code est prêt, et la fenêtre n'est plus là pour le montrer.
const PRET: &str = "Ton document est partagé : son code est prêt, dans « Collaborer ».";

/// Le code que promet ce « Partager ».
pub(super) fn code_voulu(partager: Reponse) -> Reponse {
    match partager {
        PARTAGER_LIRE => COPIER_LIRE,
        PARTAGER_ADMIN => COPIER_ADMIN,
        _ => COPIER_ECRIRE,
    }
}

/// Ce qu'un code copié permet, à qui l'a.
fn ce_qu_il_permet(bouton: Reponse) -> &'static str {
    match bouton {
        COPIER_ADMIN => "Code copié : garde-le pour tes appareils.",
        COPIER_LIRE => "Code copié : qui l'a regarde, sans rien toucher.",
        _ => "Code copié : qui l'a lit et écrit ici.",
    }
}

/// **Cette salle existe-t-elle ?** Elle a répondu, ce document y est ou l'a déjà connue, ou un autre l'administre.
pub(super) fn la_salle_existe(cp: &CanevasPartage) -> bool {
    let connue = cp.entree == Entree::Dedans || !cp.salle.is_empty() || cp.borne.retenue > 0;
    cp.a_tout_donne || connue || !cp.code.peut_administrer()
}

/// Ce que ce bouton copie, si la salle existe.
pub(super) fn code_a_copier(cp: &CanevasPartage, bouton: Reponse) -> Option<String> {
    match bouton {
        _ if !la_salle_existe(cp) => None,
        COPIER_ADMIN => cp.code.texte_admin(),
        COPIER_ECRIRE => cp.code.texte_ecrire(),
        COPIER_LIRE => Some(cp.code.texte_lire()),
        _ => None,
    }
}

impl GlucoseApp {
    /// Partage, et donne le code pour écrire : les épreuves des autres modules.
    #[cfg(test)]
    pub(crate) fn partager_ce_canevas(&mut self) {
        self.partager_pour_donner(COPIER_ECRIRE);
    }

    /// **« Copier le code… »**
    pub(super) fn copier_le_code(&mut self, bouton: Reponse) {
        let note = self.copier_et_dire(bouton);
        self.montrer_collaborer_avec(note);
    }

    /// Copie le code de ce bouton ; rend ce qui s'est passé.
    pub(super) fn copier_et_dire(&self, bouton: Reponse) -> Option<String> {
        let partage = self.lancement.agents.partage.as_ref();
        let texte = partage.and_then(|cp| code_a_copier(cp, bouton));
        texte.map(|t| self.copier_un_code(t, ce_qu_il_permet(bouton)))
    }

    /// Copie un code ; rend ce qui s'est passé, pour la question — le code lui-même s'il n'a pas pu
    /// se copier, à recopier à la main.
    fn copier_un_code(&self, code: String, copie_dit: &str) -> String {
        let copie =
            crate::interactions::presse_papiers::ouvrir().and_then(|mut a| a.ecrire(code.clone()));
        match copie {
            Ok(()) => copie_dit.into(),
            Err(e) => format!("Le code n'a pas pu se copier ({e}) ; le voici :\n{code}"),
        }
    }

    /// **La salle que ce Glucose vient de créer répond** : la fenêtre qui attendait donne le code, déjà copié. Fermée, ou à une
    /// autre page, elle ne revient pas d'elle-même, et rien ne se copie dans son dos : un mot dit où il est.
    pub(super) fn la_salle_est_nee(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        let Some(cp) = partage.filter(|cp| cp.entree == Entree::Partage) else {
            return;
        };
        let attend = match &self.ui.question {
            Some((q, Suite::Collaborer)) => q.texte.contains(BIENTOT),
            Some(_) => false,
            None => matches!(self.ui.onglets.menu, Some(MenuDesOnglets::Partager)),
        };
        if !attend {
            return self.ui.show_toast_a_lire(PRET);
        }
        let note = self.copier_et_dire(cp.a_donner);
        self.montrer_le_partage(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::salle::lien;
    use glucose_core::salle::code::Code;

    /// Ce Glucose vient de partager son canevas ; la salle n'a pas encore répondu.
    fn vient_de_partager(app: &mut GlucoseApp, code: Code, entree: Entree) {
        let qui = app.qui_je_suis("a11".into());
        let objets = std::sync::Arc::clone(&app.disque.objets);
        let (lien, _) = lien::d_epreuve();
        let cp = CanevasPartage::neuf(lien, code, qui, entree, objets);
        app.lancement.agents.partage = Some(cp);
        app.montrer_collaborer();
    }

    fn fenetre(app: &GlucoseApp) -> (String, usize) {
        let Some((q, Suite::Collaborer)) = &app.ui.question else {
            panic!("la fenêtre de Collaborer");
        };
        let copier = q.choix.iter().filter(|(l, _)| l.starts_with("Copier"));
        (q.texte.clone(), copier.count())
    }

    fn cp(app: &mut GlucoseApp) -> &mut CanevasPartage {
        app.lancement.agents.partage.as_mut().expect("partagé")
    }

    /// **Rien à copier tant que la salle n'a pas répondu, et la fenêtre dit pourquoi** ; dès qu'elle répond, la fenêtre qui
    /// attendait donne les codes.
    #[test]
    fn partage_6_le_code_attend_la_salle() {
        let mut app = GlucoseApp::new();
        vient_de_partager(&mut app, Code::neuf_administre([7; 32]), Entree::Partage);
        let (texte, copier) = fenetre(&app);
        assert!(texte.contains(BIENTOT), "{texte}");
        assert_eq!(copier, 0);
        for bouton in [COPIER_ADMIN, COPIER_ECRIRE, COPIER_LIRE] {
            assert_eq!(code_a_copier(cp(&mut app), bouton), None);
        }
        app.salle_a_jour(0);
        let (texte, copier) = fenetre(&app);
        assert!(!texte.contains(BIENTOT), "{texte}");
        assert!(texte.starts_with("Code copié") || texte.starts_with("Le code n'a pas pu"));
        assert_eq!(copier, 2, "celui de ses autres appareils est aux accès");
    }

    /// **La fenêtre fermée ne revient pas** : un mot dit que le code est prêt, une seule fois.
    #[test]
    fn partage_6_la_fenetre_fermee_ne_revient_pas() {
        let mut app = GlucoseApp::new();
        vient_de_partager(&mut app, Code::neuf_administre([7; 32]), Entree::Partage);
        app.ui.question = None;
        app.salle_a_jour(0);
        assert!(app.ui.question.is_none());
        assert_eq!(app.ui.toast_message(), Some(PRET));
        app.ui.show_toast("autre chose");
        app.salle_a_jour(3);
        assert_eq!(
            app.ui.toast_message(),
            Some("autre chose"),
            "le réseau revient"
        );
    }

    /// **Une salle déjà connue donne ses codes hors ligne**, et l'invité, le sien.
    #[test]
    fn partage_6_une_salle_connue_donne_ses_codes_hors_ligne() {
        let mut app = GlucoseApp::new();
        vient_de_partager(&mut app, Code::neuf_administre([7; 32]), Entree::Revient);
        assert!(!la_salle_existe(cp(&mut app)), "jamais vue");
        cp(&mut app).salle = "a11-1".into();
        assert!(la_salle_existe(cp(&mut app)));
        cp(&mut app).salle.clear();
        cp(&mut app).borne.retenue = 4;
        assert!(la_salle_existe(cp(&mut app)));
        vient_de_partager(&mut app, Code::neuf([7; 32]), Entree::Revient);
        assert_eq!(fenetre(&app).1, 2, "l'invité");
    }
}
