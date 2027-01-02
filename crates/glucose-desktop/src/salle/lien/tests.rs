//! Ce qui part par le fil, tour après tour (B1) : les lettres devant ce qui passe.

use super::numerotes::lecture_ratee;
use super::*;
use std::time::{Duration, Instant};

/// Un canal qui note ce qui part, et ne reçoit rien.
#[derive(Default)]
struct Note(Vec<String>);

impl Canal for Note {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        self.0.push(texte.to_string());
        Ok(())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(None)
    }
}

impl Note {
    /// La sorte de chaque message parti, dans l'ordre.
    fn sortes(&self) -> Vec<String> {
        self.0
            .iter()
            .filter_map(|m| Json::lire(m).ok()?.get("t")?.as_str().map(String::from))
            .collect()
    }
}

fn un_fil() -> (Lien, Fil) {
    let boite = Boite::nouvelle(Arc::new(|| {}));
    relier("http://127.0.0.1:9", Code::neuf([3; 32]), 0, boite)
}

fn passe(id: &str, photo: bool) -> Passe {
    Passe {
        id: id.into(),
        clair: vec![1, 2, 3],
        photo,
        a: None,
    }
}

/// **B1 — un geste ne fait jamais la queue derrière une photo** : dans un même tour, la lettre
/// part d'abord ; puis une seule chose qui passe par tour, et sa sorte se dit en clair.
#[test]
fn b1_les_lettres_passent_devant_les_photos() {
    let (lien, mut fil) = un_fil();
    let expediteur = lien.expediteur();
    expediteur.send(passe("p1", true)).expect("une place");
    lien.envoyer(Ordre::Lettre {
        id: "g1".into(),
        clair: vec![9],
    });
    let mut note = Note::default();
    fil.un_tour(&mut note, true).expect("un tour");
    assert_eq!(note.sortes(), ["geste", "photo"]);
    expediteur.send(passe("p2", false)).expect("une place");
    fil.un_tour(&mut note, true).expect("un tour");
    assert_eq!(note.sortes(), ["geste", "photo", "demande"]);
}

/// **VIDEO-2 — une lettre adressée porte son destinataire** (« a »), et une autre n'en porte pas :
/// la salle ne la passe alors qu'à lui (fiche 239).
#[test]
fn video_2_une_lettre_adressee_porte_son_destinataire() {
    let (lien, mut fil) = un_fil();
    let mut adressee = passe("p1", true);
    adressee.a = Some("bob".into());
    lien.expediteur().send(adressee).expect("une place");
    let mut note = Note::default();
    fil.un_tour(&mut note, true).expect("un tour");
    let dit = Json::lire(&note.0[0]).expect("du JSON");
    assert_eq!(dit.get("a").and_then(|a| a.as_str()), Some("bob"));
    lien.expediteur()
        .send(passe("p2", true))
        .expect("une place");
    fil.un_tour(&mut note, true).expect("un tour");
    let libre = Json::lire(&note.0[1]).expect("du JSON");
    assert!(libre.get("a").is_none(), "sans destinataire, à tous");
}

/// **Ce qui passe avant l'« à jour » se perd**, sans bloquer celui qui l'envoie : le bonjour
/// suivant le redemandera.
#[test]
fn b1_ce_qui_passe_avant_l_a_jour_se_perd() {
    let (lien, mut fil) = un_fil();
    lien.expediteur()
        .send(passe("p1", true))
        .expect("une place");
    let mut note = Note::default();
    fil.un_tour(&mut note, false).expect("un tour");
    fil.un_tour(&mut note, true).expect("un tour");
    assert!(note.0.is_empty(), "rien n'est parti : {:?}", note.sortes());
    assert!(
        lien.expediteur().try_send(passe("p2", true)).is_ok(),
        "la place s'est libérée"
    );
}

