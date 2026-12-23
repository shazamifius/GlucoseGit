//! **Un poste géré par une organisation** (fiche 501) : ce que l'interface dit d'une sortie que l'administrateur a
//! coupée. Le bouton reste — disparu, on croirait à un défaut —, et dit qui l'a coupé au lieu de faire semblant.
//!
//! Rien ne se juge ici : la porte du réseau refuse d'elle-même ([`crate::plateforme::politique`]).

use super::GlucoseApp;
use crate::plateforme::politique::{self, Sortie};
use crate::ui::question::{Question, Reponse, Suite};

impl GlucoseApp {
    /// **Cette sortie est-elle coupée ?** Si oui, une fenêtre le dit, à la place de celle qu'on demandait.
    pub(crate) fn coupe_par_l_organisation(&mut self, sortie: Sortie) -> bool {
        let politique = politique::du_poste();
        if !politique.coupe(sortie) {
            return false;
        }
        let question = Question {
            titre: "Coupé par ton organisation".into(),
            texte: format!(
                "Ici, ton organisation a coupé {}. Glucose ne peut pas le rallumer : c'est à elle qu'il faut le \
                 demander.\n\n{}",
                sortie.en_clair(),
                politique.annonce().unwrap_or_default()
            ),
            choix: vec![("Fermer".into(), Reponse::Annuler)],
            ..Default::default()
        };
        self.demander(question, Suite::Reglages);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plateforme::politique::tests::jouer;

    /// Ce que l'interface offre de chaque sortie : la fenêtre dit qui l'a coupée ; permise, elle est celle d'avant.
    #[test]
    fn test_gere_1_chaque_bouton_d_une_sortie_coupee_dit_qui_l_a_coupee() {
        type Geste = fn(&mut GlucoseApp);
        let gestes: [(Sortie, Geste); 7] = [
            (Sortie::MisesAJour, |a| a.montrer_les_mises_a_jour(None)),
            (Sortie::Journal, GlucoseApp::revoir_la_telemetrie),
            (Sortie::Partage, |a| {
                a.repondre_a_collaborer(Reponse::Choix(0))
            }),
            (Sortie::IaDuNuage, GlucoseApp::montrer_la_porte_publique),
            (Sortie::IaDeGoogle, |a| a.montrer_l_api_publique(None)),
            (Sortie::IaDeGoogle, GlucoseApp::ouvrir_la_discussion),
            (Sortie::Plugins, |a| {
                a.demander_un_plugin(String::new(), None)
            }),
        ];
        let titre = |geste: Geste| {
            let mut app = GlucoseApp::new();
            geste(&mut app);
            app.ui.question.map(|(q, _)| (q.titre, q.texte))
        };
        for (sortie, geste) in gestes {
            let (t, texte) =
                jouer(&format!("{}=coupe", sortie.nom()), || titre(geste)).expect("une fenêtre");
            assert_eq!(t, "Coupé par ton organisation", "{sortie:?}");
            assert!(texte.contains(sortie.en_clair()), "{texte}");
            let avant = titre(geste);
            assert!(
                avant.is_some_and(|(t, _)| t != "Coupé par ton organisation"),
                "{sortie:?}"
            );
        }
    }

    #[test]
    fn test_gere_2_les_reglages_disent_que_le_poste_est_gere_et_un_reglage_illisible() {
        let texte = || {
            let mut app = GlucoseApp::new();
            app.montrer_les_reglages();
            app.ui.question.map(|(q, _)| q.texte).unwrap_or_default()
        };
        assert!(!texte().contains("géré"));
        assert!(jouer(
            "mises-a-jour=coupe",
            crate::mise_a_jour::cycle::coupee
        ));
        let gere = jouer("partage=coupe", texte);
        assert!(
            gere.contains("géré") && gere.contains("le canevas partagé"),
            "{gere}"
        );
        assert!(gere.contains("Mises à jour : actives"), "{gere}");
        let faute = jouer("tuot=coupe", texte);
        assert!(
            faute.contains("illisible") && faute.contains("ligne 1"),
            "{faute}"
        );
        assert!(
            faute.contains("Mises à jour : coupées par ton organisation"),
            "{faute}"
        );
    }
}
