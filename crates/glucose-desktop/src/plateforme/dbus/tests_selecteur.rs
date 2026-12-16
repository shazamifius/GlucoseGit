//! Le sélecteur du portail (decisions/23, étape 2) : un faux portail sur une paire de prises joue
//! la demande, une personne qui prend son temps, des signaux qui ne nous regardent pas, puis la
//! réponse — et le portail qui meurt pendant le choix.

use super::selecteur::{chemin_de_l_uri, choisir, motif_sans_casse, Demande};
use super::tests::{message_recu, reponse};
use super::valeur::{Ecrivain, Valeur};
use super::{Bus, Recu};
use crate::dialogue::Mode;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

const PORTAIL: &str = "org.freedesktop.portal.Desktop";

/// Un signal, écrit comme le bus l'écrirait.
fn signal(chemin: &str, interface: &str, membre: &str, corps: &[Valeur]) -> Vec<u8> {
    let mut b = Ecrivain::default();
    corps.iter().for_each(|v| b.valeur(v));
    let champ = |code: u8, v: Valeur| {
        Valeur::Struct(vec![Valeur::Octet(code), Valeur::Variante(Box::new(v))])
    };
    let champs = vec![
        champ(1, Valeur::Chemin(chemin.into())),
        champ(2, Valeur::Texte(interface.into())),
        champ(3, Valeur::Texte(membre.into())),
        champ(8, Valeur::Signature(super::signature_de(corps))),
    ];
    let mut m = Ecrivain::default();
    m.octets.extend_from_slice(&[b'l', 4, 1, 1]);
    m.octets
        .extend_from_slice(&(b.octets.len() as u32).to_le_bytes());
    m.octets.extend_from_slice(&2000u32.to_le_bytes());
    m.valeur(&Valeur::Tableau("(yv)".into(), champs));
    m.aligner(8);
    m.octets.extend_from_slice(&b.octets);
    m.octets
}

/// La réponse d'une demande : son code, et les adresses choisies.
fn response(demande: &str, code: u32, uris: &[&str]) -> Vec<u8> {
    let uris = uris.iter().map(|u| Valeur::Texte((*u).into())).collect();
    let entree = Valeur::Entree(
        Box::new(Valeur::Texte("uris".into())),
        Box::new(Valeur::Variante(Box::new(Valeur::Tableau(
            "s".into(),
            uris,
        )))),
    );
    let corps = [
        Valeur::U32(code),
        Valeur::Tableau("{sv}".into(), vec![entree]),
    ];
    signal(
        demande,
        "org.freedesktop.portal.Request",
        "Response",
        &corps,
    )
}

/// Un nom qui change de propriétaire.
fn proprietaire(nom: &str, nouveau: &str) -> Vec<u8> {
    let corps = [nom, ":1.5", nouveau].map(|t| Valeur::Texte(t.into()));
    signal(
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameOwnerChanged",
        &corps,
    )
}

/// **Le faux bus** : l'authentification et `Hello` (notre nom : `:1.42`), puis `jouer`.
fn faux_bus(
    jouer: impl FnOnce(&mut UnixStream) + Send + 'static,
) -> (Bus, std::thread::JoinHandle<()>) {
    let (client, mut bus) = UnixStream::pair().expect("une paire");
    bus.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("une attente");
    let faux = std::thread::spawn(move || {
        let _ = bus.read(&mut [0u8; 64]);
        bus.write_all(b"OK 00\r\n").expect("OK");
        let _ = bus.read_exact(&mut [0u8; 7]);
        let (_, serie, _) = message_recu(&mut bus);
        bus.write_all(&reponse(2, serie, None, &[Valeur::Texte(":1.42".into())]))
            .expect("Hello");
        jouer(&mut bus);
    });
    (Bus::sur(client).expect("connecté"), faux)
}

/// Le message suivant doit être `membre` : on y répond par `corps`, et on le rend.
fn attendre(bus: &mut UnixStream, membre: &str, corps: &[Valeur]) -> Recu {
    let (m, serie, recu) = message_recu(bus);
    assert_eq!(m, membre);
    bus.write_all(&reponse(2, serie, None, corps))
        .expect("réponse");
    recu
}

