//! PORTE-CANEVAS-1 (fiche 641) : un seul appareil répond aux IA d'un canevas, un autre prend sa suite quand il s'en va, et rien ne
//! s'ouvre quand on ne sait pas.

use super::*;
use crate::salle::lien::en_route::DEPART;
use crate::ui::question::Reponse;
use std::sync::atomic::Ordering;

/// Un canevas à jour, la porte ouverte pour Nova, et ce Glucose qui y répond.
fn ouverte(d: &Path) -> Scene {
    let mut s = Scene::ouvrir(d, Sait::Tout);
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.donner_a_nova(true);
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    s
}

/// Le rang, parmi tout ce que le relais a lu, du dernier message de cette sorte.
fn dernier(relais: &Relais, chemin: &str, sorte: &str) -> Option<usize> {
    let dits = relais.dits.lock().expect("libre");
    dits.iter()
        .rposition(|(c, m)| c == chemin && m.get("t").and_then(Json::as_str) == Some(sorte))
}

fn la_salle_a_tout(s: &mut Scene) {
    s.jusqu_a("la salle a tout", |s| {
        let partage = s.porte.app.lancement.agents.partage.as_ref();
        partage.is_some_and(|cp| cp.lien.en_route().tout_arrive(Duration::ZERO))
    });
}

/// Laisse à Glucose le temps d'une relance, et davantage : une porte qui se rouvrirait seule l'aurait fait.
fn plus_qu_une_pause(s: &mut Scene) {
    let debut = Instant::now();
    while debut.elapsed() < Duration::from_millis(1500) {
        s.tourner();
    }
}

/// **L'autre moitié du § 1 de la 637** : la salle tient un registre, un accès y vaut, la porte du canevas s'ouvre, et l'IA écrit
/// par elle. Celle de l'appareil continue de servir la sienne ; sans accès, aucune ne s'ouvrait.
#[test]
fn canevas_641_la_porte_s_ouvre_avec_un_acces_et_l_ia_ecrit() {
    let d = dossier("canevas-641-ouvre");
    let mut s = Scene::ouvrir(&d, Sait::Tout);
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.tourner();
    let porte = s.porte_du_canevas();
    assert_eq!((s.tour(), s.relais.ouvertures(&porte)), (None, 0));

    s.donner_a_nova(true);
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    assert_eq!(s.ecrit(&porte, CLE_DE_NOVA, " vu par Nova"), 200.0);
    assert!(
        s.texte_de_a().ends_with("vu par Nova"),
        "{}",
        s.texte_de_a()
    );
    // La clé de l'appareil n'ouvre pas la porte du canevas, ni l'inverse.
    assert_eq!(s.ecrit(&porte, CLE, " non"), 401.0);
    let appareil = s.porte_de_l_appareil();
    assert_eq!(s.ecrit(&appareil, CLE_DE_NOVA, " non"), 401.0);
    assert_eq!(s.ecrit(&appareil, CLE, " vu par Meta"), 200.0);
    assert!(!s.texte_de_a().contains("non"), "{}", s.texte_de_a());
}

/// **Repris, l'accès ne vaut plus à l'appel suivant**, et la porte se rend : plus personne n'est à servir.
#[test]
fn canevas_641_repris_l_acces_ferme_la_porte() {
    let d = dossier("canevas-641-repris");
    let mut s = ouverte(&d);
    let porte = s.porte_du_canevas();
    let avant = s.texte_de_a();
    let n = s.demander_d_ecrire(&porte, CLE_DE_NOVA, " trop tard");
    s.reprendre_a_nova();
    s.jusqu_a("la porte se rend", |s| {
        s.tour().is_none() && s.relais.sortes(&porte, "rendre") == 1
    });
    assert_eq!(s.texte_de_a(), avant);
    let dits = s.relais.dits.lock().expect("libre");
    let sienne = |m: &Json| m.get("n").and_then(Json::as_f64) == Some(n as f64);
    let ecrits: Vec<String> = (dits.iter().filter(|(_, m)| sienne(m)))
        .map(|(_, m)| m.ecrire())
        .collect();
    assert!(
        ecrits.iter().all(|r| !r.contains("\"statut\":200")),
        "{ecrits:?}"
    );
}

