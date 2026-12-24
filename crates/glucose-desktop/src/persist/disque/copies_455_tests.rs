//! **Les copies de secours se demandent** (fiche 455) : après un
//! allègement ou une réparation, la question ; aucune copie ne part sans « Supprimer » ; gardée,
//! elle revient au bout de trois jours ; ailleurs, elle s'écrit entière et celle d'ici reste.

use super::tests::{application, dossier, image_suivante, noter, rouvrir};
use crate::app::GlucoseApp;
use crate::persist::copies::{self, Raison, AILLEURS, GARDER, SUPPRIMER};
use crate::persist::recuperation::DOSSIER;
use crate::ui::question::{Reponse, Suite};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use winit::keyboard::{Key, NamedKey};

const JOUR: i64 = 24 * 3600 * 1000;

fn maintenant() -> i64 {
    crate::persist::now_millis()
}

/// Une copie rangée là où le scribe les range.
fn copie(d: &Path, nom: &str, octets: &[u8]) -> PathBuf {
    let dossier = d.join("brouillons").join(DOSSIER);
    std::fs::create_dir_all(&dossier).unwrap();
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, octets).unwrap();
    chemin
}

/// Une application neuve, comme à un lancement.
fn lancer(d: &Path) -> GlucoseApp {
    let mut app = application(d);
    app.retrouver_le_travail(None);
    app.suivre_les_copies();
    app
}

/// La copie dont on parle, et ce que la question dit.
fn demandee(app: &GlucoseApp) -> Option<(PathBuf, String)> {
    match &app.ui.question {
        Some((q, Suite::CopieDeSecours(c))) => Some((c.clone(), q.texte.clone())),
        _ => None,
    }
}

/// Répond comme un clic : la question se retire, sa suite part, la boucle tourne.
fn repondre(app: &mut GlucoseApp, reponse: Reponse) {
    let (_, suite) = app.ui.question.take().expect("une question");
    let Suite::CopieDeSecours(c) = suite else {
        panic!("la question d'une copie");
    };
    app.repondre_a_la_copie(c, reponse);
    let debut = Instant::now();
    loop {
        app.suivre_les_fichiers_choisis();
        app.suivre_les_copies();
        if !app.disque.copies.en_route() {
            break;
        }
        assert!(debut.elapsed() < Duration::from_secs(30), "la copie finit");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// **Alléger pose la question**, sur la vraie copie, qui ne porte pas `.glucose` ; « Garder » la
/// laisse entière.
#[test]
fn copies_455_alleger_demande_et_garder_la_laisse() {
    let d = dossier("copies-455-alleger");
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    for i in 0..12 {
        noter(
            &mut app,
            &format!("t{i}"),
            "une idée parmi d'autres, assez longue",
        );
        image_suivante(&mut app);
        app.store.project.boards[0].viewport.x = f64::from(i) * 10.0;
        let projet = &app.store.project;
        app.disque.ecriture.as_mut().unwrap().instantane(projet);
        image_suivante(&mut app);
    }
    let original = std::fs::read(&chemin).unwrap();
    app.alleger_le_fichier();
    let debut = Instant::now();
    while app.disque.allegement.is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(30),
            "le scribe répond"
        );
        app.consigner();
        app.suivre_l_allegement();
        std::thread::sleep(Duration::from_millis(2));
    }
    // Il écrit : la question attend qu'il ait fini, puis vient.
    app.start_text_edit("t1".into(), "une idée".into());
    app.suivre_les_copies();
    assert!(demandee(&app).is_none(), "jamais par-dessus ce qu'il écrit");
    app.editing_session = None;
    app.suivre_les_copies();
    let (c, texte) = demandee(&app).expect("la question");
    assert!(texte.contains("carnet"), "{texte}");
    assert_eq!(c.extension().unwrap(), "glucose-copie");
    assert_eq!(std::fs::read(&c).unwrap(), original);
    let (q, _) = app.ui.question.as_ref().unwrap();
    assert_eq!(q.choix[q.focus].1, GARDER, "Entrée ne détruit rien");
    repondre(&mut app, GARDER);
    assert!(app.ui.question.is_none());
    assert_eq!(std::fs::read(&c).unwrap(), original);
}

/// **Trois jours**, d'un lancement à l'autre : rien avant, la question après.
#[test]
fn copies_455_gardee_elle_revient_au_bout_de_trois_jours() {
    let d = dossier("copies-455-trois-jours");
    let nom = copies::nom_de_la_copie("plan", Raison::Reparation, maintenant());
    let c = copie(&d, &nom, b"entier");
    let mut app = lancer(&d);
    assert_eq!(demandee(&app).expect("la question").0, c);
    repondre(&mut app, GARDER);
    assert!(demandee(&lancer(&d)).is_none(), "gardée : pas un mot");
    let brouillons = d.join("brouillons");
    let rappel = copies::lister(&brouillons, maintenant())[0].rappel;
    assert!(
        (rappel - maintenant() - 3 * JOUR).abs() < 60_000,
        "{rappel}"
    );
    // Les trois jours passés.
    let garde = d
        .join("brouillons")
        .join(DOSSIER)
        .join(format!("{nom}.garder"));
    std::fs::write(&garde, (maintenant() - 1).to_string()).unwrap();
    assert_eq!(demandee(&lancer(&d)).expect("elle revient").0, c);
    // Une horloge qui a reculé, un rappel illisible : on redemande, on n'attend pas des années.
    for ecrit in [(maintenant() + 400 * JOUR).to_string(), "?".into()] {
        std::fs::write(&garde, ecrit).unwrap();
        assert!(demandee(&lancer(&d)).is_some());
    }
}

