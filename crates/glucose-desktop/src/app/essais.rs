//! **« Essais… »**, dans les Réglages : ce qu'on essaie, à côté de ce qui marche. Rien de ce qu'on a imaginé ne se jette, rien ne
//! s'impose. Chacun s'allume et s'éteint d'un appui, sans relancer, et la fenêtre reste : on compare. Aucun ne change le document.
//!
//! **Ajouter un essai**, c'est ajouter une ligne à [`ESSAIS`] : son mot, sa phrase, s'il est allumé, comment le basculer.

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};

/// Un essai : ce qu'il dit, et ses deux gestes.
struct Essai {
    mot: &'static str,
    phrase: &'static str,
    allume: fn(&GlucoseApp) -> bool,
    basculer: fn(&mut GlucoseApp),
}

const ESSAIS: &[Essai] = &[
    Essai {
        mot: "L'interface neuve",
        phrase: "six mots en bas, le reste derrière le nom du document",
        allume: |app| app.ui.neuve.is_some(),
        basculer: GlucoseApp::basculer_l_interface,
    },
    Essai {
        mot: "Le texte nu",
        phrase: "les textes sans leur papier, sauf le temps d'écrire",
        allume: |app| app.lancement.texte_nu,
        basculer: GlucoseApp::basculer_le_texte_nu,
    },
];

impl GlucoseApp {
    /// La fenêtre ; `evidence` : l'essai qu'on vient de basculer, Entrée le rebascule.
    pub(crate) fn montrer_les_essais(&mut self, evidence: usize) {
        let etat = |e: &Essai| {
            if (e.allume)(self) {
                "allumé"
            } else {
                "éteint"
            }
        };
        let dits = ESSAIS
            .iter()
            .map(|e| format!("{} : {} ({}).", e.mot, etat(e), e.phrase));
        let texte = dits.collect::<Vec<_>>().join("\n");
        let bouton = |(i, e): (usize, &Essai)| {
            let geste = if (e.allume)(self) {
                "Éteindre"
            } else {
                "Essayer"
            };
            (format!("{geste} : {}", minuscule(e.mot)), Reponse::Choix(i))
        };
        let mut choix: Vec<_> = ESSAIS.iter().enumerate().map(bouton).collect();
        choix.push(("Fermer".to_string(), Reponse::Annuler));
        let question = Question {
            titre: "Essais".into(),
            texte: format!("{texte}\n\nRien ici ne change ton document."),
            choix,
            focus: evidence,
            ..Default::default()
        };
        self.demander(question, Suite::Essais);
    }

    /// Sa réponse : l'essai bascule, et la fenêtre revient.
    pub(crate) fn repondre_aux_essais(&mut self, reponse: Reponse) {
        let Reponse::Choix(rang) = reponse else {
            return;
        };
        if let Some(essai) = ESSAIS.get(rang) {
            (essai.basculer)(self);
            self.montrer_les_essais(rang);
        }
    }

    /// Combien sont allumés, pour la ligne des Réglages.
    pub(super) fn essais_allumes(&self) -> usize {
        ESSAIS.iter().filter(|e| (e.allume)(self)).count()
    }
}

fn minuscule(mot: &str) -> String {
    let mut lettres = mot.chars();
    lettres
        .next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(lettres).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Chaque essai s'allume, se dit allumé, et s'éteint** ; la fenêtre reste ouverte, le document ne bouge pas.
    #[test]
    fn essais_708_chacun_bascule_et_se_dit() {
        let mut app = GlucoseApp::new();
        let avant = app.store.project.clone();
        app.montrer_les_reglages();
        app.repondre_aux_reglages(crate::app::reglages::ESSAIS);
        for (rang, essai) in ESSAIS.iter().enumerate() {
            assert!(!(essai.allume)(&app), "{} : éteint d'origine", essai.mot);
            for allume in [true, false] {
                app.repondre_aux_essais(Reponse::Choix(rang));
                assert_eq!((essai.allume)(&app), allume, "{}", essai.mot);
                let Some((q, Suite::Essais)) = &app.ui.question else {
                    panic!("la fenêtre reste");
                };
                assert_eq!(q.focus, rang, "Entrée le rebascule");
                let mot = if allume { "allumé" } else { "éteint" };
                assert!(
                    q.texte.contains(&format!("{} : {mot}", essai.mot)),
                    "{}",
                    q.texte
                );
                assert_eq!(app.essais_allumes(), usize::from(allume));
            }
        }
        assert_eq!(app.store.project, avant);
    }
}