/// **Un seul répond ; l'autre prend la suite quand il s'en va, et il a tout** : ce que l'IA vient d'écrire chez le premier est
/// dans la salle avant que la porte se rende.
#[test]
fn canevas_641_l_autre_prend_la_suite_avec_tout() {
    let (d, d2) = (dossier("canevas-641-un"), dossier("canevas-641-deux"));
    let mut un = ouverte(&d);
    let mut deux = un.un_autre_appareil(&d2);
    deux.jusqu_a("il attend son tour", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    let porte = un.porte_du_canevas();
    assert_eq!(un.ecrit(&porte, CLE_DE_NOVA, " un"), 200.0);
    un.porte.app.quitter_le_canevas_partage();

    deux.jusqu_a("il prend la suite", |s| s.tour() == Some(Tour::Ici));
    let salle = un.salle();
    let geste = dernier(&un.relais, &salle, "geste");
    let rendue = dernier(&un.relais, &porte, "rendre");
    assert!(
        geste.is_some() && geste < rendue,
        "{geste:?} puis {rendue:?}"
    );
    assert_eq!(deux.ecrit(&porte, CLE_DE_NOVA, " deux"), 200.0);
    assert!(
        deux.texte_de_a().ends_with(" un deux"),
        "{}",
        deux.texte_de_a()
    );
}

/// **La salle tarde : la porte l'attend**, et reste reliée à elle jusque-là. L'autre ne prend la suite qu'avec ce que l'IA a écrit.
#[test]
fn canevas_641_la_salle_tarde_la_porte_l_attend() {
    let (d, d2) = (dossier("canevas-641-tarde"), dossier("canevas-641-tarde-2"));
    let mut un = ouverte(&d);
    let mut deux = un.un_autre_appareil(&d2);
    deux.jusqu_a("il attend son tour", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    let porte = un.porte_du_canevas();
    la_salle_a_tout(&mut un);
    un.relais.muette.store(true, Ordering::SeqCst);
    assert_eq!(un.ecrit(&porte, CLE_DE_NOVA, " un"), 200.0);
    un.porte.app.quitter_le_canevas_partage();
    let debut = Instant::now();
    while debut.elapsed() < DEPART / 5 {
        deux.tourner();
    }
    assert_eq!(un.relais.sortes(&porte, "rendre"), 0);
    un.relais.parler_de_nouveau();
    deux.jusqu_a("il prend la suite", |s| {
        s.tour() == Some(Tour::Ici) && s.texte_de_a().ends_with(" un")
    });
}

/// **La salle n'a pas reçu ce qui s'est écrit : la porte ne se rend pas.** L'autre ne sait pas ce que l'IA croit écrit ; il
/// attend, et apprend que plus personne ne répond.
#[test]
fn canevas_641_sans_nouvelles_de_la_salle_la_porte_ne_se_rend_pas() {
    let (d, d2) = (dossier("canevas-641-muet"), dossier("canevas-641-muet-2"));
    let mut un = ouverte(&d);
    let mut deux = un.un_autre_appareil(&d2);
    deux.jusqu_a("il attend son tour", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    let porte = un.porte_du_canevas();
    la_salle_a_tout(&mut un);
    un.relais.muette.store(true, Ordering::SeqCst);
    assert_eq!(un.ecrit(&porte, CLE_DE_NOVA, " un"), 200.0);
    un.porte.app.quitter_le_canevas_partage();
    deux.jusqu_a("plus personne ne répond", |s| {
        s.tour() == Some(Tour::Ailleurs { present: false })
    });
    assert_eq!(un.relais.sortes(&porte, "rendre"), 0);
}

/// **Glucose qu'on ferme rend la porte avant de disparaître**, et n'attend pas quand un autre répond.
#[test]
fn canevas_641_glucose_ferme_rend_la_porte() {
    let (d, d2) = (dossier("canevas-641-fin"), dossier("canevas-641-fin-2"));
    let mut un = ouverte(&d);
    let mut deux = un.un_autre_appareil(&d2);
    deux.jusqu_a("il attend son tour", |s| {
        s.tour() == Some(Tour::Ailleurs { present: true })
    });
    let porte = un.porte_du_canevas();
    // La salle ne répond plus : celui qui n'a pas la porte n'attend personne.
    un.relais.muette.store(true, Ordering::SeqCst);
    let debut = Instant::now();
    deux.porte.app.rendre_la_porte_du_canevas();
    assert!(debut.elapsed() < DEPART / 2, "{:?}", debut.elapsed());
    un.relais.parler_de_nouveau();

    un.porte.app.finir();
    let debut = Instant::now();
    while un.relais.sortes(&porte, "rendre") == 0 {
        assert!(debut.elapsed() < Duration::from_millis(500), "pas rendue");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// **Glucose ne disparaît pas pendant que sa porte se rend** : le document fermé a déjà lâché le partage, et le programme qui
/// s'arrête tuerait le fil. La salle muette le fait attendre jusqu'au bout.
#[test]
fn canevas_641_glucose_ferme_attend_sa_porte() {
    let d = dossier("canevas-641-attend");
    let mut s = ouverte(&d);
    la_salle_a_tout(&mut s);
    let porte = s.porte_du_canevas();
    s.relais.muette.store(true, Ordering::SeqCst);
    assert_eq!(s.ecrit(&porte, CLE_DE_NOVA, " un"), 200.0);
    let partage = s.porte.app.lancement.agents.partage.as_ref();
    let guichet = partage.and_then(|cp| cp.porte.guichet()).expect("ouverte");
    s.porte.app.finir();
    assert_eq!(Arc::strong_count(&guichet), 1, "son fil a fini");
    assert_eq!(s.relais.sortes(&porte, "rendre"), 0);
}

/// **Remplacée, elle ne se rouvre jamais seule ; coupée, elle se relie** : le relais ne dit [`Tour::Prise`] que sur une connexion
/// encore bonne.
#[test]
fn canevas_641_remplacee_elle_se_tait_coupee_elle_revient() {
    let d = dossier("canevas-641-remplacee");
    let mut s = ouverte(&d);
    let porte = s.porte_du_canevas();
    s.relais.couper(&porte);
    s.jusqu_a("elle se relie", |s| {
        s.relais.ouvertures(&porte) == 2 && s.tour() == Some(Tour::Ici)
    });
    // Un relais qui redémarre ferme aussi : ce n'est pas un autre Glucose.
    s.relais.fermer(&porte, 1012);
    s.jusqu_a("elle se relie encore", |s| {
        s.relais.ouvertures(&porte) == 3 && s.tour() == Some(Tour::Ici)
    });
    s.relais.fermer(&porte, 4000);
    s.jusqu_a("un autre l'a prise", |s| s.tour() == Some(Tour::Prise));
    plus_qu_une_pause(&mut s);
    assert_eq!(s.relais.ouvertures(&porte), 3);
    // Ni quand la salle revient.
    let salle = s.salle();
    s.relais.couper(&salle);
    s.jusqu_a("la salle est revenue", |s| {
        s.relais.ouvertures(&salle) == 2 && s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.tourner();
    assert_eq!(
        (s.tour(), s.relais.ouvertures(&porte)),
        (Some(Tour::Prise), 3)
    );
}

/// **Une demande avant le mot `porte`** : le relais ne sait pas départager deux appareils. Rien ne se fait, la porte se retire, et
/// ne réessaie qu'à la prochaine arrivée dans la salle.
#[test]
fn canevas_641_une_demande_avant_le_mot_porte_la_retire() {
    let d = dossier("canevas-641-avant-le-mot");
    let mut s = Scene::ouvrir(&d, Sait::LeRegistre);
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.donner_a_nova(true);
    let porte = s.porte_du_canevas();
    s.jusqu_a("elle se relie", |s| s.relais.repond(&porte));
    let avant = s.texte_de_a();
    s.demander_d_ecrire(&porte, CLE_DE_NOVA, " non");
    s.jusqu_a("elle se retire", |s| s.tour() == Some(Tour::RelaisDAvant));
    plus_qu_une_pause(&mut s);
    assert_eq!((s.texte_de_a(), s.relais.ouvertures(&porte)), (avant, 1));

    let salle = s.salle();
    s.relais.couper(&salle);
    s.jusqu_a("elle réessaie", |s| s.relais.ouvertures(&porte) == 2);
}

/// **La salle injoignable, l'IA n'a rien** : un autre administrateur a pu reprendre son accès. Sa clé, elle, reste bonne : `503`,
/// et non `401`. La salle revenue, elle écrit.
#[test]
fn canevas_641_la_salle_injoignable_l_ia_attend() {
    let d = dossier("canevas-641-injoignable");
    let mut s = ouverte(&d);
    let (porte, salle) = (s.porte_du_canevas(), s.salle());
    let avant = s.texte_de_a();
    s.relais.salle_fermee.store(true, Ordering::SeqCst);
    s.relais.couper(&salle);
    s.jusqu_a("elle est coupée", |s| {
        s.fraicheur() == Some(Fraicheur::Attend)
    });
    assert_eq!(s.ecrit(&porte, CLE_DE_NOVA, " non"), 503.0);
    assert_eq!(s.texte_de_a(), avant);
    s.relais.salle_fermee.store(false, Ordering::SeqCst);
    s.jusqu_a("elle revient", |s| s.fraicheur() == Some(Fraicheur::AJour));
    s.tourner();
    assert_eq!(s.ecrit(&porte, CLE_DE_NOVA, " oui"), 200.0);
}

/// **« Changer les codes » reprend tout** : l'ancienne adresse ne répond plus, et le canevas neuf n'a donné aucun accès.
#[test]
fn canevas_641_les_codes_changes_l_ancienne_adresse_ne_lit_plus_rien() {
    let d = dossier("canevas-641-changer");
    let mut s = ouverte(&d);
    let ancienne = s.porte_du_canevas();
    // « Changer les codes », dans la question qui le confirme (`collaborer/changer.rs`).
    s.porte.app.repondre_a_collaborer(Reponse::Choix(9));
    let code = |s: &Scene| {
        let partage = s.porte.app.lancement.agents.partage.as_ref();
        partage.map(|cp| cp.code.clone()).expect("partagé")
    };
    assert_ne!(
        code(&s).porte().map(|p| p.adresse()),
        s.code.porte().map(|p| p.adresse())
    );
    s.code = code(&s);
    s.jusqu_a("la salle neuve est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.jusqu_a("l'ancienne ne répond plus", |s| {
        !s.relais.repond(&ancienne)
    });
    plus_qu_une_pause(&mut s);
    let neuve = s.porte_du_canevas();
    assert!(!s.relais.repond(&ancienne));
    assert_eq!((s.tour(), s.relais.ouvertures(&neuve)), (None, 0));
}

/// **Ce que l'IA écrit part dans la salle avec sa réponse**, sans attendre le tour suivant : une porte qui se rend entre les deux
/// ne verrait rien en route.
#[test]
fn canevas_641_ce_que_l_ia_ecrit_part_avec_sa_reponse() {
    let d = dossier("canevas-641-part");
    let mut s = ouverte(&d);
    la_salle_a_tout(&mut s);
    let (porte, salle, avant) = (s.porte_du_canevas(), s.salle(), s.texte_de_a());
    let partis = s.relais.sortes(&salle, "geste");
    s.demander_d_ecrire(&porte, CLE_DE_NOVA, " vu");
    let debut = Instant::now();
    while s.relais.sortes(&salle, "geste") == partis {
        assert!(debut.elapsed() < Duration::from_secs(20), "rien ne part");
        // Seuls les agents sont servis : le canevas partagé n'a pas son tour.
        s.porte.app.suivre_les_agents();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(s.texte_de_a(), format!("{avant} vu"));
}

/// **Une seconde fenêtre du même compte ne l'ouvre pas** : elle porterait le même secret d'appareil, et les deux se la prendraient.
#[test]
fn canevas_641_une_seconde_fenetre_ne_l_ouvre_pas() {
    let d = dossier("canevas-641-fenetre");
    let mut s = Scene::ouvrir(&d, Sait::Tout);
    s.porte.app.lancement.agents.porte_d_un_autre = Some("la première".into());
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    s.donner_a_nova(true);
    plus_qu_une_pause(&mut s);
    let porte = s.porte_du_canevas();
    assert_eq!((s.tour(), s.relais.ouvertures(&porte)), (None, 0));
    s.porte.app.lancement.agents.porte_d_un_autre = None;
    s.jusqu_a("seule, elle l'ouvre", |s| s.tour() == Some(Tour::Ici));
}

/// **Le relais remis à la version d'avant** : la salle ne parle plus de registre, la porte se retire.
#[test]
fn canevas_641_le_relais_remis_en_arriere_la_porte_se_retire() {
    let d = dossier("canevas-641-arriere");
    let mut s = ouverte(&d);
    s.relais.remis_en_arriere.store(true, Ordering::SeqCst);
    let salle = s.salle();
    s.relais.couper(&salle);
    s.jusqu_a("elle se retire", |s| s.tour().is_none());
    assert_eq!(s.fraicheur(), Some(Fraicheur::SansRegistre));
}

/// **Hors ligne, avec un geste à soi en route : on ferme sans attendre**, et la porte ne se rend pas. Le fil de la salle s'arrête,
/// plus rien ne reviendra.
#[test]
fn canevas_641_hors_ligne_on_ferme_sans_attendre() {
    let d = dossier("canevas-641-hors-ligne");
    let mut s = ouverte(&d);
    let (porte, salle) = (s.porte_du_canevas(), s.salle());
    s.relais.salle_fermee.store(true, Ordering::SeqCst);
    s.relais.couper(&salle);
    s.jusqu_a("elle est coupée", |s| {
        s.fraicheur() == Some(Fraicheur::Attend)
    });
    s.porte
        .app
        .store
        .ecrire_le_texte(enclos::T, "a", "écrit seul");
    s.porte.app.consigner();
    s.jusqu_a("la lettre attend", |s| {
        let partage = s.porte.app.lancement.agents.partage.as_ref();
        partage.is_some_and(|cp| !cp.lien.en_route().tout_arrive(Duration::ZERO))
    });
    assert_eq!(s.tour(), Some(Tour::Ici));
    let debut = Instant::now();
    s.porte.app.rendre_la_porte_du_canevas();
    assert!(debut.elapsed() < DEPART / 2, "{:?}", debut.elapsed());
    assert_eq!(s.relais.sortes(&porte, "rendre"), 0);
}

/// Un canevas à jour, dont la salle a tout, sans aucune porte ouverte aux IA.
fn sans_porte(d: &Path) -> Scene {
    let mut s = Scene::ouvrir(d, Sait::Tout);
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    // La base du canevas part après le registre : tant qu'elle n'est pas partie, rien n'est en route non plus.
    s.jusqu_a("la base est partie", |s| {
        s.relais.sortes(&s.salle(), "geste") > 0
    });
    la_salle_a_tout(&mut s);
    s
}

/// **🐞 494 — le dernier geste arrive chez les autres**, même fait juste avant de fermer, sans un tour de boucle entre les deux.
#[test]
fn bug_494_le_dernier_geste_part_en_fermant() {
    let d = dossier("bug-494");
    let mut s = sans_porte(&d);
    let (salle, avant) = (s.salle(), s.relais.sortes(&s.salle(), "geste"));
    let debut = Instant::now();
    (s.porte.app.store).ecrire_le_texte(enclos::T, "a", "le dernier mot");
    s.porte.app.finir();
    assert_eq!(s.relais.sortes(&salle, "geste"), avant + 1);
    assert!(debut.elapsed() < DEPART, "la salle a répondu : on part");
}

/// La salle ne répond plus : Glucose l'attend, puis se ferme quand même.
#[test]
fn bug_494_une_salle_muette_ne_retient_pas_longtemps() {
    let d = dossier("bug-494-muette");
    let mut s = sans_porte(&d);
    s.relais.muette.store(true, Ordering::SeqCst);
    (s.porte.app.store).ecrire_le_texte(enclos::T, "a", "le dernier mot");
    let debut = Instant::now();
    s.porte.app.finir();
    let attendu = debut.elapsed();
    assert!(attendu > DEPART / 2 && attendu < DEPART * 3, "{attendu:?}");
}
