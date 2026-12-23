use super::super::{politique::Sortie, reconnaitre, sources::decouper, telecharger_sur};
use super::{est_de_la_maison, Pas, Piste};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Les ports des serveurs d'épreuve qui jouent un site du dehors : aucune épreuve ne sort sur le réseau.
static DEHORS: Mutex<Vec<u16>> = Mutex::new(Vec::new());

pub(in super::super) fn joue_le_dehors(port: u16) -> bool {
    DEHORS.lock().expect("les ports").contains(&port)
}

/// Le serveur à cette adresse joue un site du dehors.
pub(in super::super) fn mettre_dehors(url: &str) {
    let port = decouper(url).expect("une adresse").port;
    DEHORS.lock().expect("les ports").push(port);
}

/// Un serveur de cette machine : son adresse, et combien de fois on lui a demandé.
fn serveur(reponse: String) -> (String, Arc<AtomicUsize>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let adresse = format!("http://{}", ecoute.local_addr().unwrap());
    let demandes = Arc::new(AtomicUsize::new(0));
    let compte = demandes.clone();
    std::thread::spawn(move || {
        for mut client in ecoute.incoming().flatten() {
            let _ = client.read(&mut [0; 4096]);
            compte.fetch_add(1, Ordering::SeqCst);
            let _ = client.write_all(reponse.as_bytes());
        }
    });
    (adresse, demandes)
}

fn image() -> String {
    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nGIF89".into()
}

