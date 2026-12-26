//! **« Ranger » et « Revenir » à deux** (🐞 380) : ce que l'écran en dit quand la salle les fait se retirer.

use super::tests::{app, appuyer_sur_revenir, boite, poser, ranger};
use super::*;
use glucose_core::store::journal::partage::{Deplacement, EditionPartagee, GestePartage};
use glucose_core::store::journal::Main;
use glucose_core::store::{Arrivee, Envoi};
use glucose_core::types::Annotation;

/// Ce qui est parti revient numéroté, comme la salle le ferait, après ces lettres d'un autre.
fn la_salle_repond(app: &mut GlucoseApp, n: &mut u64, des_autres: Vec<GestePartage>) {
    app.store.partager_les_gestes();
    let mut lettres: Vec<_> = (des_autres.into_iter().enumerate())
        .map(|(k, g)| (format!("k3-{n}-{k}"), g))
        .collect();
    for s in app.store.prendre_les_sortants() {
        match s.envoi {
            Envoi::Geste(g) => lettres.push((s.id, g)),
            Envoi::Base(_) => lettres.push((s.id, GestePartage::default())),
            Envoi::Ecrit { .. } => {}
        }
    }
    for (id, geste) in lettres {
        *n += 1;
        let main = Main::Participant {
            nom: "Bob".into(),
            marque: "k3".into(),
        };
        app.store.recevoir(Arrivee {
            n: *n,
            id,
            main,
            geste,
        });
    }
    app.store.appliquer_les_arrivees();
}

/// Une question, une réponse sous elle et une autre au loin, dans un canevas partagé ; et la dernière lettre de sa salle. Il faut
/// une colonne déjà là pour qu'un nœud passe pour en être sorti : la question et sa réponse au loin, seules, n'en sont pas une.
fn un_fil_partage() -> (GlucoseApp, u64) {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    // « Ranger » la retournerait, et le geste ne serait plus fait que de places : rien n'y ressemblerait à une main.
    app.store.remove_annotations(&b, &["f"]);
    let question = Annotation::text("r8", 9000.0, 0.0, "Pourquoi la nuit est noire ?");
    app.store.add_annotation(&b, question);
    let reponse = r#"{"id":"r9","texte":"Le paradoxe d'Olbers.","x":12000,"y":1500}"#;
    poser(&mut app, "glucose_poser_texte", reponse);
    let dessous = r#"{"id":"r10","texte":"Elle ne l'est pas partout.","x":9000,"y":300}"#;
    poser(&mut app, "glucose_poser_texte", dessous);
    for fleche in [
        r#"{"id":"f9","source":"r8","cible":"r9","texte":"réponse"}"#,
        r#"{"id":"f10","source":"r8","cible":"r10","texte":"réponse"}"#,
    ] {
        poser(&mut app, "glucose_relier", fleche);
    }
    app.store.clear_selection();
    assert!(app.store.partager_ce_canevas("a7"));
    app.store.relier_a_la_salle(true);
    let mut n = 0;
    la_salle_repond(&mut app, &mut n, Vec::new());
    app.consigner();
    (app, n)
}

/// Le cadre retaillé à la main : ce qui défait le rangement n'en est plus l'inverse exact, et seul un écrit dit qui a déplacé.
fn retailler_le_cadre(app: &mut GlucoseApp) {
    let b = app.store.project.active_board_id.clone();
    app.store.update_annotation(&b, "m", |a| {
        if let Annotation::Membrane { width, .. } = a {
            *width += 333.0;
        }
    });
}

/// Ce qui s'est retiré ou remis tout seul ne se lit pas comme une correction de l'humain : une IA croirait qu'il a choisi ces places.
fn aucun_avis_de_l_humain(app: &mut GlucoseApp) {
    app.consigner();
    let o = app.lire_l_histoire().expect("une histoire");
    let avis = |n: &&glucose_core::persist::histoire::Note| n.texte.starts_with("L'humain");
    assert_eq!(o.notes.iter().find(avis), None);
}

/// Bob pousse ce nœud de 40 vers la droite.
fn le_pas_de_bob(app: &GlucoseApp, id: &str) -> GestePartage {
    let pas = Deplacement {
        board: app.store.project.active_board_id.clone(),
        delta: (40.0, 0.0),
        images: Vec::new(),
        annotations: vec![id.into()],
        bouts: Vec::new(),
        folders: Vec::new(),
    };
    GestePartage {
        editions: vec![EditionPartagee::Deplacement(pas)],
    }
}

