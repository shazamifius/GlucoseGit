//! Fiche 523 : quel mandataire, pour quelle adresse, et ce qu'il répond.

use super::*;
use crate::plateforme::sources::decouper;
use std::collections::HashMap;

fn a(url: &str) -> Adresse {
    decouper(url).expect("une adresse")
}

fn avec(vars: &[(&str, &str)], url: &str) -> Result<Option<Mandataire>, String> {
    let env: HashMap<&str, &str> = vars.iter().copied().collect();
    choisir(&a(url), |n| env.get(n).map(|v| v.to_string()))
}

/// Où il mène, en court : `hôte:port`, ou « direct ».
fn ou(vars: &[(&str, &str)], url: &str) -> String {
    match avec(vars, url) {
        Ok(Some(m)) => format!("{m:?}"),
        Ok(None) => "direct".into(),
        Err(e) => e,
    }
}

#[test]
fn mandataire_523_les_variables_dans_l_ordre_de_curl() {
    let https = "https://relais.fr/x";
    assert_eq!(ou(&[], https), "direct");
    assert_eq!(
        ou(&[("HTTPS_PROXY", "http://p.fr:3128")], https),
        "p.fr:3128"
    );
    let deux = [("HTTPS_PROXY", "grand:1"), ("https_proxy", "petit:2")];
    assert_eq!(ou(&deux, https), "petit:2", "les minuscules devant");
    assert_eq!(ou(&[("ALL_PROXY", "tout:3")], https), "tout:3");
    let vide = [("https_proxy", ""), ("ALL_PROXY", "tout:3")];
    assert_eq!(ou(&vide, https), "direct", "vide : aucun");
    let http = "http://relais.fr/x";
    assert_eq!(
        ou(&[("HTTP_PROXY", "p:1")], http),
        "direct",
        "en majuscules, jamais"
    );
    assert_eq!(ou(&[("http_proxy", "p:1")], http), "p:1");
    assert_eq!(ou(&[("HTTPS_PROXY", "p:1")], http), "direct");
}

#[test]
fn mandataire_523_no_proxy_nomme_ce_qui_sort_en_direct() {
    let essai = |liste: &str, url: &str| ou(&[("https_proxy", "p:1"), ("no_proxy", liste)], url);
    for (liste, url) in [
        ("*", "https://a.fr/"),
        ("a.fr", "https://a.fr/"),
        ("a.fr", "https://b.a.fr/"),
        (".a.fr", "https://b.a.fr/"),
        ("*.a.fr", "https://b.a.fr/"),
        ("x.fr, A.FR", "https://a.fr/"),
        ("x.fr a.fr", "https://a.fr/"),
        ("a.fr:8443", "https://a.fr:8443/"),
        ("10.0.0.0/8", "https://10.2.3.4/"),
        ("192.168.1.7", "https://192.168.1.7/"),
        ("0.0.0.0/0", "https://9.9.9.9/"),
    ] {
        assert_eq!(essai(liste, url), "direct", "« {liste} » pour {url}");
    }
    for (liste, url) in [
        ("", "https://a.fr/"),
        ("a.fr", "https://ba.fr/"),
        ("b.a.fr", "https://a.fr/"),
        ("a.fr:8443", "https://a.fr/"),
        ("10.0.0.0/8", "https://11.2.3.4/"),
        ("10.0.0.0/99", "https://10.2.3.4/"),
        ("10.0.0.0/8", "https://10.fr/"),
        (".", "https://a.fr/"),
    ] {
        assert_eq!(essai(liste, url), "p:1", "« {liste} » pour {url}");
    }
}

/// Un mandataire de l'entreprise ne sait pas joindre cette machine : elle se joint toujours en direct.
#[test]
fn mandataire_523_cette_machine_se_joint_en_direct() {
    for hote in ["localhost", "essai.localhost", "127.0.0.1", "127.8.8.8"] {
        assert_eq!(
            ou(&[("https_proxy", "p:1")], &format!("https://{hote}/")),
            "direct",
            "{hote}"
        );
    }
    assert!(est_ici("[::1]") && est_ici("::1"));
    assert_eq!(
        ou(&[("https_proxy", "p:1")], "https://localhost.fr/"),
        "p:1"
    );
}

