//! **« Couleur de la fenêtre… »** (fiche 731), depuis la fenêtre des essais : trois, chacune dans son image. La fenêtre reste ouverte
//! tant qu'on en change.

use crate::app::GlucoseApp;
use crate::essais::teinte::Teinte;
use crate::essais::Essai;
use crate::renderer::essais::vignette;
use crate::ui::question::interrupteurs::{cote, Interrupteur};
use crate::ui::question::tuiles::Image;
use crate::ui::question::{Question, Reponse, Suite};

impl GlucoseApp {
    /// Sa fenêtre ; `evidence`, celle qu'on vient de choisir.
    pub(super) fn montrer_la_teinte(&mut self, evidence: Option<Reponse>) {
        let essais = self.ui.essais;
        let cote = cote(self.ui.scale());
        let mut choix = Vec::new();
        let mut interrupteurs = Vec::new();
        for (rang, teinte) in Teinte::TOUTES.into_iter().enumerate() {
            let montre = (Essai::Fenetre, (essais.grain, teinte));
            let Some(image) = vignette::de(montre, cote, &self.renderer.theme) else {
                continue;
            };
            let (mot, phrase) = teinte.dit();
            choix.push((mot.to_string(), Reponse::Choix(rang)));
            let interrupteur = Interrupteur {
                image: Image::nouvelle(image),
                phrase: phrase.to_string(),
                allume: essais.teinte == teinte,
            };
            interrupteurs.push((Reponse::Choix(rang), interrupteur));
        }
        choix.push(("Retour aux essais".to_string(), Reponse::Non));
        let focus = choix.iter().position(|(_, r)| Some(*r) == evidence);
        let question = Question {
            titre: "La couleur de la fenêtre".into(),
            texte: "Pour voir la sienne, choisis un texte.".into(),
            focus: focus.unwrap_or(0),
            feuille: self.sous_la_bande(),
            choix,
            interrupteurs,
            ..Default::default()
        };
        self.demander(question, Suite::Teinte);
    }

    /// Sa réponse : une seule couleur à la fois.
    pub(crate) fn repondre_a_la_teinte(&mut self, reponse: Reponse) {
        let teinte = match reponse {
            Reponse::Choix(rang) => Teinte::TOUTES.get(rang),
            Reponse::Non => return self.montrer_les_essais(Some(super::essais_reglage::TEINTE)),
            _ => None,
        };
        let Some(teinte) = teinte else { return };
        let mut essais = self.ui.essais;
        essais.teinte = *teinte;
        self.prendre_les_essais(essais);
        self.montrer_la_teinte(Some(reponse));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La couleur n'a sa ligne que si la fenêtre est allumée ; ce qu'on choisit se retient, une seule à la fois.
    #[test]
    fn essais_731_la_couleur_de_la_fenetre_se_choisit_et_se_retient() {
        let d = crate::epreuve::Dossier::nouveau("essais-731");
        let mut app = GlucoseApp::new();
        app.retrouver_les_reglages(d.to_path_buf());
        let en_a = |app: &GlucoseApp| {
            let q = &app.ui.question.as_ref().expect("une fenêtre").0;
            (q.choix.iter()).any(|(_, r)| *r == crate::app::essais_reglage::TEINTE)
        };
        app.montrer_les_essais(None);
        assert!(!en_a(&app), "rien n'est allumé");
        app.repondre_aux_essais(Reponse::Choix(Essai::Fenetre as usize));
        assert!(en_a(&app));
        app.repondre_aux_essais(crate::app::essais_reglage::TEINTE);
        for (rang, teinte) in Teinte::TOUTES.into_iter().enumerate() {
            app.repondre_a_la_teinte(Reponse::Choix(rang));
            assert_eq!(app.ui.essais.teinte, teinte);
            let q = &app.ui.question.as_ref().expect("une fenêtre").0;
            let allumes: Vec<bool> = q.interrupteurs.iter().map(|(_, i)| i.allume).collect();
            assert_eq!(allumes, [rang == 0, rang == 1, rang == 2]);
        }
        app.repondre_a_la_teinte(Reponse::Non);
        assert!(en_a(&app), "de retour aux essais");
        let mut autre = GlucoseApp::new();
        autre.retrouver_les_reglages(d.to_path_buf());
        assert_eq!(autre.ui.essais.teinte, Teinte::Blanche);
    }
}
