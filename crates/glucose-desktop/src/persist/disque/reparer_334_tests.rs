//! **La réparation qui demande** (fiche 334) : un
//! en-tête abîmé retrouvé entier ne se répare plus seul. La question vient, rien n'est touché
//! avant sa réponse ; « Réparer » range l'original et récrit les seize octets ; `Ctrl+Z` la défait
//! tant qu'aucun geste n'est venu après elle ; « Ne plus jamais me demander » ne répond qu'après
//! son compte de cinq secondes, puis répare seul ; « Réglages… » fait revenir la question.
//!
//! `Ctrl+Z` et `Ctrl+Y` passent par la commande, comme la touche : sa loi (APPLIQUE-1) ne
//! regardait que la pile du document, vide après une ouverture — trouvé au pilote, 11/12.

use super::en_tete_330_tests::{intact, message, ranges};
use super::tests::{application, image_suivante, noter};
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::persist::reparer::{retenir_sans_demander, sans_demander};
use crate::ui::question::{self, retenue::DUREE, Question, Reponse, Suite};
use glucose_core::persist::histoire::ENTETE;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use winit::keyboard::{Key, NamedKey};

const JAMAIS: Reponse = Reponse::Choix(0);

/// Un document à l'en-tête abîmé, et ce qu'il était intact.
struct Cas {
    d: PathBuf,
    chemin: PathBuf,
    octets: Vec<u8>,
    abime: Vec<u8>,
    place: usize,
}

fn abime(nom: &str) -> Cas {
    let (d, chemin, octets, place) = intact(nom);
    let mut abime = octets.clone();
    abime[place + 3] ^= 0x5a;
    std::fs::write(&chemin, &abime).unwrap();
    Cas {
        d,
        chemin,
        octets,
        abime,
        place,
    }
}

impl Cas {
    /// Rouvrir, avec son dossier de réglages à lui.
    fn ouvrir(&self) -> GlucoseApp {
        let mut app = application(&self.d);
        app.lancement.reglages = self.d.join("reglages");
        app.open_from(self.chemin.clone());
        app
    }

    /// Ce qu'il y a sur le disque, une fois tout ce qui a été confié au scribe écrit.
    fn sur_le_disque(&self, app: &GlucoseApp) -> Vec<u8> {
        let e = app.disque.ecriture.as_ref().expect("le document s'écrit");
        e.synchroniser().unwrap();
        std::fs::read(&self.chemin).unwrap()
    }

    /// Les seize octets de l'en-tête, tels que le disque les porte.
    fn en_tete(&self, app: &GlucoseApp) -> Vec<u8> {
        self.sur_le_disque(app)[self.place..self.place + ENTETE].to_vec()
    }

    fn en_tete_juste(&self) -> &[u8] {
        &self.octets[self.place..self.place + ENTETE]
    }

    fn en_tete_abime(&self) -> &[u8] {
        &self.abime[self.place..self.place + ENTETE]
    }
}

fn la_question(app: &mut GlucoseApp) -> &mut Question {
    match &mut app.ui.question {
        Some((q, Suite::Reparer)) => q,
        autre => panic!("la question de la réparation, pas {autre:?}"),
    }
}

/// Au tour suivant de la boucle, Glucose demande que faire de l'original rangé (fiche 455).
fn la_copie_se_demande(app: &mut GlucoseApp) {
    app.suivre_les_copies();
    let question = app.ui.question.as_ref().map(|(_, suite)| suite);
    assert!(
        matches!(question, Some(Suite::CopieDeSecours(_))),
        "{question:?}"
    );
    crate::interactions::question::tests::entree_n_y_fait_rien(app);
}

/// Répond, puis attend le scribe comme la boucle l'attend.
fn repondre(app: &mut GlucoseApp, reponse: Reponse) {
    app.repondre_a_la_question(Some(reponse));
    let fin = Instant::now() + Duration::from_secs(10);
    while app.disque.reparation.attend() {
        assert!(Instant::now() < fin, "le scribe répond");
        std::thread::sleep(Duration::from_millis(5));
        app.suivre_la_reparation();
    }
}

/// Son compte de cinq secondes, fini.
fn compte_fini(app: &mut GlucoseApp) {
    let r = la_question(app)
        .retenue
        .as_mut()
        .expect("une réponse retenue");
    r.depuis = Instant::now() - DUREE - Duration::from_secs(1);
}

