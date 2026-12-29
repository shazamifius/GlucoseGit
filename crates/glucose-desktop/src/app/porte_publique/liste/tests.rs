//! La liste des IA qui ont la porte (fiche 495, le reproche 56) : l'ordre, la visite à côté du
//! bouton, et un retrait qui retire vraiment — la bonne IA, porte ouverte ou fermée.

use super::{MONTRES, PLUS_BAS, PLUS_HAUT};
use crate::agents::json::Json;
use crate::agents::outils::Portee;
use crate::agents::protocole::Appel;
use crate::agents::publique::accords::{self, Accord, Droits, Duree, Etat, Passage};
use crate::agents::publique::lien;
use crate::agents::{Boite, Demande};
use crate::app::agents::{a_present, Agents};
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::interactions::question::tests::repondre;
use crate::plateforme::heure::heure_locale;
use crate::ui::question::{Famille, Reponse};
use std::sync::Arc;

const UN_JOUR: u64 = 86_400;

/// Midi, à l'horloge d'ici, il y a tant de jours : loin de minuit, qu'un changement d'heure déplace.
fn midi_il_y_a(jours: u64) -> u64 {
    let maintenant = a_present();
    let h = heure_locale(maintenant as i64 * 1000).expect("une heure locale");
    let ecoulees = u64::from(h.heure) * 3600 + u64::from(h.minute) * 60;
    maintenant - ecoulees + UN_JOUR / 2 - jours * UN_JOUR
}

/// Une IA accordée il y a tant de jours, avec sa dernière visite.
fn ia(nom: &str, accordee: u64, servi: Passage) -> Accord {
    Accord {
        client_id: format!("dcr:{nom}"),
        nom: nom.into(),
        hote: "exemple.org".into(),
        droits: Droits::partout(true),
        empreinte: accords::empreinte(nom),
        depuis: midi_il_y_a(accordee),
        duree: Duree::JusquAuRetrait,
        servi,
        retraits: 0,
    }
}

fn vue(jours: u64) -> Passage {
    Passage::Le(midi_il_y_a(jours))
}

/// Trois IA, dans l'ordre où elles sont venues — pas celui de la liste.
fn trois() -> Vec<Accord> {
    vec![
        ia("Aline", 90, vue(1)),
        ia("Basile", 80, vue(40)),
        ia("Carole", 10, Passage::Jamais),
    ]
}

/// Un Glucose, sa porte fermée, et ces IA sur le disque.
fn fermee(d: &Dossier, accords: Vec<Accord>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = d.join(accords::FICHIER);
    let mut etat = Etat::neuf().expect("un secret");
    etat.accords = accords;
    accords::enregistrer(&app.disque.porte_publique, &etat).expect("écrit");
    app
}

/// Un Glucose, sa porte ouverte vers un relais qui n'existe pas : le guichet, lui, est le vrai.
fn ouverte(d: &Dossier, ia: Vec<Accord>) -> (GlucoseApp, Boite) {
    let mut app = fermee(d, ia);
    let etat = accords::charger(&app.disque.porte_publique).expect("lisible");
    let boite = Boite::nouvelle(Arc::new(|| {}));
    app.lancement.agents = Agents::avec_la_boite(boite.clone());
    let fichier = app.disque.porte_publique.clone();
    let lien = lien::lancer("http://127.0.0.1:9", etat, fichier, boite.clone());
    app.lancement.agents.publique = Some(lien);
    (app, boite)
}

/// Change l'état de la porte ouverte, comme une IA qui frappe.
fn au_guichet(app: &GlucoseApp, geste: impl FnOnce(&mut Etat)) {
    let lien = app.lancement.agents.publique.as_ref().expect("ouverte");
    geste(&mut lien.guichet.lock().expect("guichet").etat);
}

/// Chaque réponse de la fenêtre, et ce qui se lit à sa droite.
fn rangees(app: &GlucoseApp) -> Vec<(String, String)> {
    let (q, _) = app.ui.question.as_ref().expect("une fenêtre");
    let a_droite = |r: &Reponse| {
        let precision = q.precisions.iter().find(|(p, _)| p == r);
        precision.map_or_else(String::new, |(_, p)| p.texte.clone())
    };
    let lignes = q.choix.iter().map(|(dit, r)| (dit.clone(), a_droite(r)));
    lignes.collect()
}

fn texte(app: &GlucoseApp) -> String {
    let (q, _) = app.ui.question.as_ref().expect("une fenêtre");
    q.texte.clone()
}

/// Les IA qui restent sur le disque.
fn gardees(app: &GlucoseApp) -> Vec<String> {
    let etat = accords::charger(&app.disque.porte_publique).expect("lisible");
    etat.accords.into_iter().map(|a| a.nom).collect()
}

