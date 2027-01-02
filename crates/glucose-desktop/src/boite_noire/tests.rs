//! La boîte noire, éprouvée dans un dossier à elle — jamais dans celui de l'utilisateur.

use super::bilan::{self, Fin};
use super::enregistrement::{ligne_de_panique, Enregistrement};
use super::{sondes, BoiteNoire, DOSSIER};
use crate::chronique::Geste;
use crate::epreuve::Dossier;
use glucose_core::persist::tauri::{json, Valeur};
use std::path::{Path, PathBuf};

/// Une image dont les postes ne sont pas l'objet de l'épreuve.
const SANS_POSTES: (&[&str], &[u32]) = (&[], &[]);

/// Le dossier du journal technique, dans un dossier d'épreuve.
fn boite(d: &Dossier) -> PathBuf {
    d.join(DOSSIER)
}

fn lire(p: &Path) -> String {
    std::fs::read_to_string(p).expect("session lisible")
}

fn lignes_du_type(texte: &str, nom: &str) -> Vec<Valeur> {
    texte
        .lines()
        .filter_map(|l| json::lire(l).ok())
        .filter(|v| v.texte("type") == Some(nom))
        .collect()
}

/// **Une session fermée se relit propre**, au lancement suivant, avec ses épisodes.
#[test]
fn test_une_session_fermee_se_relit_propre() {
    let d = Dossier::nouveau("propre");
    crate::telemetrie::accord::Accord::donner(&d);
    let (mut b, precedente) = BoiteNoire::ouvrir(&d).expect("ouverte");
    assert_eq!(precedente, None, "rien avant la première");
    for us in [1000, 3000, 2000] {
        b.image(Geste::Zoomer, us, SANS_POSTES);
    }
    b.image(Geste::DeplacerLaVue, 500, SANS_POSTES);
    let premiere = b.chemin().to_path_buf();
    b.clore();

    let texte = lire(&premiere);
    let episodes = lignes_du_type(&texte, "episode");
    assert_eq!(episodes.len(), 2, "le zoom, puis le déplacement");
    assert_eq!(episodes[0].texte("geste"), Some("zoomer"));
    assert_eq!(episodes[0].entier("images"), Some(3));
    assert_eq!(episodes[0].entier("pire_us"), Some(3000));
    assert_eq!(lignes_du_type(&texte, "fin").len(), 1);

    let (seconde, precedente) = BoiteNoire::ouvrir(&d).expect("rouverte");
    let p = precedente.expect("la session d'avant");
    assert_eq!(p.fin, Fin::Propre);
    assert!(!p.appareil_redemarre);
    let texte = {
        seconde.synchroniser();
        lire(seconde.chemin())
    };
    let dite = lignes_du_type(&texte, "precedente");
    assert_eq!(dite.len(), 1, "le bilan voyage avec la session suivante");
    assert_eq!(dite[0].texte("fin"), Some("propre"));
}

/// **Ce qui est confié est sur le disque avant la fin** : une session copiée en plein vol — ce
/// qu'un plantage laisserait — se relit interrompue, avec ses épisodes clos.
#[test]
fn test_une_session_coupee_se_relit_interrompue() {
    let d = Dossier::nouveau("coupee");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.image(Geste::GlisserUnNoeud, 4000, SANS_POSTES);
    b.image(Geste::Repos, 100, SANS_POSTES);
    b.synchroniser();
    let en_vol = lire(b.chemin());
    assert_eq!(
        lignes_du_type(&en_vol, "episode").len(),
        1,
        "le glisser, clos"
    );
    let bilan = bilan::bilan(&en_vol, None).expect("une session");
    assert_eq!(bilan.fin, Fin::Interrompue);
    assert!(
        !bilan.appareil_redemarre,
        "sans démarrage connu, on ne dit rien"
    );
}

/// **L'appareil qui a redémarré se dit — et seulement lui** : la dernière trace avant le
/// démarrage présent, oui ; après, non ; une session propre, jamais.
#[test]
fn test_l_appareil_redemarre_se_dit_d_apres_la_derniere_trace() {
    let texte = concat!(
        "{\"type\":\"debut\",\"epoque_ms\":1000000,\"version\":\"x\",\"systeme\":\"x\",",
        "\"architecture\":\"x\",\"demarrage_appareil_ms\":900000}\n",
        "{\"type\":\"machine\",\"instant_ms\":5000,\"batterie_pct\":3,\"en_charge\":false}\n",
        "{\"type\":\"episode\",\"instant_ms\":6000,\"duree_ms\":4000,\"geste\":\"zoomer\",",
        "\"images\":9,\"median_us\":1,\"p99_us\":1,\"pire_us\":1}\n",
    );
    // La dernière trace : 1 000 000 + 6 000.
    let apres = bilan::bilan(texte, Some(1_006_001)).expect("session");
    assert!(apres.appareil_redemarre);
    assert_eq!(apres.machine.batterie_pct, Some(3));
    assert_eq!(apres.machine.en_charge, Some(false));
    assert!(
        apres.dire().contains("3 %, sur batterie"),
        "{}",
        apres.dire()
    );
    let avant = bilan::bilan(texte, Some(1_005_999)).expect("session");
    assert!(!avant.appareil_redemarre);
    // Fermée proprement, puis l'appareil éteint : ce n'est pas la session qui s'est arrêtée.
    let propre = format!("{texte}{{\"type\":\"fin\",\"instant_ms\":7000}}\n");
    let fermee = bilan::bilan(&propre, Some(1_007_001)).expect("session");
    assert_eq!(fermee.fin, Fin::Propre);
    assert!(!fermee.appareil_redemarre);
}