/// **La question vient, et rien n'est touché** avant sa réponse : ni l'en-tête, ni le dossier
/// « recuperation ». « Ne plus jamais me demander » est la réponse retenue.
#[test]
fn test_334_la_question_vient_et_rien_n_est_touche() {
    let c = abime("reparer-334-question");
    let mut app = c.ouvrir();
    let q = la_question(&mut app);
    assert_eq!(q.titre, "Réparer ce fichier ?");
    let reponses: Vec<Reponse> = q.choix.iter().map(|(_, r)| *r).collect();
    assert_eq!(reponses, [Reponse::Oui, Reponse::Non, JAMAIS]);
    assert_eq!(q.retenue.as_ref().map(|r| r.reponse), Some(JAMAIS));
    assert_eq!(
        c.sur_le_disque(&app),
        c.abime,
        "pas un octet avant sa réponse"
    );
    assert!(ranges(&c.d).is_empty());
}

/// **« Ne pas réparer »** : rien n'est touché, et la question revient à la prochaine ouverture.
#[test]
fn test_334_non_ne_touche_rien_et_la_question_revient() {
    let c = abime("reparer-334-non");
    let mut app = c.ouvrir();
    let avant = message(&app);
    repondre(&mut app, Reponse::Non);
    assert!(app.ui.question.is_none());
    assert_eq!(
        message(&app),
        avant,
        "sans un mot de plus : la question l'a dit"
    );
    assert_eq!(c.sur_le_disque(&app), c.abime);
    assert!(ranges(&c.d).is_empty());
    drop(app);
    let mut encore = c.ouvrir();
    la_question(&mut encore);
}

/// **« Réparer »**, puis `Ctrl+Z` qui la défait, puis `Ctrl+Y` qui la refait — sur le disque.
#[test]
fn test_334_oui_repare_ctrl_z_la_defait_ctrl_y_la_refait() {
    let c = abime("reparer-334-oui");
    let mut app = c.ouvrir();
    repondre(&mut app, Reponse::Oui);
    assert_eq!(c.sur_le_disque(&app), c.octets, "réparé à l'octet près");
    assert_eq!(
        ranges(&c.d),
        vec![c.abime.clone()],
        "l'original, rangé entier"
    );
    assert!(
        message(&app).contains(&format!(
            "{}+Z la défait",
            glucose_core::raccourcis::COMMANDE
        )),
        "{}",
        message(&app)
    );

    app.executer(Commande::Annuler);
    assert_eq!(
        c.sur_le_disque(&app),
        c.abime,
        "Ctrl+Z : le fichier d'avant"
    );
    assert!(message(&app).contains("défaite"), "{}", message(&app));
    app.executer(Commande::Annuler);
    assert_eq!(
        c.sur_le_disque(&app),
        c.abime,
        "un second Ctrl+Z ne refait rien"
    );

    app.executer(Commande::Retablir);
    assert_eq!(
        c.sur_le_disque(&app),
        c.octets,
        "Ctrl+Y : réparé de nouveau"
    );
    app.executer(Commande::Retablir);
    assert_eq!(c.sur_le_disque(&app), c.octets);
    drop(app);
    assert!(
        c.ouvrir().ui.question.is_none(),
        "réparé : plus de question"
    );
}

/// 🐞 286 — **tombé en défaisant une réparation**, avant de remettre un en-tête : il recommence du début, et va au bout.
#[test]
fn chute_286_defaire_une_reparation_recommence() {
    use crate::persist::scribe::chute::Lieu;
    let c = abime("chute-286-reparer");
    let mut app = c.ouvrir();
    repondre(&mut app, Reponse::Oui);
    app.disque
        .ecriture
        .as_ref()
        .unwrap()
        .faire_tomber(Lieu::EnTete, 1);
    app.executer(Commande::Annuler);
    assert_eq!(c.sur_le_disque(&app), c.abime);
}

/// **Un geste venu après la réparation** : `Ctrl+Z` le défait d'abord, puis la réparation ;
/// `Ctrl+Y` les refait dans l'ordre inverse.
#[test]
fn test_334_un_geste_apres_ctrl_z_le_defait_d_abord() {
    let c = abime("reparer-334-geste-apres");
    let mut app = c.ouvrir();
    repondre(&mut app, Reponse::Oui);
    noter(&mut app, "apres", "posé après la réparation");
    image_suivante(&mut app);
    let pose = |app: &GlucoseApp| app.store.project.boards[0].annotation("apres").is_some();
    assert!(pose(&app));

    app.executer(Commande::Annuler);
    assert!(!pose(&app), "le geste d'abord");
    assert_eq!(c.en_tete(&app), c.en_tete_juste(), "la réparation reste");
    app.executer(Commande::Annuler);
    assert_eq!(c.en_tete(&app), c.en_tete_abime(), "puis la réparation");

    app.executer(Commande::Retablir);
    assert_eq!(
        c.en_tete(&app),
        c.en_tete_juste(),
        "Ctrl+Y : la réparation d'abord"
    );
    assert!(!pose(&app));
    app.executer(Commande::Retablir);
    assert!(pose(&app), "puis le geste");
}

