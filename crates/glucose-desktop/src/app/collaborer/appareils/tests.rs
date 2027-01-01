use super::*;
use crate::app::collaborer::{CanevasPartage, Entree};
use crate::salle::lien::appareils::Mot;
use crate::salle::lien::{self, Moi};
use glucose_core::salle::code::Code;
use std::sync::{mpsc, Arc};

fn dedans(app: &mut GlucoseApp, code: Code) -> mpsc::Receiver<Ordre> {
    let (fil, _salle, confies) = lien::a_l_ecoute();
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0);
    let objets = Arc::clone(&app.disque.objets);
    app.lancement.agents.partage =
        Some(CanevasPartage::neuf(fil, code, qui, Entree::Dedans, objets));
    confies
}

fn parti(confies: &mpsc::Receiver<Ordre>) -> Vec<String> {
    confies
        .try_iter()
        .filter_map(|o| match o {
            Ordre::Admin(t) => Some(t),
            _ => None,
        })
        .collect()
}

fn appareil(id: &str, grade: &str, banni: bool) -> Appareil {
    Appareil {
        id: id.into(),
        grade: grade.into(),
        vu: 60_000,
        banni,
        en_ligne: !banni,
        ia: 0,
        nom: Some(format!("N{id}")),
    }
}

fn liste() -> Liste {
    Liste {
        nouveaux: false,
        anonymes: 2,
        ia_libre: false,
        appareils: vec![
            appareil("moi", "admin", false),
            appareil("lea", "lit", false),
            appareil("bob", "ecrit", true),
        ],
    }
}

#[test]
fn qui_est_entre_montre_chacun_et_ne_ferme_ni_a_l_administrateur_ni_deux_fois() {
    let (texte, choix) = page(Some(&liste()), 3_660_000);
    assert!(texte.contains("• Nmoi — administre, en ligne"), "{texte}");
    assert!(texte.contains("• Nlea — regarde, en ligne"), "{texte}");
    assert!(texte.contains("• Nbob — travaille, accès fermé"), "{texte}");
    assert!(texte.contains("fermé aux appareils jamais vus"), "{texte}");
    assert!(
        texte.contains("Et 2 connexions d'un Glucose plus ancien"),
        "{texte}"
    );
    let libelles: Vec<&str> = choix.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(
        libelles,
        [
            "Fermer l'accès à Nlea…",
            "Rouvrir à Nbob",
            "Laisser entrer de nouveaux appareils",
            "IA des invités : sur demande. Les laisser libres",
            "Retour",
            "Fermer"
        ]
    );
}

/// **Quand on l'a vu** : hier se dit hier, et une heure que la salle ne connaît pas ne se dit pas.
#[test]
fn partager_737_une_heure_inconnue_ne_se_dit_pas() {
    let maintenant = 1_798_770_000_000;
    let il_y_a = |minutes: u64| vu(maintenant, maintenant - minutes * 60_000);
    for (minutes, dit) in [
        (0, "vu à l'instant"),
        (59, "vu il y a 59 min"),
        (60, "vu il y a 1 h"),
        (1_439, "vu il y a 23 h"),
        (1_440, "vu hier"),
        (2_880, "vu il y a 2 j"),
    ] {
        assert_eq!(il_y_a(minutes).as_deref(), Some(dit));
    }
    assert_eq!(vu(maintenant, 0), None);
    let mut lea = liste().appareils.remove(1);
    (lea.en_ligne, lea.vu, lea.banni) = (false, 0, false);
    let dit = ligne(&lea, maintenant);
    assert!(!dit.contains("vu") && !dit.contains(','), "{dit}");
}

