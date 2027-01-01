//! La question du mandataire qui ouvre le chiffrement, et sa ligne dans « Réglages » (fiche 530 § 5).

use super::*;
use crate::mise_a_jour::cycle::{Cause, Source, Veille};
use crate::mise_a_jour::installation::Installation;
use crate::mise_a_jour::version::Version;
use crate::plateforme::certificats::{retenu, tests::Poste};
use std::sync::Arc;

fn application(poste: &Poste) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.lancement.reglages = poste.reglages().to_path_buf();
    app
}

/// La fenêtre « Réglages » : son texte, et le libellé du bouton des certificats.
fn reglages(app: &mut GlucoseApp) -> (String, Option<String>) {
    app.montrer_les_reglages();
    let Some((q, Suite::Reglages)) = &app.ui.question else {
        panic!("la fenêtre des réglages");
    };
    let bouton = q.choix.iter().find(|(_, r)| *r == CERTIFICATS);
    (q.texte.clone(), bouton.map(|(l, _)| l.clone()))
}

/// **Elle attend son tour, vient une fois, et Entrée n'y accorde rien** (🐞 433) : rien n'est alors cru ni retenu.
#[test]
fn mandataire_530_la_question_attend_son_tour_et_entree_refuse() {
    let poste = Poste::qui_propose();
    let mut app = application(&poste);
    app.montrer_les_reglages();
    app.suivre_les_certificats();
    assert!(
        matches!(app.ui.question, Some((_, Suite::Reglages))),
        "elle ne chasse pas une question ouverte"
    );
    app.ui.question = None;
    app.suivre_les_certificats();
    let Some((q, Suite::Certificats)) = &app.ui.question else {
        panic!("la question des certificats");
    };
    for vrai in ["et leurs clés", "documents partagés restent chiffrés"] {
        assert!(q.texte.contains(vrai), "{}", q.texte);
    }
    crate::interactions::question::tests::entree_n_y_fait_rien(&mut app);
    app.repondre_a_la_question(Some(Reponse::Annuler));
    app.suivre_les_certificats();
    assert!(app.ui.question.is_none(), "une fois par session");
    assert!(!retenu(poste.reglages()));
}

/// **Oui se retient, se lit dans « Réglages », et s'y défait** ; le bouton y repose alors la question.
#[test]
fn mandataire_530_le_choix_se_voit_et_se_defait_dans_les_reglages() {
    let poste = Poste::qui_propose();
    let mut app = application(&poste);
    app.suivre_les_certificats();
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(retenu(poste.reglages()));
    let (texte, bouton) = reglages(&mut app);
    assert!(texte.contains("croit ceux de cet ordinateur"), "{texte}");
    assert!(bouton.is_some_and(|b| b.starts_with("Ne plus croire")));
    app.repondre_a_la_question(Some(CERTIFICATS));
    assert!(!retenu(poste.reglages()));
    let (texte, bouton) = reglages(&mut app);
    assert!(texte.contains("ne croit que les siens"), "{texte}");
    assert!(bouton.is_some_and(|b| b.starts_with("Croire")));
    app.repondre_a_la_question(Some(CERTIFICATS));
    let Some((question, Suite::Certificats)) = &app.ui.question else {
        panic!("la question se repose");
    };
    let evidence = crate::ui::question::reponse_en_evidence(question);
    assert_eq!(evidence, Some(Reponse::Annuler), "Entrée y dit « Non »");
}

/// Là où aucun mandataire n'a rien demandé, « Réglages » n'en parle pas.
#[test]
fn mandataire_530_les_reglages_se_taisent_sans_mandataire() {
    let (texte, bouton) = reglages(&mut GlucoseApp::new());
    assert!(!texte.contains("Certificats"), "{texte}");
    assert_eq!(bouton, None);
}

/// La vérification qui avait échoué repart d'elle-même après son accord.
#[test]
fn mandataire_530_la_mise_a_jour_se_reessaie_apres_son_accord() {
    let poste = Poste::qui_propose();
    let mut app = application(&poste);
    let source = Source {
        adresse: "http://127.0.0.1:1/latest.json".into(),
        courante: Version::courante(),
        cle: String::new(),
    };
    let installeurs = poste.reglages().join("installeurs");
    let veille = Veille::commencer_a(source, installeurs, Arc::new(|| {}), Installation::Nix);
    app.lancement.mise_a_jour = Some(veille);
    app.ui.mise_a_jour = Some(Ligne::Injoignable(Cause::Reseau));
    app.repondre_aux_certificats(Reponse::Annuler);
    assert_ne!(app.ui.mise_a_jour, Some(Ligne::Verifie), "sans accord");
    app.repondre_aux_certificats(Reponse::Oui);
    assert_eq!(app.ui.mise_a_jour, Some(Ligne::Verifie));
}
