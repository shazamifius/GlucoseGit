//! REGARD-1 : sa dernière sélection se retient, part aux autres, se redit à qui arrive ; celle
//! d'un autre se lit, datée de l'âge qu'elle dit.

use super::super::{lien, CanevasPartage, Entree};
use super::*;
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::Lettre;
use glucose_core::types::BoardImage;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Une application où trois nœuds sont posés, `a`, `b`, `c`, et aucun choisi.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        let x = 20.0 * i as f64;
        app.store
            .add_image(&board, BoardImage::new(id, x, 0.0, 10.0, 10.0));
    }
    // Poser un nœud le choisit.
    app.store.clear_selection();
    app
}

fn choisir(app: &mut GlucoseApp, ids: &[&str]) {
    app.store.clear_selection();
    for id in ids {
        app.store.select_image((*id).to_string(), true);
    }
}

/// Dans un canevas partagé, sous la marque de Bob ; rend ce que Glucose confie au fil.
fn dedans(app: &mut GlucoseApp) -> mpsc::Receiver<lien::Ordre> {
    let (fil, _salle, confies) = lien::a_l_ecoute();
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0);
    let objets = Arc::clone(&app.disque.objets);
    let code = Code::neuf([7; 32]);
    let cp = CanevasPartage::neuf(fil, code, qui, Entree::Dedans, objets);
    app.lancement.agents.partage = Some(cp);
    confies
}

/// La sélection que ce Glucose a confiée au fil, s'il en a confié une.
fn selection_partie(confies: &mpsc::Receiver<lien::Ordre>) -> Option<(Vec<String>, u64)> {
    confies.try_iter().find_map(|o| {
        let lien::Ordre::Curseur(clair) = o else {
            return None;
        };
        match Lettre::lire(&clair).expect("une lettre").corps {
            Corps::Selection { ids, age, .. } => Some((ids, age)),
            _ => None,
        }
    })
}

fn d_alice(corps: Corps) -> Lettre {
    Lettre {
        marque: "a1ce".into(),
        appareil: String::new(),
        nom: "Aigle Émeraude".into(),
        couleur: 1,
        main: Main::Humain,
        corps,
    }
}

/// **Sa dernière sélection non vide est son regard** : vider la sélection ne l'efface pas ; la
/// même réécrite sans passer par le vide (un geste d'IA la remet telle qu'elle était) garde son
/// heure ; choisie de nouveau après le vide, elle en prend une neuve.
#[test]
fn regard_1_sa_derniere_selection_est_son_regard() {
    let mut app = app();
    app.suivre_le_regard();
    assert_eq!(app.lancement.agents.regards.ici, None, "rien de choisi");
    choisir(&mut app, &["b", "a"]);
    app.suivre_le_regard();
    let ici = app.lancement.agents.regards.ici.clone().expect("un regard");
    assert_eq!(
        (ici.ids, ici.en_tout),
        (vec!["b".to_string(), "a".into()], 2)
    );
    assert_eq!(ici.tableau, app.store.project.active_board_id);
    choisir(&mut app, &[]);
    app.suivre_le_regard();
    let reste = app.lancement.agents.regards.ici.clone().map(|r| r.ids);
    assert_eq!(
        reste,
        Some(vec!["b".into(), "a".into()]),
        "vider ne l'efface pas"
    );

    choisir(&mut app, &["c"]);
    app.suivre_le_regard();
    let regarde = |app: &GlucoseApp| app.lancement.agents.regards.ici.clone().expect("c");
    app.lancement
        .agents
        .regards
        .ici
        .as_mut()
        .expect("c")
        .quand_ms = 0;
    choisir(&mut app, &["c"]);
    app.suivre_le_regard();
    assert_eq!(
        regarde(&app).quand_ms,
        0,
        "la même, réécrite : son heure reste"
    );
    choisir(&mut app, &[]);
    app.suivre_le_regard();
    choisir(&mut app, &["c"]);
    app.suivre_le_regard();
    assert!(
        regarde(&app).quand_ms > 0,
        "choisie de nouveau : une heure neuve"
    );
}