/// **La plus ancienne visite d'abord, à côté de « Retirer »** : dans les deux fenêtres. Une IA
/// jamais venue se range au jour de son accord : dix jours, entre quarante et un.
#[test]
fn acces_56_la_visite_la_plus_ancienne_d_abord_a_cote_de_son_bouton() {
    let d = Dossier::nouveau("acces-56-ordre");
    let mut app = fermee(&d, trois());
    let attendu = |bouton: &str, visite: &str| (bouton.to_string(), visite.to_string());
    let trois = [
        attendu("Retirer Basile (exemple.org)", "vue il y a 40 j"),
        attendu("Retirer Carole (exemple.org)", "jamais venue"),
        attendu("Retirer Aline (exemple.org)", "vue il y a 1 j"),
    ];
    app.montrer_les_ia();
    assert_eq!(rangees(&app)[..3], trois);
    let dit =
        "• Carole (exemple.org) : lire et écrire dans tous tes documents, jusqu'à ce que tu la \
               retires, accordé il y a 10 j";
    assert!(texte(&app).contains(dit), "{}", texte(&app));

    app.montrer_collaborer();
    repondre(&mut app, Reponse::Choix(23));
    assert_eq!(rangees(&app)[..3], trois);
}

/// **Entrée ne retire personne** : la première réponse retire, l'évidence va à « Fermer ». Sans IA,
/// elle reste à la première.
#[test]
fn acces_56_entree_ne_retire_personne() {
    let d = Dossier::nouveau("acces-56-entree");
    let mut app = fermee(&d, trois());
    let evidence = |app: &GlucoseApp| {
        let (q, _) = app.ui.question.as_ref().expect("une fenêtre");
        q.choix[q.focus].0.clone()
    };
    app.montrer_les_ia();
    assert_eq!(evidence(&app), "Fermer");
    app.montrer_collaborer();
    repondre(&mut app, Reponse::Choix(23));
    assert_eq!(evidence(&app), "Fermer");

    let mut seul = fermee(&Dossier::nouveau("acces-56-sans-ia"), Vec::new());
    seul.montrer_collaborer();
    repondre(&mut seul, Reponse::Choix(23));
    let (q, _) = seul.ui.question.as_ref().expect("une fenêtre");
    assert_eq!(q.focus, 0);
}

/// **Porte fermée, « Retirer » retire** : le bouton s'offrait, disait « n'a plus ta porte », et
/// laissait l'IA sur le disque — la porte rouverte la lui rendait.
#[test]
fn acces_56_porte_fermee_retirer_retire_vraiment() {
    let d = Dossier::nouveau("acces-56-fermee");
    let mut app = fermee(&d, trois());
    app.montrer_les_ia();
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    assert_eq!(gardees(&app), ["Aline", "Carole"]);
    // La fenêtre se rouvre, le dit, et montre ce qui reste.
    let dit = texte(&app);
    let note = "« Basile (exemple.org) » n'a plus ta porte.";
    assert!(dit.starts_with(note), "{dit}");
    assert_eq!(rangees(&app)[0].0, "Retirer Carole (exemple.org)");
}

/// **Un bouton retire l'IA qu'il nomme**, même si elle est revenue depuis avec une clé neuve, et a
/// changé de rang. Par son rang, il aurait retiré Aline.
#[test]
fn acces_56_un_bouton_retire_l_ia_qu_il_nomme() {
    let d = Dossier::nouveau("acces-56-rang");
    let (mut app, _boite) = ouverte(&d, trois());
    app.montrer_les_ia();
    au_guichet(&app, |etat| {
        let mut revenue = etat.accords[1].clone();
        revenue.empreinte = accords::empreinte("une clé neuve");
        etat.accorder(revenue);
    });
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    assert_eq!(gardees(&app), ["Aline", "Carole"]);
}

/// **Une visite pendant que la liste est ouverte** se dit à sa rangée, et aucune rangée ne bouge.
#[test]
fn acces_56_une_visite_se_dit_dans_la_liste_ouverte_sans_la_deplacer() {
    let d = Dossier::nouveau("acces-56-visite");
    let (mut app, _boite) = ouverte(&d, trois());
    app.montrer_les_ia();
    let avant = rangees(&app);
    au_guichet(&app, |etat| etat.accords[1].servi = vue(0));
    app.suivre_la_porte_publique();
    let apres = rangees(&app);
    assert_eq!(
        apres[0],
        (
            "Retirer Basile (exemple.org)".to_string(),
            "vue aujourd'hui".to_string()
        )
    );
    assert_eq!(apres[1..], avant[1..]);
}

