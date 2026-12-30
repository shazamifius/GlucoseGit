//! ACCES-4 et ACCES-5 — **la question** : rien ne s'autorise par accident, rien ne se donne qu'on n'ait vu, et
//! un accès d'avant attend sa réponse.

use super::*;
use crate::agents::outils::Portee;
use crate::agents::protocole::Appel;
use crate::agents::publique::oauth::{self, Client, Issue};
use crate::app::porte_publique::acces::EnCours;
use crate::interactions::question::tests::repondre;
use crate::ui::question::{Famille, Question, Reponse as Touche, Suite};
use glucose_core::types::Annotation;
use std::time::Instant;
use winit::keyboard::{Key, NamedKey};

const RETOUR: &str = "https://meta.ai/retour";
pub(super) const AUTORISER: Touche = Touche::Oui;
pub(super) const OU: Touche = Touche::Choix(0);
const LUES: Touche = Touche::Choix(1);
pub(super) const DUREE: Touche = Touche::Choix(2);
pub(super) const TOUT: Touche = Touche::Choix(3);
pub(super) const REPRENDRE: Touche = Touche::Choix(4);
const NEUVE: Touche = Touche::Choix(5);
/// La première membrane de la liste.
const PREMIERE: Touche = Touche::De(Famille::Membrane, 0);

/// Le document de « Deux mondes », sa porte ouverte, et ces accords.
pub(super) fn ouverte(nom: &str, accords: Vec<Accord>) -> Porte {
    let d = dossier(nom);
    let mut app = application(&d);
    app.save_to(d.join("carnet.glucose"));
    enclos::remplir(&mut app, true);
    image_suivante(&mut app);
    let mut etat = Etat::neuf().expect("un état");
    accords.into_iter().for_each(|a| etat.accorder(a));
    Porte::avec(app, &d, etat)
}

/// Un accès à tout le document, tel qu'une version d'avant l'a écrit.
pub(super) fn d_avant(ecrire: bool) -> Accord {
    accord(Droits::Tout {
        ecrire,
        ou: Lesquels::DAvant,
    })
}

/// Une IA demande la porte, et la question se pose, le code de sa page déjà tapé. Rend sa demande.
pub(super) fn demander_la_porte(porte: &mut Porte, client: Client) -> String {
    let demande = arriver_a_la_porte(porte, client);
    passer_le_code(&mut porte.app);
    demande
}

/// Une IA demande la porte : la question du code est à l'écran.
pub(super) fn arriver_a_la_porte(porte: &mut Porte, client: Client) -> String {
    let params = Json::objet([
        ("response_type", Json::from("code")),
        ("client_id", Json::from(client.id.as_str())),
        ("redirect_uri", Json::from(client.retour.as_str())),
        ("code_challenge", Json::from("A".repeat(43))),
        ("code_challenge_method", Json::from("S256")),
    ]);
    let mut g = porte.guichet.lock().expect("le guichet");
    let fait = oauth::demander(&mut g, &params, client, &porte.adresses, Instant::now());
    drop(g);
    let fait = fait.unwrap_or_else(|r| panic!("{}", r.description));
    porte.app.suivre_la_porte_publique();
    let demande = fait.get("demande").and_then(Json::as_str);
    demande.expect("une demande").to_string()
}

pub(super) fn meta() -> Client {
    Client {
        id: "https://meta.ai/nouvelle".into(),
        nom: "Meta".into(),
        hote: "meta.ai".into(),
        retour: RETOUR.into(),
    }
}

pub(super) fn issue(porte: &Porte, demande: &str) -> Issue {
    let g = porte.guichet.lock().expect("le guichet");
    let a = g.autorisations.iter().find(|a| a.demande == demande);
    a.expect("la demande").issue.clone()
}

pub(super) fn posee(app: &GlucoseApp) -> &Question {
    &app.ui.question.as_ref().expect("une question").0
}

pub(super) fn en_cours(app: &GlucoseApp) -> &EnCours {
    match &app.ui.question {
        Some((_, Suite::AccordPublic(e))) => e,
        autre => panic!("la question d'accord, pas {autre:?}"),
    }
}