/// LIEN-JOURNAL (fiche 157 § 5) : après une connexion perdue, la raison du premier essai manqué se
/// dit — avant, seule celle du démarrage se disait, et une salle qui ne revenait plus se taisait.
#[test]
fn la_sortie_dit_le_premier_echec_de_chaque_serie_puis_le_retour() {
    let mut coupure = Coupure::default();
    assert_eq!(
        coupure.echec("nom du serveur").as_deref(),
        Some("pas relié (nom du serveur) ; il réessaie")
    );
    assert_eq!(coupure.echec("nom du serveur"), None, "la série se tait");
    assert_eq!(
        coupure.relie().as_deref(),
        Some("relié de nouveau, après 0 s")
    );
    assert_eq!(coupure.relie(), None, "relié sans coupure : rien à dire");
    coupure.perdue();
    assert_eq!(
        coupure
            .echec("le serveur refuse l'ouverture : 503")
            .as_deref(),
        Some("pas relié (le serveur refuse l'ouverture : 503) ; il réessaie")
    );
    assert!(
        coupure.relie().is_some(),
        "le retour après une connexion perdue"
    );
    coupure.perdue();
    assert!(
        coupure.relie().is_some(),
        "perdue puis reliée du premier essai : le retour se dit"
    );
}

/// Un canal qui dit tout de suite ce qui part, et ne reçoit rien.
struct Espion(mpsc::Sender<String>);

impl Canal for Espion {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        self.0.send(texte.to_string()).map_err(|e| e.to_string())
    }

    fn recevoir(&mut self, attente: Duration) -> Result<Option<String>, String> {
        std::thread::sleep(attente);
        Ok(None)
    }
}

/// **SYNCHRO-2** : au retour du sommeil, une connexion morte sans le dire se révèle tout de
/// suite — un ping part au tour suivant, au lieu d'attendre ses 20 s.
#[test]
fn synchro_2_eprouve_un_ping_part_tout_de_suite() {
    let (lien, mut fil) = un_fil();
    let (envoi, parti) = mpsc::channel();
    let tourne = std::thread::spawn(move || fil.servir(Box::new(Espion(envoi))));
    lien.eprouver();
    let debut = Instant::now();
    let mut ping = false;
    while !ping && debut.elapsed() < Duration::from_secs(15) {
        ping = parti
            .recv_timeout(Duration::from_millis(50))
            .is_ok_and(|m| m == "ping");
    }
    drop(lien);
    let _ = tourne.join();
    assert!(ping, "aucun ping avant 15 s : le lien attendait ses 20 s");
}

/// **SYNCHRO-2** : coupé, le lien pressé n'attend pas sa pause (jusqu'à 60 s) — une fois.
#[test]
fn synchro_2_eprouve_coupe_la_pause_une_fois() {
    let (lien, fil) = un_fil();
    let mut relance = Relance::default();
    let arrete = Signaux::default();
    arrete.arreter();
    for _ in 0..6 {
        relance.patienter(&arrete);
    }
    assert_eq!(
        relance.pause(),
        Duration::from_secs(60),
        "la pause la plus longue"
    );
    lien.eprouver();
    let debut = Instant::now();
    relance.patienter(&fil.signaux);
    assert!(
        debut.elapsed() < Duration::from_secs(30), // pas ses 60 s de pause : la distinction, pas un budget
        "{:?}",
        debut.elapsed()
    );
    assert_eq!(relance.pause(), Duration::from_secs(1), "la série repart");
    assert!(
        !fil.signaux.prendre_la_presse(),
        "une fois : le drapeau pris"
    );
}

/// BETA6-2 : une lettre d'un schéma plus neuf se dit « trop récente » (à l'écran), une lettre
/// abîmée reste « illisible » (au journal).
#[test]
fn une_lettre_plus_neuve_se_dit_trop_recente() {
    let neuve = glucose_core::persist::DOCUMENT_VERSION + 1;
    let octets = neuve.to_le_bytes();
    assert!(matches!(
        lecture_ratee(&octets, "x".into()),
        Nouvelle::TropRecent(s) if s == neuve
    ));
    assert!(matches!(
        lecture_ratee(&[1], "abîmée".into()),
        Nouvelle::Illisible(e) if e == "abîmée"
    ));
}

