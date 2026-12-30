//! **De la 14 vers la 15, par le vrai chemin** (🐞 189, fiche 423 § 6) : une application qui
//! veille sur un serveur local, ce qu'elle récolte, la ligne qu'elle montre, le toucher qui
//! rouvre la question, puis l'APK téléchargé, vérifié et confié à un faux Android ; le retour au
//! premier plan ; et ce que la boîte noire en garde.

use crate::app::GlucoseApp;
use crate::interactions::question::tests::repondre;
use crate::mise_a_jour::cycle::{Cause, Source, Veille};
use crate::mise_a_jour::installation::Installation;
use crate::mise_a_jour::tests::{CLE_D_ESSAI, MESSAGE, SIG_PREHACHEE};
use crate::mise_a_jour::version::Version;
use crate::params::{Pointer, ScreenFrame};
use crate::ui::ligne_de_mise_a_jour::Ligne;
use crate::ui::question::{Reponse, Suite};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Celle d'ici, et celle qui paraît : la seule que la signature d'essai nomme, donc la seule qui s'installe (🐞 477).
const ANCIENNE: &str = "2.0.0";
const NEUVE: &str = "2.0.1";

/// Ce que le serveur rend pour le fichier des versions : une version, ou un 404.
type Page = Arc<Mutex<Option<String>>>;

/// **Le serveur des versions** : `/latest.json` selon `page` (une version, ou rien : un 404),
/// `/glucose.apk` l'APK d'essai signé. Rend la racine.
fn serveur(page: &Page) -> String {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let racine = format!("http://127.0.0.1:{}", ecoute.local_addr().unwrap().port());
    let (page, apk) = (Arc::clone(page), format!("{racine}/glucose.apk"));
    std::thread::spawn(move || {
        for flux in ecoute.incoming().flatten() {
            let mut lecteur = BufReader::new(&flux);
            let mut premiere = String::new();
            let _ = lecteur.read_line(&mut premiere);
            let mut ligne = String::new();
            while lecteur.read_line(&mut ligne).is_ok_and(|n| n > 2) {
                ligne.clear();
            }
            let corps = match premiere.split_whitespace().nth(1) {
                Some("/glucose.apk") => Some(MESSAGE.to_vec()),
                Some("/publie.json") => (page.lock().unwrap().as_deref())
                    .map(|v| format!("{{\"version\":\"{v}\",\"hash\":\"sha256-\"}}").into_bytes()),
                _ => page.lock().unwrap().as_deref().map(|v| manifeste(v, &apk)),
            };
            let tete = match &corps {
                Some(o) => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n", o.len()),
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n".into(),
            };
            let mut flux = &flux;
            let _ = flux
                .write_all(format!("{tete}Connection: close\r\n\r\n").as_bytes())
                .and_then(|()| flux.write_all(&corps.unwrap_or_default()));
        }
    });
    racine
}

fn manifeste(version: &str, url: &str) -> Vec<u8> {
    format!(
        "{{\"version\":\"{version}\",\"notes\":\"essai\",\"platforms\":{{\"{}\":\
         {{\"signature\":\"{SIG_PREHACHEE}\",\"url\":\"{url}\"}}}}}}",
        crate::mise_a_jour::plateforme()
    )
    .into_bytes()
}

/// **Une application de la 14, installée en APK**, qui veille sur `page`, sa boîte noire
/// ouverte dans `dossier`.
fn application(page: &Page, dossier: &str) -> (GlucoseApp, PathBuf) {
    installee(page, dossier, Installation::Apk)
}