/// **Rien ne s'efface sans « Supprimer »** : ni Échap, ni un relancement, ni « Enregistrer
/// ailleurs » ; « Supprimer » n'emporte que celle-là, et la suivante se demande.
#[test]
fn copies_455_seul_supprimer_supprime() {
    let d = dossier("copies-455-supprimer");
    let nom = |n: &str, i| copies::nom_de_la_copie(n, Raison::Allegement, i);
    let vieille = copie(
        &d,
        "avant-avant-allegement-1790000000000.glucose",
        b"vieille",
    );
    let neuve = copie(&d, &nom("neuf", 1_790_000_000_001), b"neuve");
    let autre = copie(&d, "abime-81234-1790000000000.fin", b"une fin");
    let brouillon = copie(&d, "1790000000000-Sans titre.glucose", b"un brouillon");
    let mut app = lancer(&d);
    assert_eq!(demandee(&app).expect("la plus ancienne").0, vieille);
    // Échap : la question se retire sans réponse, et ne revient pas dans la foulée.
    app.touche_de_la_question(&Key::Named(NamedKey::Escape), true, None);
    app.suivre_les_copies();
    assert!(app.ui.question.is_none());
    app.repondre_a_la_copie(vieille.clone(), Reponse::Annuler);
    assert!(vieille.exists() && neuve.exists());

    let mut app = lancer(&d);
    repondre(&mut app, SUPPRIMER);
    assert!(!vieille.exists());
    assert_eq!(demandee(&app).expect("la suivante").0, neuve);
    // Le second clic d'un double-clic : muet, la suivante reste.
    let (q, _) = app.ui.question.as_ref().unwrap();
    assert_eq!(q.retenue.as_ref().map(|r| r.reponse), Some(SUPPRIMER));
    app.ui.question.as_mut().unwrap().0.focus = 2;
    app.touche_de_la_question(&Key::Named(NamedKey::Enter), true, None);
    assert!(neuve.exists() && demandee(&app).is_some());
    assert_eq!(std::fs::read(&neuve).unwrap(), b"neuve");
    repondre(&mut app, SUPPRIMER);
    assert!(!neuve.exists() && demandee(&app).is_none());
    assert!(
        autre.exists() && brouillon.exists(),
        "ce ne sont pas des copies"
    );
}

/// **Ailleurs** : entière, sous son extension ; celle d'ici reste, et la question revient le dire.
#[test]
fn copies_455_ailleurs_elle_s_ecrit_entiere_et_celle_d_ici_reste() {
    let d = dossier("copies-455-ailleurs");
    let octets: Vec<u8> = (0..3_000_000_u32).map(|i| (i % 251) as u8).collect();
    let nom = copies::nom_de_la_copie("plan", Raison::Allegement, maintenant());
    let c = copie(&d, &nom, &octets);
    let cle_usb = d.join("cle");
    std::fs::create_dir_all(&cle_usb).unwrap();
    let mut app = lancer(&d);
    crate::dialogue::epreuve::choisir(Some(vec![cle_usb.join("plan.glucose")]));
    repondre(&mut app, AILLEURS);
    let la_bas = cle_usb.join("plan.glucose-copie");
    assert_eq!(std::fs::read(&la_bas).unwrap(), octets);
    assert_eq!(std::fs::read(&c).unwrap(), octets, "celle d'ici reste");
    let (encore, texte) = demandee(&app).expect("la question revient");
    assert_eq!(encore, c);
    assert!(texte.starts_with("C'est fait"), "{texte}");

    // Renoncer au sélecteur : la question revient aussi.
    crate::dialogue::epreuve::choisir(None);
    repondre(&mut app, AILLEURS);
    assert_eq!(demandee(&app).expect("encore").0, c);
    // Le dossier même des copies : ce ne serait pas ailleurs.
    crate::dialogue::epreuve::choisir(Some(vec![c.clone()]));
    repondre(&mut app, AILLEURS);
    let (_, texte) = demandee(&app).expect("encore");
    assert!(
        texte.starts_with("Elle est déjà dans ce dossier"),
        "{texte}"
    );
    // Une clé retirée : l'échec se dit, celle d'ici reste.
    crate::dialogue::epreuve::choisir(Some(vec![d.join("retiree").join("x.y").join("plan")]));
    std::fs::write(d.join("retiree"), b"un fichier, pas un dossier").unwrap();
    repondre(&mut app, AILLEURS);
    let (_, texte) = demandee(&app).expect("encore");
    assert!(texte.starts_with("Elle n'a pas pu s'écrire"), "{texte}");
    assert_eq!(std::fs::read(&c).unwrap(), octets);
}