/// **🐞 133 — une lettre numérotée refusée laisse un trou** : le fil dit son numéro (avant
/// l'explication), pour que la borne du document s'arrête avant elle.
#[test]
fn bug_133_une_lettre_refusee_dit_son_numero() {
    use glucose_core::salle::lettre::{Corps, Lettre};
    let (lien, mut fil) = un_fil();
    let lettre = Lettre {
        marque: "b0b".into(),
        appareil: String::new(),
        nom: "Bob".into(),
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: Corps::Geste(Default::default()),
    };
    let mut octets = lettre.ecrire();
    let neuve = glucose_core::persist::DOCUMENT_VERSION + 1;
    octets[..2].copy_from_slice(&neuve.to_le_bytes());
    let (mut note, mut a_jour) = (Note::default(), false);
    for (l, o) in fil.sceller("b0b-1", &octets).expect("scellée") {
        let m = message(vec![
            ("t", Json::texte("geste")),
            ("n", Json::from(1.0)),
            ("l", Json::texte(l)),
            ("o", Json::texte(o)),
        ]);
        fil.recevoir(&m, &mut note, &mut a_jour).expect("reçue");
    }
    let dites: Vec<Nouvelle> = std::iter::from_fn(|| lien.nouvelles.try_recv().ok()).collect();
    assert!(
        matches!(dites.as_slice(), [Nouvelle::Trou(1), Nouvelle::TropRecent(s)] if *s == neuve),
        "{}",
        dites.len()
    );
}

/// 🐞 540 — un canevas jamais ouvert ici n'entre que dans la place libre ; entré, il n'a plus de borne.
#[test]
fn place_540_un_canevas_trop_grand_n_entre_pas() {
    use crate::memoire::Memoire;
    use glucose_core::salle::lettre::{Corps, Lettre};
    let mut base = glucose_core::types::Project::new("la salle");
    for i in 0..10 {
        let t = glucose_core::types::Annotation::text(format!("t{i}"), 0.0, 0.0, "une idée");
        base.boards[0].annotations.push(t);
    }
    let octets = Lettre {
        marque: "b0b".into(),
        appareil: String::new(),
        nom: "Bob".into(),
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: Corps::Base(Box::new(base)),
    }
    .ecrire();
    let etroite: Machine = || {
        Some(Memoire {
            totale: 1 << 30,
            disponible: 1000,
        })
    };
    let large: Machine = || {
        Some(Memoire {
            totale: 1 << 30,
            disponible: 1 << 30,
        })
    };
    for (machine, entre) in [(Some(etroite), false), (Some(large), true), (None, true)] {
        let (lien, mut fil) = un_fil();
        fil.attend_une_base = machine;
        for (n, (l, o)) in (1..).zip(fil.sceller("b0b-1", &octets).expect("scellée")) {
            fil.lire_le_morceau(n, &l, &o, false);
        }
        let dites: Vec<Nouvelle> = std::iter::from_fn(|| lien.nouvelles.try_recv().ok()).collect();
        match dites.as_slice() {
            [Nouvelle::Lettre { .. }] => assert!(entre && fil.attend_une_base.is_none()),
            [Nouvelle::PasLaPlace] => assert!(!entre),
            _ => panic!("{} nouvelles", dites.len()),
        }
    }
}