/// **Une ligne coupée par la fin brutale ne cache pas ce qui la précède**, et un fichier sans
/// début n'est pas une session.
#[test]
fn test_une_ligne_coupee_ne_cache_pas_la_fin() {
    let texte = "{\"type\":\"debut\",\"epoque_ms\":10}\n{\"type\":\"machine\",\"instant_ms\":7,\
                 \"batterie_pct\":40,\"en_charge\":true}\n{\"type\":\"episode\",\"insta";
    let b = bilan::bilan(texte, None).expect("session");
    assert_eq!(b.fin, Fin::Interrompue);
    assert_eq!(b.duree_ms, 7);
    assert_eq!(b.machine.batterie_pct, Some(40));
    assert_eq!(bilan::bilan("{\"type\":\"episode\"}\n", None), None);
}

/// **Seule une panique du fil principal finit la session** : un autre fil peut tomber, et
/// Glucose continuer jusqu'à sa fermeture.
#[test]
fn test_une_panique_d_un_autre_fil_ne_finit_pas_la_session() {
    let debut = "{\"type\":\"debut\",\"epoque_ms\":10}\n";
    let ailleurs = ligne_de_panique(5, "src/atelier.rs", 12, false);
    let fin = "{\"type\":\"fin\",\"instant_ms\":9}\n";
    let survecue = bilan::bilan(&format!("{debut}{ailleurs}{fin}"), None).expect("session");
    assert_eq!(survecue.fin, Fin::Propre);
    let muette = bilan::bilan(&format!("{debut}{ailleurs}"), None).expect("session");
    assert_eq!(
        muette.fin,
        Fin::Interrompue,
        "elle s'est arrêtée ailleurs que dans cette panique"
    );
    let principale = ligne_de_panique(5, "src/app.rs", 40, true);
    let tombee = bilan::bilan(&format!("{debut}{principale}"), None).expect("session");
    assert_eq!(tombee.fin, Fin::Panique);
}

/// **Le rangement garde la session d'avant et ce qui a mal fini**, et efface le reste : une
/// ancienne session propre, un fichier qui n'est pas une session.
#[test]
fn test_ranger_garde_la_precedente_et_ce_qui_a_mal_fini() {
    let d = Dossier::nouveau("ranger");
    std::fs::create_dir_all(boite(&d)).expect("boîte");
    let ecrire = |nom: &str, texte: &str| {
        let p = boite(&d).join(nom);
        std::fs::write(&p, texte).expect("écrite");
        p
    };
    let debut = |ms: u64| format!("{{\"type\":\"debut\",\"epoque_ms\":{ms}}}\n");
    let fin = "{\"type\":\"fin\",\"instant_ms\":9}\n";
    let nom = |ms: u64| super::fichiers::nom_de_session(ms, 1);
    let ancienne_propre = ecrire(&nom(1_000), &format!("{}{fin}", debut(1_000)));
    let interrompue = ecrire(&nom(2_000), &debut(2_000));
    let muette = ecrire(&nom(3_000), "rien\n");
    let derniere = ecrire(&nom(4_000), &format!("{}{fin}", debut(4_000)));
    let autre = ecrire("autre-chose.txt", "à ne pas toucher");

    let precedente = bilan::ranger(
        &boite(&d),
        None,
        |_| panic!("une session propre ne demande rien au système"),
        || panic!("ni à Android"),
    )
    .expect("la dernière");
    assert_eq!(precedente.fin, Fin::Propre);
    assert!(
        !ancienne_propre.exists(),
        "racontée au lancement qui la suivait"
    );
    assert!(interrompue.exists(), "elle a quelque chose à apprendre");
    assert!(!muette.exists(), "elle ne dit rien");
    assert!(derniere.exists(), "c'est elle qu'on raconte");
    assert!(
        autre.exists(),
        "ce qui n'est pas une session ne se touche pas"
    );
}

