//! Le client D-Bus (decisions/23) : un message écrit octet par octet d'après la spécification,
//! chaque valeur aller-retour, un faux bus sur une paire de prises, des messages hostiles — et le
//! vrai bus de cette machine, avec son portail (`dbus_vrai_bus`, qui se dit sautée ailleurs).

use super::valeur::{Ecrivain, Lecteur, Valeur};
use super::{lire, longueur, Appel, Bus, Recu};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

/// **Le message écrit à la main** : chemin `/`, membre `M`, rien d'autre. Chaque champ d'en-tête
/// est une structure (alignée sur 8), chaque chaîne sa longueur (alignée sur 4), son texte et son
/// zéro ; l'en-tête se complète jusqu'à un multiple de 8.
#[test]
fn dbus_un_appel_s_ecrit_comme_la_specification() {
    let appel = Appel {
        destination: None,
        chemin: "/",
        interface: None,
        membre: "M",
        arguments: &[],
    };
    #[rustfmt::skip]
    let attendu: [u8; 48] = [
        b'l', 1, 0, 1, 0, 0, 0, 0, 7, 0, 0, 0, 26, 0, 0, 0,
        1, 1, b'o', 0, 1, 0, 0, 0, b'/', 0, 0, 0, 0, 0, 0, 0,
        3, 1, b's', 0, 1, 0, 0, 0, b'M', 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(appel.octets(7), attendu);
}

fn aller_retour(v: &Valeur) -> Valeur {
    let mut e = Ecrivain::default();
    e.valeur(v);
    let mut l = Lecteur {
        octets: &e.octets,
        pos: 0,
        gros: false,
    };
    let mut lu = l.valeurs(&v.signature()).expect("relu");
    assert_eq!(l.pos, e.octets.len(), "{v:?}");
    lu.remove(0)
}

/// **Chaque valeur se relit telle qu'écrite**, alignements compris.
#[test]
fn dbus_chaque_valeur_fait_l_aller_retour() {
    let entree =
        |c: &str, v: Valeur| Valeur::Entree(Box::new(Valeur::Texte(c.into())), Box::new(v));
    let options = Valeur::Tableau(
        "{sv}".into(),
        vec![
            entree(
                "multiple",
                Valeur::Variante(Box::new(Valeur::Booleen(true))),
            ),
            entree("n", Valeur::Variante(Box::new(Valeur::U64(u64::MAX)))),
        ],
    );
    let toutes = Valeur::Struct(vec![
        Valeur::Octet(9),
        Valeur::I16(-2),
        Valeur::U16(3),
        Valeur::I32(-4),
        Valeur::U32(5),
        Valeur::I64(-6),
        Valeur::Double(0.5),
        Valeur::Texte("été".into()),
        Valeur::Chemin("/a/b".into()),
        Valeur::Signature("a{sv}".into()),
        Valeur::Tableau("s".into(), vec![]),
        Valeur::Tableau("(ut)".into(), vec![]),
        options,
        Valeur::Variante(Box::new(Valeur::Variante(Box::new(Valeur::U32(1))))),
    ]);
    assert_eq!(aller_retour(&toutes), toutes);
}

/// Un message reçu, écrit comme le bus l'écrirait : `sorte`, réponse à `serie`, une erreur.
pub(super) fn reponse(sorte: u8, serie: u32, erreur: Option<&str>, corps: &[Valeur]) -> Vec<u8> {
    let mut b = Ecrivain::default();
    corps.iter().for_each(|v| b.valeur(v));
    let champ = |code: u8, v: Valeur| {
        Valeur::Struct(vec![Valeur::Octet(code), Valeur::Variante(Box::new(v))])
    };
    let mut champs = vec![champ(5, Valeur::U32(serie))];
    if let Some(e) = erreur {
        champs.push(champ(4, Valeur::Texte(e.into())));
    }
    if !corps.is_empty() {
        champs.push(champ(8, Valeur::Signature(super::signature_de(corps))));
    }
    let mut m = Ecrivain::default();
    m.octets.extend_from_slice(&[b'l', sorte, 1, 1]);
    m.octets
        .extend_from_slice(&(b.octets.len() as u32).to_le_bytes());
    m.octets.extend_from_slice(&1000u32.to_le_bytes());
    m.valeur(&Valeur::Tableau("(yv)".into(), champs));
    m.aligner(8);
    m.octets.extend_from_slice(&b.octets);
    m.octets
}

/// Le message suivant que le client écrit, lu par le faux bus : son membre et son numéro.
pub(super) fn appel_recu(flux: &mut UnixStream) -> (String, u32) {
    let (membre, serie, _) = message_recu(flux);
    (membre, serie)
}

/// Le message suivant que le client écrit : son membre, son numéro, et lui entier.
pub(super) fn message_recu(flux: &mut UnixStream) -> (String, u32, Recu) {
    let mut debut = [0u8; 16];
    flux.read_exact(&mut debut).expect("un en-tête");
    let mut m = debut.to_vec();
    m.resize(longueur(&debut).expect("sa longueur"), 0);
    flux.read_exact(&mut m[16..]).expect("le message");
    let recu = lire(&m).expect("un message lisible");
    let membre = recu.membre.clone().expect("un membre");
    (membre, recu.serie, recu)
}

/// **Un faux bus** : l'authentification, `Hello`, puis un portail d'avant `ReadOne` qui ne
/// connaît que `Read` et enveloppe sa valeur deux fois — un signal passe entre-temps.
#[test]
fn dbus_un_reglage_se_lit_par_read_sur_un_vieux_portail() {
    let (client, mut bus) = UnixStream::pair().expect("une paire");
    // Le faux bus ne se fige jamais : un client qui se tait le fait échouer.
    bus.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .expect("une attente");
    let faux = std::thread::spawn(move || {
        let mut salut = [0u8; 64];
        let n = bus.read(&mut salut).expect("le salut");
        assert!(
            salut[..n].starts_with(b"\0AUTH EXTERNAL "),
            "{:?}",
            &salut[..n]
        );
        bus.write_all(b"OK 0123456789abcdef0123456789abcdef\r\n")
            .expect("OK");
        let mut begin = [0u8; 7];
        bus.read_exact(&mut begin).expect("BEGIN");
        assert_eq!(&begin, b"BEGIN\r\n");
        let (membre, serie) = appel_recu(&mut bus);
        assert_eq!(membre, "Hello");
        bus.write_all(&reponse(2, serie, None, &[Valeur::Texte(":1.42".into())]))
            .expect("Hello");
        let (membre, serie) = appel_recu(&mut bus);
        assert_eq!(membre, "ReadOne");
        let inconnue = "org.freedesktop.DBus.Error.UnknownMethod";
        bus.write_all(&reponse(4, 0, None, &[])).expect("un signal");
        bus.write_all(&reponse(
            3,
            serie,
            Some(inconnue),
            &[Valeur::Texte("non".into())],
        ))
        .expect("erreur");
        let (membre, serie) = appel_recu(&mut bus);
        assert_eq!(membre, "Read");
        let double = Valeur::Variante(Box::new(Valeur::Variante(Box::new(Valeur::U32(1)))));
        bus.write_all(&reponse(2, serie, None, &[double]))
            .expect("Read");
    });
    let mut b = Bus::sur(client).expect("connecté");
    let v = b.reglage("org.freedesktop.appearance", "reduced-motion");
    drop(b);
    faux.join().expect("le faux bus");
    assert_eq!(v, Ok(Valeur::U32(1)));
}

/// **Une erreur du portail se dit** avec son nom, et rien ne se relance.
#[test]
fn dbus_une_erreur_du_portail_se_dit() {
    let (client, mut bus) = UnixStream::pair().expect("une paire");
    // Le faux bus ne se fige jamais : un client qui se tait le fait échouer.
    bus.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .expect("une attente");
    let faux = std::thread::spawn(move || {
        let mut tampon = [0u8; 64];
        let _ = bus.read(&mut tampon);
        bus.write_all(b"OK 00\r\n").expect("OK");
        let _ = bus.read_exact(&mut [0u8; 7]);
        let (_, serie) = appel_recu(&mut bus);
        bus.write_all(&reponse(2, serie, None, &[Valeur::Texte(":1.7".into())]))
            .expect("Hello");
        let (_, serie) = appel_recu(&mut bus);
        let introuvable = "org.freedesktop.portal.Error.NotFound";
        bus.write_all(&reponse(
            3,
            serie,
            Some(introuvable),
            &[Valeur::Texte("pas là".into())],
        ))
        .expect("erreur");
    });
    let mut b = Bus::sur(client).expect("connecté");
    let e = b.reglage("x", "y").expect_err("refusé");
    drop(b);
    faux.join().expect("le faux bus");
    assert_eq!(e, "org.freedesktop.portal.Error.NotFound : pas là");
}

/// **Un bus qui se tait** fait échouer, il ne fige rien.
#[test]
fn dbus_un_bus_muet_fait_echouer() {
    let (client, _bus) = UnixStream::pair().expect("une paire");
    let debut = std::time::Instant::now();
    assert!(Bus::sur(client).is_err());
    assert!(debut.elapsed() < std::time::Duration::from_secs(5));
}

/// **Des octets hostiles** : chaque longueur se vérifie avant d'être crue.
#[test]
fn dbus_un_message_hostile_est_refuse() {
    let bon = reponse(2, 1, None, &[Valeur::Texte("a".into())]);
    assert!(lire(&bon).is_ok());
    // Un corps annoncé de 4 Gio : refusé dès l'en-tête.
    let mut enorme = [0u8; 16];
    enorme[..4].copy_from_slice(&[b'l', 2, 0, 1]);
    enorme[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(longueur(&enorme).is_err());
    // Chaque message tronqué, et chaque octet changé en 0xff : jamais de panique.
    for n in 0..bon.len() {
        let _ = lire(&bon[..n]);
        let mut abime = bon.clone();
        abime[n] = 0xff;
        let _ = lire(&abime);
    }
    // Un tableau qui dit plus que son message.
    let mut l = Lecteur {
        octets: &[0xff, 0xff, 0, 0],
        pos: 0,
        gros: false,
    };
    assert!(l.valeurs("ay").is_err());
    // Des variantes imbriquées sans fin.
    let mut v = Valeur::U32(0);
    for _ in 0..100 {
        v = Valeur::Variante(Box::new(v));
    }
    let mut e = Ecrivain::default();
    e.valeur(&v);
    let mut l = Lecteur {
        octets: &e.octets,
        pos: 0,
        gros: false,
    };
    assert!(l.valeurs("v").is_err());
}

/// **Un bureau est-il là** : son bus de session, et son portail ? La porte de SAUTÉE-1 pour ce qui le demande.
/// Une prise qui ne répond pas, un bus sans portail, il manque ; un bus qui répond et que Glucose ne sait pas
/// saluer est une faute, jamais une absence. `GLUCOSE_EXIGER_LE_BUREAU` le promet (`outils/suite.sh`).
pub(crate) fn bureau_present() -> bool {
    let promis = std::env::var_os("GLUCOSE_EXIGER_LE_BUREAU").is_some();
    if super::adresse_de_session().map_or(true, |a| super::connecter(&a).is_err()) {
        crate::sautee::sautee("un bus de session", promis);
        return false;
    }
    let mut bus = Bus::session().expect("le bus répond : il se salue");
    let mut noms = |membre| {
        let dits = bus.appeler(&Appel {
            destination: Some("org.freedesktop.DBus"),
            chemin: "/org/freedesktop/DBus",
            interface: Some("org.freedesktop.DBus"),
            membre,
            arguments: &[],
        });
        format!("{:?}", dits.expect("le bus dit ses noms"))
    };
    // En marche, ou prêt à l'être au premier appel.
    let la = ["ListNames", "ListActivatableNames"]
        .into_iter()
        .any(|m| noms(m).contains("\"org.freedesktop.portal.Desktop\""));
    if !la {
        crate::sautee::sautee("le portail d'un bureau", promis);
    }
    la
}

/// **Le vrai bus de cette machine** : `Hello`, puis le réglage « moins de mouvement » du vrai portail.
#[test]
fn dbus_vrai_bus() {
    if !bureau_present() {
        return;
    }
    let mut b = Bus::session().expect("le bus de session");
    let portail = b.reglage("org.freedesktop.appearance", "reduced-motion");
    let gnome = b.reglage("org.gnome.desktop.interface", "enable-animations");
    println!("[dbus] reduced-motion : {portail:?} ; enable-animations : {gnome:?}");
    assert!(portail.is_ok() || gnome.is_ok());
}

/// **Trouvé par le fuzz** (`fuzz/cibles/dbus.rs`, sous ASan, 16/12) : un champ d'en-tête de
/// signature `aa()` — un tableau de structures vides, qui ne prennent aucun octet — faisait
/// tourner la lecture sans fin, la mémoire jusqu'à 6 Gio. La spécification interdit la structure
/// vide : elle est refusée. L'entrée exacte du fuzz, puis la plus courte.
#[test]
fn dbus_un_tableau_de_structures_vides_est_refuse() {
    #[rustfmt::skip]
    let fuzz: [u8; 81] = [0x6c, 0xeb, 0x0b, 0x01, 0x01, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x3f, 0x00, 0x00, 0x00, 0x05, 0x01, 0x75, 0x00, 0x01, 0x00, 0x00, 0x00, 0x60, 0x05, 0x61, 0x61, 0x28, 0x29, 0x7d, 0x00, 0x20, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x07, 0x01, 0x73, 0x00, 0x00, 0x00, 0x00, 0x01, 0x73, 0x00, 0xec, 0x00, 0x00, 0x00, 0xc1, 0xce, 0x2e, 0x31, 0x39, 0x34, 0x00, 0x00, 0x08, 0x01, 0x67, 0x00, 0x06, 0x00, 0x3a, 0x2e, 0x38, 0x33, 0x06, 0x00, 0x3a, 0x2e, 0x38, 0x31, 0x00, 0x39, 0x00];
    assert!(lire(&fuzz).is_err());
    let mut l = Lecteur {
        octets: &[4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        pos: 0,
        gros: false,
    };
    let e = l.valeurs("a()").expect_err("refusé");
    assert_eq!(e, "une structure vide");
}