/// Ce qu'une rangée dit à droite de son nom.
fn dit(app: &GlucoseApp, reponse: Touche) -> &str {
    let q = posee(app);
    let p = q.precisions.iter().find(|(r, _)| *r == reponse);
    &p.expect("une précision").1.texte
}

fn frapper(app: &mut GlucoseApp, touche: NamedKey) {
    app.touche_de_la_question(&Key::Named(touche), true, None);
}

pub(super) fn ecrire(app: &mut GlucoseApp, mots: &str) {
    for c in mots.chars() {
        let lettre = c.to_string();
        app.touche_de_la_question(&Key::Character(lettre.as_str().into()), true, Some(&lettre));
    }
    app.suivre_les_membranes_cherchees();
}

fn membranes(app: &GlucoseApp) -> usize {
    let b = app.store.active_board().expect("un tableau");
    let est = |a: &&Annotation| matches!(a, Annotation::Membrane { .. });
    b.annotations.iter().filter(est).count()
}

/// **« Autoriser » est éteint** tant qu'aucune membrane n'est choisie, au doigt comme au clavier ; et Entrée,
/// même tenue, n'autorise jamais : l'évidence ne s'y pose pas d'elle-même.
#[test]
fn acces_560_rien_ne_s_autorise_par_accident() {
    let mut porte = ouverte("acces-560-accident", vec![]);
    let demande = demander_la_porte(&mut porte, meta());
    assert_eq!(posee(&porte.app).eteintes, [AUTORISER]);
    repondre(&mut porte.app, AUTORISER);
    assert_eq!(posee(&porte.app).eteintes, [AUTORISER], "le doigt");
    let rang = |q: &Question| q.choix.iter().position(|(_, r)| *r == AUTORISER);
    // Un tour de ses réponses suffit : Tab qui n'avancerait pas tournerait sans fin.
    for _ in 0..posee(&porte.app).choix.len() {
        if Some(posee(&porte.app).focus) != rang(posee(&porte.app)) {
            frapper(&mut porte.app, NamedKey::Tab);
        }
    }
    let q = posee(&porte.app);
    assert_eq!(Some(q.focus), rang(q), "Tab y mène");
    frapper(&mut porte.app, NamedKey::Enter);
    assert_eq!(posee(&porte.app).eteintes, [AUTORISER], "le clavier");
    assert_eq!(issue(&porte, &demande), Issue::Attente);

    // Entrée encore tenue après le code : elle va de la question à la liste, et en revient.
    let mut porte = ouverte("acces-560-tenue", vec![]);
    let demande = demander_la_porte(&mut porte, meta());
    let avant = membranes(&porte.app);
    let mut choisie = false;
    for _ in 0..30 {
        frapper(&mut porte.app, NamedKey::Enter);
        choisie |= en_cours(&porte.app).ou.is_some();
        assert_eq!(issue(&porte, &demande), Issue::Attente);
    }
    assert!(choisie, "Entrée choisit une membrane, sans la donner");
    assert_eq!(membranes(&porte.app), avant, "rien ne naît avant l'accord");
}

