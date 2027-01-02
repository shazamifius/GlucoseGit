//! **L'écran de la porte du canevas** (fiche 648) : donner un accès, le changer, le reprendre, choisir qui répond. Tout par les
//! réponses de l'utilisateur, devant un relais.

use super::*;
use crate::agents::publique::http::{formulaire, pourcent};
use crate::app::porte_publique::tests::{RETOUR, VERIFICATEUR};
use crate::interactions::question::tests::repondre;
use crate::ui::question::{Famille, Question, Reponse as Touche, Suite};
use glucose_core::encodage::base64_adresse;
use glucose_core::types::Annotation;
use std::sync::atomic::Ordering;

pub(super) fn a_l_ecran(s: &Scene) -> &Question {
    &s.porte.app.ui.question.as_ref().expect("une question").0
}

fn boutons(s: &Scene) -> Vec<&str> {
    (a_l_ecran(s).choix.iter())
        .map(|(dit, _)| dit.as_str())
        .collect()
}

/// Touche le bouton qui commence ainsi.
pub(super) fn toucher(s: &mut Scene, debut: &str) {
    let choix = &a_l_ecran(s).choix;
    let trouve = choix.iter().find(|(dit, _)| dit.starts_with(debut));
    let (_, reponse) = *trouve.unwrap_or_else(|| panic!("{debut} : {choix:?}"));
    repondre(&mut s.porte.app, reponse);
}

pub(super) fn fenetre(s: &mut Scene) -> String {
    s.porte.app.montrer_la_porte_du_canevas("");
    a_l_ecran(s).texte.clone()
}

pub(super) fn a_jour(d: &Path) -> Scene {
    let mut s = Scene::ouvrir(d, Sait::Tout);
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.tourner();
    // Une membrane de plus sur le même tableau, et une dans « Missions ».
    let mut hotels = Annotation::membrane("hotels", 2000.0, 0.0, 400.0, 400.0);
    if let Annotation::Membrane { text, .. } = &mut hotels {
        *text = Some("Hôtels".into());
    }
    s.porte.app.store.add_annotation(enclos::T, hotels);
    s
}

/// Nova a la membrane « m », et sa page est ouverte.
fn page_de_nova(d: &Path) -> Scene {
    let mut s = a_jour(d);
    s.donner_a_nova(true);
    s.tourner();
    fenetre(&mut s);
    toucher(&mut s, "Nova (nova.exemple)…");
    s
}

/// Ce que Nova a, d'après le registre : la membrane, et si elle y écrit.
fn a_nova(s: &Scene) -> Vec<(String, bool)> {
    let cle = sha256(CLE_DE_NOVA.as_bytes());
    let ias = crate::app::porte_publique::canevas::ias::lire(&s.registre());
    let ia = ias.into_iter().find(|ia| ia.cle == cle);
    let reglages = ia.map_or(Vec::new(), |ia| ia.reglages);
    assert!(reglages.len() < 2, "un seul réglage reste");
    let membranes = reglages.into_iter().flat_map(|(_, r)| r.membranes);
    membranes.map(|p| (p.membrane, p.ecrire)).collect()
}

fn champ(j: &Json, nom: &str) -> String {
    let trouve = j.get(nom).and_then(Json::as_str);
    trouve.unwrap_or_else(|| panic!("{nom} : {j:?}")).into()
}