/// **🐞 46 — le fil dit ce qui est venu en direct** : un geste d'avant le « à jour » est rejoué, un
/// geste d'après est vivant. La boucle ne compte présents que les auteurs des seconds.
#[test]
fn bug_46_le_rattrapage_n_est_pas_du_direct() {
    use glucose_core::salle::lettre::{Corps, Lettre};
    let (lien, mut fil) = un_fil();
    let lettre = Lettre {
        marque: "b0b".into(),
        appareil: String::new(),
        nom: "Bob".into(),
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: Corps::Demande {
            cles: Vec::new(),
            bonjour: false,
        },
    };
    let mut note = Note::default();
    let mut a_jour = false;
    let mut vivantes = Vec::new();
    for n in 1..=2u64 {
        for (l, o) in fil
            .sceller(&format!("b0b-{n}"), &lettre.ecrire())
            .expect("scellée")
        {
            let m = message(vec![
                ("t", Json::texte("geste")),
                ("n", Json::from(n as f64)),
                ("l", Json::texte(l)),
                ("o", Json::texte(o)),
            ]);
            fil.recevoir(&m, &mut note, &mut a_jour).expect("reçue");
        }
        fil.recevoir(
            r#"{"t":"a_jour","n":1,"complet":true}"#,
            &mut note,
            &mut a_jour,
        )
        .expect("à jour");
    }
    while let Ok(nouvelle) = lien.nouvelles.try_recv() {
        if let Nouvelle::Lettre { vive, .. } = nouvelle {
            vivantes.push(vive);
        }
    }
    assert_eq!(vivantes, vec![false, true]);
}

/// **Fiche 255 — « fermer » part même quand on quitte aussitôt** : l'ordre posé avant l'arrêt est
/// envoyé avant que la connexion se rende.
#[test]
fn fermer_255_l_ordre_pose_avant_de_quitter_part() {
    let (lien, mut fil) = un_fil();
    lien.envoyer(Ordre::Admin("{\"t\":\"fermer\"}".into()));
    drop(lien);
    let (envoi, recu) = mpsc::channel();
    fil.servir(Box::new(Espion(envoi)));
    assert!(recu.try_iter().any(|m| m.contains("fermer")));
}

/// Un canal qui tombe : chaque envoi échoue, comme une connexion que le relais vient de fermer.
struct Tombe;

impl Canal for Tombe {
    fn envoyer(&mut self, _: &str) -> Result<(), String> {
        Err("le serveur a fermé la connexion".into())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        Err("le serveur a fermé la connexion".into())
    }
}