#[test]
fn mandataire_523_son_adresse_se_lit_et_un_type_inconnu_ferme() {
    let lire = |v: &str| avec(&[("https_proxy", v)], "https://a.fr/");
    let m = lire("https://nom%40ici:p%3Aw%25d@P.fr/")
        .expect("lu")
        .expect("un");
    assert!(m.securise && m.hote == "p.fr" && m.port == 443);
    assert_eq!(m.identite, Some(("nom@ici".into(), "p:w%d".into())));
    assert_eq!(
        ou(&[("https_proxy", "p.fr")], "https://a.fr/"),
        "p.fr:1080",
        "le port de curl"
    );
    assert_eq!(
        ou(&[("https_proxy", "http://[fd00::1]:8080")], "https://a.fr/"),
        "fd00::1:8080"
    );
    let secret = "motdepasse";
    for mauvais in [
        "socks5://nom:motdepasse@p.fr:1",
        "http://nom:motdepasse@p.fr:port",
        "http://nom:motdepasse%@p.fr:1",
        "http://nom:motdepasse@",
        "http://nom:motdepasse@p\r\nX: y:1",
    ] {
        let refus = lire(mauvais).expect_err(mauvais);
        assert!(
            !refus.contains(secret),
            "le mot de passe est redit : {refus}"
        );
    }
    assert!(!format!("{:?}", lire("http://nom:motdepasse@p.fr:1")).contains(secret));
}