/// **Mon regard part, et se redit à qui arrive** : quand il change, au bonjour d'un autre, au
/// mien ; jamais à son simple curseur. Celui d'un autre se lit, daté de l'âge qu'il dit, et une
/// IA les lit tous, le plus récent d'abord.
#[test]
fn regard_1_mon_regard_part_et_celui_d_un_autre_se_lit() {
    let mut app = app();
    let confies = dedans(&mut app);
    let entree = |app: &mut GlucoseApp, e| {
        app.lancement
            .agents
            .partage
            .as_mut()
            .expect("partagé")
            .entree = e;
    };
    entree(&mut app, Entree::AttendLaBase);
    choisir(&mut app, &["a"]);
    app.suivre_le_regard();
    assert_eq!(
        selection_partie(&confies),
        None,
        "rien ne part avant d'être dedans"
    );
    entree(&mut app, Entree::Dedans);
    app.dire_mon_regard();
    assert_eq!(selection_partie(&confies), Some((vec!["a".into()], 0)));
    choisir(&mut app, &["b"]);
    app.suivre_le_regard();
    assert_eq!(
        selection_partie(&confies),
        Some((vec!["b".into()], 0)),
        "il change"
    );
    app.suivre_le_regard();
    assert_eq!(
        selection_partie(&confies),
        None,
        "rien de neuf, rien ne part"
    );

    let curseur = Corps::Curseur {
        tableau: "main".into(),
        x: 1.0,
        y: 2.0,
    };
    app.un_curseur(d_alice(curseur));
    assert_eq!(
        selection_partie(&confies),
        None,
        "un curseur n'appelle rien"
    );
    let bonjour = Corps::Demande {
        cles: Vec::new(),
        bonjour: true,
    };
    app.une_lettre_qui_passe(d_alice(bonjour));
    assert!(
        selection_partie(&confies).is_some(),
        "redit au bonjour d'Alice"
    );
    app.salle_a_jour(0);
    assert!(selection_partie(&confies).is_some(), "redit à mon bonjour");

    let sienne = Corps::Selection {
        tableau: "main".into(),
        ids: vec!["b".into(), "c".into()],
        en_tout: 40,
        age: 120,
    };
    app.un_curseur(d_alice(sienne));
    let regards = app.regards_en_json();
    let texte = |j: &Json, cle| j.get(cle).and_then(Json::as_str).map(String::from);
    let appareils: Vec<_> = regards.iter().map(|r| texte(r, "appareil")).collect();
    assert_eq!(
        appareils,
        [Some("ici".into()), Some("Aigle Émeraude".into())],
        "le plus récent d'abord"
    );
    let alice = &regards[1];
    assert_eq!(alice.get("en_tout").and_then(Json::as_f64), Some(40.0));
    assert_eq!(
        regards[0].get("en_tout"),
        None,
        "une sélection entière ne le redit pas"
    );
    let quand = app.lancement.agents.partage.as_ref().expect("dedans").pairs["a1ce"]
        .regard
        .as_ref()
        .expect("son regard")
        .quand_ms;
    let il_y_a = maintenant_ms().saturating_sub(quand);
    assert!((119_000..=125_000).contains(&il_y_a), "il y a {il_y_a} ms");
}

/// Un dossier choisi est un regard comme un autre nœud (vu au pilote le 30/11 : seul, il n'en
/// faisait pas ; avec une image, il manquait à la liste).
#[test]
fn regard_1_un_dossier_choisi_est_regarde() {
    let mut app = app();
    choisir(&mut app, &["a"]);
    app.store.select_folder("un-dossier".into(), true);
    app.suivre_le_regard();
    let ici = app.lancement.agents.regards.ici.clone().expect("un regard");
    assert_eq!(ici.ids, ["a", "un-dossier"]);
    // Un dossier de plus, rien d'autre : sa marque seule dit que le regard a changé.
    app.store.select_folder("un-autre".into(), true);
    app.suivre_le_regard();
    let ici = app
        .lancement
        .agents
        .regards
        .ici
        .clone()
        .expect("deux dossiers");
    assert_eq!(ici.ids, ["a", "un-dossier", "un-autre"]);
}