/// **Une liste longue** : la fenêtre garde la hauteur d'une liste, chaque IA se joint, et la
/// dernière page vidée rend la précédente.
#[test]
fn acces_56_une_liste_longue_se_parcourt_et_chaque_ia_s_y_retire() {
    let d = Dossier::nouveau("acces-56-longue");
    let combien = 2 * (MONTRES - 1) + 1;
    let toutes: Vec<Accord> = (0..combien)
        .map(|i| ia(&format!("ia-{i:02}"), 200, vue(100 - i as u64)))
        .collect();
    let mut app = fermee(&d, toutes);
    app.montrer_les_ia();
    let mut vues = Vec::new();
    for page in 0..3 {
        let rangees = rangees(&app);
        assert!(rangees.len() <= MONTRES + 2, "page {page} : {rangees:?}");
        let retirer = rangees.iter().filter(|(dit, _)| dit.starts_with("Retirer"));
        vues.extend(retirer.map(|(dit, _)| dit.clone()));
        if page < 2 {
            repondre(&mut app, PLUS_BAS);
        }
    }
    let attendues: Vec<String> = (0..combien)
        .map(|i| format!("Retirer ia-{i:02} (exemple.org)"))
        .collect();
    assert_eq!(vues, attendues);

    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    let premiere = |app: &GlucoseApp| {
        let rangees = rangees(app);
        let retirer = rangees.iter().find(|(dit, _)| dit.starts_with("Retirer"));
        retirer.expect("une IA").0.clone()
    };
    assert_eq!(premiere(&app), attendues[MONTRES - 1], "la page d'avant");
    repondre(&mut app, PLUS_HAUT);
    assert_eq!(premiere(&app), attendues[0]);
    // Rouverte, la liste repart du début.
    repondre(&mut app, PLUS_BAS);
    app.montrer_les_ia();
    assert_eq!(premiere(&app), attendues[0]);
}

/// Dans « Les accès », ce que la page porte d'autre prend sur la place des IA.
#[test]
fn acces_56_la_page_des_acces_garde_la_hauteur_d_une_liste() {
    let d = Dossier::nouveau("acces-56-page");
    let toutes = (0..30).map(|i| ia(&format!("ia-{i:02}"), 200, vue(100 - i)));
    let mut app = fermee(&d, toutes.collect());
    app.montrer_collaborer();
    repondre(&mut app, Reponse::Choix(23));
    repondre(&mut app, PLUS_BAS);
    let rangees = rangees(&app);
    assert_eq!(rangees.len(), MONTRES + 2, "{rangees:?}");
    assert!(rangees[0].0.starts_with('↑'), "{rangees:?}");
}

/// **Ce que l'IA avait déjà demandé ne se fait plus** : l'appel attendait dans la boîte quand
/// l'utilisateur l'a retirée. Celui d'une autre passe.
#[test]
fn acces_56_un_appel_qui_attendait_ne_se_fait_plus() {
    let d = Dossier::nouveau("acces-56-attente");
    let (mut app, boite) = ouverte(&d, trois());
    app.montrer_les_ia();
    let deposer = |client: &str, id: &str| {
        let (envoi, attente) = std::sync::mpsc::channel();
        let arguments = [("id", Json::from(id)), ("texte", Json::from("x"))];
        boite.deposer(Demande {
            appel: Appel {
                id: Json::Nombre(1.0),
                nom: "glucose_poser_texte".into(),
                arguments: Json::objet(arguments),
                client: client.into(),
                moderne: false,
                portee: Portee::publique(true),
            },
            reponse: envoi,
            cle: None,
            sort: Default::default(),
        });
        attente
    };
    let retiree = deposer("Basile (exemple.org)", "de-basile");
    let _autre = deposer("Aline (exemple.org)", "d-aline");
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    app.suivre_les_agents();
    let ligne = retiree.try_recv().expect("répondu");
    assert!(ligne.contains("lui a retiré sa porte"), "{ligne}");
    let b = app.store.project.active_board_id.clone();
    let pose = |id: &str| app.store.project.annotation(&b, id).is_some();
    assert!(!pose("de-basile"));
    assert!(pose("d-aline"));
}

