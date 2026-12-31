//! **« Réglages… »** : une seule fenêtre où l'on voit l'état de chaque réglage et d'où l'on ouvre
//! sa fenêtre. Aucun réglage n'y est recopié : chacun garde sa porte (palette, ou ici).

use super::moteur_reglage::{ESSAYER, GARDER, REVENIR};
use crate::app::GlucoseApp;
use crate::mise_a_jour::cycle;
use crate::plateforme::politique::{self, Sortie};
use crate::ui::question::{Question, Reponse, Suite};

const MISES_A_JOUR: Reponse = Reponse::Choix(0);
const COPIE: Reponse = Reponse::Choix(1);
const REDEMANDER: Reponse = Reponse::Choix(2);
pub(crate) const MINICARTE: Reponse = Reponse::Choix(3);
const SORTIR: Reponse = Reponse::Choix(4);
pub(super) const TEXTE_NU: Reponse = Reponse::Choix(9);
pub(super) const INTERFACE: Reponse = Reponse::Choix(10);
#[cfg(target_os = "linux")]
pub(super) const CERTIFICATS: Reponse = Reponse::Choix(5);

impl GlucoseApp {
    /// **Au lancement** : le dossier des réglages, et ceux que l'image lit.
    pub(crate) fn retrouver_les_reglages(&mut self, dossier: std::path::PathBuf) {
        self.ui.minicarte.taille = super::minicarte_reglage::retenue(&dossier);
        self.ui.minicarte.presence = super::minicarte_reglage::presence_retenue(&dossier);
        self.poser_le_texte_nu(super::texte_nu_reglage::retenu(&dossier));
        self.poser_l_interface(super::interface_reglage::neuve_retenue(&dossier));
        self.lancement.reglages = dossier;
    }

    /// La fenêtre : une ligne d'état par réglage, un bouton pour chacun.
    pub(crate) fn montrer_les_reglages(&mut self) {
        let politique = politique::du_poste();
        let maj = if politique.coupe(Sortie::MisesAJour) {
            "Mises à jour : coupées par ton organisation."
        } else if let Some(ailleurs) = self.lancement.mis_a_jour_ailleurs {
            ailleurs.en_bref()
        } else if cycle::retenue_coupee(&self.lancement.reglages) {
            "Mises à jour : coupées (aucune recherche à l'ouverture)."
        } else {
            "Mises à jour : actives (une recherche à l'ouverture)."
        };
        let copie = match &self.lancement.copie_md.dossier {
            Some(d) => format!(
                "Copie de secours en .md : allumée, dans « {} ».",
                d.display()
            ),
            None => "Copie de secours en .md : éteinte.".to_string(),
        };
        // Réparer un fichier abîmé : le bouton n'est là que s'il a quelque chose à faire.
        let seul = crate::persist::reparer::sans_demander(&self.lancement.reglages);
        let reparer = match seul {
            true => "Fichier abîmé : Glucose le répare sans demander (l'original est gardé).",
            false => "Fichier abîmé : Glucose demande avant de le réparer.",
        };
        let minicarte = self.pour_cent_de_la_minicarte();
        let presence = self.presence_de_la_minicarte();
        let (texte_nu, l_autre) = match self.lancement.texte_nu {
            true => (
                "allumé (sans papier, sauf le temps d'écrire)",
                "Remettre le papier des textes",
            ),
            false => ("éteint", "Essayer le texte nu"),
        };
        let mut choix = vec![
            ("Minicarte…".to_string(), MINICARTE),
            (l_autre.to_string(), TEXTE_NU),
            (self.l_autre_interface().to_string(), INTERFACE),
            ("Version et mises à jour…".to_string(), MISES_A_JOUR),
            ("Copie de secours en .md…".to_string(), COPIE),
        ];
        if seul {
            choix.push(("Redemander avant de réparer".to_string(), REDEMANDER));
        }
        // Au téléphone, les documents vivent dans l'application, et partent avec elle.
        let range = self.ui.documents_ranges && crate::plateforme::partager::disponible();
        let mut documents = "";
        if range {
            documents =
                "\nTes documents vivent dans Glucose : Android les efface s'il est désinstallé.";
            choix.push(("Garder mes documents hors de Glucose…".to_string(), SORTIR));
        }
        // Derrière un mandataire qui ouvre le chiffrement, et là seulement.
        #[cfg(target_os = "linux")]
        let certificats = super::certificats_reglage::dans_les_reglages(&mut choix);
        #[cfg(not(target_os = "linux"))]
        let certificats = "";
        let dessin = self.moteur_dans_les_reglages(&mut choix);
        choix.push(("Fermer".to_string(), Reponse::Annuler));
        let version = crate::mise_a_jour::origine::dite();
        let gere = politique.annonce().map(|a| a + "\n\n").unwrap_or_default();
        let question = Question {
            titre: "Réglages".into(),
            texte: format!(
                "{gere}{version}.\nMinicarte : {minicarte} % de sa taille d'origine ; se montre : {presence}.\nTexte nu : {texte_nu}.\n{maj}\n{copie}\n{reparer}{dessin}{certificats}{documents}"
            ),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Reglages);
    }