/// **🐞 46 — sans rien de choisi, le bonjour reçoit quand même un « je suis là »** : un regard
/// vide part ; reçu, il ne devient le regard de personne.
#[test]
fn bug_46_sans_rien_de_choisi_je_dis_quand_meme_que_je_suis_la() {
    let mut app = app();
    let confies = dedans(&mut app);
    app.une_lettre_qui_passe(d_alice(Corps::Demande {
        cles: Vec::new(),
        bonjour: true,
    }));
    assert_eq!(selection_partie(&confies), Some((Vec::new(), 0)));
    app.une_nouvelle(lien::Nouvelle::Curseur(Box::new(d_alice(
        Corps::Selection {
            tableau: "t".into(),
            ids: Vec::new(),
            en_tout: 0,
            age: 0,
        },
    ))));
    let cp = app.lancement.agents.partage.as_ref().expect("le partage");
    assert_eq!(cp.presents().len(), 1, "il est là");
    assert!(cp.presents()[0].regard.is_none(), "sans regard");
}

/// **Derrière un rideau personnel, rien ne dit où je suis** (🐞 277) : ni la souris ni la sélection ne nomment son tableau
/// ou ses nœuds ; je suis là quand même, et de retour au grand jour, tout repart. **De même s'il a perdu sa membrane** (🐞 387) :
/// la dernière garde les retenait, et le disait à chaque pas comme un défaut.
#[test]
fn regard_277_derriere_un_rideau_personnel_rien_ne_le_nomme() {
    for sans_porte in [false, true] {
        rien_ne_nomme_le_rideau(sans_porte);
    }
}

fn rien_ne_nomme_le_rideau(sans_porte: bool) {
    use glucose_core::curtain_model::CurtainOwner;
    use glucose_core::types::Annotation;
    let mut app = app();
    let main = app.store.project.active_board_id.clone();
    let m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    app.store.add_annotation(&main, m);
    let moi = CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#ff0000".into(),
    };
    let rideau = app.store.creer_un_rideau("m", moi, 1).expect("un rideau");
    let photo = BoardImage::new("secrete", 0.0, 0.0, 10.0, 10.0);
    app.store.add_image(&rideau, photo);
    if sans_porte {
        app.store.update_annotation(&main, "m", |a| {
            if let Annotation::Membrane { curtains, .. } = a {
                curtains.clear();
            }
        });
        assert!(app.store.membrane_du_rideau(&rideau).is_none());
    }
    let confies = dedans(&mut app);
    app.curseur.vu = true;
    for (tableau, choisi) in [(&main, "a"), (&rideau, "secrete"), (&main, "b")] {
        app.store.project.active_board_id.clone_from(tableau);
        choisir(&mut app, &[choisi]);
        app.suivre_le_regard();
        app.dire_mon_regard();
        let derriere = *tableau == rideau;
        app.mouse_pos = (120.0, 80.0);
        let cp = app.lancement.agents.partage.as_mut().expect("partagé");
        cp.curseur_parti = None;
        let (ou, x, y) = app.curseur_a_partir().expect("je suis là");
        assert_eq!((x, y) == (0.0, 0.0), derriere, "ni le point");
        // Partie il y a une seconde, puis la souris bouge : ce mouvement non plus ne se devine pas.
        let cp = app.lancement.agents.partage.as_mut().expect("partagé");
        let hier = Instant::now() - Duration::from_secs(1);
        cp.curseur_parti = Some((hier, ou.clone(), x, y));
        app.mouse_pos = (300.0, 200.0);
        assert_eq!(app.curseur_a_partir().is_none(), derriere, "ni le geste");
        let dites: Vec<Corps> = (confies.try_iter())
            .filter_map(|o| match o {
                lien::Ordre::Curseur(clair) => {
                    Some(Lettre::lire(&clair).expect("une lettre").corps)
                }
                _ => None,
            })
            .filter(|c| matches!(c, Corps::Selection { .. }))
            .collect();
        let dites = format!("{ou} {dites:?}");
        assert!(dites.contains("Selection"), "je suis là : {dites}");
        for nom in [tableau.as_str(), choisi] {
            assert_eq!(dites.contains(nom), !derriere, "{nom} : {dites}");
        }
    }
    // Ce Glucose, lui, le retient : ses agents savent sur quoi il travaille.
    app.store.project.active_board_id = rideau;
    choisir(&mut app, &["secrete"]);
    app.suivre_le_regard();
    let ici = app.lancement.agents.regards.ici.as_ref();
    assert_eq!(ici.expect("retenu").ids, ["secrete"]);
    app.dire_mon_regard();
    let cp = app.lancement.agents.partage.as_ref().expect("partagé");
    assert_eq!(cp.dire_ce_qui_est_retenu(), None, "aucune fausse alarme");
}