/// **Ce qui n'a pas pu s'écrire se dit** : porte ouverte, l'IA est dehors mais le disque la garde ;
/// porte fermée, elle a encore l'accès. Un accord d'une fois n'est pas sur le disque : rien à dire.
#[test]
fn acces_56_un_disque_qui_refuse_se_dit() {
    let d = Dossier::nouveau("acces-56-disque");
    let mut une_fois = ia("Denis", 0, Passage::Jamais);
    une_fois.duree = Duree::CetteFois;
    let (mut app, _boite) = ouverte(&d, vec![ia("Basile", 80, vue(40))]);
    au_guichet(&app, |etat| etat.accorder(une_fois));
    let bon = std::mem::replace(
        &mut app.disque.porte_publique,
        d.join(accords::FICHIER).join("impossible"),
    );
    app.montrer_les_ia();
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    let dit = texte(&app);
    let note = "« Basile (exemple.org) » n'a plus ta porte, mais le disque ne l'a pas noté";
    assert!(dit.starts_with(note), "{dit}");
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    let dit = texte(&app);
    assert_eq!(
        dit,
        "« Denis (exemple.org) » n'a plus ta porte.\n\nAucune IA n'a ta porte."
    );

    app.lancement.agents.publique = None;
    app.disque.porte_publique = bon;
    app.montrer_les_ia();
    std::fs::write(&app.disque.porte_publique, "abîmé").expect("écrit");
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    let dit = texte(&app);
    assert!(dit.starts_with("Cette IA a encore ta porte"), "{dit}");
    assert!(dit.contains("On ne sait pas qui a ta porte"), "{dit}");
}

/// **Un second Glucose n'offre pas un bouton qui ne retirerait rien** : l'autre tient la porte, et
/// récrirait le fichier avec l'IA dedans. L'autre parti, les boutons reviennent.
#[cfg(all(unix, not(target_os = "android")))]
#[test]
fn acces_56_la_porte_d_un_autre_glucose_ne_se_retire_pas_d_ici() {
    use crate::agents::porte::Porte;
    let d = Dossier::nouveau("acces-56-autre");
    let mut app = fermee(&d, trois());
    let mut etat = accords::charger(&app.disque.porte_publique).expect("lisible");
    etat.ouverte = true;
    accords::enregistrer(&app.disque.porte_publique, &etat).expect("écrit");
    let nom = d.join("porte.sock").to_string_lossy().into_owned();
    let autre = Porte::ouvrir_pour(&nom, drop).expect("la porte de l'autre");
    app.lancement.agents.porte_d_un_autre = Some(nom);
    app.montrer_les_ia();
    let boutons = |app: &GlucoseApp| rangees(app).len();
    assert_eq!(boutons(&app), 1, "« Fermer » seul");
    let dit = texte(&app);
    assert!(dit.contains("Un autre Glucose ouvert"), "{dit}");
    assert!(dit.contains("vue il y a 40 j"), "{dit}");
    drop(autre);
    app.montrer_les_ia();
    assert_eq!(boutons(&app), 4);
}

/// **Une seconde fenêtre a ouvert la porte après nous** : la première, qui tient la porte locale, ne prétend pas retirer, ni
/// dans une liste neuve, ni dans celle qu'elle montrait déjà ; et le disque n'a pas bougé.
#[cfg(all(unix, not(target_os = "android")))]
#[test]
fn acces_56_la_porte_ouverte_par_une_seconde_fenetre_ne_se_retire_pas_d_ici() {
    use crate::agents::porte::Porte;
    let d = Dossier::nouveau("acces-56-seconde");
    let mut app = fermee(&d, trois());
    let nom = d.join("porte.sock").to_string_lossy().into_owned();
    let porte = Porte::ouvrir_pour(&nom, drop).expect("la nôtre");
    app.lancement.agents = Agents::avec_la_porte(porte);
    app.montrer_les_ia();
    assert_eq!(
        rangees(&app).len(),
        4,
        "la porte fermée partout, on retire d'ici"
    );
    let mut etat = accords::charger(&app.disque.porte_publique).expect("lisible");
    etat.ouverte = true;
    accords::enregistrer(&app.disque.porte_publique, &etat).expect("écrit");
    app.repondre_a_la_question(Some(Reponse::De(Famille::IaARetirer, 0)));
    let dit = texte(&app);
    assert!(dit.contains("Un autre Glucose ouvert"), "{dit}");
    assert_eq!(rangees(&app).len(), 1, "« Fermer » seul");
    let relu = accords::charger(&app.disque.porte_publique).expect("lisible");
    assert_eq!(relu.accords.len(), 3, "rien n'a bougé");
}

/// La liste vide ne montre aucune IA, et n'en garde aucune sous ses boutons.
#[test]
fn acces_56_une_reponse_sans_ia_n_est_pas_pour_la_liste() {
    let mut app = fermee(&Dossier::nouveau("acces-56-vide"), Vec::new());
    app.montrer_les_ia();
    assert!(texte(&app).starts_with("Aucune IA n'a ta porte."));
    assert_eq!(
        app.repondre_a_la_liste(Reponse::De(Famille::IaARetirer, 0)),
        None
    );
    assert_eq!(app.repondre_a_la_liste(Reponse::Choix(0)), None);
    assert_eq!(app.repondre_a_la_liste(Reponse::Annuler), None);
}
