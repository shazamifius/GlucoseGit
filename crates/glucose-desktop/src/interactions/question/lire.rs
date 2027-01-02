//! **Tourner les pages d'une question** (LIRE-1) : la suite de son texte, ses autres réponses. Rien n'est répondu.

use crate::app::GlucoseApp;
use crate::ui::question::{placer, reponse_en_evidence, Placee, Reponse};

impl GlucoseApp {
    /// La question, telle que l'écran la montre.
    fn question_placee(&self) -> Option<Placee> {
        let (question, _) = self.ui.question.as_ref()?;
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let screen = self.screen_frame(largeur, hauteur);
        let ecran = self.ui.ecran_de_la_question((screen.width, screen.height));
        let typo = &self.renderer.typography;
        Some(placer(question, typo, ecran, screen.scale))
    }

    /// Tourne la page que cette réponse demande ; rend `false` si elle n'en demande aucune. Arrivé à la fin du texte,
    /// il est lu : la même question, reposée après un réglage, ne le redemande pas.
    pub(super) fn tourner_la_page(&mut self, reponse: Option<Reponse>) -> bool {
        let Some((question, _)) = &mut self.ui.question else {
            return false;
        };
        match reponse {
            Some(Reponse::Montrer(rang)) => (question.focus, question.defilee) = (rang, true),
            Some(Reponse::LireLaSuite(lues)) => question.lues = lues,
            _ => return false,
        }
        let fini = self.question_placee().is_some_and(|p| p.montre_la_fin());
        if let (true, Some((question, _))) = (fini, &mut self.ui.question) {
            question.lu = true;
            self.ui.texte_lu.clone_from(&question.texte);
        }
        true
    }

    /// **Entrée, quand la réponse en évidence attend qu'on ait lu** : elle montre la suite du texte. S'il ne tient pas
    /// du tout, elle ne fait rien. Rend `true` si la réponse attendait.
    pub(super) fn lire_avant_d_accorder(&mut self) -> bool {
        let Some(placee) = self.question_placee() else {
            return false;
        };
        let evidence = (self.ui.question.as_ref()).and_then(|(q, _)| reponse_en_evidence(q));
        if !evidence.is_some_and(|r| placee.eteintes.contains(&r)) {
            return false;
        }
        self.tourner_la_page(placee.suite.map(|(_, suite)| suite));
        self.sonder();
        true
    }

    /// **Page suivante** montre la suite du texte, quelle que soit la réponse en évidence.
    pub(super) fn lire_la_suite(&mut self) {
        let suite = (self.question_placee()).and_then(|p| p.suite.map(|(_, suite)| suite));
        self.tourner_la_page(suite);
    }
}
