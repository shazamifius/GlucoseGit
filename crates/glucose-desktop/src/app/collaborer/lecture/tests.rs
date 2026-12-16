//! **🐞 99** (fiche 329 ; les épreuves du chef, 11/12 7 h 58) : trois pairs simulés par leurs vraies
//! lettres — une beta.6 (ses curseurs seuls), une beta.11 (sa sélection sans annonce), un appareil à
//! jour (son annonce, puis sa sélection) —, et le message seulement au-delà de ce qu'un pair lit.

use super::super::{lien, CanevasPartage, Entree, Pair};
use super::*;
use crate::salle::lien::Nouvelle;
use glucose_core::salle::code::Code;
use glucose_core::store::journal::Main;
use glucose_core::types::Annotation;
use std::sync::Arc;
use std::time::Instant;

fn de(marque: &str, nom: &str, corps: Corps) -> Lettre {
    Lettre {
        marque: marque.into(),
        nom: nom.into(),
        couleur: 1,
        main: Main::Humain,
        corps,
    }
}

fn curseur() -> Corps {
    Corps::Curseur {
        tableau: "main".into(),
        x: 1.0,
        y: 2.0,
    }
}

fn selection() -> Corps {
    Corps::Selection {
        tableau: "main".into(),
        ids: Vec::new(),
        en_tout: 0,
        age: 0,
    }
}

/// Ce qu'envoient la beta.6, la beta.11 et un appareil à jour, dans l'ordre de leur fil.
fn les_trois() -> Vec<Lettre> {
    vec![
        de("b6", "Téléphone", curseur()),
        de("b11", "Portable", curseur()),
        de("b11", "Portable", selection()),
        de(
            "neuf",
            "Bureau",
            Corps::Lecture {
                jusqu_au_schema: DOCUMENT_VERSION,
            },
        ),
        de("neuf", "Bureau", selection()),
    ]
}

/// Une application partagée, reliée à une salle qui ne répond pas, sa base partie, où les trois
/// entrent ensuite.
fn app_partagee() -> GlucoseApp {
    app_partagee_avec(les_trois())
}

/// [`app_partagee`], avec ces pairs-là.
fn app_partagee_avec(pairs: Vec<Lettre>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let lien = lien::lancer(
        "http://127.0.0.1:9",
        Code::neuf([7; 32]),
        0,
        crate::agents::Boite::nouvelle(Arc::new(|| {})),
        Default::default(),
    );
    let qui = ("moi".into(), "Moi".into(), 0);
    let cp = CanevasPartage::neuf(
        lien,
        Code::neuf([7; 32]),
        qui,
        Entree::Partage,
        Arc::clone(&app.disque.objets),
    );
    app.lancement.agents.partage = Some(cp);
    app.store.partager_ce_canevas("moi");
    // La base part avant que quiconque entre : les pairs la recevront entière en entrant.
    app.faire_partir();
    for l in pairs {
        app.une_nouvelle(Nouvelle::Curseur(Box::new(l)));
    }
    app.ui.current_toast = None;
    app
}

/// Pose un texte libre (le schéma 9, LIBRE_DEPUIS), puis fait un tour du partage.
fn poser_un_texte(app: &mut GlucoseApp, id: &str) {
    let b = app.store.project.active_board_id.clone();
    app.store.add_annotation(&b, texte(id, true));
    app.store.partager_les_gestes();
    // Le vrai tour de la boucle : ce qui part, puis ce qu'il faut en dire.
    app.suivre_le_canevas_partage();
}

/// Un texte ; `libre` : sa largeur suit ce qu'on tape (le schéma 9, LIBRE_DEPUIS), sinon fixe
/// (au plancher de toute lettre).
fn texte(id: &str, libre_ici: bool) -> Annotation {
    let mut t = Annotation::text(id, 0.0, 0.0, "neuf");
    if let Annotation::Text { libre, .. } = &mut t {
        *libre = libre_ici;
    }
    t
}

fn message(app: &GlucoseApp) -> String {
    app.ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default()
}

/// **Un geste** (au schéma de la fusion champ par champ, FUSION-132) : la beta.6 peut ne pas le
/// voir — on le dit, par son nom, sans rien affirmer de plus que ce qu'on sait ; la beta.11, dont on
/// sait qu'elle ne lit pas si loin, est nommée sûrement ; l'appareil à jour le lit : rien.
/// Une fois seulement.
#[test]
fn test_99_un_geste_nomme_seulement_qui_peut_ne_pas_le_lire() {
    let mut app = app_partagee();
    poser_un_texte(&mut app, "t1");
    let dit = message(&app);
    assert!(dit.contains("Si « Téléphone » a encore la bêta 6"), "{dit}");
    assert!(
        dit.contains("« Portable » a une version de Glucose trop ancienne"),
        "{dit}"
    );
    assert!(!dit.contains("Bureau"), "{dit}");
    app.ui.current_toast = None;
    poser_un_texte(&mut app, "t2");
    assert_eq!(message(&app), "", "une fois par séance");
}