    /// Sa réponse : ouvre la fenêtre du réglage choisi.
    pub(crate) fn repondre_aux_reglages(&mut self, reponse: Reponse) {
        match reponse {
            MISES_A_JOUR => self.montrer_les_mises_a_jour(None),
            COPIE => self.montrer_la_copie_md(None),
            MINICARTE => self.montrer_la_minicarte(None),
            // La fenêtre se ferme : c'est le canevas qu'on veut voir.
            TEXTE_NU => self.basculer_le_texte_nu(),
            INTERFACE => self.basculer_l_interface(),
            SORTIR => self.sortir_tous_les_documents(),
            moteur @ (ESSAYER | GARDER | REVENIR) => self.changer_de_moteur(moteur),
            #[cfg(target_os = "linux")]
            CERTIFICATS => self.changer_les_certificats(),
            // La fenêtre revient : sa ligne dit le choix retenu (pas de message de plus).
            REDEMANDER => {
                let reglages = self.lancement.reglages.clone();
                match crate::persist::reparer::retenir_sans_demander(&reglages, false) {
                    Ok(()) => self.montrer_les_reglages(),
                    Err(e) => self
                        .ui
                        .show_alerte(format!("Ton choix n'a pas pu être retenu : {e}")),
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fenetre_dit_l_etat_de_chaque_reglage_et_ouvre_sa_fenetre() {
        let d = std::env::temp_dir().join(format!("glucose-reglages-{}", std::process::id()));
        let mut app = GlucoseApp::new();
        app.lancement.reglages = d.clone();
        app.montrer_les_reglages();
        let Some((q, Suite::Reglages)) = &app.ui.question else {
            panic!("la fenêtre des réglages");
        };
        assert!(q.texte.contains("Mises à jour : actives"), "{}", q.texte);
        let version = crate::mise_a_jour::origine::dite();
        assert!(q.texte.starts_with(&version), "{}", q.texte);
        assert!(
            q.texte.contains("Copie de secours en .md : éteinte"),
            "{}",
            q.texte
        );
        cycle::retenir_coupure(&d, true).expect("couper");
        app.montrer_les_reglages();
        let Some((q, _)) = &app.ui.question else {
            panic!("la fenêtre des réglages");
        };
        assert!(q.texte.contains("Mises à jour : coupées"), "{}", q.texte);
        app.repondre_aux_reglages(MISES_A_JOUR);
        assert!(matches!(app.ui.question, Some((_, Suite::MisesAJour))));
        app.repondre_aux_reglages(COPIE);
        assert!(matches!(app.ui.question, Some((_, Suite::CopieMd))));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Le mot « GLUCOSE », en haut à gauche, ouvre la fenêtre — par la souris, comme l'utilisateur.
    #[test]
    fn un_clic_sur_le_mot_glucose_ouvre_les_reglages() {
        use winit::dpi::PhysicalPosition;
        use winit::event::MouseButton;
        let mut app = GlucoseApp::new();
        let (w, h) = (1440.0, 900.0);
        app.handle_cursor_moved(PhysicalPosition::new(30.0, 22.0));
        app.handle_mouse_down(MouseButton::Left, w, h);
        app.handle_mouse_up(MouseButton::Left);
        assert!(
            matches!(app.ui.question, Some((_, Suite::Reglages))),
            "le clic sur GLUCOSE n'a pas ouvert les réglages"
        );
    }
}