/// Claude s'inscrit à cette porte ; rend son identité.
pub(super) fn s_inscrire(s: &mut Scene, porte: &str) -> String {
    let inscription = format!(r#"{{"client_name":"Claude","redirect_uris":["{RETOUR}"]}}"#);
    let (statut, j) = s.demander(porte, "/register", inscription);
    assert_eq!(statut, 201.0, "{j:?}");
    champ(&j, "client_id")
}

/// Claude demande la porte ; rend sa demande.
pub(super) fn demander_la_porte(s: &mut Scene, porte: &str, client: &str) -> String {
    let defi = base64_adresse(&sha256(VERIFICATEUR.as_bytes()));
    let params = Json::objet([
        ("response_type", Json::from("code")),
        ("client_id", Json::from(client)),
        ("redirect_uri", Json::from(RETOUR)),
        ("code_challenge", Json::from(defi)),
        ("code_challenge_method", Json::from("S256")),
    ]);
    let (statut, j) = s.demander(porte, "/authorize/demande", params.ecrire());
    assert_eq!(statut, 200.0, "{j:?}");
    s.porte.app.suivre_la_porte_publique();
    passer_le_code(&mut s.porte.app);
    champ(&j, "demande")
}

/// L'accord donné, Claude l'échange contre sa clé.
pub(super) fn echanger(s: &mut Scene, porte: &str, client: &str, demande: String) -> String {
    let attente = Json::objet([("demande", Json::from(demande))]).ecrire();
    let (_, j) = s.demander(porte, "/authorize/attente", attente);
    let redirection = champ(&j, "redirection");
    let code = formulaire(redirection.split_once('?').expect("paramètres").1);
    let code = &code.iter().find(|(k, _)| k == "code").expect("un code").1;
    let echange = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={VERIFICATEUR}",
        pourcent(code),
        pourcent(RETOUR),
        pourcent(client),
    );
    let (statut, j) = s.demander(porte, "/token", echange);
    assert_eq!(statut, 200.0, "{j:?}");
    champ(&j, "access_token")
}

/// La porte est ouverte, sans aucun accès : l'adresse vient d'être copiée.
fn qui_attend_une_ia(d: &Path) -> (Scene, String) {
    let mut s = a_jour(d);
    fenetre(&mut s);
    toucher(&mut s, "Copier l'adresse");
    repondre(&mut s.porte.app, Touche::Annuler);
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    let porte = s.porte_du_canevas();
    (s, porte)
}

/// **Du premier geste au premier mot** : l'adresse copiée ouvre la porte, l'IA demande, la question dit pour qui l'accès vaudra,
/// et l'IA écrit avec sa clé. Rien n'est écrit sur ce PC seul : tout est au registre.
#[test]
fn ecran_648_donner_un_acces_par_le_canevas() {
    let d = dossier("ecran-648-donner");
    let mut s = a_jour(&d);
    let porte = s.porte_du_canevas();
    assert_eq!(s.tour(), None, "personne à servir");
    let dit = fenetre(&mut s);
    assert!(
        dit.starts_with("Aucune IA n'a d'accès à ce document"),
        "{dit}"
    );
    toucher(&mut s, "Copier l'adresse");
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    s.tourner();
    let dit = a_l_ecran(&s).texte.clone();
    assert!(dit.starts_with("Adresse copiée"), "{dit}");
    assert!(
        dit.contains("Cet appareil répond aux IA de ce document."),
        "la fenêtre suit la porte : {dit}"
    );
    repondre(&mut s.porte.app, Touche::Annuler);

    let client = s_inscrire(&mut s, &porte);
    let demande = demander_la_porte(&mut s, &porte, &client);
    s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
    let texte = a_l_ecran(&s).texte.clone();
    assert!(
        texte.contains("Toute personne qui a son code d'administrateur pourra le voir"),
        "{texte}"
    );
    assert_eq!(
        boutons(&s),
        [
            "Où elle écrit",
            "Autoriser : choisis d'abord où elle écrit",
            "Refuser"
        ],
        "ni « Jusqu'à quand », ni tout le document"
    );
    toucher(&mut s, "Où elle écrit");
    toucher(&mut s, "« Missions »");
    toucher(&mut s, "Autoriser dans « Missions »");
    let cle = echanger(&mut s, &porte, &client, demande);
    assert_eq!(s.ecrit(&porte, &cle, " vu par Claude"), 200.0);
    assert!(s.texte_de_a().ends_with("vu par Claude"));
    let appareil = s.porte.app.etat_de_la_porte().expect("lisible").accords;
    assert_eq!(appareil.len(), 1, "Meta seule sur cet appareil");
    let dit = fenetre(&mut s);
    assert!(
        dit.contains("• Claude (claude.ai) : lit et écrit dans « Missions »"),
        "{dit}"
    );
}

