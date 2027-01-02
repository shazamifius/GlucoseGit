//! L'effacement vu d'un Glucose (fiche 503) : ce qui part, ce qui se dit, et ce que le document garde.

use super::super::reprise::tests::{document_partage_par, geste_de_bob, relancer, souvenir};
use super::*;
use crate::persist::disque::tests::{dossier, image_suivante};
use crate::salle::lien::{self, Lien, Nouvelle};
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::Main;
use std::path::PathBuf;
use std::sync::mpsc;

/// Un canevas partagé et enregistré, sous ce code ; ce que la salle dira, et ce qu'on lui dit.
fn partage(
    nom: &str,
    code: Code,
) -> (
    GlucoseApp,
    PathBuf,
    PathBuf,
    mpsc::Sender<Nouvelle>,
    mpsc::Receiver<Ordre>,
) {
    let d = dossier(nom);
    let (fil, salle, confies): (Lien, _, _) = lien::a_l_ecoute();
    let (mut app, chemin, _) = document_partage_par(&d, fil, code);
    entrer(&mut app, NEUF);
    (app, d, chemin, salle, confies)
}

/// Ce qu'un relais dit à l'entrée : celui d'avant la fiche 503, puis le neuf.
const D_AVANT: &str = r#"{"t":"a_jour","n":1,"complet":true,"admin":true,"ia":true,"demandes":0}"#;
const NEUF: &str =
    r#"{"t":"a_jour","n":1,"complet":true,"admin":true,"ia":true,"demandes":0,"efface":true}"#;

fn entrer(app: &mut GlucoseApp, dit: &str) {
    let dit = crate::agents::json::Json::lire(dit).expect("du JSON");
    app.la_salle_dit(lien::appareils::mot(&dit).expect("un mot de la salle"));
}

fn admin() -> Code {
    Code::neuf_administre([5; 32])
}