/// La règle d'un `AddMatch`.
fn regle(recu: &Recu) -> &str {
    match recu.corps.first() {
        Some(Valeur::Texte(r)) => r,
        autre => panic!("une règle attendue : {autre:?}"),
    }
}

/// Une option de l'appel au portail, déballée.
fn option<'a>(appel: &'a Recu, cle: &str) -> Option<&'a Valeur> {
    let Some(Valeur::Tableau(_, options)) = appel.corps.get(2) else {
        panic!("des options a{{sv}}");
    };
    options.iter().find_map(|e| match e {
        Valeur::Entree(c, v) if **c == Valeur::Texte(cle.into()) => Some(v.deballee()),
        _ => None,
    })
}

/// **Une personne qui prend son temps, sur un portail d'avant 0.9** : on s'abonne à la réponse
/// avant d'appeler, puis au chemin que ce vieux portail rend ; on attend au-delà des 2 s d'un
/// appel ; les signaux d'une autre demande et d'un autre nom passent sans rien finir.
#[test]
fn dbus_le_selecteur_attend_la_personne() {
    let (mut client, faux) = faux_bus(|bus| {
        let r = attendre(bus, "AddMatch", &[]);
        assert!(
            regle(&r).contains("path='/org/freedesktop/portal/desktop/request/1_42/glucose"),
            "{}",
            regle(&r)
        );
        let r = attendre(bus, "AddMatch", &[]);
        assert!(regle(&r).contains(&format!("arg0='{PORTAIL}'")));
        let appel = attendre(bus, "OpenFile", &[Valeur::Chemin("/vieux/1".into())]);
        assert_eq!(appel.corps[0], Valeur::Texte("x11:2a".into()));
        assert_eq!(option(&appel, "multiple"), Some(&Valeur::Booleen(true)));
        assert_eq!(option(&appel, "modal"), Some(&Valeur::Booleen(true)));
        let filtres = format!("{:?}", option(&appel, "filters"));
        assert!(filtres.contains("\"*.[jJ][pP][gG]\""), "{filtres}");
        assert_eq!(filtres.matches("[jJ]").count(), 1, "{filtres}");
        let r = attendre(bus, "AddMatch", &[]);
        assert!(regle(&r).contains("path='/vieux/1'"));
        std::thread::sleep(Duration::from_millis(2300));
        bus.write_all(&response("/vieux/2", 0, &["file:///faux"]))
            .expect("une autre demande");
        bus.write_all(&proprietaire("org.autre", ""))
            .expect("un autre nom");
        let uris = [
            "file:///tmp/a%20b.jpg",
            "https://exemple.org/c.jpg",
            "file://localhost/home/%C3%A9t%C3%A9.png",
        ];
        bus.write_all(&response("/vieux/1", 0, &uris))
            .expect("la réponse");
    });
    let filtres = [(
        "Images".to_string(),
        vec!["jpg".into(), "JPG".into(), "png".into()],
    )];
    let demande = Demande {
        mode: Mode::Plusieurs,
        filtres: &filtres,
        nom: None,
        parent: "x11:2a",
    };
    let choisi = choisir(&mut client, &demande);
    drop(client);
    faux.join().expect("le faux portail");
    let attendu = ["/tmp/a b.jpg", "/home/été.png"].map(PathBuf::from);
    assert_eq!(choisi, Ok(Some(attendu.to_vec())));
}