/// **Rien au-delà de ce qu'il lit** : entre appareils à jour, un geste ne fait rien dire.
#[test]
fn test_99_ce_que_tous_lisent_ne_dit_rien() {
    let a_jour = les_trois()
        .into_iter()
        .filter(|l| l.nom == "Bureau")
        .collect();
    let mut app = app_partagee_avec(a_jour);
    let b = app.store.project.active_board_id.clone();
    app.store.add_annotation(&b, texte("fixe", false));
    app.store.partager_les_gestes();
    app.faire_partir();
    app.dire_qui_ne_lit_pas();
    assert_eq!(message(&app), "");
}

/// **Pendant la frappe**, rien : le message attendrait le geste suivant, qui est la lettre tapée.
/// Il vient quand la frappe finit.
#[test]
fn test_99_rien_pendant_la_frappe() {
    let mut app = app_partagee();
    let b = app.store.project.active_board_id.clone();
    app.store.add_annotation(&b, texte("t", true));
    app.editing_session = Some(crate::renderer::TextEditSession {
        ann_id: "t".into(),
        buffer: "neuf".into(),
        selection: glucose_core::text::Selection::at(0),
        goal_x: None,
        blink_timer: Instant::now(),
        curseur_visible: true,
    });
    app.store.partager_les_gestes();
    app.faire_partir();
    app.dire_qui_ne_lit_pas();
    assert_eq!(message(&app), "", "pas pendant la frappe");
    app.editing_session = None;
    app.dire_qui_ne_lit_pas();
    assert!(message(&app).contains("Téléphone"));
}

/// **Sûr quand c'est sûr** : une lettre du schéma 16 (le jour où la salle l'écrira), la beta.11 ne
/// la lit pas — dit sans « si » ; l'appareil à jour la lit — rien ; un pair parti n'est plus dit.
#[test]
fn test_99_au_dela_du_15_la_beta_11_est_dite_surement() {
    let mut pairs = BTreeMap::new();
    let lecteur = |corps: &[Corps]| Lecture {
        lecteur: corps.iter().fold(Lecteur::default(), |l, c| l.apprendre(c)),
        prevenu: Prevenu::Non,
    };
    let pair = |nom: &str, lecture: Lecture, vu: Instant| Pair {
        nom: nom.into(),
        couleur: 1,
        curseur: None,
        regard: None,
        vu,
        lecture,
    };
    let annonce = Corps::Lecture {
        jusqu_au_schema: 16,
    };
    let parti = Instant::now() - SILENCE - std::time::Duration::from_secs(1);
    pairs.insert(
        "b11".into(),
        pair("Portable", lecteur(&[selection()]), Instant::now()),
    );
    pairs.insert(
        "neuf".into(),
        pair("Bureau", lecteur(&[annonce, selection()]), Instant::now()),
    );
    pairs.insert("loin".into(), pair("Ancien", lecteur(&[curseur()]), parti));
    marquer_qui_ne_lit_pas(&mut pairs, 16);
    let dit = ce_qu_il_faut_dire(&mut pairs);
    assert_eq!(dit.len(), 1, "{dit:?}");
    assert!(dit[0].starts_with("« Portable » a une version de Glucose trop ancienne"));
}

/// **Mon annonce part juste avant ma sélection**, sur le fil des curseurs : sans elle, qui reçoit
/// ma sélection me prendrait pour une version d'avant.
#[test]
fn test_99_mon_annonce_dit_jusqu_ou_je_lis() {
    let app = app_partagee();
    let cp = app.lancement.agents.partage.as_ref().expect("partagé");
    let l = mon_annonce(cp);
    assert_eq!(
        l.corps,
        Corps::Lecture {
            jusqu_au_schema: DOCUMENT_VERSION
        }
    );
    assert_eq!(Lettre::lire(&l.ecrire()).expect("elle se relit"), l);
}

/// **Mon annonce part juste avant ma sélection**, sur le fil des curseurs, à chaque regard dit
/// (mon arrivée, chaque bonjour) : sans elle, qui reçoit ma sélection me prendrait pour une version
/// d'avant, et me dirait à tort ne pas voir ce qu'il pose.
#[test]
fn test_99_mon_annonce_precede_ma_selection() {
    let (lien, _nouvelles, ordres) = lien::a_l_ecoute();
    let mut app = GlucoseApp::new();
    let qui = ("moi".into(), "Moi".into(), 0);
    let cp = CanevasPartage::neuf(
        lien,
        Code::neuf([7; 32]),
        qui,
        Entree::Partage,
        Arc::clone(&app.disque.objets),
    );
    app.lancement.agents.partage = Some(cp);
    while ordres.try_recv().is_ok() {}
    app.dire_mon_regard();
    let corps: Vec<Corps> = ordres
        .try_iter()
        .filter_map(|o| match o {
            Ordre::Curseur(clair) => Some(Lettre::lire(&clair).expect("elle se lit").corps),
            _ => None,
        })
        .collect();
    assert!(
        matches!(
            corps.as_slice(),
            [Corps::Lecture { jusqu_au_schema }, Corps::Selection { .. }]
                if *jusqu_au_schema == DOCUMENT_VERSION
        ),
        "{corps:?}"
    );
}