/// **Chaque ligne est du JSON**, dont le `type` est le nom de l'enregistrement — la panique
/// comprise, même quand son chemin porte ce que JSON doit échapper.
#[test]
fn test_chaque_ligne_est_du_json() {
    let tous = [
        Enregistrement::Debut {
            epoque_ms: 1,
            version: "2.0.1",
            systeme: "windows",
            architecture: "x86_64",
            demarrage_appareil_ms: None,
        },
        Enregistrement::Precedente {
            instant_ms: 0,
            fin: "interrompue",
            appareil_redemarre: true,
            duree_ms: 3,
            batterie_pct: Some(3),
            en_charge: Some(false),
        },
        Enregistrement::Episode {
            instant_ms: 1,
            duree_ms: 2,
            geste: "glisser un noeud",
            images: 3,
            median_us: 4,
            p99_us: 5,
            pire_us: 6,
            travail_us: (2, 3),
            retard_main_us: Some((7, 8)),
            frappe: None,
        },
        Enregistrement::Machine {
            instant_ms: 1,
            batterie_pct: None,
            en_charge: Some(true),
        },
        Enregistrement::Pire {
            instant_ms: 1,
            duree_us: 2,
            geste: "zoomer",
        },
        Enregistrement::Pave {
            instant_ms: 1,
            quoi: "contact",
            valeur: 2_147_942_402,
        },
        Enregistrement::Carte {
            instant_ms: 1,
            carte: super::enregistrement::Carte {
                moteur: "vulkan",
                genre: "integree",
                fabricant: 0x13B5,
                modele: 0x7402_1000,
                plafond: 8192,
                presentation: Some("fifo"),
                pilote: None,
            },
        },
        Enregistrement::Fin { instant_ms: 9 },
    ];
    for e in tous {
        let ligne = e.ligne();
        assert!(ligne.ends_with('\n') && ligne.matches('\n').count() == 1);
        let v = json::lire(ligne.trim_end()).expect("du JSON");
        assert_eq!(v.texte("type"), Some(e.nom()), "{ligne}");
    }
    let chemin = "crates\\glucose \"desktop\"\\src.rs";
    let panique = ligne_de_panique(1, chemin, 7, true);
    let v = json::lire(panique.trim_end()).expect("du JSON");
    assert_eq!(v.texte("fichier"), Some(chemin));
    assert_eq!(v.entier("ligne"), Some(7));
}

