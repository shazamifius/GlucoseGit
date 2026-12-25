//! TUES-1 — **une adresse refusée ne rouvre plus la question** : ses demandes se refusent, se comptent dans la
//! liste, et l'utilisateur seul lui rend le droit de demander.

use super::question::{d_avant, demander_la_porte, meta, ouverte};
use super::*;
use crate::agents::publique::oauth::{self, Client};
use crate::interactions::question::tests::repondre;
use crate::ui::question::{Famille, Question, Reponse as Touche, Suite};
use std::time::Instant;

const LAISSER: Touche = Touche::De(Famille::AdresseRefusee, 0);

/// La même adresse, sous une autre identité et un autre nom : elle s'inscrit comme elle veut.
fn deguisee(n: usize) -> Client {
    Client {
        id: format!("dcr:{n}"),
        nom: format!("Autre {n}"),
        hote: ["meta.ai", "meta.ai."][n % 2].into(),
        ..meta()
    }
}

fn autre() -> Client {
    Client {
        id: "https://claude.ai/mcp".into(),
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        retour: "https://claude.ai/retour".into(),
    }
}

/// Ce que la page de l'IA lit de sa demande.
fn lu_par_la_page(porte: &Porte, demande: &str) -> Json {
    let params = Json::objet([("demande", Json::from(demande))]);
    let mut g = porte.guichet.lock().expect("le guichet");
    let lu = oauth::attendre(&mut g, &params, &porte.adresses, Instant::now());
    lu.unwrap_or_else(|r| panic!("{}", r.description))
}

fn est_refusee(porte: &Porte, demande: &str) -> bool {
    let lu = lu_par_la_page(porte, demande);
    let vers = lu.get("redirection").and_then(Json::as_str);
    lu.get("etat").and_then(Json::as_str) == Some("refuse")
        && vers.is_some_and(|v| v.contains("error=access_denied"))
}

fn question_de(app: &GlucoseApp) -> Option<&str> {
    match &app.ui.question {
        Some((_, Suite::AccordPublic(e))) => Some(&e.client.hote),
        _ => None,
    }
}

/// La liste, ouverte : son texte, et ses rangées avec ce qu'elles disent à droite.
fn la_liste(app: &mut GlucoseApp) -> (String, Vec<(String, String)>) {
    app.montrer_les_ia();
    let q: &Question = &app.ui.question.as_ref().expect("la liste").0;
    let a_droite = |r: &Touche| {
        let p = q.precisions.iter().find(|(p, _)| p == r);
        p.map(|(_, p)| p.texte.clone()).unwrap_or_default()
    };
    let rangees = q.choix.iter().map(|(dit, r)| (dit.clone(), a_droite(r)));
    let vue = (q.texte.clone(), rangees.collect());
    app.ui.question = None;
    vue
}

/// Une porte où il vient de refuser meta.ai.
fn refusee(nom: &str) -> Porte {
    let mut porte = ouverte(nom, vec![]);
    let premiere = demander_la_porte(&mut porte, meta());
    assert_eq!(question_de(&porte.app), Some("meta.ai"));
    repondre(&mut porte.app, Touche::Annuler);
    assert!(est_refusee(&porte, &premiere));
    porte
}

/// **Cent demandes après un refus, une seule question vue.** Chacune lit le refus de tout le monde.
#[test]
fn tues_568_cent_demandes_apres_un_refus_une_seule_question() {
    let mut porte = refusee("tues-568-cent");
    let (texte, rangees) = la_liste(&mut porte.app);
    assert_eq!(
        (texte.as_str(), rangees.len()),
        ("Aucune IA n'a ta porte.", 1)
    );
    for n in 0..100 {
        let demande = demander_la_porte(&mut porte, deguisee(n));
        assert_eq!(
            question_de(&porte.app),
            None,
            "la {n}e a rouvert la question"
        );
        assert!(est_refusee(&porte, &demande), "la {n}e attend");
    }
    let (texte, rangees) = la_liste(&mut porte.app);
    let rangee = ("Laisser meta.ai redemander", "a redemandé 100 fois");
    assert_eq!(rangees[0], (rangee.0.into(), rangee.1.into()));
    assert!(
        texte.starts_with("Aucune IA n'a ta porte.\n\n• meta.ai : n'a pas"),
        "{texte}"
    );
    // Une autre adresse n'a rien fait : elle demande.
    demander_la_porte(&mut porte, autre());
    assert_eq!(question_de(&porte.app), Some("claude.ai"));
}