/// **La réponse retenue est muette avant cinq secondes** : ni le clic sur son bouton, ni Entrée
/// sur elle ne la donnent, et Entrée ne ferme pas la question. Le compte fini, elle répond.
#[test]
fn test_334_la_retenue_est_muette_avant_cinq_secondes() {
    let c = abime("reparer-334-retenue");
    let mut app = c.ouvrir();
    let clic = |app: &mut GlucoseApp| {
        let q = la_question(app).clone();
        let p = question::placer(&q, &app.renderer.typography, (1200.0, 900.0), 1.0);
        let (r, _, _) = p.boutons.iter().find(|(_, _, r)| *r == JAMAIS).unwrap();
        question::reponse_sous(&p, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
    };
    crate::interactions::question::tests::entree_n_y_fait_rien(&mut app);
    // Choisie au clavier : la question est venue seule (🐞 433).
    let q = la_question(&mut app);
    (q.venue_seule, q.focus) = (false, 2);
    assert!(question::evidence_retenue(la_question(&mut app)));
    assert_eq!(clic(&mut app), None, "le clic avant la fin du compte");
    let entree = Key::Named(NamedKey::Enter);
    assert!(app.touche_de_la_question(&entree, true, None));
    la_question(&mut app);

    compte_fini(&mut app);
    assert!(!question::evidence_retenue(la_question(&mut app)));
    assert_eq!(clic(&mut app), Some(JAMAIS));
    assert_eq!(c.sur_le_disque(&app), c.abime, "toujours rien de touché");
    app.touche_de_la_question(&entree, true, None);
    assert!(
        app.ui.question.is_none(),
        "Entrée, le compte fini : elle répond"
    );
}

/// **« Ne plus jamais me demander »** : réparé tout de suite, retenu ; la fois suivante, réparé
/// seul à l'ouverture, sans question, l'original toujours rangé.
#[test]
fn test_334_jamais_repare_puis_repare_seul() {
    let c = abime("reparer-334-jamais");
    let mut app = c.ouvrir();
    compte_fini(&mut app);
    repondre(&mut app, JAMAIS);
    assert_eq!(c.sur_le_disque(&app), c.octets);
    assert!(sans_demander(&c.d.join("reglages")));
    la_copie_se_demande(&mut app);
    drop(app);

    std::fs::write(&c.chemin, &c.abime).unwrap();
    let mut app = c.ouvrir();
    assert!(app.ui.question.is_none(), "plus de question");
    assert_eq!(c.sur_le_disque(&app), c.octets, "réparé seul");
    assert_eq!(ranges(&c.d).len(), 2, "l'original rangé, chaque fois");
    assert!(message(&app).contains("a été réparé"), "{}", message(&app));
    la_copie_se_demande(&mut app);
}

/// **« Réglages… » fait revenir la question** : le bouton n'est là que s'il répare seul.
#[test]
fn test_334_les_reglages_font_revenir_la_question() {
    let c = abime("reparer-334-reglages");
    let reglages = c.d.join("reglages");
    retenir_sans_demander(&reglages, true).unwrap();
    let mut app = application(&c.d);
    app.lancement.reglages = reglages.clone();
    let redemander = |app: &GlucoseApp| {
        let Some((q, Suite::Reglages)) = &app.ui.question else {
            panic!("la fenêtre des réglages");
        };
        (q.choix.iter())
            .find(|(l, _)| l == "Redemander avant de réparer")
            .map(|(_, r)| *r)
    };
    app.montrer_les_reglages();
    let r = redemander(&app).expect("le bouton, quand il répare seul");
    app.repondre_a_la_question(Some(r));
    assert!(!sans_demander(&reglages));
    let Some((q, Suite::Reglages)) = &app.ui.question else {
        panic!("la fenêtre revient");
    };
    assert!(
        q.texte.contains("demande avant de le réparer"),
        "{}",
        q.texte
    );
    assert_eq!(redemander(&app), None, "plus de bouton : il demande déjà");
    drop(app);
    let mut app = c.ouvrir();
    la_question(&mut app);
}