/// **Un signe de vie du pavé s'écrit à son heure à lui** (fiche 54) : il peut attendre l'image
/// suivante avant d'arriver, et c'est l'instant où il a eu lieu qui doit rester — sans quoi une
/// coupure sans image se lirait au mauvais moment. Un signe daté de cinq secondes après
/// l'ouverture s'écrit à cinq secondes, quelle que soit l'heure de l'écriture.
#[test]
fn test_un_signe_du_pave_s_ecrit_a_son_heure() {
    let d = Dossier::nouveau("pave");
    let (b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.signe_du_pave(crate::plateforme::pave::Signe {
        quand: b.depart + std::time::Duration::from_millis(5_000),
        quoi: "statut_suspendu",
        valeur: 3,
    });
    b.synchroniser();
    let signes = lignes_du_type(&lire(b.chemin()), "pave");
    assert_eq!(signes.len(), 1);
    assert_eq!(signes[0].entier("instant_ms"), Some(5_000));
    assert_eq!(signes[0].texte("quoi"), Some("statut_suspendu"));
    assert_eq!(signes[0].entier("valeur"), Some(3));
}

/// **Le serveur connaît chaque nom que la boîte noire écrit** (fiche 54) : il n'accepte que les
/// valeurs de ses listes fermées — un nom nouveau ici, absent là-bas, ferait refuser en silence
/// chaque session qui le porte. Les types de ligne, les gestes, les fins, les signes du pavé.
#[test]
fn test_le_serveur_connait_chaque_nom_que_la_boite_noire_ecrit() {
    let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
    let connu = |nom: &str| {
        serveur.contains(&format!("\"{nom}\"")) || serveur.contains(&format!("  {nom}: {{"))
    };
    let types = [
        "debut",
        "precedente",
        "episode",
        "poste",
        "machine",
        "pire",
        "pave",
        "fin",
        "carte",
        "panique",
        "plantage",
        "arriere_plan",
        "premier_plan",
        "memoire",
        "alerte_memoire",
        "sortie",
        "reprise",
    ];
    let gestes = Geste::TOUS.map(Geste::nom);
    let moteurs = [
        wgpu::Backend::Vulkan,
        wgpu::Backend::Gl,
        wgpu::Backend::Dx12,
        wgpu::Backend::Metal,
        wgpu::Backend::BrowserWebGpu,
        wgpu::Backend::Noop,
    ]
    .map(super::enregistrement::moteur);
    let genres = [
        wgpu::DeviceType::IntegratedGpu,
        wgpu::DeviceType::DiscreteGpu,
        wgpu::DeviceType::VirtualGpu,
        wgpu::DeviceType::Cpu,
        wgpu::DeviceType::Other,
    ]
    .map(super::enregistrement::genre);
    let fins = [
        Fin::Propre,
        Fin::Panique,
        Fin::Interrompue,
        Fin::Plantee,
        Fin::Gelee,
        Fin::ArrierePlan,
        Fin::MiseAJour,
        Fin::FauteDeMemoire,
    ]
    .map(Fin::nom);
    let raisons = super::sortie::toutes_les_raisons();
    let noms = types
        .iter()
        .chain(&gestes)
        .chain(&fins)
        .chain(&crate::plateforme::pave::NOMS_DES_SIGNES)
        .chain(&moteurs)
        .chain(&genres)
        .chain(&raisons)
        .chain(&super::enregistrement::Reprise::ROUVERTS)
        .chain(&[std::env::consts::OS, std::env::consts::ARCH]);
    for nom in noms {
        assert!(connu(nom), "le serveur ne connaît pas « {nom} »");
    }
}

/// **Un record s'écrit quand l'image bat le précédent**, et seulement alors.
#[test]
fn test_seules_les_images_record_s_ecrivent_une_a_une() {
    let d = Dossier::nouveau("pires");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    for us in [100, 50, 300, 300, 200, 900] {
        b.image(Geste::Zoomer, us, SANS_POSTES);
    }
    b.synchroniser();
    let pires: Vec<i64> = lignes_du_type(&lire(b.chemin()), "pire")
        .iter()
        .filter_map(|v| v.entier("duree_us"))
        .collect();
    assert_eq!(pires, vec![100, 300, 900]);
}

/// **L'état de la machine ne s'écrit que s'il a changé** : jamais deux fois le même de suite.
#[test]
fn test_la_machine_ne_s_ecrit_que_si_elle_change() {
    let d = Dossier::nouveau("machine");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    for geste in [Geste::Zoomer, Geste::Repos, Geste::Zoomer, Geste::Repos] {
        b.image(geste, 10, SANS_POSTES);
        b.synchroniser();
    }
    let etats: Vec<(Option<i64>, Option<bool>)> = lignes_du_type(&lire(b.chemin()), "machine")
        .iter()
        .map(|v| (v.entier("batterie_pct"), v.booleen("en_charge")))
        .collect();
    assert!(!etats.is_empty(), "le premier réveil écrit l'état");
    assert!(
        etats.windows(2).all(|w| w[0] != w[1]),
        "jamais deux fois le même de suite : {etats:?}"
    );
}

/// **Les sondes répondent** : l'appareil a démarré avant maintenant, et une batterie dit un
/// pourcentage.
#[test]
fn test_les_sondes_repondent() {
    let etat = sondes::etat_de_la_machine();
    assert!(etat.batterie_pct.is_none_or(|p| p <= 100));
    let demarrage = sondes::demarrage_de_l_appareil_ms();
    #[cfg(any(windows, target_os = "linux"))]
    assert!(demarrage.is_some(), "Windows et Linux le disent");
    if let Some(d) = demarrage {
        assert!(d < sondes::maintenant_ms());
    }
}

/// **Le témoin note une vraie panique** : où, et sur quel fil — jamais son message.
#[test]
fn test_le_temoin_note_une_vraie_panique() {
    let d = Dossier::nouveau("temoin");
    let (b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.temoigner_des_paniques();
    let _ = std::thread::spawn(|| panic!("secret de l'utilisateur")).join();
    b.synchroniser();
    let texte = lire(b.chemin());
    assert!(!texte.contains("secret"), "le message ne s'écrit jamais");
    let paniques = lignes_du_type(&texte, "panique");
    assert!(
        paniques.iter().any(
            |v| v.texte("fichier").is_some_and(|f| f.ends_with("tests.rs"))
                && v.booleen("principal") == Some(false)
        ),
        "{texte}"
    );
}

/// Le plantage que le système aurait noté pour la session `chemin` : son processus, créé
/// avant son début, tombé après — lus comme la boîte noire les lit : le processus dans le nom,
/// le début dans la première ligne.
pub(super) fn vu_par_le_systeme(chemin: &Path, gel: bool) -> crate::plateforme::journal::Evenement {
    let nom = chemin.file_name().unwrap().to_str().unwrap();
    let processus = super::fichiers::processus_de(nom).expect("une session");
    let debut = super::fichiers::debut_du_fichier(chemin).expect("son début");
    crate::plateforme::journal::Evenement {
        gel,
        processus,
        creation_ms: debut - 250,
        instant_ms: debut + 60_000,
        module: Some("nvoglv64.dll".into()),
        version_du_module: Some("32.0.16.1074".into()),
        code: Some("c0000005".into()),
        decalage: Some("0000000000a48b17".into()),
    }
}

/// **Une session arrêtée sans rien dire se dit plantée, si le système l'a vue tomber** — et la
/// session suivante l'écrit, pour que ce bilan voyage avec elle.
#[test]
fn test_une_session_arretee_se_dit_plantee_d_apres_le_systeme() {
    let d = Dossier::nouveau("plantee");
    crate::telemetrie::accord::Accord::donner(&d);
    let (mut b, _) = BoiteNoire::ouvrir_avec(&d, |_| Vec::new(), Vec::new).expect("ouverte");
    b.image(Geste::Zoomer, 900, SANS_POSTES);
    b.synchroniser();
    let tombee = b.chemin().to_path_buf();
    // Ce qu'un plantage laisse : la session lâchée sans être close — sans sa ligne de fin.
    drop(b);
    let vu = vu_par_le_systeme(&tombee, false);
    let (seconde, precedente) = BoiteNoire::ouvrir_avec(
        &d,
        |depuis| {
            assert!(
                depuis <= vu.instant_ms,
                "on lit depuis le début de la session"
            );
            vec![vu.clone()]
        },
        Vec::new,
    )
    .expect("rouverte");
    let p = precedente.expect("la session d'avant");
    assert_eq!(p.fin, Fin::Plantee);
    assert!(
        p.dire()
            .starts_with("plantée dans nvoglv64.dll 32.0.16.1074"),
        "{}",
        p.dire()
    );
    seconde.synchroniser();
    let texte = lire(seconde.chemin());
    assert_eq!(
        lignes_du_type(&texte, "precedente")[0].texte("fin"),
        Some("plantee")
    );
    let plantage = &lignes_du_type(&texte, "plantage")[0];
    assert_eq!(plantage.texte("module"), Some("nvoglv64.dll"));
    assert_eq!(plantage.entier("code"), Some(0xC000_0005));
    assert_eq!(plantage.booleen("gel"), Some(false));
}

/// **Ce que le système n'a pas vu ne s'invente pas** : sans événement de ce processus, la
/// session reste « arrêtée sans rien dire », et aucune ligne de plantage ne s'écrit.
#[test]
fn test_sans_rien_du_systeme_la_session_reste_muette() {
    let d = Dossier::nouveau("muette");
    crate::telemetrie::accord::Accord::donner(&d);
    let (b, _) = BoiteNoire::ouvrir_avec(&d, |_| Vec::new(), Vec::new).expect("ouverte");
    b.synchroniser();
    let tombee = b.chemin().to_path_buf();
    drop(b);
    let mut ailleurs = vu_par_le_systeme(&tombee, false);
    ailleurs.processus = ailleurs.processus.wrapping_add(1);
    let (seconde, precedente) =
        BoiteNoire::ouvrir_avec(&d, move |_| vec![ailleurs], Vec::new).expect("rouverte");
    assert_eq!(
        precedente.expect("la session d'avant").fin,
        Fin::Interrompue
    );
    seconde.synchroniser();
    assert!(lignes_du_type(&lire(seconde.chemin()), "plantage").is_empty());
}

/// **Un gel que le système a fermé se dit gel.**
#[test]
fn test_un_gel_ferme_par_le_systeme_se_dit_gel() {
    let d = Dossier::nouveau("gelee");
    let (b, _) = BoiteNoire::ouvrir_avec(&d, |_| Vec::new(), Vec::new).expect("ouverte");
    b.synchroniser();
    let tombee = b.chemin().to_path_buf();
    drop(b);
    let gel = vu_par_le_systeme(&tombee, true);
    let (_, precedente) =
        BoiteNoire::ouvrir_avec(&d, move |_| vec![gel], Vec::new).expect("rouverte");
    let p = precedente.expect("la session d'avant");
    assert_eq!(p.fin, Fin::Gelee);
    assert!(p.dire().starts_with("gelée"), "{}", p.dire());
}

/// **La ligne d'un plantage est du JSON**, ce qui manque écrit `null`.
#[test]
fn test_la_ligne_d_un_plantage_est_du_json() {
    let p = super::plantage::Plantage {
        gel: false,
        module: Some("vulkan-1.dll".into()),
        version_du_module: None,
        code: Some(0xC000_0005),
        decalage: None,
    };
    let ligne = super::enregistrement::ligne_de_plantage(0, &p);
    let v = json::lire(ligne.trim_end()).expect("du JSON");
    assert_eq!(v.texte("type"), Some("plantage"));
    assert_eq!(v.texte("module"), Some("vulkan-1.dll"));
    assert!(ligne.contains("\"version_du_module\":null"), "{ligne}");
    assert!(ligne.contains("\"decalage\":null"), "{ligne}");
    assert_eq!(v.champ("version_du_module"), None);
}

/// **L'ordre du temps est celui des débuts, pas des noms** : la nuit où l'heure d'été finit,
/// l'horloge revient d'une heure — une session ouverte à 2 h 10 la seconde fois suit celle de
/// 2 h 30 la première fois. C'est elle, la session d'avant.
#[test]
fn test_l_heure_qui_revient_ne_trompe_pas_le_rangement() {
    let d = Dossier::nouveau("heure-d-ete");
    std::fs::create_dir_all(boite(&d)).expect("boîte");
    let debut = |ms: u64| format!("{{\"type\":\"debut\",\"epoque_ms\":{ms}}}\n");
    let fin = "{\"type\":\"fin\",\"instant_ms\":9}\n";
    let premiere = boite(&d).join("2026-10-25 02h30m00 (1).txt");
    std::fs::write(&premiere, debut(1_000)).expect("écrite");
    let seconde = boite(&d).join("2026-10-25 02h10m00 (2).txt");
    std::fs::write(&seconde, format!("{}{fin}", debut(4_000_000))).expect("écrite");
    let precedente =
        bilan::ranger(&boite(&d), None, |_| Vec::new(), Vec::new).expect("la dernière");
    assert_eq!(
        precedente.fin,
        Fin::Propre,
        "la plus récente est celle de 2 h 10"
    );
    assert!(
        premiere.exists(),
        "l'interrompue reste : elle a quelque chose à apprendre"
    );
}

/// **La carte s'écrit par ses numéros, à l'instant où elle s'ouvre** (fiche 60) : le moteur,
/// le genre, le fabricant, le modèle et le plafond — et aucun nom venu du pilote.
#[test]
fn test_la_carte_s_ecrit_par_ses_numeros() {
    let d = Dossier::nouveau("carte");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.carte(super::enregistrement::Carte {
        moteur: "gl",
        genre: "integree",
        fabricant: 0x13B5,
        modele: 0,
        plafond: 4096,
        presentation: None,
        pilote: super::pilote::Pilote::lire("1.15@6133110", 0),
    });
    b.synchroniser();
    let cartes = lignes_du_type(&lire(b.chemin()), "carte");
    assert_eq!(cartes.len(), 1);
    assert_eq!(cartes[0].texte("moteur"), Some("gl"));
    assert_eq!(cartes[0].texte("genre"), Some("integree"));
    assert_eq!(cartes[0].entier("fabricant"), Some(0x13B5));
    assert_eq!(cartes[0].entier("modele"), Some(0));
    assert_eq!(cartes[0].entier("plafond"), Some(4096));
    assert_eq!(cartes[0].texte("pilote"), Some("1.15@6133110"));
}

/// **POSTES-1 — un épisode trop lent dit où son temps est parti** : les postes du plus cher au
/// moins cher, jusqu'à couvrir ce qui dépasse le plancher — ceux sans lesquels l'image y
/// tiendrait, ni plus, ni les postes nuls. Un épisode sous le plancher n'en dit rien.
#[test]
fn test_postes_1_un_episode_trop_lent_dit_ou_son_temps_est_parti() {
    let d = Dossier::nouveau("postes");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let noms: &[&str] = &["clear", "textures", "present", "ui", "docks"];
    // Une image de 19 ms, 9 de trop : 6 de textures, 5 de présentation, 4 et 4 ailleurs.
    for _ in 0..5 {
        b.image(
            Geste::DeplacerLaVue,
            19_000,
            (noms, &[0, 6_000, 5_000, 4_000, 4_000]),
        );
    }
    // Puis un zoom sous le plancher : rien à expliquer.
    for _ in 0..5 {
        b.image(Geste::Zoomer, 4_000, (noms, &[1_000, 2_000, 1_000, 0, 0]));
    }
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let postes = lignes_du_type(&lire(&chemin), "poste");
    let dits: Vec<(&str, i64)> = postes
        .iter()
        .map(|p| {
            (
                p.texte("nom").expect("un nom"),
                p.entier("median_us").expect("une mediane"),
            )
        })
        .collect();
    assert_eq!(
        dits,
        vec![("textures", 6_000), ("present", 5_000)],
        "sans eux, l'image tiendrait dans les 10 ms -- et rien du zoom"
    );
    assert!(postes
        .iter()
        .all(|p| p.texte("geste") == Some("deplacer la vue")));
}

/// **Un seul poste suffit quand il porte tout l'excès** : les autres ne diraient rien que lui
/// n'ait déjà dit, et une session garde le poids qu'elle a.
#[test]
fn test_postes_1_un_poste_qui_porte_l_exces_suffit() {
    let d = Dossier::nouveau("postes-couverts");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let noms: &[&str] = &["textures", "present", "ui"];
    b.image(Geste::Zoomer, 30_000, (noms, &[25_000, 3_000, 2_000]));
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let postes = lignes_du_type(&lire(&chemin), "poste");
    assert_eq!(postes.len(), 1, "les textures portent les 20 ms de trop");
    assert_eq!(postes[0].texte("nom"), Some("textures"));
}

/// **Un poste nul ne se dit jamais**, même quand les postes ne couvrent pas tout l'excès : le
/// temps que la chronique ne mesure pas n'est la faute d'aucun d'eux.
#[test]
fn test_postes_1_un_poste_nul_ne_se_dit_jamais() {
    let d = Dossier::nouveau("postes-nuls");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let noms: &[&str] = &["textures", "ui"];
    b.image(Geste::Zoomer, 30_000, (noms, &[5_000, 0]));
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let postes = lignes_du_type(&lire(&chemin), "poste");
    let noms: Vec<_> = postes.iter().filter_map(|p| p.texte("nom")).collect();
    assert_eq!(noms, vec!["textures"]);
}

/// **La chronique transmet les postes de chaque image à la boîte noire** — par le chemin même
/// de l'application, et non la boîte appelée à la main : sans lui, les lignes « poste »
/// n'existeraient que dans les épreuves.
#[test]
fn test_postes_1_la_chronique_transmet_les_postes() {
    let d = Dossier::nouveau("postes-chronique");
    let mut chronique = crate::chronique::Chronique::nouvelle();
    chronique.ouvrir_la_boite_noire(&d);
    let textures = chronique.poste("textures").expect("un rang");
    let mut vu = crate::chronique::Instantane {
        duree_us: 25_000,
        geste: Geste::TOUS
            .iter()
            .position(|g| *g == Geste::DeplacerLaVue)
            .expect("le geste") as u8,
        ..Default::default()
    };
    vu.postes_us.0[textures] = 20_000;
    for _ in 0..3 {
        chronique.enregistrer(vu);
    }
    let b = chronique.boite.take().expect("la boite ouverte");
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let postes = lignes_du_type(&lire(&chemin), "poste");
    assert_eq!(postes.len(), 1, "le poste qui porte l'excès");
    assert_eq!(postes[0].texte("nom"), Some("textures"));
    assert_eq!(postes[0].entier("median_us"), Some(20_000));
}

// ── BOITE-ANDROID : la session qu'Android ferme en arrière-plan (fiche 65) ──────────────────

/// **Une session qui finit derrière une autre application a fini ordinairement** : Android
/// tue Glucose sans prévenir ; revenue au premier plan avant de s'arrêter, elle est
/// interrompue comme avant. Ni l'une ni l'autre n'a de ligne de fin.
#[test]
fn test_boite_android_une_session_tuee_en_arriere_plan_finit_ordinairement() {
    let debut = "{\"type\":\"debut\",\"epoque_ms\":10}\n";
    let derriere = "{\"type\":\"arriere_plan\",\"instant_ms\":50}\n";
    let devant = "{\"type\":\"premier_plan\",\"instant_ms\":90}\n";
    let tuee = bilan::bilan(&format!("{debut}{derriere}"), None).expect("session");
    assert_eq!(tuee.fin, Fin::ArrierePlan);
    assert!(tuee.fin.est_ordinaire());
    assert!(tuee.dire().contains("en arrière-plan"), "{}", tuee.dire());
    let revenue = bilan::bilan(&format!("{debut}{derriere}{devant}"), None).expect("session");
    assert_eq!(
        revenue.fin,
        Fin::Interrompue,
        "elle s'est arrêtée au premier plan"
    );
    assert!(!revenue.fin.est_ordinaire());
    // À l'envers : sans la ligne d'arrière-plan, la même session paraissait interrompue.
    let sans = bilan::bilan(debut, None).expect("session");
    assert_eq!(sans.fin, Fin::Interrompue);
}

/// **Passer derrière est sur le disque aussitôt** : le système peut tuer Glucose l'instant
/// d'après — la ligne se lit sans rien attendre d'autre.
#[test]
fn test_boite_android_l_arriere_plan_est_ecrit_aussitot() {
    let d = Dossier::nouveau("arriere-plan");
    let (b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.plan(true);
    let texte = lire(b.chemin());
    assert_eq!(lignes_du_type(&texte, "arriere_plan").len(), 1);
    let bilan = bilan::bilan(&texte, None).expect("une session");
    assert_eq!(bilan.fin, Fin::ArrierePlan);
    b.plan(false);
    b.synchroniser();
    let revenue = lire(b.chemin());
    assert_eq!(lignes_du_type(&revenue, "premier_plan").len(), 1);
}

/// **Une session fermée en arrière-plan se range comme une fin ordinaire** : racontée au
/// lancement qui la suit, puis effacée — elle n'a rien à apprendre.
#[test]
fn test_boite_android_le_rangement_traite_l_arriere_plan_comme_ordinaire() {
    let d = Dossier::nouveau("ranger-arriere-plan");
    std::fs::create_dir_all(boite(&d)).expect("boîte");
    let ecrire = |nom: &str, texte: &str| {
        let p = boite(&d).join(nom);
        std::fs::write(&p, texte).expect("écrite");
        p
    };
    let debut = |ms: u64| format!("{{\"type\":\"debut\",\"epoque_ms\":{ms}}}\n");
    let derriere = "{\"type\":\"arriere_plan\",\"instant_ms\":9}\n";
    let nom = |ms: u64| super::fichiers::nom_de_session(ms, 1);
    let ancienne = ecrire(&nom(1_000), &format!("{}{derriere}", debut(1_000)));
    let derniere = ecrire(&nom(2_000), &format!("{}{derriere}", debut(2_000)));
    let precedente = bilan::ranger(
        &boite(&d),
        None,
        |_| panic!("une session fermée en arrière-plan ne demande rien au système"),
        Vec::new,
    )
    .expect("la dernière");
    assert_eq!(precedente.fin, Fin::ArrierePlan);
    assert!(!ancienne.exists(), "rien à apprendre : effacée");
    assert!(derniere.exists(), "c'est elle qu'on raconte");
}

// ── MEMOIRE-1 et 2 : ce que Glucose occupe, et ce que la machine laisse (fiche 66) ─────────

fn occupation(processus: u64, disponible: u64) -> super::enregistrement::Occupation {
    super::enregistrement::Occupation {
        processus_mo: Some(processus),
        disponible_mo: Some(disponible),
        images_mo: 1,
        offerts_mo: 2,
        decodages_mo: 4,
        carte_mo: Some(3),
    }
}

/// **Une ligne par record, et quand on la force** : l'empreinte la plus haute de la session,
/// ce qui reste le plus bas — la règle des images les plus lentes, sans période choisie.
#[test]
fn test_memoire_1_une_ligne_par_record_et_quand_on_la_force() {
    let d = Dossier::nouveau("memoire-records");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.memoire(occupation(100, 900), false); // la première : deux records
    b.memoire(occupation(100, 900), false); // rien de neuf
    b.memoire(occupation(90, 950), false); // moins, et plus de place : rien
    b.memoire(occupation(120, 950), false); // plus haut
    b.memoire(occupation(110, 800), false); // plus bas
    b.memoire(occupation(110, 850), true); // forcée
    b.synchroniser();
    let lignes = lignes_du_type(&lire(b.chemin()), "memoire");
    let vues: Vec<_> = lignes
        .iter()
        .map(|l| (l.entier("processus_mo"), l.entier("disponible_mo")))
        .collect();
    assert_eq!(
        vues,
        vec![
            (Some(100), Some(900)),
            (Some(120), Some(950)),
            (Some(110), Some(800)),
            (Some(110), Some(850)),
        ]
    );
    assert_eq!(lignes[0].entier("carte_mo"), Some(3));
    assert_eq!(lignes[0].entier("offerts_mo"), Some(2));
    assert_eq!(lignes[0].entier("decodages_mo"), Some(4));
}

/// **Ce qui ne se lit pas est absent, jamais zéro** (cliquet 9) : sans empreinte ni carte, la
/// ligne dit `null`, et aucun record ne se fonde sur ce qui manque.
#[test]
fn test_memoire_1_ce_qui_ne_se_lit_pas_est_absent() {
    let d = Dossier::nouveau("memoire-absent");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let muette = super::enregistrement::Occupation::default();
    b.memoire(muette, false);
    b.memoire(muette, true);
    b.synchroniser();
    let texte = lire(b.chemin());
    let lignes = lignes_du_type(&texte, "memoire");
    assert_eq!(lignes.len(), 1, "seule la forcée : {texte}");
    assert!(texte.contains("\"processus_mo\":null"), "{texte}");
    assert!(texte.contains("\"carte_mo\":null"), "{texte}");
}

/// Les champs qu'une loi du serveur déclare pour un type : `  nom: { a: "…", b: "…" },`, sur une
/// ou plusieurs lignes.
fn champs_du_serveur(serveur: &str, type_: &str) -> Vec<String> {
    let debut = serveur
        .find(&format!("  {type_}: {{"))
        .unwrap_or_else(|| panic!("le serveur ne connaît pas « {type_} »"));
    let corps = &serveur[debut..];
    let corps = &corps[corps.find('{').expect("une loi") + 1..corps.find('}').expect("sa fin")];
    // Une ligne de commentaire ne porte aucun champ (🐞 165 : ses virgules et ses deux-points se
    // lisaient comme des champs).
    let sans_commentaires: String = (corps.lines())
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut champs: Vec<String> = (sans_commentaires.split(','))
        .filter_map(|c| c.split(':').next())
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect();
    champs.sort();
    champs
}

/// **Le serveur attend exactement les champs que Glucose écrit** pour les lignes de la mémoire :
/// un champ de trop ou de moins, et chaque session qui le porte serait refusée en silence
/// (fiche 54). Les clés sont lues sur de vraies lignes, pas recopiées.
#[test]
fn test_memoire_1_le_serveur_attend_les_champs_que_glucose_ecrit() {
    let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
    let lignes = [
        Enregistrement::Memoire {
            instant_ms: 1,
            occupation: occupation(1, 2),
        },
        Enregistrement::AlerteMemoire {
            instant_ms: 1,
            arriere_plan: true,
        },
        // REPRISE-1 et SORTIE-1 (fiche 72) : la même promesse pour la reprise et la mort d'avant.
        Enregistrement::Reprise {
            instant_ms: 3,
            reprise: super::enregistrement::Reprise {
                rouvert: "brouillon",
                brouillons: 1,
                tenus: 1,
                brouillons_mo: 9_000,
                images: 6_000,
                mo: 900,
                libre_mo: Some(120),
                total_mo: None,
            },
        },
        // 🐞 164, 165 et 185 : un épisode et tous ses champs, les facultatifs compris.
        Enregistrement::Episode {
            instant_ms: 1,
            duree_ms: 2,
            geste: "redimensionner",
            images: 3,
            median_us: 4,
            p99_us: 5,
            pire_us: 6,
            travail_us: (2, 3),
            retard_main_us: Some((7, 8)),
            frappe: Some(super::enregistrement::Frappe {
                frappes: 9,
                median_us: 10,
                p99_us: 11,
                pire_us: 12,
                caracteres_max: 13,
            }),
        },
        Enregistrement::Sortie {
            instant_ms: 0,
            fermeture: super::sortie::Fermeture {
                raison: "memoire_basse",
                statut: Some(9),
                importance: 100,
                pss_mo: 1,
                rss_mo: 2,
            },
        },
    ];
    for e in lignes {
        let ligne = e.ligne();
        let v = json::lire(ligne.trim()).expect("du JSON");
        let mut cles: Vec<String> = ligne
            .trim()
            .trim_matches(|c| c == '{' || c == '}')
            .split(',')
            .filter_map(|c| c.split(':').next())
            .map(|c| c.trim_matches('"').to_string())
            .filter(|c| c != "type")
            .collect();
        cles.sort();
        let nom = v.texte("type").expect("un type").to_string();
        assert_eq!(cles, champs_du_serveur(serveur, &nom), "la ligne « {nom} »");
    }
}

/// **La pire image dit ses propres étapes** (fiche 752), à son instant ; celles d'une image ordinaire ne partent pas, ni ce qui dure
/// moins d'une milliseconde.
#[test]
fn pire_752_elle_dit_ses_propres_etapes() {
    let d = Dossier::nouveau("pire-752");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let noms = ["soumettre", "poses", "ui"];
    b.image(Geste::Zoomer, 300_000, (&noms, &[211_000, 80_000, 400]));
    b.image(Geste::Zoomer, 9_000, (&noms, &[5_000, 3_000, 900]));
    b.synchroniser();
    let texte = lire(b.chemin());
    let instant = lignes_du_type(&texte, "pire")[0].entier("instant_ms");
    let dites: Vec<(String, i64)> = (lignes_du_type(&texte, "poste").iter())
        .filter(|p| p.entier("instant_ms") == instant)
        .filter_map(|p| Some((p.texte("nom")?.to_string(), p.entier("p99_us")?)))
        .collect();
    let attendu = [("soumettre", 211_000), ("poses", 80_000)];
    assert_eq!(dites, attendu.map(|(n, us)| (n.to_string(), us)));
}