/// Un mandataire qui répond ceci : ce qu'il a reçu, et ce qu'on en conclut.
fn percer(m: &Mandataire, reponse: &[u8]) -> (String, Result<(), String>, Vec<u8>) {
    struct Faux<'a>(Vec<u8>, &'a [u8]);
    impl Read for Faux<'_> {
        fn read(&mut self, t: &mut [u8]) -> std::io::Result<usize> {
            self.1.read(t)
        }
    }
    impl Write for Faux<'_> {
        fn write(&mut self, o: &[u8]) -> std::io::Result<usize> {
            self.0.extend_from_slice(o);
            Ok(o.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut f = Faux(Vec::new(), reponse);
    let issue = m.percer(&mut f, ("relais.fr", 443));
    (
        String::from_utf8(f.0).expect("du texte"),
        issue,
        f.1.to_vec(),
    )
}

#[test]
fn mandataire_523_le_tunnel_se_demande_et_se_juge() {
    let nu = lire_une_adresse("p.fr:3128").expect("lu");
    let (dit, issue, reste) = percer(
        &nu,
        b"HTTP/1.1 200 Connection established\r\nVia: x\r\n\r\nTUNNEL",
    );
    assert_eq!(
        dit,
        "CONNECT relais.fr:443 HTTP/1.1\r\nHost: relais.fr:443\r\n\r\n"
    );
    assert_eq!(
        (issue, &reste[..]),
        (Ok(()), &b"TUNNEL"[..]),
        "le tunnel reste entier"
    );
    let nomme = lire_une_adresse("http://Aladdin:open%20sesame@p.fr:3128").expect("lu");
    let (dit, ..) = percer(&nomme, b"HTTP/1.1 200 OK\r\n\r\n");
    // L'exemple de la RFC 7617.
    assert!(
        dit.contains("\r\nProxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n"),
        "{dit}"
    );
    for (m, reponse, attendu) in [
        (
            &nu,
            "HTTP/1.1 407 X\r\nProxy-Authenticate: Basic realm=\"x\"\r\n\r\n",
            "un nom et un mot de passe",
        ),
        (
            &nu,
            "HTTP/1.1 407 X\r\nProxy-Authenticate: NTLM\r\n\r\n",
            "ne sait pas donner",
        ),
        (&nomme, "HTTP/1.1 407 X\r\n\r\n", "refuse ce nom"),
        (&nu, "HTTP/1.1 403 Non\r\n\r\n", "interdit"),
        (&nu, "HTTP/1.1 502 Non\r\n\r\n", "502"),
        (&nu, "SSH-2.0 200\r\n\r\n", "pas comme un mandataire"),
        (&nu, "HTTP/1.1 200", "raccroché"),
    ] {
        let refus = percer(m, reponse.as_bytes()).1.expect_err(reponse);
        assert!(refus.contains(attendu), "{refus}");
        assert!(!refus.contains("sesame"), "{refus}");
    }
    let sans_fin = vec![b'a'; REPONSE_MAX * 2];
    assert!(percer(&nu, &sans_fin)
        .1
        .expect_err("sans fin")
        .contains("sans fin"));
}

/// La bibliothèque des demandes web reçoit la même décision, et ne relit pas l'environnement.
#[test]
fn mandataire_523_les_demandes_web_suivent_la_meme_loi() {
    let m = lire_une_adresse("http://nom:m%40t@p.fr:3128").expect("lu");
    let p = crate::plateforme::telechargement::relayer(&m).expect("réglé");
    assert_eq!((p.host(), p.port()), ("p.fr", 3128));
    assert_eq!(p.username(), Some("nom"));
    assert!(p.password().is_some_and(|m| m == "m@t" || m == "m%40t"));
    assert!(!p.is_from_env());
}

/// **Derrière un mandataire, c'est lui qui résout** (🐞 285) : un nom inconnu ici lui est donné tel quel, et lui-même peut
/// être de la maison. Un nom que ce poste sait être de la maison ne lui est pas demandé.
#[test]
fn mandataire_285_il_resout_et_ne_se_juge_pas() {
    use crate::plateforme::piste::{tests::nommer, Etape, Piste};
    use crate::plateforme::politique::{demander, Sortie};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let ici = ecoute.local_addr().expect("son adresse").to_string();
    let m = lire_une_adresse(&ici).expect("lu");
    let passe = demander(Sortie::ImagesDuWeb).expect("rien n'est coupé");
    let lire = |url: &str| {
        let piste = Piste::d_un_inconnu();
        crate::plateforme::telechargement::telecharger_par(Some(&m), &a(url), 100, &piste, &passe)
    };

    nommer("http://nas-285.invalid", &[&["192.168.1.9:80"]]);
    assert!(lire("http://nas-285.invalid/i.gif").is_err());
    ecoute.set_nonblocking(true).expect("réglé");
    assert!(ecoute.accept().is_err(), "il n'a rien reçu");
    ecoute.set_nonblocking(false).expect("réglé");

    let lui = std::thread::spawn(move || {
        let (mut client, _) = ecoute.accept().expect("un client");
        ["", "Content-Length: 5\r\nConnection: close\r\n"].map(|entetes| {
            let (mut recu, mut un) = (Vec::new(), [0u8; 1]);
            while !recu.ends_with(b"\r\n\r\n") && client.read(&mut un).is_ok_and(|n| n == 1) {
                recu.push(un[0]);
            }
            let corps = if entetes.is_empty() { "" } else { "GIF89" };
            let reponse = format!("HTTP/1.1 200 OK\r\n{entetes}\r\n{corps}");
            client.write_all(reponse.as_bytes()).expect("répondu");
            String::from_utf8_lossy(&recu).into_owned()
        })
    });
    nommer("http://ailleurs-285.invalid", &[&[]]);
    let Ok(Etape::Octets(octets)) = lire("http://ailleurs-285.invalid/i.gif") else {
        panic!("le mandataire connaît ce nom");
    };
    assert_eq!(octets, b"GIF89");
    let [tunnel, demande] = lui.join().expect("le mandataire");
    let attendu = "CONNECT ailleurs-285.invalid:80 ";
    assert!(tunnel.starts_with(attendu), "{tunnel}");
    assert!(demande.starts_with("GET /i.gif "), "{demande}");
}