fn renvoi(vers: &str) -> String {
    format!(
        "HTTP/1.1 302 Found\r\nLocation: {vers}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

#[test]
fn piste_220_la_maison_se_reconnait_sous_toutes_ses_ecritures() {
    for ip in [
        "127.0.0.1",
        "0.0.0.0",
        "10.1.2.3",
        "172.31.0.1",
        "192.168.1.1",
        "169.254.1.1",
        "100.64.0.1",
        "100.127.0.1",
        "::1",
        "::",
        "fd00::1",
        "fe80::1",
        "::ffff:192.168.1.1",
        "64:ff9b::192.168.1.1",
    ] {
        assert!(est_de_la_maison(ip.parse().unwrap()), "{ip}");
    }
    for ip in [
        "1.1.1.1",
        "172.32.0.1",
        "100.128.0.1",
        "100.63.0.1",
        "192.169.1.1",
        "2606:4700::1111",
        "::ffff:1.1.1.1",
        "64:ff9b::1.1.1.1",
    ] {
        assert!(!est_de_la_maison(ip.parse().unwrap()), "{ip}");
    }
}

/// La maison d'abord, puis le dehors : permis. Le dehors d'abord : plus jamais la maison, même mêlée à du public.
#[test]
fn piste_220_une_fois_dehors_on_ne_rentre_plus() {
    let (nas, web) = ("192.168.1.9".parse().unwrap(), "1.1.1.1".parse().unwrap());
    let piste = Piste::neuve();
    assert!(piste.admet(&[nas]) && piste.admet(&[nas]));
    let avant = piste.fourche();
    assert!(piste.admet(&[web]) && piste.admet(&[web]));
    assert!(!piste.admet(&[nas]));
    assert!(!piste.admet(&[web, nas]));
    assert!(!piste.clone().admet(&[nas]), "un clone est la même piste");
    assert!(!piste.fourche().admet(&[nas]), "une fourche part d'ici");
    assert!(avant.admet(&[nas]), "et n'est pas touchée ensuite");
}

/// **L'image glissée depuis un site de la maison arrive**, redirection comprise, relative ou entière.
#[test]
fn piste_220_un_site_de_la_maison_rend_son_image() {
    let (nas, _) = serveur(image());
    let (porte, _) = serveur(renvoi(&format!("{nas}/i.gif")));
    let octets = telecharger_sur(Sortie::ImagesDuWeb, &porte, 100, &Piste::neuve())
        .expect("la maison y mène");
    assert_eq!(octets, b"GIF89");
}

/// **Une redirection du dehors vers la maison ne part pas** : l'appareil visé ne reçoit rien.
#[test]
fn piste_220_une_redirection_du_dehors_n_atteint_pas_la_maison() {
    let (box_, demandes) = serveur(image());
    let (site, vus) = serveur(renvoi(&box_));
    mettre_dehors(&site);
    let refus = telecharger_sur(Sortie::ImagesDuWeb, &site, 100, &Piste::neuve())
        .expect_err("rien à la maison");
    assert!(String::from(refus).contains("chez toi"));
    assert_eq!(vus.load(Ordering::SeqCst), 1);
    assert_eq!(demandes.load(Ordering::SeqCst), 0);
}

/// **L'adresse d'un inconnu ne va que là où elle dit** : jamais à la maison, et une redirection, même du dehors vers le
/// dehors, ne se suit pas. Ce qui répond tout de suite se lit.
#[test]
fn piste_l_adresse_d_un_inconnu_ne_va_que_la_ou_elle_dit() {
    let lire = |url: &str| telecharger_sur(Sortie::ImagesDuWeb, url, 100, &Piste::d_un_inconnu());
    let (nas, a_la_maison) = serveur(image());
    assert!(lire(&nas).is_err());
    assert_eq!(a_la_maison.load(Ordering::SeqCst), 0);

    let (suivant, demandes) = serveur(image());
    let (site, vus) = serveur(renvoi(&suivant));
    mettre_dehors(&suivant);
    mettre_dehors(&site);
    assert!(lire(&site).is_err());
    assert_eq!(vus.load(Ordering::SeqCst), 1);
    assert_eq!(demandes.load(Ordering::SeqCst), 0);
    assert_eq!(lire(&suivant).expect("il répond lui-même"), b"GIF89");
}

/// Un serveur qui se renvoie à lui-même ne retient pas Glucose.
#[test]
fn piste_220_une_ronde_de_redirections_finit() {
    let (site, demandes) = serveur(renvoi("/encore"));
    assert!(telecharger_sur(Sortie::ImagesDuWeb, &site, 100, &Piste::neuve()).is_err());
    assert_eq!(demandes.load(Ordering::SeqCst), 11);
}

/// **Une adresse courte se suit pas à pas, et le bout ne se demande pas** : ni ce qu'on cherchait, ni un serveur inconnu.
#[test]
fn piste_les_renvois_se_jugent_avant_d_etre_suivis() {
    let (bout, au_bout) = serveur(image());
    let (milieu, au_milieu) = serveur(renvoi(&format!("{bout}/tableau")));
    let (court, au_depart) = serveur(renvoi(&format!("{milieu}/encore")));
    let port = |url: &str| decouper(url).unwrap().port;
    let connus = [port(&court), port(&milieu)];
    let suivre = |arrive: bool| {
        reconnaitre(Sortie::ImagesDuWeb, &court, &Piste::neuve(), |a| match a {
            a if connus.contains(&a.port) => Pas::Demander,
            a if arrive => Pas::Arrive(a.chemin.clone()),
            _ => Pas::Assez,
        })
    };
    assert_eq!(suivre(true).as_deref(), Some("/tableau"));
    assert_eq!(suivre(false), None);
    let demandes = [&au_depart, &au_milieu, &au_bout].map(|n| n.load(Ordering::SeqCst));
    assert_eq!(demandes, [2, 2, 0]);
}

/// **Un renvoi qui tourne en rond s'arrête**, et un site du dehors ne mène pas à la maison.
#[test]
fn piste_les_renvois_sont_bornes_et_ne_rentrent_pas() {
    let (rond, tours) = serveur(renvoi("/encore"));
    let sans_fin = |_: &_| Pas::<()>::Demander;
    let piste = Piste::neuve();
    assert_eq!(
        reconnaitre(Sortie::ImagesDuWeb, &rond, &piste, sans_fin),
        None
    );
    assert_eq!(tours.load(Ordering::SeqCst), super::REDIRECTIONS + 1);
    let (maison, visites) = serveur(image());
    let (dehors, _) = serveur(renvoi(&maison));
    mettre_dehors(&dehors);
    let piste = Piste::neuve();
    assert_eq!(
        reconnaitre(Sortie::ImagesDuWeb, &dehors, &piste, sans_fin),
        None
    );
    assert_eq!(visites.load(Ordering::SeqCst), 0, "elle n'est pas demandée");
}
