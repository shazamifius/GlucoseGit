//! L'image livrée et la plus grande que le site garde, par un vrai serveur de cette machine (fiche 462).

use super::super::chercher_la_page;
use super::*;
use crate::plateforme::piste::tests::mettre_dehors;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

/// Un site : ce que rend chaque chemin (`404` sinon), et les chemins demandés. `{ici}` dans une page est son adresse.
fn site(pages: &[(&str, Vec<u8>)]) -> (String, Arc<Mutex<Vec<String>>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let ici = format!("http://{}", ecoute.local_addr().expect("un port"));
    let demandes = Arc::new(Mutex::new(Vec::new()));
    let pages: HashMap<String, Vec<u8>> = pages
        .iter()
        .map(|(chemin, corps)| {
            let corps = match std::str::from_utf8(corps) {
                Ok(page) => page.replace("{ici}", &ici).into_bytes(),
                Err(_) => corps.clone(),
            };
            (chemin.to_string(), corps)
        })
        .collect();
    let notes = Arc::clone(&demandes);
    std::thread::spawn(move || {
        for mut flux in ecoute.incoming().flatten() {
            let mut lignes = BufReader::new(&flux).lines().map_while(Result::ok);
            let demande = lignes.next().unwrap_or_default();
            lignes.take_while(|l| !l.is_empty()).for_each(drop);
            let chemin = demande.split(' ').nth(1).unwrap_or_default().to_string();
            let (statut, corps) = match pages.get(&chemin) {
                Some(corps) => ("200 OK", corps.as_slice()),
                None => ("404 Not Found", &b""[..]),
            };
            notes.lock().expect("les demandes").push(chemin);
            let tete = format!(
                "HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corps.len()
            );
            let _ = flux
                .write_all(tete.as_bytes())
                .and_then(|()| flux.write_all(corps));
        }
    });
    (ici, demandes)
}

fn png(cote: u32) -> Vec<u8> {
    let image = tiny_skia::Pixmap::new(cote, cote).expect("une image");
    image.encode_png().expect("un png")
}

fn page_vers(image: &str) -> Vec<u8> {
    format!(r#"<meta property="og:image" content="{{ici}}{image}">"#).into_bytes()
}

fn trouver(file: Vec<Candidat>) -> Option<Vec<u8>> {
    match chercher_parmi(file.into(), &Piste::neuve(), None) {
        Ok(Arrivee::Nouvelle(r) | Arrivee::Meilleure(r)) => Some(r.octets),
        _ => None,
    }
}

/// L'adresse d'un fichier de Wikimedia finit en `.jpg` et rend une page : son image se trouve quand même ; et une
/// adresse sans extension qui rend une image est cette image.
#[test]
fn glisser_462_l_adresse_ne_dit_pas_ce_qu_elle_rend() {
    let (ici, _) = site(&[
        ("/wiki/Chat.jpg", page_vers("/grande")),
        ("/grande", png(40)),
    ]);
    let fichier = Candidat::Image(format!("{ici}/wiki/Chat.jpg"));
    assert_eq!(trouver(vec![fichier]), Some(png(40)));
    let nue = Candidat::Page(format!("{ici}/grande"));
    assert_eq!(trouver(vec![nue]), Some(png(40)));
}

/// Une page n'en ouvre pas une autre : l'image qu'elle annonce, si elle rend une page, ne se suit pas.
#[test]
fn glisser_462_une_page_n_en_ouvre_pas_une_autre() {
    let (ici, demandes) = site(&[
        ("/a.jpg", page_vers("/b.jpg")),
        ("/b.jpg", page_vers("/c.png")),
        ("/c.png", png(40)),
    ]);
    assert_eq!(trouver(vec![Candidat::Image(format!("{ici}/a.jpg"))]), None);
    let demandes = demandes.lock().expect("les demandes");
    assert!(!demandes.iter().any(|d| d == "/c.png"), "{demandes:?}");
}

/// La livrée se pose d'abord. Une plus grande prend sa place ; une plus petite ou un refus la laissent, elle.
#[test]
fn glisser_462_une_plus_grande_prend_la_place_de_la_livree() {
    let (ici, _) = site(&[("/grande.png", png(40)), ("/petite.png", png(5))]);
    for (chemin, attendue) in [("grande", 40), ("petite", 10), ("refusee", 10)] {
        let (vers, recu) = channel();
        let livree = Recu::nouveau("livree.png", png(10)).expect("un reçu");
        let copie = Moisson {
            recus: vec![livree],
            ..Moisson::default()
        };
        let file = vec![Candidat::Image(format!("{ici}/{chemin}.png"))];
        ameliorer(7, file, copie, (vers, Arc::new(|| {})));
        let Ok(Depot::EnChemin { numero, .. }) = recu.recv() else {
            panic!("d'abord l'annonce");
        };
        let Ok(Depot::Pose { moisson, .. }) = recu.recv() else {
            panic!("puis la livrée");
        };
        assert_eq!(moisson.recus[0].octets, png(10));
        assert_eq!(moisson.apercu, Some(numero));
        let Ok(Depot::Ameliore { numero: n, recu }) = recu.recv() else {
            panic!("puis la meilleure");
        };
        assert_eq!(n, numero);
        assert_eq!(recu.expect("une image").octets, png(attendue), "{chemin}");
    }
}

/// Un site qui refuse se dit en mots, avec son nom.
#[test]
fn glisser_464_un_refus_se_dit_en_mots() {
    let (ici, _) = site(&[]);
    let file = vec![Candidat::Image(format!("{ici}/partie.png"))];
    let Err(raison) = chercher_parmi(file.into(), &Piste::neuve(), None) else {
        panic!("rien à cette adresse");
    };
    assert_eq!(raison, "127.0.0.1 : l'adresse ne mène à rien (404)");
    let phrase = |code| String::from(crate::plateforme::Refus::Statut(code));
    assert!(phrase(429).starts_with("le site refuse, trop de demandes"));
    assert!(phrase(403).starts_with("le site refuse"));
    assert_eq!(phrase(503), "le site répond de travers (503)");
}

/// **Ce qu'une page annonce suit la piste de la page** (🐞 220) : une page du dehors n'envoie pas Glucose vers un
/// appareil de la maison ; une page de la maison rend son image, et ce que l'utilisateur a glissé lui-même s'essaie
/// toujours, même après une page du dehors.
#[test]
fn piste_220_une_page_du_dehors_n_annonce_pas_la_maison() {
    let (maison, demandes) = site(&[("/i.png", png(7)), ("/page", page_vers("/i.png"))]);
    let annonce = format!(r#"<meta property="og:image" content="{maison}/i.png">"#);
    let (dehors, _) = site(&[("/page", annonce.into_bytes())]);
    mettre_dehors(&dehors);
    let page = |ici: &str| Candidat::Page(format!("{ici}/page"));

    assert!(trouver(vec![page(&dehors)]).is_none());
    assert!(chercher_la_page(&[format!("{dehors}/page")])
        .expect("la page se lit")
        .recus
        .is_empty());
    assert!(demandes.lock().expect("les demandes").is_empty());

    assert_eq!(trouver(vec![page(&maison)]), Some(png(7)));
    let glissee = Candidat::Image(format!("{maison}/i.png"));
    assert_eq!(trouver(vec![page(&dehors), glissee]), Some(png(7)));
}
