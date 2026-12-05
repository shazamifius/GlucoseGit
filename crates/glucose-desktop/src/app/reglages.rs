//! **« Réglages… »** : une seule fenêtre où l'on voit l'état de chaque réglage et d'où l'on ouvre
//! sa fenêtre. Aucun réglage n'y est recopié : chacun garde sa porte (palette, ou ici).

use crate::app::GlucoseApp;
use crate::mise_a_jour::cycle;
use crate::ui::question::{Question, Reponse, Suite};

const MISES_A_JOUR: Reponse = Reponse::Choix(0);
const COPIE: Reponse = Reponse::Choix(1);

impl GlucoseApp {
    /// La fenêtre : une ligne d'état par réglage, un bouton pour chacun.
    pub(crate) fn montrer_les_reglages(&mut self) {
        let maj = if cycle::retenue_coupee(&self.lancement.reglages) {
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
        let question = Question {
            titre: "Réglages".into(),
            texte: format!("{maj}\n{copie}"),
            choix: vec![
                ("Mises à jour…".to_string(), MISES_A_JOUR),
                ("Copie de secours en .md…".to_string(), COPIE),
                ("Fermer".to_string(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Reglages);
    }

    /// Sa réponse : ouvre la fenêtre du réglage choisi.
    pub(crate) fn repondre_aux_reglages(&mut self, reponse: Reponse) {
        match reponse {
            MISES_A_JOUR => self.montrer_les_mises_a_jour(None),
            COPIE => self.montrer_la_copie_md(None),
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