/// La même, installée ainsi.
fn installee(page: &Page, dossier: &str, par: Installation) -> (GlucoseApp, PathBuf) {
    let dossier = std::env::temp_dir().join(format!("{dossier}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    let mut app = GlucoseApp::new();
    app.chronique.ouvrir_la_boite_noire(&dossier);
    let source = Source {
        adresse: match par {
            Installation::Nix => serveur(page) + "/publie.json",
            _ => serveur(page) + "/latest.json",
        },
        courante: Version::lire(ANCIENNE).unwrap(),
        cle: CLE_D_ESSAI.into(),
    };
    let installeurs = dossier.join("installeurs");
    let veille = Veille::commencer_a(source, installeurs, Arc::new(|| {}), par);
    app.lancement.mise_a_jour = Some(veille);
    (app, dossier)
}

/// La boucle récolte jusqu'à ce que `fait` soit vrai, cinq secondes au plus.
fn recolter_jusqu_a(app: &mut GlucoseApp, quoi: &str, fait: impl Fn(&GlucoseApp) -> bool) {
    let fin = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fin {
        app.suivre_la_mise_a_jour();
        if fait(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "{quoi} : n'est pas venu ; la ligne : {:?}",
        app.ui.mise_a_jour
    );
}

/// Les étapes que la boîte noire a écrites, dans l'ordre, et leur déclencheur.
fn etapes(app: &GlucoseApp) -> Vec<String> {
    let b = app.chronique.boite_noire().expect("la boîte noire");
    b.synchroniser();
    let texte = std::fs::read_to_string(b.chemin()).unwrap_or_default();
    let champ = |l: &str, nom: &str| {
        let debut = l.find(&format!("\"{nom}\":\""))? + nom.len() + 4;
        Some(l[debut..].split('"').next()?.to_string())
    };
    texte
        .lines()
        .filter(|l| l.contains("\"type\":\"mise_a_jour\""))
        .filter_map(|l| {
            let etape = champ(l, "etape")?;
            Some(champ(l, "declencheur").map_or(etape.clone(), |d| format!("{etape}/{d}")))
        })
        .collect()
}

/// Il touche la ligne, par le chemin du clic de la bande.
fn toucher_la_ligne(app: &mut GlucoseApp) {
    let (largeur, typo) = (1440.0, &app.renderer.typography);
    let bout = crate::ui::onglets::bout(&app.store, &app.ui, typo, largeur);
    let [x, y, l, h] = bout.ligne.expect("la ligne a une place").boite;
    let ecran = ScreenFrame {
        width: largeur,
        height: 900.0,
        header_h: app.ui.header_height(),
        scale: 1.0,
    };
    let pointe = Pointer {
        x: x + l / 2.0,
        y: y + h / 2.0,
    };
    assert!(app.click_chrome(pointe, ecran), "la bande prend le toucher");
}

/// **La 15 est publiée : la ligne la montre, « Plus tard » ne la retire pas, et la toucher va
/// jusqu'à la demande d'installation** — l'APK téléchargé, sa signature vérifiée, confié à
/// Android (ici un faux, qui le garde).
#[test]
fn bug_189_de_la_14_vers_la_15_la_ligne_reste_puis_installe_au_toucher() {
    use crate::plateforme::installation::{installer_le_confieur, relever, tests::a_moi};
    let _tour = a_moi();
    let _ = relever();
    let confies = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let garde = Arc::clone(&confies);
    installer_le_confieur(Arc::new(move |apk| garde.lock().unwrap().push(apk.into())));

    let page: Page = Arc::new(Mutex::new(Some(NEUVE.into())));
    let (mut app, dossier) = application(&page, "glucose-ligne-189");
    recolter_jusqu_a(&mut app, "la 15 proposée", |a| a.ui.question.is_some());
    assert!(
        matches!(&app.ui.mise_a_jour, Some(Ligne::Proposee(p)) if p.version.to_string() == NEUVE)
    );
    repondre(&mut app, Reponse::Annuler);
    assert!(app.ui.question.is_none());
    assert!(
        matches!(app.ui.mise_a_jour, Some(Ligne::Proposee(_))),
        "« Plus tard » a retiré la ligne"
    );
    let encre = crate::ui::ligne_de_mise_a_jour::tests::encre(&mut app.ui, &app.store, 1440.0);
    assert!(encre > 100, "la ligne n'est pas à l'écran");

    toucher_la_ligne(&mut app);
    assert!(
        matches!(&app.ui.question, Some((_, Suite::MiseAJour(p))) if p.version.to_string() == NEUVE),
        "le toucher ne rouvre pas la question"
    );
    repondre(&mut app, Reponse::Oui);
    assert!(matches!(app.ui.mise_a_jour, Some(Ligne::EnCours(_))));
    recolter_jusqu_a(&mut app, "l'APK confié", |_| {
        !confies.lock().unwrap().is_empty()
    });
    let apk = confies.lock().unwrap()[0].clone();
    assert_eq!(
        std::fs::read(&apk).unwrap(),
        MESSAGE,
        "l'APK confié n'est pas celui servi"
    );
    assert!(
        matches!(app.ui.mise_a_jour, Some(Ligne::Proposee(_))),
        "la ligne reste jusqu'à ce qu'Android remplace ce Glucose"
    );
    assert_eq!(
        etapes(&app),
        ["proposee/lancement", "reportee", "acceptee", "prete"]
    );
    let _ = std::fs::remove_dir_all(dossier);
}

/// **Une vérification qui échoue se dit dans la ligne, avec sa cause** — le serveur répond 404,
/// ce n'est pas le réseau ; la toucher réessaie, et la première vérification réussie la retire.
#[test]
fn bug_189_un_echec_se_dit_dans_la_ligne_et_s_en_va_a_la_verification_reussie() {
    let page: Page = Arc::new(Mutex::new(None));
    let (mut app, dossier) = application(&page, "glucose-echec-189");
    recolter_jusqu_a(&mut app, "l'échec dit", |a| a.ui.mise_a_jour.is_some());
    let ligne = app.ui.mise_a_jour.clone().unwrap();
    assert_eq!(ligne, Ligne::Injoignable(Cause::Serveur(404)));
    assert!(ligne.texte().contains("404"));
    *page.lock().unwrap() = Some(ANCIENNE.into());
    toucher_la_ligne(&mut app);
    assert_eq!(app.ui.mise_a_jour, Some(Ligne::Verifie));
    app.sonde_demandee.set(false);
    recolter_jusqu_a(&mut app, "la ligne retirée", |a| {
        a.ui.mise_a_jour.is_none()
    });
    assert!(
        app.sonde_demandee.get(),
        "la ligne a changé sans demander d'image"
    );
    assert_eq!(etapes(&app), ["echec/lancement", "a_jour/toucher"]);
    let _ = std::fs::remove_dir_all(dossier);
}

/// **La 15 paraît pendant que la 14 vit derrière** : un retour au premier plan dans l'heure ne
/// vérifie pas ; après l'heure, la ligne la montre, et la question passe — une fois : le retour
/// suivant la retrouve sans la reposer, et un échec ensuite ne chasse pas la version connue.
#[test]
fn bug_189_une_version_parue_derriere_se_voit_au_retour_apres_l_heure_dans_la_ligne() {
    let page: Page = Arc::new(Mutex::new(Some(ANCIENNE.into())));
    let (mut app, dossier) = application(&page, "glucose-retour-189");
    // Une présentation sans surface : Glucose est derrière, et `reprendre` le ramène.
    let derriere = crate::app::vie::tests::Temoin(Arc::new(Default::default()), false);
    app.presenter = Some(Box::new(derriere));
    recolter_jusqu_a(&mut app, "à jour au lancement", |a| !etapes(a).is_empty());
    assert!(app.ui.mise_a_jour.is_none());
    *page.lock().unwrap() = Some(NEUVE.into());
    app.reprendre();
    std::thread::sleep(Duration::from_millis(100));
    app.suivre_la_mise_a_jour();
    assert!(
        app.ui.mise_a_jour.is_none(),
        "dans l'heure, le retour a vérifié"
    );
    let revenir_apres_l_heure = |app: &mut GlucoseApp| {
        app.lancement.mise_a_jour.as_ref().unwrap().vieillir();
        app.reprendre();
    };
    revenir_apres_l_heure(&mut app);
    recolter_jusqu_a(&mut app, "la 15 au retour", |a| a.ui.mise_a_jour.is_some());
    let quinze = |app: &GlucoseApp| matches!(&app.ui.mise_a_jour, Some(Ligne::Proposee(p)) if p.version.to_string() == NEUVE);
    assert!(quinze(&app));
    assert!(app.ui.question.is_some(), "la question passe");
    repondre(&mut app, Reponse::Annuler);
    revenir_apres_l_heure(&mut app);
    recolter_jusqu_a(&mut app, "la 15 retrouvée", |a| etapes(a).len() == 4);
    assert!(
        app.ui.question.is_none(),
        "la question repasse à chaque retour"
    );
    *page.lock().unwrap() = None;
    revenir_apres_l_heure(&mut app);
    recolter_jusqu_a(&mut app, "l'échec", |a| etapes(a).len() == 5);
    assert!(quinze(&app), "un échec a chassé la version connue");
    assert_eq!(
        etapes(&app),
        [
            "a_jour/lancement",
            "proposee/premier_plan",
            "reportee",
            "proposee/premier_plan",
            "echec/premier_plan"
        ]
    );
    let _ = std::fs::remove_dir_all(dossier);
}

/// **Prise dans Nix, la 14 dit que la 15 existe et quoi taper** (fiche 530) : elle n'offre pas
/// d'installer ce que Nix seul peut poser, et la ligne reste.
#[cfg(target_os = "linux")]
#[test]
fn nix_530_la_version_plus_neuve_se_dit_sans_s_installer() {
    let page: Page = Arc::new(Mutex::new(Some(NEUVE.into())));
    let (mut app, dossier) = installee(&page, "glucose-nix-530", Installation::Nix);
    recolter_jusqu_a(&mut app, "la 15 dite", |a| a.ui.question.is_some());
    let (q, _) = app.ui.question.as_ref().unwrap();
    assert!(
        q.texte.contains(NEUVE)
            && q.texte
                .contains("--extra-experimental-features 'nix-command flakes' run --refresh"),
        "{}",
        q.texte
    );
    let reponses: Vec<_> = q.choix.iter().map(|(_, r)| *r).collect();
    assert_eq!(reponses, [Reponse::Annuler], "rien à installer");
    repondre(&mut app, Reponse::Annuler);
    assert!(matches!(app.ui.mise_a_jour, Some(Ligne::Proposee(_))));
    let _ = std::fs::remove_dir_all(dossier);
}

/// Le fichier de Nix absent, ou plus vieux que la version ouverte : rien ne s'annonce.
#[cfg(target_os = "linux")]
#[test]
fn nix_578_sans_version_plus_neuve_rien_ne_s_annonce() {
    let manque = Some(Ligne::Injoignable(Cause::Serveur(404)));
    for (nommee, etape, ligne) in [
        (None, "echec/lancement", manque),
        (Some("1.9.9".to_string()), "a_jour/lancement", None),
    ] {
        let page: Page = Arc::new(Mutex::new(nommee));
        let (mut app, dossier) = installee(&page, "glucose-nix-578", Installation::Nix);
        recolter_jusqu_a(&mut app, etape, |a| etapes(a) == [etape]);
        assert!(app.ui.question.is_none(), "{etape}");
        assert_eq!(app.ui.mise_a_jour, ligne);
        let _ = std::fs::remove_dir_all(dossier);
    }
}