/// **Une copie ouverte ne s'écrit pas sur place**, et ne se supprime pas sous l'œil qui la lit.
#[test]
fn copies_455_ouverte_elle_ne_change_pas_et_ne_part_pas() {
    let d = dossier("copies-455-ouverte");
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "idee", "à garder");
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    let nom = copies::nom_de_la_copie("carnet", Raison::Allegement, maintenant());
    let c = copie(&d, &nom, &std::fs::read(&chemin).unwrap());
    let avant = std::fs::read(&c).unwrap();
    let mut autre = rouvrir(&d, &c);
    let lue = |a: &GlucoseApp| {
        let mut noeuds = a.store.project.boards[0].annotations.iter();
        noeuds.any(|n| n.id() == "idee")
    };
    assert!(lue(&autre), "elle se lit");
    noter(&mut autre, "de-plus", "écrit en la regardant");
    image_suivante(&mut autre);
    assert_eq!(std::fs::read(&c).unwrap(), avant, "pas un octet");
    autre.project_path = Some(c.clone());
    autre.repondre_a_la_copie(c.clone(), SUPPRIMER);
    assert!(c.exists());
    autre.suivre_les_copies();
    let (_, texte) = demandee(&autre).expect("elle le dit");
    assert!(texte.starts_with("Elle n'est pas supprimée"), "{texte}");
}

/// **Déposée sur les onglets, une copie s'ajoute comme un document**, sans qu'elle change.
#[test]
fn copies_455_sur_les_onglets_elle_s_ajoute() {
    let d = dossier("copies-455-onglets");
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "idee", "à garder");
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    let c = copie(&d, "carnet.glucose-copie", &std::fs::read(&chemin).unwrap());
    let avant = std::fs::read(&c).unwrap();
    let mut autre = application(&d);
    let onglets = autre.store.project.boards.len();
    let moisson = crate::plateforme::moisson::Moisson {
        chemins: vec![c.clone()],
        ..Default::default()
    };
    let y = f64::from(autre.ui.topbar_height() + autre.ui.tabs_height() / 2.0);
    autre.poser_une_moisson(&moisson, Some((300.0, y)), None);
    assert!(autre.store.project.boards.len() > onglets, "ses onglets");
    assert_eq!(std::fs::read(&c).unwrap(), avant);
}

/// **Au téléphone**, la feuille de partage tient lieu de sélecteur : elle reçoit la copie entière.
#[test]
fn copies_455_au_telephone_elle_se_partage() {
    let d = dossier("copies-455-partage");
    let nom = copies::nom_de_la_copie("plan", Raison::Allegement, maintenant());
    let c = copie(&d, &nom, b"entier");
    let offerts = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let boite = offerts.clone();
    crate::plateforme::partager::installer_le_partageur(std::sync::Arc::new(
        move |f: &Path, _: &str| boite.lock().unwrap().push(std::fs::read(f).unwrap()),
    ));
    let mut app = application(&d);
    app.disque.partages = d.join("partages");
    app.relire_les_copies();
    app.suivre_les_copies();
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert_eq!(q.choix[1].0, "Partager…");
    repondre(&mut app, AILLEURS);
    assert_eq!(*offerts.lock().unwrap(), [b"entier".to_vec()]);
    assert!(c.exists() && demandee(&app).is_some());
}

/// **« Relue et identique »** n'est dit que si c'est vrai : un octet, ou la fin, et c'est non.
#[test]
fn copies_455_une_ecriture_infidele_se_voit() {
    let d = dossier("copies-455-fidele");
    let bon: Vec<u8> = (0..2_500_000_u32).map(|i| (i % 253) as u8).collect();
    let mut change = bon.clone();
    change[2_400_000] ^= 1;
    let ecrire = |nom: &str, o: &[u8]| {
        std::fs::write(d.join(nom), o).unwrap();
        d.join(nom)
    };
    let a = ecrire("a", &bon);
    assert!(copies::meme_contenu(&a, &ecrire("b", &bon)).unwrap());
    assert!(!copies::meme_contenu(&a, &ecrire("c", &change)).unwrap());
    assert!(!copies::meme_contenu(&a, &ecrire("d", &bon[..bon.len() - 1])).unwrap());
}

/// **Un document sans nom se dit ainsi**, pas par les chiffres de son brouillon ; une date, elle, est un nom.
#[test]
fn copies_455_un_brouillon_se_dit_sans_nom() {
    for (document, dit) in [
        (
            "1798073645565-3126287-0",
            "Avant d'alléger un document sans nom,",
        ),
        ("2026-12-24", "Avant d'alléger « 2026-12-24 »,"),
        ("Voyage", "Avant d'alléger « Voyage »,"),
    ] {
        let d = dossier(&format!("copies-455-nom-{document}"));
        let nom = copies::nom_de_la_copie(document, Raison::Allegement, 1);
        copie(&d, &nom, b"octets");
        let app = lancer(&d);
        let (_, texte) = demandee(&app).expect("la copie se demande");
        assert!(texte.contains(dit), "{texte}");
    }
}
