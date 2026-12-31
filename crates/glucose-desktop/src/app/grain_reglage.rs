//! **« Le grain de la lumière… »** (fiche 717), depuis la fenêtre des essais : ses quatre sortes, chacune dans son image, sa force
//! et sa taille. La fenêtre reste ouverte tant qu'on en change.

use crate::app::GlucoseApp;
use crate::essais::grain::Sorte;
use crate::essais::Essai;
use crate::renderer::essais::vignette;
use crate::ui::question::interrupteurs::{cote, Interrupteur};
use crate::ui::question::tuiles::Image;
use crate::ui::question::{Question, Reponse, Suite};

/// Après les quatre sortes, dont chacune répond son rang.
const FORCE: Reponse = Reponse::Choix(10);
const TAILLE: Reponse = Reponse::Choix(11);

impl GlucoseApp {
    /// Sa fenêtre ; `evidence`, ce qu'on vient de changer : Entrée le change encore.
    pub(super) fn montrer_le_grain(&mut self, evidence: Option<Reponse>) {
        let grain = self.ui.essais.grain;
        let cote = cote(self.ui.scale());
        let mut choix = Vec::new();
        let mut interrupteurs = Vec::new();
        for (rang, sorte) in Sorte::TOUTES.into_iter().enumerate() {
            let (mot, phrase) = sorte.dit();
            let montre = crate::essais::grain::Grain { sorte, ..grain };
            let image = vignette::de((Essai::Fenetre, montre), cote, &self.renderer.theme);
            let Some(image) = image else { continue };
            choix.push((mot.to_string(), Reponse::Choix(rang)));
            let interrupteur = Interrupteur {
                image: Image::nouvelle(image),
                phrase: phrase.to_string(),
                allume: grain.sorte == sorte,
            };
            interrupteurs.push((Reponse::Choix(rang), interrupteur));
        }
        choix.push((format!("Force : {}", grain.dit_la_force()), FORCE));
        choix.push((format!("Taille : {}", grain.dit_la_taille()), TAILLE));
        choix.push(("Retour aux essais".to_string(), Reponse::Non));
        let focus = choix.iter().position(|(_, r)| Some(*r) == evidence);
        let question = Question {
            titre: "Le grain de la lumière".into(),
            texte: "Il ne bouge jamais tout seul, et garde sa taille quand tu zoomes.".into(),
            focus: focus.unwrap_or(0),
            feuille: self.sous_la_bande(),
            choix,
            interrupteurs,
            ..Default::default()
        };
        self.demander(question, Suite::Grain);
    }

    /// Sa réponse : une seule sorte à la fois ; la force et la taille passent au cran suivant.
    pub(crate) fn repondre_au_grain(&mut self, reponse: Reponse) {
        let mut essais = self.ui.essais;
        let grain = &mut essais.grain;
        match reponse {
            FORCE => grain.force = grain.force.suivant(),
            TAILLE => grain.taille = grain.taille.suivant(),
            Reponse::Choix(rang) => match Sorte::TOUTES.get(rang) {
                Some(sorte) => grain.sorte = *sorte,
                None => return,
            },
            Reponse::Non => return self.montrer_les_essais(Some(super::essais_reglage::GRAIN)),
            _ => return,
        }
        self.prendre_les_essais(essais);
        self.montrer_le_grain(Some(reponse));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::grain::Cran;

    /// Le grain n'a sa ligne que si une lumière est allumée ; ce qu'on choisit se retient, et survit à « l'aspect d'hier ».
    #[test]
    fn essais_717_le_grain_se_choisit_et_se_retient() {
        let d = crate::epreuve::Dossier::nouveau("essais-717");
        let mut app = GlucoseApp::new();
        app.retrouver_les_reglages(d.to_path_buf());
        let en_a = |app: &GlucoseApp| {
            let q = &app.ui.question.as_ref().expect("une fenêtre").0;
            (q.choix.iter()).any(|(_, r)| *r == crate::app::essais_reglage::GRAIN)
        };
        app.montrer_les_essais(None);
        assert!(!en_a(&app), "rien n'est allumé");
        app.repondre_aux_essais(Reponse::Choix(0));
        assert!(en_a(&app));
        app.repondre_aux_essais(crate::app::essais_reglage::GRAIN);
        app.repondre_au_grain(Reponse::Choix(2));
        app.repondre_au_grain(FORCE);
        let choisi = app.ui.essais.grain;
        assert_eq!((choisi.sorte, choisi.force), (Sorte::Poudre, Cran::Plus));
        let allumes = |app: &GlucoseApp| {
            let q = &app.ui.question.as_ref().expect("une fenêtre").0;
            q.interrupteurs.iter().filter(|(_, i)| i.allume).count()
        };
        assert_eq!(allumes(&app), 1, "une seule sorte à la fois");
        app.repondre_au_grain(Reponse::Non);
        app.repondre_aux_essais(Reponse::Non);
        let mut autre = GlucoseApp::new();
        autre.retrouver_les_reglages(d.to_path_buf());
        assert!(!autre.ui.essais.un_seul());
        assert_eq!(autre.ui.essais.grain, choisi);
    }
}