#[test]
fn fermer_la_porte_demande_d_abord_puis_vise_le_bon_appareil() {
    let mut app = GlucoseApp::new();
    let confies = dedans(&mut app, Code::neuf_administre([5; 32]));
    assert!(app.repondre_a_qui_entre(QUI));
    assert_eq!(parti(&confies), [r#"{"t":"qui"}"#]);
    app.recevoir_les_appareils(liste());
    let (q, _) = app.ui.question.as_ref().expect("la page est ouverte");
    assert!(
        q.texte.contains("Nlea"),
        "la page ouverte se récrit : {}",
        q.texte
    );

    assert!(app.repondre_a_qui_entre(Reponse::De(Famille::AppareilAFermer, 1)));
    assert!(
        parti(&confies).is_empty(),
        "rien ne part avant la confirmation"
    );
    assert!(app.repondre_a_qui_entre(CONFIRMER));
    assert_eq!(parti(&confies), [r#"{"t":"bannir","i":"lea"}"#]);
    assert!(app.repondre_a_qui_entre(Reponse::De(Famille::AppareilARouvrir, 2)));
    assert_eq!(parti(&confies), [r#"{"t":"pardonner","i":"bob"}"#]);
    // Bob est dehors : la question d'abord (324).
    assert!(app.repondre_a_qui_entre(OUVRIR_QUAND_MEME));
    assert_eq!(parti(&confies), [r#"{"t":"nouveaux","ouvert":true}"#]);
}

#[test]
fn un_travailleur_ne_demande_rien_a_la_salle() {
    let mut app = GlucoseApp::new();
    let confies = dedans(&mut app, Code::neuf([5; 32]));
    assert!(!app.repondre_a_qui_entre(QUI));
    assert!(parti(&confies).is_empty());
}

#[test]
fn le_nom_part_scelle_et_se_relit_avec_la_seule_cle_de_la_salle() {
    let code = Code::neuf([5; 32]);
    let moi = Moi {
        graine: None,
        nom: "Aigle Émeraude".into(),
        couleur: 2,
    };
    let dit = appareils::dire_moi(&moi, &code.cle(), &code.salle(), nonce_de(1));
    assert!(!dit.contains("Aigle"), "la salle ne lit pas le nom : {dit}");
    let o = crate::agents::json::Json::lire(&dit).expect("du JSON");
    let o = o
        .get("o")
        .and_then(crate::agents::json::Json::as_str)
        .expect("o");
    let reponse = format!(
        r#"{{"t":"qui","nouveaux":true,"a":[{{"i":"x1","grade":"lit","vu":5,"banni":false,"ligne":true,"o":"{o}"}}]}}"#
    );
    let m = crate::agents::json::Json::lire(&reponse).expect("du JSON");
    let lue = appareils::lire(&m, &code.cle(), &code.salle()).expect("une liste");
    assert_eq!(lue.appareils[0].nom.as_deref(), Some("Aigle Émeraude"));
    let autre = Code::neuf([6; 32]);
    let ailleurs = appareils::lire(&m, &autre.cle(), &autre.salle()).expect("une liste");
    assert_eq!(ailleurs.appareils[0].nom, None);
}

#[test]
fn le_secret_d_appareil_se_garde_et_change_d_une_salle_a_l_autre() {
    let d = std::env::temp_dir().join(format!("glucose-appareil-{}", std::process::id()));
    let chemin = d.join("appareil");
    let g = graine(&chemin).expect("tirée");
    assert_eq!(graine(&chemin), Some(g), "la même au lancement suivant");
    let (a, b) = (Code::neuf([5; 32]), Code::neuf([6; 32]));
    assert_ne!(a.secret_d_appareil(&g), b.secret_d_appareil(&g));
    assert_eq!(a.secret_d_appareil(&g), a.secret_d_appareil(&g));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn dans_une_salle_administree_un_travailleur_ne_gere_plus_les_codes() {
    let mut app = GlucoseApp::new();
    let boutons = |app: &mut GlucoseApp| {
        app.montrer_collaborer();
        let (q, _) = app.ui.question.as_ref().expect("ouverte");
        let gere = |l: &str| q.choix.iter().any(|c| c.0.starts_with(l));
        assert_eq!(app.peut_changer_les_codes(), gere("Changer les codes"));
        (
            gere("Changer les codes"),
            gere("Copier le code pour regarder"),
        )
    };
    let _fil = dedans(&mut app, Code::neuf([5; 32]));
    assert_eq!(
        boutons(&mut app),
        (true, true),
        "sans administrateur, comme avant"
    );
    app.la_salle_dit(Mot::Etat {
        administree: true,
        ia: false,
        demandes: 0,
        efface: false,
    });
    assert_eq!(boutons(&mut app), (false, false));
    let _fil = dedans(&mut app, Code::neuf_administre([5; 32]));
    app.la_salle_dit(Mot::Etat {
        administree: true,
        ia: false,
        demandes: 0,
        efface: false,
    });
    assert_eq!(boutons(&mut app), (true, true), "l'administrateur gère");
}

#[test]
fn sans_accord_l_ia_d_un_invite_est_refusee_et_la_demande_part_une_fois() {
    let mut app = GlucoseApp::new();
    let confies = dedans(&mut app, Code::neuf([5; 32]));
    assert!(!app.les_ia_sont_refusees_ici(), "la salle n'a rien dit");
    app.la_salle_dit(Mot::Etat {
        administree: true,
        ia: false,
        demandes: 0,
        efface: false,
    });
    assert!(app.les_ia_sont_refusees_ici());
    assert!(app.les_ia_sont_refusees_ici());
    assert_eq!(parti(&confies), [r#"{"t":"ia_demande"}"#]);
    app.la_salle_dit(Mot::Droit(true));
    assert!(!app.les_ia_sont_refusees_ici());
}

#[test]
fn l_administrateur_accorde_les_ia_a_qui_demande() {
    let mut app = GlucoseApp::new();
    let confies = dedans(&mut app, Code::neuf_administre([5; 32]));
    let mut l = liste();
    l.appareils[1].ia = 1;
    let (texte, choix) = page(Some(&l), 0);
    assert!(texte.contains("demande à brancher une IA"), "{texte}");
    assert!(choix.iter().any(|c| c.0 == "Laisser Nlea brancher une IA"));
    app.recevoir_les_appareils(l);
    assert!(app.repondre_a_qui_entre(Reponse::De(Famille::IaPermise, 1)));
    assert!(app.repondre_a_qui_entre(Reponse::De(Famille::IaRefusee, 1)));
    assert!(app.repondre_a_qui_entre(IA_LIBRES));
    assert_eq!(
        parti(&confies),
        [
            r#"{"t":"ia_accord","i":"lea","oui":true}"#,
            r#"{"t":"ia_accord","i":"lea","oui":false}"#,
            r#"{"t":"ia_libre","libre":true}"#
        ]
    );
}

/// Un nonce de test, tiré de sa graine : aucun littéral de nonce dans les épreuves.
fn nonce_de(graine: u8) -> [u8; 12] {
    std::array::from_fn(|i| graine.wrapping_mul(17).wrapping_add(i as u8))
}

/// 🐞 319 — **l'administrateur refuse les IA : aucune photo ne part non plus**. Elle se servait avant qu'on le demande.
#[test]
fn ia_319_une_photo_ne_part_pas_quand_les_ia_sont_refusees() {
    let mut app = GlucoseApp::new();
    let _fil = dedans(&mut app, Code::neuf([5; 32]));
    app.la_salle_dit(Mot::Etat {
        administree: true,
        ia: false,
        demandes: 0,
        efface: false,
    });
    let boite = crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {}));
    app.lancement.agents.boite = Some(boite.clone());
    // Un programme de cet ordinateur, autorisé ici : seul l'administrateur le refuse.
    app.repondre_a_l_agent("Une IA".into(), Reponse::Oui);
    let (envoi, recue) = std::sync::mpsc::channel();
    let lire = |t: &str| crate::agents::json::Json::lire(t).expect("JSON");
    boite.deposer(crate::agents::Demande {
        appel: crate::agents::protocole::Appel {
            id: lire("1"),
            nom: "glucose_voir".into(),
            arguments: lire(r#"{"id":"photo"}"#),
            client: "Une IA".into(),
            moderne: true,
            portee: Default::default(),
        },
        reponse: envoi,
        cle: None,
        sort: Default::default(),
    });
    app.suivre_les_agents();
    let dit = recue.try_recv().expect("répondu");
    assert!(
        dit.contains("l'administrateur de ce document partagé"),
        "{dit}"
    );
}

/// 🐞 324 — **rouvrir aux nouveaux prévient, si quelqu'un est dehors** : il reviendrait sous un autre nom. Sinon, rien ne se demande.
#[test]
fn ia_324_rouvrir_aux_nouveaux_previent_si_quelqu_un_est_dehors() {
    for dehors in [false, true] {
        let mut app = GlucoseApp::new();
        let confies = dedans(&mut app, Code::neuf_administre([5; 32]));
        let mut l = liste();
        l.nouveaux = false;
        l.appareils.iter_mut().for_each(|a| a.banni = false);
        l.appareils[1].banni = dehors;
        let cp = app.lancement.agents.partage.as_mut().expect("dedans");
        cp.qui_entre.liste = Some(l);
        assert!(app.repondre_a_qui_entre(NOUVEAUX));
        if dehors {
            assert!(
                parti(&confies).is_empty(),
                "rien ne s'ouvre avant sa réponse"
            );
            let (q, _) = app.ui.question.as_ref().expect("la question");
            assert!(q.texte.contains("revenir sous un autre nom"), "{}", q.texte);
            assert_eq!(q.choix[0].1, crate::app::collaborer::changer::CHANGER);
            assert!(app.repondre_a_qui_entre(OUVRIR_QUAND_MEME));
        }
        assert_eq!(parti(&confies).len(), 1, "la porte s'ouvre une fois");
    }
}