fn partis(confies: &mpsc::Receiver<Ordre>) -> Vec<String> {
    let texte = |o| match o {
        Ordre::Admin(t) => Some(t),
        Ordre::Effacer => Some(r#"{"t":"effacer"}"#.into()),
        _ => None,
    };
    confies.try_iter().filter_map(texte).collect()
}

/// La fenêtre de Collaborer : ce qu'elle dit, et ses boutons.
fn fenetre(app: &GlucoseApp) -> (String, Vec<String>) {
    let Some((q, Suite::Collaborer)) = &app.ui.question else {
        panic!("la question de Collaborer");
    };
    (
        q.texte.clone(),
        q.choix.iter().map(|(l, _)| l.clone()).collect(),
    )
}

const BOUTON: &str = "Arrêter de partager…";

fn vers_le_relais(app: &mut GlucoseApp) {
    app.montrer_collaborer();
    assert!(fenetre(app).1.contains(&BOUTON.to_string()));
    app.repondre_a_collaborer(EFFACER);
    let (texte, choix) = fenetre(app);
    assert!(texte.contains("Ce partage ne se reprend pas"));
    assert_eq!(choix, ["Arrêter de partager", "Retour"]);
    let entree = app.ui.question.as_ref().map(|(q, _)| q.choix[q.focus].1);
    assert_eq!(entree, Some(RETOUR), "Entrée ne détruit pas");
    app.repondre_a_collaborer(EFFACER_VRAIMENT);
}

/// Le geste de Bob, tel que la salle le dit.
fn de_bob(app: &GlucoseApp, n: u64) -> Nouvelle {
    let geste = geste_de_bob(&app.store.project, "b0b-2");
    Nouvelle::Lettre {
        n,
        id: "b0b-2".into(),
        lettre: Box::new(Lettre {
            marque: "b0b".into(),
            appareil: String::new(),
            nom: "Bob".into(),
            couleur: 0,
            main: Main::Humain,
            corps: Corps::Geste(geste),
        }),
        vive: true,
    }
}

fn a_le_texte_de_bob(app: &GlucoseApp) -> bool {
    let tableau = &app.store.project.active_board_id;
    app.store.project.annotation(tableau, "b0b-2").is_some()
}

/// **L'administrateur efface** : rien ne change ici avant que le relais l'ait dit ; ensuite le
/// document sort du partage, garde tout, et le lancement suivant n'y revient pas.
#[test]
fn effacer_503_le_document_ne_sort_que_quand_le_relais_l_a_dit() {
    let (mut app, d, chemin, salle, confies) = partage("effacer-admin", admin());
    vers_le_relais(&mut app);
    assert_eq!(partis(&confies), [r#"{"t":"effacer"}"#]);
    assert!(fenetre(&app).0.starts_with(EN_ROUTE));
    app.suivre_le_canevas_partage();
    assert!(app.store.partage.is_some(), "pas avant sa réponse");
    assert!(souvenir(&d, &chemin).is_some_and(|s| s.dedans));

    salle.send(de_bob(&app, 2)).expect("le fil");
    salle.send(Nouvelle::Effacee).expect("le fil");
    app.suivre_le_canevas_partage();
    assert!(app.lancement.agents.partage.is_none() && app.store.partage.is_none());
    assert!(a_le_texte_de_bob(&app), "arrivé juste avant : gardé");
    assert!(fenetre(&app).0.starts_with("Le partage est arrêté."));
    assert!(fenetre(&app)
        .1
        .contains(&"Partager ce document".to_string()));
    assert_eq!(souvenir(&d, &chemin), None, "le code est oublié");
    image_suivante(&mut app);
    drop(app);
    let relance = relancer(&d);
    assert!(relance.lancement.agents.partage.is_none());
    assert!(a_le_texte_de_bob(&relance), "et sur le disque");
}

/// **Chez les autres** : une phrase le dit, et un geste ouvert retient la sortie — ce que la salle
/// avait donné se pose d'abord, puisqu'elle ne le redira plus.
#[test]
fn effacer_503_chez_un_autre_rien_ne_se_perd_pendant_un_geste() {
    let (mut app, d, chemin, salle, _confies) = partage("effacer-autre", Code::neuf([5; 32]));
    app.montrer_collaborer();
    assert!(!fenetre(&app).1.contains(&BOUTON.to_string()));
    app.ui.question = None;
    salle.send(de_bob(&app, 2)).expect("le fil");
    salle.send(Nouvelle::Effacee).expect("le fil");
    app.store.begin_live_edit();
    app.suivre_le_canevas_partage();
    assert!(app.store.partage.is_some(), "le geste ouvert d'abord");
    app.store.end_live_edit();
    app.suivre_le_canevas_partage();
    assert!(app.store.partage.is_none() && a_le_texte_de_bob(&app));
    assert_eq!(souvenir(&d, &chemin), None);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("Celui qui partageait ce document"), "{dit}");
}

/// **Rien ne part à moitié** : hors ligne, pendant que le canevas arrive, ou d'un code qui n'administre
/// pas, aucun ordre ; un relais d'avant qui refuse se dit, et l'on reste partagé.
#[test]
fn effacer_503_sans_pouvoir_le_finir_rien_ne_part() {
    let (mut app, _, _, salle, confies) = partage("effacer-refus", admin());
    let cp = |app: &mut GlucoseApp, etat, entree| {
        let cp = app.lancement.agents.partage.as_mut().expect("partagé");
        cp.lien.poser_l_etat(etat);
        cp.entree = entree;
    };
    cp(&mut app, EtatDuLien::Hors("panne".into()), Entree::Dedans);
    vers_le_relais(&mut app);
    assert!(fenetre(&app).0.starts_with(PAS_RELIE));
    cp(&mut app, EtatDuLien::Relie, Entree::Revient);
    vers_le_relais(&mut app);
    assert!(fenetre(&app).0.starts_with(ARRIVE_ENCORE));
    assert!(partis(&confies).is_empty());

    cp(&mut app, EtatDuLien::Relie, Entree::Dedans);
    vers_le_relais(&mut app);
    let refus = "message inconnu ou trop gros".to_string();
    salle.send(Nouvelle::Refus(refus)).expect("le fil");
    app.suivre_le_canevas_partage();
    assert!(fenetre(&app).0.starts_with(NE_SAIT_PAS));
    assert!(app.store.partage.is_some());

    let (mut app, _, _, _salle, confies) = partage("effacer-travailleur", Code::neuf([5; 32]));
    assert!(app.effacer_du_relais(EFFACER_VRAIMENT));
    assert!(partis(&confies).is_empty(), "un travailleur n'envoie rien");
}

/// **Le bouton n'apparaît que s'il marche** : absent face à un relais d'avant, et aucun ordre n'y part ;
/// là face au neuf ; et il s'en va si le relais revient en arrière.
#[test]
fn effacer_504_le_bouton_suit_ce_que_le_relais_sait_faire() {
    let (mut app, _, _, _salle, confies) = partage("effacer-d-avant", admin());
    for (dit, montre) in [(D_AVANT, false), (NEUF, true), (D_AVANT, false)] {
        entrer(&mut app, dit);
        app.montrer_collaborer();
        let bouton = fenetre(&app).1.contains(&BOUTON.to_string());
        assert_eq!(bouton, montre, "{dit}");
    }
    app.repondre_a_collaborer(EFFACER_VRAIMENT);
    assert!(partis(&confies).is_empty(), "rien ne part vers lui");
}

/// **Un code dont la salle est effacée se dit**, à qui voulait la rejoindre.
#[test]
fn effacer_503_chacun_lit_ce_qui_le_concerne() {
    assert!(ce_qui_s_est_passe(false, Entree::AttendLaBase).contains("ce code ne mène plus"));
    assert!(ce_qui_s_est_passe(false, Entree::Revient).contains("Il est à toi seul"));
    assert!(ce_qui_s_est_passe(true, Entree::Dedans).contains("n'a pas changé"));
}

/// **Arrêter ferme aussi la porte aux IA d'internet**, et la question l'avait dit : « Personne d'autre ne le voit » est alors vrai.
/// Arrêté par un autre, la mienne reste ouverte : c'est moi qui l'ai ouverte.
#[test]
fn effacer_732_arreter_ferme_la_porte_aux_ia() {
    for (d_ici, ouverte) in [(true, false), (false, true)] {
        let nom = format!("effacer-porte-{d_ici}");
        let (mut app, d, _, salle, _confies) = partage(&nom, admin());
        app.disque.porte_publique = d.join("porte.json");
        app.lancement.agents.publique = Some(crate::agents::publique::lien::lancer(
            "http://127.0.0.1:9",
            crate::agents::publique::accords::Etat::neuf().expect("un secret"),
            app.disque.porte_publique.clone(),
            crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})),
        ));
        if d_ici {
            app.repondre_a_collaborer(EFFACER);
            assert!(fenetre(&app).0.contains("Les IA d'internet n'entrent plus"));
            app.repondre_a_collaborer(EFFACER_VRAIMENT);
        }
        salle.send(Nouvelle::Effacee).expect("le fil");
        app.suivre_le_canevas_partage();
        assert!(app.lancement.agents.partage.is_none());
        assert_eq!(app.lancement.agents.publique.is_some(), ouverte, "{d_ici}");
    }
}