/// **Retiré parce qu'un autre a déplacé un de ses nœuds** (🐞 380), le rangement se dit, et un second « Ranger » reprend tout : ses
/// nœuds ne sont pas sortis de leur fil par une main.
#[test]
fn ranger_380_retire_il_se_dit_et_se_refait() {
    let (mut app, mut n) = un_fil_partage();
    let r9 = boite(&app, "r9");
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left);
    retailler_le_cadre(&mut app);
    let bob = le_pas_de_bob(&app, "r9");
    la_salle_repond(&mut app, &mut n, vec![bob]);
    assert_eq!(
        boite(&app, "r9").left,
        r9.left + 40.0,
        "le pas de Bob, seul"
    );
    let dit = "Quelqu'un a déplacé ces blocs en même temps. Clique encore sur « Ranger ».";
    assert_eq!(
        app.dire_les_rangements_retires(),
        Some((dit.to_string(), false))
    );
    assert_eq!(app.dire_les_rangements_retires(), None, "une fois");
    aucun_avis_de_l_humain(&mut app);
    la_salle_repond(&mut app, &mut n, Vec::new());
    app.consigner();
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left, "repris");
    la_salle_repond(&mut app, &mut n, Vec::new());
    assert_eq!(app.dire_les_rangements_retires(), None, "il reste");
}

/// **Un « Revenir » croisé se retire, et rend son bouton** : le fil est de nouveau rangé, plus le pas de Bob. Recliqué, la question
/// revient, et la réponse reste où Bob l'a mise. « Ranger » reprend tout ensuite.
#[test]
fn ranger_380_un_revenir_retire_rend_son_bouton() {
    let ecran = (1440.0, 900.0);
    let (mut app, mut n) = un_fil_partage();
    let r8 = boite(&app, "r8");
    ranger(&mut app);
    la_salle_repond(&mut app, &mut n, Vec::new());
    let range = (boite(&app, "r8"), boite(&app, "r9"));
    assert_ne!(range.0, r8);
    appuyer_sur_revenir(&mut app, ecran);
    assert_eq!(boite(&app, "r8"), r8);
    let bob = le_pas_de_bob(&app, "r9");
    la_salle_repond(&mut app, &mut n, vec![bob]);
    app.dire_les_croisements(Vec::new(), 0);
    assert_eq!(boite(&app, "r8"), range.0, "rangé de nouveau");
    assert_eq!(boite(&app, "r9").left, range.1.left + 40.0);
    let dit = app.ui.toast_message().expect("il le dit");
    assert!(dit.ends_with("Clique encore sur « Revenir »."), "{dit}");
    appuyer_sur_revenir(&mut app, ecran);
    la_salle_repond(&mut app, &mut n, Vec::new());
    assert_eq!(app.dire_les_rangements_retires(), None, "il reste");
    assert_eq!(boite(&app, "r8"), r8);
    assert_eq!(boite(&app, "r9").left, range.1.left + 40.0);
    app.consigner();
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left, "repris");
}

/// **Un canevas à soi n'a pas changé** : « Revenir » y est un `Ctrl+Z`. Partagé, c'est un geste neuf, qu'un `Ctrl+Z` défait.
#[test]
fn ranger_380_partage_revenir_est_un_geste_neuf() {
    let (mut app, mut n) = un_fil_partage();
    let avant = (boite(&app, "r8"), boite(&app, "r9"));
    ranger(&mut app);
    let range = boite(&app, "r9");
    appuyer_sur_revenir(&mut app, (360.0, 760.0));
    assert_eq!((boite(&app, "r8"), boite(&app, "r9")), avant);
    la_salle_repond(&mut app, &mut n, Vec::new());
    assert!(app.executer(Commande::Annuler));
    assert_eq!(boite(&app, "r9"), range);
}

/// **Le rangement remis est l'œuvre de la salle, pas d'une main** : une IA emmène ensuite la réponse, et « Ranger » la reprend.
#[test]
fn ranger_380_un_rangement_remis_n_est_pas_d_une_main() {
    let (mut app, mut n) = un_fil_partage();
    ranger(&mut app);
    la_salle_repond(&mut app, &mut n, Vec::new());
    appuyer_sur_revenir(&mut app, (1440.0, 900.0));
    retailler_le_cadre(&mut app);
    let bob = le_pas_de_bob(&app, "r9");
    la_salle_repond(&mut app, &mut n, vec![bob]);
    app.dire_les_croisements(Vec::new(), 0);
    aucun_avis_de_l_humain(&mut app);
    poser(
        &mut app,
        "glucose_deplacer",
        r#"{"id":"r9","x":20000,"y":3000}"#,
    );
    app.consigner();
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left);
}