/// **Un registre abîmé rend la porte** : un appareil qui ne lit plus les accès la laisse à un autre, et l'écran dit pourquoi.
#[test]
fn ecran_648_registre_abime_la_porte_se_rend() {
    let d = dossier("ecran-648-abime");
    let mut s = a_jour(&d);
    s.donner_a_nova(true);
    let porte = s.porte_du_canevas();
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    s.registre().s_abime();
    s.jusqu_a("la porte se rend", |s| {
        s.tour().is_none() && s.relais.sortes(&porte, "rendre") == 1
    });
    let dit = fenetre(&mut s);
    assert!(dit.starts_with("Cet appareil ne répond pas"), "{dit}");
    assert!(
        dit.contains("tant que tu n'as pas changé ses codes"),
        "{dit}"
    );
    assert!(!dit.contains("Y ont un accès"), "{dit}");
}

/// **Une membrane de plus** : la question dit où part ce qu'elle lira, Entrée ne donne rien, et elle a les deux.
#[test]
fn ecran_648_ouvrir_une_membrane_de_plus() {
    for (bouton, ecrire) in [
        ("Lire et écrire dans", true),
        ("Lire « Hôtels » seulement", false),
    ] {
        let mut s = page_de_nova(&dossier(&format!("ecran-648-plus-{ecrire}")));
        toucher(&mut s, "Lui ouvrir une autre membrane…");
        assert_eq!(
            boutons(&s),
            ["« Hôtels »", "Revenir"],
            "pas ce qu'elle a déjà"
        );
        toucher(&mut s, "« Hôtels »");
        let q = a_l_ecran(&s);
        assert_eq!(q.titre, "Donner aussi « Hôtels » à Nova (nova.exemple) ?");
        assert!(q
            .texte
            .contains("part chez nova.exemple, et ne se reprend pas"));
        assert_eq!(q.choix[q.focus].1, Touche::Annuler);
        toucher(&mut s, bouton);
        assert_eq!(
            a_nova(&s),
            [("m".to_string(), true), ("hotels".into(), ecrire)]
        );
        assert!(a_l_ecran(&s)
            .texte
            .starts_with("Nova (nova.exemple) lit et écrit dans"));
    }
}

/// **La recherche suit ce qu'on tape**, et une membrane effacée entre-temps ne se donne pas.
#[test]
fn ecran_648_la_recherche_suit_le_champ() {
    let d = dossier("ecran-648-cherche");
    let mut s = page_de_nova(&d);
    toucher(&mut s, "Lui ouvrir une autre membrane…");
    let taper = |s: &mut Scene, mots: &str| {
        let question = s.porte.app.ui.question.as_mut();
        let champ = question.and_then(|(q, _)| q.champ.as_mut());
        champ.expect("un champ").texte = mots.into();
        s.porte.app.suivre_les_membranes_cherchees();
    };
    taper(&mut s, "musique");
    assert_eq!(boutons(&s), ["Revenir"]);
    taper(&mut s, "hotel");
    toucher(&mut s, "« Hôtels »");
    s.porte.app.store.remove_annotations(enclos::T, &["hotels"]);
    toucher(&mut s, "Lire et écrire");
    assert_eq!(a_nova(&s), [("m".to_string(), true)]);
    assert!(a_l_ecran(&s)
        .texte
        .starts_with("Cette membrane n'est plus là"));
}

/// **Moins** : lire seulement, puis de nouveau écrire, puis plus du tout. La seule qui reste ne se referme pas ici.
#[test]
fn ecran_648_reduire_et_rendre() {
    let d = dossier("ecran-648-moins");
    let mut s = page_de_nova(&d);
    let nova = "Nova (nova.exemple)…";
    toucher(&mut s, "« Missions »");
    assert_eq!(
        a_l_ecran(&s).titre,
        "Nova (nova.exemple) ne fera plus que lire « Missions » ?"
    );
    assert_eq!(boutons(&s), ["Lire seulement", "Annuler"]);
    toucher(&mut s, "Lire seulement");
    assert_eq!(a_nova(&s), [("m".to_string(), false)]);
    for bouton in [nova, "« Missions »", "Y écrire aussi"] {
        toucher(&mut s, bouton);
    }
    assert_eq!(a_nova(&s), [("m".to_string(), true)]);
    for bouton in [
        nova,
        "Lui ouvrir",
        "« Hôtels »",
        "Lire « Hôtels »",
        nova,
        "« Hôtels »",
    ] {
        toucher(&mut s, bouton);
    }
    toucher(&mut s, "Ne plus la lui ouvrir");
    assert_eq!(a_nova(&s), [("m".to_string(), true)]);
}