/// **Le réseau tombe avant la réponse** : ce n'est plus « il s'arrête », et rien ne se redemande seul. La salle répond de nouveau :
/// elle existe encore ; ou elle dit qu'elle a effacé, et c'est bien d'ici.
#[test]
fn effacer_732_sans_reponse_cela_se_dit_et_ne_repart_pas() {
    for effacee in [false, true] {
        let nom = format!("effacer-sans-reponse-{effacee}");
        let (mut app, _, _, salle, confies) = partage(&nom, admin());
        vers_le_relais(&mut app);
        assert_eq!(partis(&confies).len(), 1);
        salle.send(Nouvelle::SansReponse).expect("le fil");
        app.suivre_le_canevas_partage();
        assert!(fenetre(&app).0.starts_with(SANS_REPONSE));
        // Touché de nouveau sans réseau : « le partage continue » serait peut-être faux.
        let lien = |app: &GlucoseApp, e| {
            let cp = app.lancement.agents.partage.as_ref();
            cp.expect("partagé").lien.poser_l_etat(e);
        };
        lien(&app, EtatDuLien::Hors(String::new()));
        app.repondre_a_collaborer(EFFACER_VRAIMENT);
        assert!(fenetre(&app).0.starts_with(SANS_REPONSE));
        assert!(partis(&confies).is_empty());
        lien(&app, EtatDuLien::Relie);
        let retour = match effacee {
            true => Nouvelle::Effacee,
            false => Nouvelle::AJour(1),
        };
        salle.send(retour).expect("le fil");
        app.suivre_le_canevas_partage();
        let dit = match effacee {
            true => "Le partage est arrêté.",
            false => IL_CONTINUE,
        };
        assert!(fenetre(&app).0.starts_with(dit), "{}", fenetre(&app).0);
        assert!(partis(&confies).is_empty(), "rien ne repart seul");
    }
}

/// **🐞 653 : le document n'est arrivé qu'à moitié dans la salle, et celui qui le partage l'arrête** : l'ordre part, sans attendre que
/// le document y soit de nouveau entier. Une salle dont il reste à lire quelque chose, elle, se garde.
#[test]
fn base_653_un_partage_incomplet_s_arrete() {
    for (inachevee, ordres, dit) in [(true, 1, EN_ROUTE), (false, 0, ARRIVE_ENCORE)] {
        let mut app = GlucoseApp::new();
        app.lancement.agents.boite =
            Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
        assert!(app.revenir_par_le_code(admin(), (0, Lecture::ParChamp), String::new()));
        let (fil, _salle, confies): (Lien, _, _) = lien::a_l_ecoute();
        let cp = app.lancement.agents.partage.as_mut().expect("son partage");
        cp.lien = fil;
        entrer(&mut app, NEUF);
        if inachevee {
            app.une_nouvelle(Nouvelle::RienDEntier);
        }
        app.une_nouvelle(Nouvelle::AJour(2));
        vers_le_relais(&mut app);
        assert_eq!(partis(&confies).len(), ordres, "{dit}");
        assert!(fenetre(&app).0.contains(dit), "{}", fenetre(&app).0);
    }
}