/// **« Disposer en colonnes » suit la même règle** : croisé, il se retire tout entier et le dit ; demandé par une IA, il se retire
/// sans rien me dire.
#[test]
fn ranger_380_des_colonnes_croisees_se_retirent() {
    for une_ia in [false, true] {
        let (mut app, mut n) = un_fil_partage();
        let noms = ["m", "q", "r", "r8", "r9"];
        let ou = |app: &GlucoseApp| noms.map(|id| boite(app, id));
        let mut voulu = ou(&app);
        let (touche, rang) = if une_ia { ("r", 2) } else { ("r9", 4) };
        match une_ia {
            true => poser(&mut app, "glucose_disposer", r#"{"dans":"m"}"#),
            false => app.disposer_en_colonnes(),
        }
        assert_ne!(ou(&app)[rang].left, voulu[rang].left, "il a bougé");
        let bob = le_pas_de_bob(&app, touche);
        la_salle_repond(&mut app, &mut n, vec![bob]);
        voulu[rang].left += 40.0;
        assert_eq!(ou(&app), voulu, "le pas de Bob, seul ; une IA : {une_ia}");
        let dit = app.dire_les_rangements_retires().map(|(dit, _)| dit);
        let phrase = "Quelqu'un a déplacé ces blocs en même temps. Clique encore sur « Disposer en colonnes ».";
        assert_eq!(dit, (!une_ia).then(|| phrase.to_string()));
    }
}

/// Ce que cette IA lit de cet appel.
fn demander(app: &mut GlucoseApp, client: &str, outil: &str, arguments: &str) -> Json {
    let appel = protocole::Appel {
        id: Json::Nul,
        nom: outil.into(),
        arguments: Json::lire(arguments).expect("JSON"),
        client: client.into(),
        moderne: true,
        portee: Default::default(),
    };
    app.executer_dans_sa_portee(&appel).expect("fait")
}

/// Les nœuds qu'une réponse dit retirés, et leur place.
fn retires(dit: &Json) -> Vec<(String, f64)> {
    let liste = dit.get("retires").and_then(|r| r.get("noeuds"));
    (liste.and_then(Json::as_liste).unwrap_or_default().iter())
        .map(|n| {
            let id = n.get("id").and_then(Json::as_str).expect("un nom");
            (
                id.to_string(),
                n.get("x").and_then(Json::as_f64).expect("x"),
            )
        })
        .collect()
}

/// **Deux IA envoient le même nœud au même endroit** (🐞 382) : il y va une fois. La seconde l'apprend à son appel suivant, une
/// fois, et elle seule ; ce qui l'a croisée n'est pas caché derrière son retrait.
#[test]
fn ranger_382_un_deplacement_d_ia_croise_se_retire_et_s_apprend() {
    let (mut app, mut n) = un_fil_partage();
    let avant = boite(&app, "r9").left;
    let r8 = boite(&app, "r8").left;
    let deux = r#"{"noeuds":[{"id":"r9","x":20000,"y":3000},{"id":"r8","x":15000,"y":3000}]}"#;
    demander(&mut app, "une IA", "glucose_deplacer", deux);
    assert_eq!(boite(&app, "r9").left, 20_000.0);
    let bob = le_pas_de_bob(&app, "r9");
    la_salle_repond(&mut app, &mut n, vec![bob]);
    assert_eq!(app.dire_les_rangements_retires(), None, "rien à l'écran");
    let ici = (boite(&app, "r9").left, boite(&app, "r8").left);
    assert_eq!(ici, (avant + 40.0, r8), "le pas de Bob, seul");

    let autre = demander(&mut app, "une autre", "glucose_quoi_de_neuf", "{}");
    assert_eq!(retires(&autre), [], "ce n'est pas la sienne");
    let dit = demander(&mut app, "une IA", "glucose_quoi_de_neuf", "{}");
    let attendus = [("r8".to_string(), r8), ("r9".to_string(), avant + 40.0)];
    let mut lus = retires(&dit);
    lus.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(lus, attendus);
    // Le pas de Bob, puis son propre retrait : partie de celui-ci, sa lecture serait vide.
    let autres = dit.get("autres").and_then(Json::as_liste).expect("autres");
    assert!(!autres.is_empty(), "ce qui l'a croisée se dit");
    let encore = demander(&mut app, "une IA", "glucose_quoi_de_neuf", "{}");
    assert_eq!(retires(&encore), [], "une fois");
}

/// **Rien ne l'a croisé, il reste** ; une main passée après s'ajoute.
#[test]
fn ranger_382_un_deplacement_d_ia_que_rien_ne_croise_reste() {
    let (mut app, mut n) = un_fil_partage();
    let seul = r#"{"id":"r9","x":20000,"y":3000}"#;
    demander(&mut app, "une IA", "glucose_deplacer", seul);
    la_salle_repond(&mut app, &mut n, Vec::new());
    let bob = le_pas_de_bob(&app, "r9");
    la_salle_repond(&mut app, &mut n, vec![bob]);
    app.dire_les_rangements_retires();
    assert_eq!(boite(&app, "r9").left, 20_040.0);
    let dit = demander(&mut app, "une IA", "glucose_quoi_de_neuf", "{}");
    assert_eq!(retires(&dit), []);
}