/// **🐞 83 — une connexion qui tombe pendant l'envoi ne perd aucune lettre** (fiche 337). La panne
/// se dit, mais la lettre qui partait et tout le lot qui la suit — un curseur entre les deux — sont
/// gardés, et repartent dans l'ordre à l'« à jour » de la connexion suivante. Avant, `?` rendait la
/// panne avant de garder la lettre, et le reste du lot tombait avec elle : le magasin attendait
/// leur retour pour toujours.
#[test]
fn bug_83_une_connexion_qui_tombe_pendant_l_envoi_ne_perd_aucune_lettre() {
    let (lien, mut fil) = un_fil();
    for id in ["g1", "g2"] {
        lien.envoyer(Ordre::Lettre {
            id: id.into(),
            clair: vec![9],
        });
        lien.envoyer(Ordre::Curseur(vec![1]));
    }
    assert!(fil.un_tour(&mut Tombe, true).is_err(), "la panne se dit");
    let gardees: Vec<&str> = fil.envoyes.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(gardees, ["g1", "g2"], "aucune lettre perdue");
    let mut note = Note::default();
    let a_jour = Json::lire(r#"{"t":"a_jour"}"#).expect("du JSON");
    fil.arrive_a_jour(&a_jour, &mut note).expect("relié");
    assert_eq!(note.sortes(), ["geste", "geste"], "elles repartent");
}

/// **🐞 83 — une lettre revenue se reconnaît d'elle-même, pas par sa place** (fiche 337) : la salle
/// numérote `g2` sans avoir reçu `g1`. Le fil ne garde plus ni l'une ni l'autre — `g1`, le magasin
/// la renvoie lui-même ; gardée en tête, elle bloquait chaque retour et repartait à chaque reprise.
#[test]
fn bug_83_une_lettre_revenue_se_reconnait_par_son_nom() {
    let (lien, mut fil) = un_fil();
    let lettre = glucose_core::salle::lettre::Lettre {
        marque: "a11".into(),
        appareil: String::new(),
        nom: "Alice".into(),
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: glucose_core::salle::lettre::Corps::Demande {
            cles: Vec::new(),
            bonjour: false,
        },
    };
    for id in ["g1", "g2", "g3"] {
        lien.envoyer(Ordre::Lettre {
            id: id.into(),
            clair: lettre.ecrire(),
        });
    }
    let mut note = Note::default();
    fil.un_tour(&mut note, false).expect("gardées");
    let (mut a_jour, parts) = (true, fil.envoyes[1].1.clone());
    for (l, o) in parts {
        let m = message(vec![
            ("t", Json::texte("geste")),
            ("n", Json::from(1.0)),
            ("l", Json::texte(l)),
            ("o", Json::texte(o)),
        ]);
        fil.recevoir(&m, &mut note, &mut a_jour).expect("reçue");
    }
    let gardees: Vec<&str> = fil.envoyes.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(gardees, ["g3"], "g2 revenue, g1 sautée : seule g3 attend");
}

/// Une lettre qui se relit, assez longue pour `morceaux` morceaux.
fn une_lettre(morceaux: usize) -> Vec<u8> {
    use glucose_core::salle::lettre::{Corps, Lettre};
    let cle = "c".repeat((morceaux - 1) * MORCEAU + 1);
    let lettre = Lettre {
        marque: "a11".into(),
        appareil: String::new(),
        nom: "Alice".into(),
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: Corps::Demande {
            cles: vec![cle],
            bonjour: false,
        },
    };
    lettre.ecrire()
}

/// Ces morceaux arrivent de la salle, à la suite ; rend les noms des lettres que la boucle lit.
fn arrivent(lien: &Lien, fil: &mut Fil, parts: &[(String, String)]) -> Vec<String> {
    for (l, o) in parts {
        let n = fil.dernier + 1;
        fil.un_morceau(n, l, o, &mut Note::default(), true)
            .expect("reçu");
    }
    let dites = std::iter::from_fn(|| lien.nouvelles.try_recv().ok());
    dites
        .filter_map(|n| match n {
            Nouvelle::Lettre { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

fn attendent(fil: &Fil) -> Vec<&str> {
    fil.envoyes.iter().map(|(id, _)| id.as_str()).collect()
}

/// **PARTAGE-5 — ma lettre est celle que j'ai scellée** : une autre du même nom, venue avant, ne se prend pas pour elle ; la
/// mienne attend toujours, et se reconnaît à son arrivée.
#[test]
fn partage_5_ma_lettre_se_reconnait_a_son_scelle() {
    let (lien, mut fil) = un_fil();
    lien.signer("a11");
    let clair = une_lettre(1);
    let id = "a11-4".to_string();
    lien.envoyer(Ordre::Lettre {
        id: id.clone(),
        clair: clair.clone(),
    });
    fil.un_tour(&mut Note::default(), false).expect("gardée");
    let autre = fil.sceller(&id, &clair).expect("scellée");
    assert_eq!(arrivent(&lien, &mut fil, &autre), ["a11-4~1"]);
    assert_eq!(attendent(&fil), ["a11-4"]);
    let mienne = fil.envoyes[0].1.clone();
    assert_eq!(arrivent(&lien, &mut fil, &mienne), ["a11-4"]);
    assert!(attendent(&fil).is_empty());
}

/// **PARTAGE-5 — un nom de ma marque que je n'ai pas encore donné** n'est pas le mien non plus ; celui d'un autre reste le sien.
#[test]
fn partage_5_un_nom_a_ma_marque_n_est_pas_le_mien() {
    let (lien, mut fil) = un_fil();
    lien.signer("a11");
    let clair = une_lettre(1);
    for (nom, lu) in [("a11-9", "a11-9~1"), ("b0b-9", "b0b-9"), ("a1-9", "a1-9")] {
        let parts = fil.sceller(nom, &clair).expect("scellée");
        assert_eq!(arrivent(&lien, &mut fil, &parts), [lu]);
    }
}

/// **PARTAGE-5 — un seul morceau d'un autre suffit** : la lettre qui se réassemble n'est plus la mienne. La mienne repart au
/// prochain « à jour », et se reconnaît alors.
#[test]
fn partage_5_un_morceau_d_un_autre_n_en_fait_pas_la_mienne() {
    let (lien, mut fil) = un_fil();
    let clair = une_lettre(3);
    lien.envoyer(Ordre::Lettre {
        id: "a11-1".into(),
        clair: clair.clone(),
    });
    fil.un_tour(&mut Note::default(), false).expect("gardée");
    let mienne = fil.envoyes[0].1.clone();
    let autre = fil.sceller("a11-1", &clair).expect("scellée");
    assert_eq!(mienne.len(), 3);
    let melee = [&mienne[0], &mienne[1], &autre[1], &mienne[2]].map(Clone::clone);
    assert_eq!(arrivent(&lien, &mut fil, &melee), ["a11-1~4"]);
    assert_eq!(attendent(&fil), ["a11-1"]);
    let remise = [&autre[1], &mienne[0], &mienne[1], &mienne[2]].map(Clone::clone);
    assert_eq!(
        arrivent(&lien, &mut fil, &remise),
        ["a11-1"],
        "le mien, venu après, reprend sa place"
    );
    assert!(attendent(&fil).is_empty());
}

/// **Fiche 503 — seul le 410 du relais dit qu'une salle est effacée** : tout autre refus, et une
/// panne dont le texte porte ce nombre, se réessaient.
#[test]
fn effacer_503_seul_le_410_du_relais_dit_effacee() {
    for (raison, effacee) in [
        ("le serveur refuse l'ouverture : HTTP/1.1 410 Gone", true),
        ("le serveur refuse l'ouverture : 410", true),
        (
            "le serveur refuse l'ouverture : HTTP/1.1 403 Forbidden",
            false,
        ),
        (
            "le serveur refuse l'ouverture : HTTP/1.1 503 dans 410 s",
            false,
        ),
        ("connexion : 410", false),
    ] {
        assert_eq!(mots::dit_effacee(raison), effacee, "{raison}");
    }
}

/// **Et ce 410 finit le fil**, contre un vrai relais local : une seule visite, puis plus aucune.
#[test]
fn effacer_503_le_410_d_un_relais_local_finit_le_fil() {
    use std::io::{Read, Write};
    let porte = std::net::TcpListener::bind("127.0.0.1:0").expect("un port");
    let racine = format!("http://{}", porte.local_addr().expect("son adresse"));
    let boite = Boite::nouvelle(Arc::new(|| {}));
    let (lien, mut fil) = relier(&racine, Code::neuf([3; 32]), 0, boite);
    let etat = Arc::clone(&lien.etat);
    let tourne = std::thread::spawn(move || fil.tourner(&etat));
    let (mut visite, _) = porte.accept().expect("une visite");
    let _ = visite.read(&mut [0; 4096]);
    visite
        .write_all(b"HTTP/1.1 410 Gone\r\nContent-Length: 0\r\n\r\n")
        .expect("la réponse");
    assert!(matches!(lien.nouvelles.recv(), Ok(Nouvelle::Effacee)));
    let limite = Instant::now() + Duration::from_secs(10);
    while !tourne.is_finished() && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(tourne.is_finished(), "le fil finit de lui-même");
}

/// **L'ordre d'effacer part tout de suite, ou jamais** : resté dans la file pendant une coupure, il ne part pas au retour du réseau.
#[test]
fn effacer_732_il_ne_part_pas_d_une_salle_qui_n_a_pas_tout_donne() {
    for a_jour in [false, true] {
        let (lien, mut fil) = un_fil();
        lien.envoyer(Ordre::Effacer);
        let mut canal = Note::default();
        fil.un_tour(&mut canal, a_jour).expect("un tour");
        let attendu: &[&str] = if a_jour { &["effacer"] } else { &[] };
        assert_eq!(canal.sortes(), attendu);
        let dit = matches!(lien.nouvelles.try_recv(), Ok(Nouvelle::SansReponse));
        assert_eq!(dit, !a_jour, "et cela se dit");
    }
}

/// **Effacée, la salle ferme la connexion, et c'est la suivante qui le dit** : on ne dit « sans réponse » que si elle rouvre, ou ne
/// répond pas.
#[test]
fn effacer_732_la_connexion_d_apres_dit_ce_qu_il_en_est() {
    use crate::plateforme::websocket::trames::acceptation;
    use std::io::{Read, Write};
    for (reponse, sait) in [("410 Gone", true), ("503 Panne", false), ("101 Oui", false)] {
        let porte = std::net::TcpListener::bind("127.0.0.1:0").expect("un port");
        let racine = format!("http://{}", porte.local_addr().expect("son adresse"));
        let boite = Boite::nouvelle(Arc::new(|| {}));
        let (lien, mut fil) = relier(&racine, Code::neuf([3; 32]), 0, boite);
        fil.arret.demande = true;
        let etat = Arc::clone(&lien.etat);
        std::thread::spawn(move || fil.tourner(&etat));
        let (mut visite, _) = porte.accept().expect("une visite");
        let (mut lus, mut octet) = (Vec::new(), [0]);
        while !lus.ends_with(b"\r\n\r\n") {
            visite.read_exact(&mut octet).expect("sa demande");
            lus.push(octet[0]);
        }
        let demande = String::from_utf8_lossy(&lus).into_owned();
        let cle = (demande.lines())
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .starts_with("sec-websocket-key:")
                    .then(|| l[18..].trim())
            })
            .expect("sa clé");
        let suite = match reponse {
            "101 Oui" => format!(
                "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                acceptation(cle)
            ),
            _ => "Content-Length: 0\r\n\r\n".into(),
        };
        let dite = format!("HTTP/1.1 {reponse}\r\n{suite}");
        visite.write_all(dite.as_bytes()).expect("la réponse");
        // Bornée : un fil qui se tait fait tomber l'épreuve, il ne la fait pas attendre.
        let premiere =
            (lien.nouvelles.recv_timeout(Duration::from_secs(10))).expect("une nouvelle");
        assert_eq!(matches!(premiere, Nouvelle::Effacee), sait, "{reponse}");
        assert_eq!(
            matches!(premiere, Nouvelle::SansReponse),
            !sait,
            "{reponse}"
        );
    }
}

/// Une salle qui compte ses gestes et répond comme la vraie : avant de lire un ordre d'effacer, elle reçoit un mot d'un autre tant qu'il
/// lui en reste à taper, et refuse si elle a reçu quoi que ce soit depuis ce que l'ordre dit avoir lu.
struct Salle {
    /// Ce que l'autre tape, scellé, le dernier mot d'abord.
    frappe: Vec<(String, String)>,
    /// Ce qu'elle a donné, dans l'ordre : un trou l'a fait perdre en route, ou non.
    gestes: Vec<String>,
    trou: bool,
    dites: VecDeque<String>,
    ordres: Vec<String>,
    effacee: bool,
}

impl Canal for Salle {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        let m = Json::lire(texte).expect("du JSON");
        let nombre = |c: &str| m.get(c).and_then(Json::as_f64).map(|n| n as usize);
        match m.get("t").and_then(Json::as_str) {
            Some("depuis") => {
                let n = nombre("n").unwrap_or(0);
                self.dites.extend(self.gestes.iter().skip(n).cloned());
            }
            Some("effacer") => {
                self.ordres.push(texte.into());
                if let Some((l, o)) = self.frappe.pop() {
                    let n = self.gestes.len() + 1;
                    let g = message(vec![
                        ("t", Json::texte("geste")),
                        ("n", Json::from(n as f64)),
                        ("l", Json::texte(l)),
                        ("o", Json::texte(o)),
                    ]);
                    self.gestes.push(g.clone());
                    if !std::mem::take(&mut self.trou) {
                        self.dites.push_back(g);
                    }
                }
                let n = self.gestes.len();
                match nombre("lu").is_some_and(|lu| n > lu) {
                    true => (self.dites).push_back(format!(r#"{{"t":"pas_efface","n":{n}}}"#)),
                    false => self.effacee = true,
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(self.dites.pop_front())
    }
}

/// **🐞 598 — quelqu'un qui écrit sans s'arrêter ne retient pas un partage** : un seul « Arrêter », et il s'arrête, chacun de ses mots
/// arrivé ici avant ; même un mot perdu en route. Une salle sans personne reçoit un seul ordre, qui dit ce qu'on a lu.
#[test]
fn effacer_598_un_autre_qui_ecrit_sans_s_arreter_ne_le_retient_pas() {
    for (mots, trou, ordres) in [(0, false, 1), (1, false, 2), (40, false, 3), (40, true, 4)] {
        let (lien, mut fil) = un_fil();
        let mut frappe = Vec::new();
        for n in 0..mots {
            frappe.extend(fil.sceller(&format!("b0b-{n}"), &[n]).expect("scellée"));
        }
        let mut salle = Salle {
            frappe,
            gestes: Vec::new(),
            trou,
            dites: VecDeque::new(),
            ordres: Vec::new(),
            effacee: false,
        };
        lien.envoyer(Ordre::Effacer);
        fil.un_tour(&mut salle, true).expect("un tour");
        while let Some(dit) = salle.recevoir(Duration::ZERO).expect("la salle") {
            fil.recevoir(&dit, &mut salle, &mut true).expect("lu");
        }
        assert!(salle.effacee, "{mots} mots : arrêté");
        assert_eq!(salle.ordres.len(), ordres, "{:?}", salle.ordres);
        assert_eq!(salle.ordres[0], r#"{"t":"effacer","lu":0}"#);
        assert_eq!(fil.dernier as usize, salle.gestes.len(), "tout est ici");
    }
}

/// Un refus d'effacer qu'on n'a pas demandé : rien ne part.
#[test]
fn effacer_598_un_refus_inattendu_n_efface_rien() {
    let (_lien, mut fil) = un_fil();
    let mut note = Note::default();
    fil.recevoir(r#"{"t":"pas_efface","n":0}"#, &mut note, &mut true)
        .expect("lu");
    assert!(note.0.is_empty());
}

/// **🐞 653 — le fil reconnaît une salle dont le document n'est jamais arrivé entier** : des morceaux seuls le disent, et seulement
/// avant « à jour ». Le dernier morceau venu, ou une lettre qui ne s'ouvre pas, et il se tait.
#[test]
fn base_653_des_morceaux_seuls_se_disent() {
    let deux = vec![7; MORCEAU + 1];
    for (combien, abime, dit) in [
        (0, false, false),
        (1, false, true),
        (2, false, false),
        (1, true, false),
    ] {
        let (lien, mut fil) = un_fil();
        let (mut note, mut a_jour) = (Note::default(), false);
        let parts = fil.sceller("b0b-1", &deux).expect("scellée");
        assert_eq!(parts.len(), 2);
        for (n, (l, o)) in (1_u32..).zip(parts.into_iter().take(combien)) {
            let m = message(vec![
                ("t", Json::texte("geste")),
                ("n", Json::from(f64::from(n))),
                ("l", Json::texte(if abime { "b0b-2_0".into() } else { l })),
                ("o", Json::texte(o)),
            ]);
            fil.recevoir(&m, &mut note, &mut a_jour).expect("reçue");
        }
        let fini = message(vec![
            ("t", Json::texte("a_jour")),
            ("n", Json::from(combien as f64)),
        ]);
        fil.recevoir(&fini, &mut note, &mut a_jour).expect("à jour");
        let dites: Vec<Nouvelle> = std::iter::from_fn(|| lien.nouvelles.try_recv().ok()).collect();
        let rang = |f: fn(&Nouvelle) -> bool| dites.iter().position(f);
        let (en_route, la) = (
            rang(|d| matches!(d, Nouvelle::RienDEntier)),
            rang(|d| matches!(d, Nouvelle::AJour(_))),
        );
        assert_eq!(
            en_route.is_some(),
            dit,
            "{combien} morceaux, abîmé : {abime}"
        );
        assert!(la.is_some() && en_route.is_none_or(|e| Some(e) < la));
    }
}