/// **Enregistrer, puis renoncer** : `SaveFile` et le nom proposé ; un portail récent rend le
/// chemin attendu, aucun abonnement de plus ; la fenêtre fermée (code 2) dit qu'on a renoncé.
#[test]
fn dbus_le_selecteur_enregistre_puis_renonce() {
    let (mut client, faux) = faux_bus(|bus| {
        let r = attendre(bus, "AddMatch", &[]);
        let chemin = regle(&r).split("path='").nth(1).expect("un chemin");
        let chemin = chemin.trim_end_matches('\'').to_string();
        attendre(bus, "AddMatch", &[]);
        let (m, serie, appel) = message_recu(bus);
        assert_eq!(m, "SaveFile");
        assert_eq!(
            option(&appel, "current_name"),
            Some(&Valeur::Texte("carte.glucose".into()))
        );
        assert_eq!(option(&appel, "multiple"), None);
        let jeton = option(&appel, "handle_token").expect("un jeton");
        assert!(matches!(jeton, Valeur::Texte(j) if chemin.ends_with(&format!("/{j}"))));
        bus.write_all(&reponse(2, serie, None, &[Valeur::Chemin(chemin.clone())]))
            .expect("la demande");
        // 2 : la fenêtre fermée, sous GTK (essai du 17/12) — un renoncement, pas un échec.
        bus.write_all(&response(&chemin, 2, &[])).expect("renoncé");
    });
    let demande = Demande {
        mode: Mode::Enregistrer,
        filtres: &[],
        nom: Some("carte.glucose"),
        parent: "",
    };
    let choisi = choisir(&mut client, &demande);
    drop(client);
    faux.join().expect("le faux portail");
    assert_eq!(choisi, Ok(None));
}

/// **Le portail meurt pendant le choix** : on ne l'attend pas pour toujours.
#[test]
fn dbus_le_selecteur_echoue_si_le_portail_meurt() {
    let (mut client, faux) = faux_bus(|bus| {
        attendre(bus, "AddMatch", &[]);
        attendre(bus, "AddMatch", &[]);
        attendre(bus, "OpenFile", &[Valeur::Chemin("/vieux/1".into())]);
        attendre(bus, "AddMatch", &[]);
        bus.write_all(&proprietaire(PORTAIL, "")).expect("mort");
    });
    let demande = Demande {
        mode: Mode::Dossier,
        filtres: &[],
        nom: None,
        parent: "",
    };
    let choisi = choisir(&mut client, &demande);
    drop(client);
    faux.join().expect("le faux portail");
    assert_eq!(
        choisi,
        Err("le portail s'est arrêté pendant le choix".into())
    );
}

/// **Une adresse devient un chemin** ; un motif couvre toutes les casses.
#[test]
fn dbus_une_adresse_devient_un_chemin() {
    let c = |u| chemin_de_l_uri(u);
    assert_eq!(c("file:///a/b%2Fc"), Some(PathBuf::from("/a/b/c")));
    assert_eq!(c("file://localhost/x"), Some(PathBuf::from("/x")));
    assert_eq!(c("file://autre/x"), None);
    assert_eq!(c("smb://serveur/x"), None);
    // Un nom qui n'est pas de l'UTF-8 reste tel quel.
    use std::os::unix::ffi::OsStrExt;
    let latin = c("file:///%E9t%E9").expect("un chemin");
    assert_eq!(latin.as_os_str().as_bytes(), b"/\xe9t\xe9");
    assert_eq!(motif_sans_casse("mp4"), "*.[mM][pP]4");
    assert_eq!(motif_sans_casse("JPEG"), "*.[jJ][pP][eE][gG]");
}

/// **Le vrai portail de cette machine** : un sélecteur s'ouvre à l'écran ; on y tape un chemin
/// (`SELECTEUR_ATTENDU`), ou on renonce. `SELECTEUR_ATTENDU=<chemin> cargo test -p
/// glucose-desktop --lib dbus_vrai_selecteur -- --ignored --nocapture`.
#[test]
#[ignore = "le portail de cette machine, une fenêtre à l'écran"]
fn dbus_vrai_selecteur() {
    let mut bus = Bus::session().expect("le bus de session");
    let filtres = [("Images".to_string(), vec!["jpg".into(), "png".into()])];
    let demande = Demande {
        mode: Mode::Un,
        filtres: &filtres,
        nom: None,
        parent: "",
    };
    let choisi = choisir(&mut bus, &demande);
    println!("[dbus] choisi : {choisi:?}");
    let attendu = std::env::var_os("SELECTEUR_ATTENDU").map(|c| vec![PathBuf::from(c)]);
    assert_eq!(choisi, Ok(attendu));
}