/// **Reprendre** : elle n'a plus rien, sa marque s'en va ; hors ligne, la question dit ce que cela ne fait pas encore.
#[test]
fn ecran_648_reprendre() {
    let d = dossier("ecran-648-reprendre");
    let mut s = page_de_nova(&d);
    let marques = |s: &Scene| -> usize {
        let miennes = s.porte.app.marques_montrees();
        miennes.iter().filter(|m| m.texte.contains("nova")).count()
    };
    s.tourner();
    assert_eq!(marques(&s), 1);
    toucher(&mut s, "Lui reprendre son accès…");
    let texte = &a_l_ecran(&s).texte;
    assert!(texte.starts_with("Elle ne lira plus rien ici, sur aucun appareil."));
    assert!(!texte.contains("hors ligne"), "{texte}");
    s.relais.salle_fermee.store(true, Ordering::SeqCst);
    let salle = s.salle();
    s.relais.couper(&salle);
    s.jusqu_a("hors ligne", |s| s.fraicheur() == Some(Fraicheur::Attend));
    for bouton in ["Annuler", "Lui reprendre son accès…"] {
        toucher(&mut s, bouton);
    }
    let texte = &a_l_ecran(&s).texte;
    assert!(texte.contains("Tu es hors ligne : un autre de tes appareils peut encore lui répondre"));
    toucher(&mut s, "Reprendre");
    assert_eq!(a_nova(&s), []);
    let texte = &a_l_ecran(&s).texte;
    assert!(texte.contains("n'est pas encore parti"), "{texte}");
    s.tourner();
    assert_eq!(marques(&s), 0);
}

/// **Changée ailleurs pendant la question** : rien ne se fait sur ce que l'écran ne montrait pas (REGLAGES-1).
#[test]
fn ecran_648_changee_ailleurs_rien_ne_se_fait() {
    let d = dossier("ecran-648-ailleurs");
    let mut s = page_de_nova(&d);
    toucher(&mut s, "Lui ouvrir");
    toucher(&mut s, "« Hôtels »");
    s.reprendre_a_nova();
    toucher(&mut s, "Lire et écrire");
    assert_eq!(a_nova(&s), []);
    assert!(a_l_ecran(&s)
        .texte
        .starts_with("Cet accès vient de changer sur un autre appareil"));
}

/// **Deux réglages qui se croisent** : on le dit une fois, la marque aussi ; Nova n'a que ce que les deux permettent, et le choix
/// en fait un seul.
#[test]
fn ecran_648_deux_reglages_se_croisent() {
    let d = dossier("ecran-648-croises");
    let mut s = a_jour(&d);
    s.donner_a_nova(true);
    s.tourner();
    s.donner_a_nova(false);
    s.tourner();
    assert!(s
        .porte
        .app
        .ui
        .toast_message()
        .unwrap_or_default()
        .contains("Nova (nova.exemple) a reçu deux réglages contraires"));
    let marques = s.porte.app.marques_montrees();
    assert!(marques
        .iter()
        .any(|m| m.texte == "nova.exemple : deux réglages, à choisir"));
    fenetre(&mut s);
    toucher(&mut s, "Nova (nova.exemple)…");
    let q = a_l_ecran(&s);
    assert!(
        q.texte
            .ends_with("n'a que ce que les deux permettent : lire « Missions »."),
        "{}",
        q.texte
    );
    assert_eq!(q.choix[q.focus].0, "Plus tard");
    toucher(&mut s, "Lire et écrire dans « Missions »");
    assert_eq!(a_nova(&s), [("m".to_string(), true)]);
}