/// **Un flot, d'un coup, entre deux tours de Glucose**, ne prend la place de personne ; et il se refuse même sous une
/// question ouverte.
#[test]
fn tues_568_un_flot_refuse_laisse_passer_la_vraie() {
    let mut porte = refusee("tues-568-flot");
    porte
        .app
        .demander(Question::default(), Suite::NouveauDocument);
    let derniere = (0..20).map(|n| demander_la_porte(&mut porte, deguisee(n)));
    let derniere = derniere.last().expect("vingt demandes");
    assert!(
        est_refusee(&porte, &derniere),
        "sous une question ouverte aussi"
    );
    demander_la_porte(&mut porte, autre());
    porte.app.ui.question = None;
    porte.app.suivre_la_porte_publique();
    assert_eq!(question_de(&porte.app), Some("claude.ai"));
}

/// **La rangée rend le droit de demander, et rien d'autre** : aucune clé, aucun accord ; la question revient.
#[test]
fn tues_568_la_rangee_rend_la_question_pas_l_acces() {
    for collaborer in [false, true] {
        let mut porte = refusee("tues-568-rangee");
        demander_la_porte(&mut porte, meta());
        if collaborer {
            porte.app.montrer_collaborer();
            repondre(&mut porte.app, Touche::Choix(23));
        } else {
            porte.app.montrer_les_ia();
        }
        repondre(&mut porte.app, LAISSER);
        let q = &porte.app.ui.question.as_ref().expect("la liste, redite").0;
        assert!(
            q.texte.starts_with("meta.ai peut redemander"),
            "{}",
            q.texte
        );
        assert!(q.choix.iter().all(|(_, r)| *r != LAISSER));
        porte.app.ui.question = None;
        let etat = porte.app.etat_de_la_porte().expect("lisible");
        assert!(etat.accords.is_empty());
        demander_la_porte(&mut porte, meta());
        assert_eq!(question_de(&porte.app), Some("meta.ai"));
    }
}

/// **La porte fermée puis rouverte n'oublie pas** : son guichet est neuf, le refus reste.
#[test]
fn tues_568_la_porte_rouverte_se_souvient() {
    let mut porte = refusee("tues-568-rouverte");
    porte.app.lancement.agents.relais = Some("http://127.0.0.1:9".into());
    porte.app.fermer_la_porte_publique();
    porte.app.ouvrir_la_porte_publique();
    porte.app.ui.question = None;
    let lien = porte.app.lancement.agents.publique.as_ref();
    let neuf = Arc::clone(&lien.expect("rouverte").guichet);
    assert!(!Arc::ptr_eq(&neuf, &porte.guichet));
    porte.guichet = neuf;
    let demande = demander_la_porte(&mut porte, meta());
    assert_eq!(question_de(&porte.app), None);
    assert!(est_refusee(&porte, &demande));
}

/// **« Plus tard » se range pareil** : l'adresse ne contourne pas sa réponse en demandant un accès neuf.
#[test]
fn tues_568_plus_tard_tait_aussi_l_adresse() {
    let mut porte = ouverte("tues-568-plus-tard", vec![d_avant(Droits::Lire)]);
    porte.appeler("glucose_lire", &Json::objet([]));
    assert_eq!(question_de(&porte.app), Some("meta.ai"));
    repondre(&mut porte.app, Touche::Annuler);
    let demande = demander_la_porte(&mut porte, deguisee(1));
    assert_eq!(question_de(&porte.app), None);
    assert!(est_refusee(&porte, &demande));
    let (_, rangees) = la_liste(&mut porte.app);
    assert_eq!(rangees[0].0, "Répondre à Meta (meta.ai)");
    assert_eq!(rangees[1].1, "a redemandé une fois");
}