/// **Une membrane trouvée en tapant son nom**, une autre à lire, et l'accès donne cela et rien de plus.
#[test]
fn acces_560_ce_qu_on_autorise_est_ce_qu_on_a_vu() {
    let mut porte = ouverte("acces-560-choisie", vec![]);
    let tableau = porte.app.store.project.active_board_id.clone();
    let mut notes = Annotation::membrane("notes", 9000.0, 0.0, 300.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut notes {
        *text = Some("Mes notes".into());
    }
    porte.app.store.add_annotation(&tableau, notes);
    let mut dedans = Annotation::membrane("dedans", 100.0, 500.0, 200.0, 200.0);
    if let Annotation::Membrane { text, .. } = &mut dedans {
        *text = Some("Dans la sienne".into());
    }
    porte.app.store.add_annotation(&tableau, dedans);
    let demande = demander_la_porte(&mut porte, meta());
    let app = &mut porte.app;
    assert_eq!(dit(app, DUREE), "pour cette fois");
    repondre(app, OU);
    ecrire(app, "missi");
    // Son titre d'abord, puis ce qui est rangé dedans ; rien d'autre.
    let proposees: Vec<&str> = (posee(app).choix.iter())
        .map(|(dit, _)| dit.as_str())
        .collect();
    assert_eq!(proposees, ["« Missions »", "« Dans la sienne »", "Revenir"]);
    frapper(app, NamedKey::Enter);
    assert_eq!(dit(app, OU), "« Missions »");
    assert_eq!(dit(app, LUES), "cette membrane seule");
    // Ce que porte déjà la sienne ne se propose pas : seulement les autres.
    repondre(app, LUES);
    let proposees: Vec<&str> = posee(app)
        .choix
        .iter()
        .map(|(dit, _)| dit.as_str())
        .collect();
    assert_eq!(proposees, ["« Mes notes »", "Revenir"]);
    ecrire(app, "notes");
    repondre(app, PREMIERE);
    assert_eq!(posee(app).choix[0].0, "✓ « Mes notes »");
    frapper(app, NamedKey::Escape);
    assert_eq!(dit(app, LUES), "cette membrane et une autre");
    repondre(app, DUREE);
    let oui = posee(app).choix.iter().find(|(_, r)| *r == AUTORISER);
    assert_eq!(oui.expect("un oui").0, "Autoriser dans « Missions »");
    repondre(app, AUTORISER);
    let Issue::Accordee(Droits::Membrane(chez), Duree::JusquAuRetrait) = issue(&porte, &demande)
    else {
        panic!("{:?}", issue(&porte, &demande));
    };
    assert_eq!(Some(chez.document), porte.app.document_tenu());
    assert_eq!((chez.tableau, chez.membrane), (tableau, "m".into()));
    assert_eq!(chez.lues, ["notes"]);
    assert!(porte.app.ui.question.is_none());
}

/// **Une membrane neuve naît avec l'accord**, sous le nom de l'IA et de la main de l'utilisateur. Refuser n'en
/// laisse aucune ; `Ctrl+Z` la retire.
#[test]
fn acces_560_une_membrane_neuve_nait_avec_l_accord() {
    for accorde in [false, true] {
        let mut porte = ouverte("acces-560-neuve", vec![]);
        let demande = demander_la_porte(&mut porte, meta());
        let avant = membranes(&porte.app);
        repondre(&mut porte.app, OU);
        repondre(&mut porte.app, NEUVE);
        repondre(
            &mut porte.app,
            if accorde { AUTORISER } else { Touche::Annuler },
        );
        let nees = membranes(&porte.app) - avant;
        assert_eq!(nees, usize::from(accorde));
        let Issue::Accordee(Droits::Membrane(chez), Duree::CetteFois) = issue(&porte, &demande)
        else {
            assert!(!accorde);
            assert_eq!(issue(&porte, &demande), Issue::Refusee);
            continue;
        };
        let (tableau, membrane) = (&chez.tableau, &chez.membrane);
        assert_eq!(porte.app.titre_de(tableau, membrane), "« Meta (meta.ai) »");
        let ecrits = &porte.app.store.journal.provenances[tableau][membrane];
        assert_eq!(ecrits.par, ["humain"]);
        porte.app.store.undo();
        assert_eq!(membranes(&porte.app), avant);
    }
}

/// **Ce qui a changé pendant la question ne se donne pas** : un autre document, une membrane retirée. La
/// question revient.
#[test]
fn acces_560_ce_qui_a_change_ne_se_donne_pas() {
    for cas in ["document", "membrane"] {
        let mut porte = ouverte("acces-560-change", vec![]);
        let demande = demander_la_porte(&mut porte, meta());
        repondre(&mut porte.app, OU);
        ecrire(&mut porte.app, "missions");
        repondre(&mut porte.app, PREMIERE);
        if cas == "document" {
            let Some((_, Suite::AccordPublic(e))) = &mut porte.app.ui.question else {
                panic!("la question");
            };
            e.ici.tenu = Some("un autre".into());
        } else {
            let tableau = porte.app.store.project.active_board_id.clone();
            porte.app.store.remove_annotations(&tableau, &["m"]);
        }
        repondre(&mut porte.app, AUTORISER);
        assert_eq!(issue(&porte, &demande), Issue::Attente, "{cas}");
        assert!(porte
            .app
            .ui
            .toast_message()
            .is_some_and(|t| t.contains("rien n'est donné")));
        porte.app.suivre_la_porte_publique();
        assert_eq!(
            en_cours(&porte.app).ou,
            None,
            "{cas} : elle revient, sans rien de choisi"
        );
    }
}

/// **Une question chassée par une autre revient** : l'IA attend toujours, et rien n'a été répondu à sa place.
#[test]
fn acces_560_une_question_chassee_revient() {
    let mut porte = ouverte("acces-560-chassee", vec![]);
    let demande = demander_la_porte(&mut porte, meta());
    porte
        .app
        .demander(Question::default(), Suite::NouveauDocument);
    porte.app.ui.question = None;
    assert_eq!(issue(&porte, &demande), Issue::Attente);
    porte.app.suivre_la_porte_publique();
    assert_eq!(en_cours(&porte.app).client.nom, "Meta");
}

/// **L'adresse vérifiée passe devant le nom** que l'IA se donne.
#[test]
fn acces_560_l_adresse_passe_devant_le_nom() {
    for (id, debut) in [
        ("https://meta.ai/nouvelle", "meta.ai : "),
        ("dcr:e30", "L'accès ira à meta.ai."),
    ] {
        let mut porte = ouverte("acces-560-nom", vec![]);
        let client = Client {
            id: id.into(),
            ..meta()
        };
        demander_la_porte(&mut porte, client);
        let texte = &posee(&porte.app).texte;
        assert!(texte.starts_with(debut), "{texte}");
        assert!(texte.contains("Ce qu'elle lit part chez meta.ai, et ne se reprend pas."));
    }
}

/// **Un accès d'avant attend sa réponse** (ACCES-4) : son appel ne lit ni n'écrit rien, et la question se pose.
/// « Plus tard » ne la repose pas à chaque appel ; la liste de la porte la rouvre.
#[test]
fn acces_560_un_acces_d_avant_attend_sa_reponse() {
    for ecrit in [false, true] {
        let mut porte = ouverte("acces-560-avant", vec![d_avant(ecrit)]);
        let version = porte.app.store.version;
        let pose = Json::objet([("id", Json::from("n")), ("texte", Json::from("posé"))]);
        let appels = [
            ("glucose_lire", Json::objet([])),
            ("glucose_poser_texte", pose),
        ];
        // En lecture, poser est refusé plus tôt encore.
        for (outil, arguments) in appels.into_iter().take(if ecrit { 2 } else { 1 }) {
            let dit = porte.appeler(outil, &arguments);
            assert!(dit.contains("dire ce que tu gardes"), "{dit}");
            assert!(
                !dit.contains("Missions") && !dit.contains("musique"),
                "{dit}"
            );
        }
        assert_eq!(porte.app.store.version, version, "rien n'est écrit");
        assert_eq!(
            en_cours(&porte.app).etape,
            crate::app::porte_publique::acces::Etape::Avant
        );
        frapper(&mut porte.app, NamedKey::Escape);
        assert!(porte
            .appeler("glucose_lire", &Json::objet([]))
            .contains("dire ce que tu gardes"));
        assert!(porte.app.ui.question.is_none(), "« Plus tard » se tient");
        porte.app.montrer_les_ia();
        assert_eq!(posee(&porte.app).choix[0].0, "Répondre à Meta (meta.ai)");
        repondre(&mut porte.app, Touche::De(Famille::IaARepondre, 0));
        assert_eq!(en_cours(&porte.app).client.nom, "Meta");
    }
}

/// **Ses trois réponses à un accès d'avant** : tout garder, une membrane, le reprendre. Chacune s'écrit sur le
/// disque, et l'appel suivant s'y tient, avec la même clé.
#[test]
fn acces_560_sa_reponse_a_un_acces_d_avant_se_garde() {
    let sur_le_disque = |porte: &Porte| {
        let etat = accords::charger(&porte.app.disque.porte_publique).expect("lu");
        etat.accords.into_iter().next()
    };
    let poser = || {
        let mut porte = ouverte("acces-560-garde", vec![d_avant(true)]);
        assert!(sur_le_disque(&porte).is_some_and(|a| a.attend_sa_reponse()));
        porte.appeler("glucose_lire", &Json::objet([]));
        porte
    };
    let mut tout = poser();
    repondre(&mut tout.app, TOUT);
    let garde = sur_le_disque(&tout).expect("il reste");
    let document = tout.app.document_tenu();
    assert!(garde
        .lesquels()
        .is_some_and(|ou| ou.nommes().len() == 1 && ou.couvre(document.as_deref())));
    assert!(garde.portee().ecrire);
    let dit = tout.appeler("glucose_lire", &Json::objet([]));
    assert!(dit.contains("Canvas Principal"), "tout le document : {dit}");

    let mut une = poser();
    repondre(&mut une.app, OU);
    ecrire(&mut une.app, "missions");
    repondre(&mut une.app, PREMIERE);
    repondre(&mut une.app, AUTORISER);
    let garde = sur_le_disque(&une).expect("il reste");
    assert!(matches!(garde.droits, Droits::Membrane(_)), "{garde:?}");
    let dit = une.appeler("glucose_lire", &Json::objet([]));
    assert!(
        dit.contains("musique") && !dit.contains("Canvas Principal"),
        "sa membrane : {dit}"
    );
    assert!(!dit.contains(enclos::SECRET), "{dit}");

    let mut rien = poser();
    repondre(&mut rien.app, REPRENDRE);
    assert_eq!(sur_le_disque(&rien), None);
    assert!(rien
        .appeler("glucose_lire", &Json::objet([]))
        .starts_with("401"));
}

/// **Un accès restreint pendant qu'un appel attendait** : ni l'appel ni sa réponse déjà lue sur tout le document
/// ne passent.
#[test]
fn acces_560_restreindre_vaut_pour_ce_qui_est_en_route() {
    let mut porte = ouverte("acces-560-route", vec![accord(Droits::partout(true))]);
    let ligne_lue = ligne("tools/list", Json::objet([]));
    let deja_lue = porte.demander(&ligne_lue);
    assert_eq!(deja_lue.statut, 200);
    let document = porte.app.document_tenu().expect("un numéro");
    let ou = (enclos::T.to_string(), "m".to_string());
    let chez = Chez::neuf(document, ou, Vec::new()).expect("du hasard");
    let mut g = porte.guichet.lock().expect("le guichet");
    g.etat
        .resserrer("https://meta.ai/mcp", Droits::Membrane(chez))
        .expect("elle a la porte");
    drop(g);
    let partie = deja_lue.laisser_partir(&porte.guichet);
    assert_eq!((partie.statut, partie.corps.as_str()), (504, "{}"));

    let (envoi, recu) = std::sync::mpsc::channel();
    let appel = Appel {
        nom: "glucose_lire".into(),
        client: "Meta (meta.ai)".into(),
        portee: Portee::publique(true),
        id: Json::Nombre(1.0),
        arguments: Json::objet([]),
        moderne: false,
    };
    let rendue = porte.app.selon_son_acces(Demande {
        appel,
        reponse: envoi,
        cle: Some(empreinte(CLE)),
        sort: Default::default(),
    });
    assert!(rendue.is_none(), "il ne suit pas le chemin de tous");
    let dit = recu.recv().expect("une réponse");
    assert!(dit.contains("changer ton accès"), "{dit}");
}

/// **Ce qui passe d'une IA à l'autre** se dit quand c'est vrai, et seulement alors.
#[test]
fn acces_560_la_question_dit_ce_qui_passe_d_une_ia_a_l_autre() {
    let claude = |droits| Accord {
        client_id: "https://claude.ai/mcp".into(),
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        ..accord(droits)
    };
    const ELLE_ECRIT: &str =
        "Claude (claude.ai) écrit aussi ici : ce qu'elle lit peut arriver chez meta.ai.";
    const ELLE_LIT: &str =
        "Claude (claude.ai) lit aussi ici : ce que lit Meta (meta.ai) peut arriver chez claude.ai.";
    // Ce que Claude a, ce que Meta lira d'autre, et ce que la question dit.
    let cas: [(&str, &[&str], &[&str]); 6] = [
        ("tout, lire", &[], &[]),
        ("tout, écrire", &[], &[ELLE_ECRIT]),
        ("m seule", &[], &[]),
        ("m et notes", &[], &[ELLE_ECRIT]),
        ("m seule", &["notes"], &[ELLE_LIT]),
        ("notes seule", &[], &[]),
    ];
    for (a, lues, dites) in cas {
        let mut porte = ouverte("acces-560-passe", vec![]);
        let tableau = porte.app.store.project.active_board_id.clone();
        let notes = Annotation::membrane("notes", 9000.0, 0.0, 300.0, 300.0);
        porte.app.store.add_annotation(&tableau, notes);
        let document = porte.app.document_tenu().expect("un numéro");
        let chez = |m: &str, lues: &[&str]| {
            let lues = lues.iter().map(|l| (*l).to_string()).collect();
            let ou = (tableau.clone(), m.to_string());
            Droits::Membrane(Chez::neuf(document.clone(), ou, lues).expect("du hasard"))
        };
        let droits = match a {
            "tout, lire" => Droits::partout(false),
            "tout, écrire" => Droits::partout(true),
            "m seule" => chez("m", &[]),
            "m et notes" => chez("m", &["notes"]),
            _ => chez("notes", &[]),
        };
        porte
            .guichet
            .lock()
            .expect("le guichet")
            .etat
            .accorder(claude(droits));
        demander_la_porte(&mut porte, meta());
        repondre(&mut porte.app, OU);
        ecrire(&mut porte.app, "missions");
        repondre(&mut porte.app, PREMIERE);
        if !lues.is_empty() {
            repondre(&mut porte.app, LUES);
            repondre(&mut porte.app, PREMIERE);
            repondre(&mut porte.app, Touche::Annuler);
        }
        let texte = &posee(&porte.app).texte;
        for phrase in [ELLE_ECRIT, ELLE_LIT] {
            assert_eq!(
                texte.contains(phrase),
                dites.contains(&phrase),
                "{a}, {lues:?}\n{texte}"
            );
        }
    }
}

/// **Tout le document, à côté d'une IA qui n'a qu'une membrane** : ce que lit la première peut arriver chez la
/// seconde, si la première écrit. Les deux questions qui donnent tout le disent.
#[test]
fn acces_560_donner_tout_dit_aussi_ce_qui_passe() {
    const PASSE: &str =
        "Claude (claude.ai) lit aussi ici : ce que lit Meta (meta.ai) peut arriver chez claude.ai.";
    let claude = |porte: &Porte| {
        let document = porte.app.document_tenu().expect("un numéro");
        let ou = (enclos::T.to_string(), "m".to_string());
        Accord {
            client_id: "https://claude.ai/mcp".into(),
            nom: "Claude".into(),
            hote: "claude.ai".into(),
            ..accord(Droits::Membrane(
                Chez::neuf(document, ou, Vec::new()).expect("du hasard"),
            ))
        }
    };
    for passe in [true, false] {
        let mut porte = ouverte("acces-560-avant-passe", vec![d_avant(passe)]);
        let claude = claude(&porte);
        porte
            .guichet
            .lock()
            .expect("le guichet")
            .etat
            .accorder(claude);
        porte.appeler("glucose_lire", &Json::objet([]));
        assert_eq!(posee(&porte.app).texte.contains(PASSE), passe);
    }
    let mut porte = ouverte("acces-560-tout-passe", vec![]);
    let claude = claude(&porte);
    porte
        .guichet
        .lock()
        .expect("le guichet")
        .etat
        .accorder(claude);
    demander_la_porte(&mut porte, meta());
    assert!(
        !posee(&porte.app).texte.contains(PASSE),
        "rien n'est encore choisi"
    );
    repondre(&mut porte.app, TOUT);
    assert!(!posee(&porte.app).texte.contains(PASSE), "lire seulement");
    repondre(&mut porte.app, Touche::Choix(8));
    let texte = &posee(&porte.app).texte;
    assert!(texte.contains(PASSE), "{texte}");
}