/// **« Répondre d'ici »** : l'autre répondait, celui-ci prend la porte ; s'il s'était éteint net, la question prévient d'abord.
#[test]
fn ecran_648_repondre_d_ici() {
    let d = dossier("ecran-648-ici");
    let (un, deux) = (d.join("un"), d.join("deux"));
    for d in [&un, &deux] {
        std::fs::create_dir_all(d).expect("un dossier");
    }
    let mut a = a_jour(&un);
    a.donner_a_nova(true);
    a.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    let mut b = a.un_autre_appareil(&deux);
    b.jusqu_a("il attend", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    assert!(fenetre(&mut b).starts_with("Un autre appareil répond aux IA de ce document."));
    toucher(&mut b, "Répondre d'ici");
    b.jusqu_a("il répond", |s| s.tour() == Some(Tour::Ici));
    b.tourner();
    a.jusqu_a("l'autre attend", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    assert!(
        !boutons(&b).contains(&"Répondre d'ici"),
        "la fenêtre a suivi"
    );

    // Celui qui répond s'éteint net : aucun mot, et il ne revient pas.
    let porte = a.porte_du_canevas();
    a.relais.eteindre_qui_sert(&porte);
    a.jusqu_a("plus personne", |s| {
        s.tour() == Some(Tour::Ailleurs { present: false })
    });
    fenetre(&mut a);
    toucher(&mut a, "Répondre d'ici");
    assert_eq!(a_l_ecran(&a).titre, "Répondre aux IA d'ici ?");
    assert_eq!(
        a.tour(),
        Some(Tour::Ailleurs { present: false }),
        "pas encore"
    );
    toucher(&mut a, "Répondre d'ici");
    a.jusqu_a("il répond", |s| s.tour() == Some(Tour::Ici));
}

/// **Prise par un autre Glucose, elle ne revient que d'un clic.**
#[test]
fn ecran_648_prise_elle_revient_d_un_clic() {
    let d = dossier("ecran-648-prise");
    let mut s = a_jour(&d);
    s.donner_a_nova(true);
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    let porte = s.porte_du_canevas();
    s.relais.fermer(&porte, 4000);
    s.jusqu_a("prise", |s| s.tour() == Some(Tour::Prise));
    assert!(fenetre(&mut s).starts_with("Une copie de ce Glucose, ailleurs"));
    toucher(&mut s, "Répondre d'ici");
    s.jusqu_a("il répond", |s| s.tour() == Some(Tour::Ici));
}

/// **Devant le relais d'aujourd'hui, rien de plus à l'écran** : ni bouton, ni phrase, même appelée.
#[test]
fn ecran_648_devant_le_relais_d_aujourd_hui_aucun_bouton_de_plus() {
    for (sait, montre) in [(Sait::CommeAvant, false), (Sait::Tout, true)] {
        let mut s = Scene::ouvrir(&dossier(&format!("ecran-648-avant-{montre}")), sait);
        let fin = if montre {
            Fraicheur::AJour
        } else {
            Fraicheur::SansRegistre
        };
        s.jusqu_a("la salle a tout dit", |s| s.fraicheur() == Some(fin));
        s.tourner();
        let app = &mut s.porte.app;
        app.ui.question = None;
        app.montrer_la_porte_du_canevas("");
        assert_eq!(app.ui.question.is_some(), montre);
        app.montrer_la_porte_publique();
        assert_eq!(
            boutons(&s).contains(&"L'accès des IA à ce document…"),
            montre
        );
        assert_eq!(a_l_ecran(&s).texte.contains("ce document"), montre);
    }
}

/// **« Changer les codes » dit ce que les IA perdent**, s'il y en a, et seulement alors.
#[test]
fn ecran_648_changer_les_codes_le_dit() {
    let d = dossier("ecran-648-codes");
    let mut s = a_jour(&d);
    let dit = |s: &mut Scene| {
        s.porte.app.montrer_collaborer();
        toucher(s, "Changer les codes…");
        let texte = &a_l_ecran(s).texte;
        texte.ends_with(
            "Les IA de ce document perdent leur accès : redonne-le à celles qui doivent rester.",
        )
    };
    assert!(!dit(&mut s));
    s.donner_a_nova(true);
    s.tourner();
    assert!(dit(&mut s));
}

/// **Une réponse qui ouvre attend que sa question soit lue** (LIRE-1), et elle seule.
#[test]
fn ecran_648_seul_ce_qui_ouvre_engage() {
    let d = dossier("ecran-648-engage");
    let mut s = page_de_nova(&d);
    let engage = |s: &Scene, r: Touche| {
        let (_, suite) = s.porte.app.ui.question.as_ref().expect("une question");
        assert!(matches!(suite, Suite::PorteDuCanevas(_)));
        suite.engage(r)
    };
    assert!(!engage(&s, Touche::De(Famille::Membrane, 0)));
    toucher(&mut s, "Lui reprendre");
    assert!(!engage(&s, Touche::Oui), "reprendre n'ouvre rien");
    for bouton in ["Annuler", "Lui ouvrir", "« Hôtels »"] {
        toucher(&mut s, bouton);
    }
    assert!(engage(&s, Touche::Oui) && engage(&s, Touche::Choix(6)));
    assert!(!engage(&s, Touche::Annuler));
}

/// **La même IA revient** : un autre administrateur a pu la brancher. Son premier accès reste, et la question le dit.
#[test]
fn ecran_648_la_meme_ia_a_deja_un_acces() {
    let d = dossier("ecran-648-meme");
    let (mut s, porte) = qui_attend_une_ia(&d);
    let client = s_inscrire(&mut s, &porte);
    let reglage = Reglage {
        client_id: client.clone(),
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        depuis: 1,
        membranes: vec![Permis {
            tableau: enclos::T.into(),
            membrane: "m".into(),
            ecrire: true,
        }],
    };
    for (cle, dit) in [(None, false), (Some([9; 32]), true)] {
        if let Some(cle) = cle {
            let fait = s.registre().regler(&cle, &reglage, &[]);
            fait.expect("une entrée").expect("gardée");
            s.tourner();
        }
        demander_la_porte(&mut s, &porte, &client);
        s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
        let texte = &a_l_ecran(&s).texte;
        assert_eq!(
            texte.contains("Claude (claude.ai) y a déjà un accès"),
            dit,
            "{texte}"
        );
        s.porte.app.ui.question = None;
    }
}

/// **Refusée, elle ne repose plus la question** (TUES-1) : la porte du canevas ne contourne pas le refus.
#[test]
fn ecran_648_refusee_elle_ne_redemande_pas() {
    let d = dossier("ecran-648-refus");
    let (mut s, porte) = qui_attend_une_ia(&d);
    let client = s_inscrire(&mut s, &porte);
    demander_la_porte(&mut s, &porte, &client);
    s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
    toucher(&mut s, "Refuser");
    let demande = demander_la_porte(&mut s, &porte, &client);
    s.tourner();
    assert!(s.porte.app.ui.question.is_none());
    let attente = Json::objet([("demande", Json::from(demande))]).ecrire();
    let (_, j) = s.demander(&porte, "/authorize/attente", attente);
    assert_eq!(champ(&j, "etat"), "refuse");
}

/// **Deux réglages sans rien de commun** : elle n'a rien, et la question ne lui prête pas ce qu'un seul permet.
#[test]
fn ecran_648_sans_rien_de_commun() {
    let d = dossier("ecran-648-rien");
    let mut s = page_de_nova(&d);
    for bouton in [
        "Lui ouvrir",
        "« Hôtels »",
        "Lire « Hôtels »",
        "Nova",
        "« Missions »",
    ] {
        toucher(&mut s, bouton);
    }
    // Celui-ci ne garde que « Hôtels » ; un autre, sans le voir, que « Missions ».
    toucher(&mut s, "Ne plus la lui ouvrir");
    s.donner_a_nova(false);
    s.tourner();
    fenetre(&mut s);
    toucher(&mut s, "Nova");
    let texte = &a_l_ecran(&s).texte;
    assert!(
        texte.ends_with("ce que les deux permettent : rien."),
        "{texte}"
    );
}

/// **Ce qui passe d'une IA à l'autre** se dit aussi quand l'autre tient son accès du canevas.
#[test]
fn ecran_648_ce_qui_passe_par_une_ia_du_canevas() {
    let d = dossier("ecran-648-passe");
    let mut s = page_de_nova(&d);
    for bouton in ["Lui ouvrir", "« Hôtels »"] {
        toucher(&mut s, bouton);
    }
    // Meta lit et écrit dans « Missions », pas dans « Hôtels » : Nova pourrait le lui recopier.
    let passe = "ce que lit Nova (nova.exemple) peut arriver chez meta.ai";
    let texte = &a_l_ecran(&s).texte;
    assert!(texte.contains(passe), "{texte}");
    toucher(&mut s, "Lire et écrire");
    repondre(&mut s.porte.app, Touche::Annuler);
    s.porte
        .app
        .lancement
        .agents
        .partage
        .as_mut()
        .expect("partagé")
        .porte
        .demandee = true;
    let porte = s.porte_du_canevas();
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    let client = s_inscrire(&mut s, &porte);
    demander_la_porte(&mut s, &porte, &client);
    s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
    toucher(&mut s, "Où elle écrit");
    toucher(&mut s, "« Missions »");
    let texte = &a_l_ecran(&s).texte;
    assert!(
        texte.contains(
            "Nova (nova.exemple) écrit aussi ici : ce qu'elle lit peut arriver chez claude.ai"
        ),
        "{texte}"
    );
}

/// **À jour, seulement une fois le retour posé** : la salle a tout dit, et ce document ne contient pas encore ce qu'elle a dit.
#[test]
fn a_jour_648_pas_avant_que_le_retour_soit_pose() {
    use crate::app::collaborer::Entree;
    let d = dossier("a-jour-648");
    let mut s = a_jour(&d);
    assert!(s.porte.app.canevas_a_jour());
    for entree in [Entree::Revient, Entree::AttendLaBase] {
        let partage = s.porte.app.lancement.agents.partage.as_mut();
        partage.expect("partagé").entree = entree;
        assert!(!s.porte.app.canevas_a_jour(), "{entree:?}");
    }
}

/// 🐞 692 — **un bouton ne se propose que s'il fait ce qu'il dit** : rangée dans une autre membrane que l'IA a aussi, celle-ci ne se
/// referme pas seule. La question le dit ; touché quand même, le bouton d'avant ne change rien.
#[test]
fn ecran_692_une_membrane_rangee_dans_une_autre_ne_se_referme_pas_seule() {
    let d = dossier("ecran-692");
    let mut s = page_de_nova(&d);
    let nova = "Nova (nova.exemple)…";
    for bouton in ["Lui ouvrir", "« Hôtels »", "Lire « Hôtels »"] {
        toucher(&mut s, bouton);
    }
    let avant = a_nova(&s);
    assert_eq!(
        avant,
        [("m".to_string(), true), ("hotels".to_string(), false)]
    );
    for bouton in [nova, "« Hôtels »"] {
        toucher(&mut s, bouton);
    }
    assert!(boutons(&s).contains(&"Ne plus la lui ouvrir"), "à part, si");
    // On la range dans « Missions » pendant que la question est ouverte.
    let b = s
        .porte
        .app
        .store
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == enclos::T);
    let hotels = b.and_then(|b| b.annotations.iter_mut().find(|a| a.id() == "hotels"));
    hotels.expect("Hôtels").set_membrane_id(Some("m".into()));
    toucher(&mut s, "Ne plus la lui ouvrir");
    assert_eq!(a_nova(&s), avant, "rien n'a changé");
    assert!(
        !boutons(&s).contains(&"Ne plus la lui ouvrir"),
        "{:?}",
        boutons(&s)
    );
    let texte = a_l_ecran(&s).texte.clone();
    assert!(texte.contains("rangée dans « Missions »"), "{texte}");
    assert!(!texte.contains("ne la lira plus"), "{texte}");
}

/// 🐞 693 — **tous les écrans disent la même chose de qui a un accès** : une IA qui entre par le document partagé se lit partout, la
/// porte de cet appareil ouverte ou fermée.
#[test]
fn ecran_693_aucun_ecran_n_oublie_celle_du_document() {
    let d = dossier("ecran-693");
    let mut s = page_de_nova(&d);
    for porte_d_ici in [true, false] {
        if !porte_d_ici {
            s.porte.app.lancement.agents.publique = None;
        }
        let mut dits = vec![s.porte.app.qui_a_la_porte()];
        s.porte.app.montrer_les_ia();
        dits.push(a_l_ecran(&s).texte.clone());
        for chemin in ["Les accès à ce document…", "IA…"] {
            s.porte.app.montrer_collaborer();
            toucher(&mut s, chemin);
            dits.push(a_l_ecran(&s).texte.clone());
        }
        for dit in dits {
            assert!(dit.contains("Nova (nova.exemple)"), "{porte_d_ici} : {dit}");
            let faux = ["Aucune IA", "aucune.", "l'accès des IA est fermé"];
            assert!(
                !faux.iter().any(|f| dit.contains(f)),
                "{porte_d_ici} : {dit}"
            );
        }
        assert!(s.porte.app.une_ia_peut_entrer());
    }
}
