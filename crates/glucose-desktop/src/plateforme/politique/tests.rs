use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

thread_local! {
    /// La politique que l'épreuve de ce fil joue.
    pub(super) static JOUEE: RefCell<Arc<Politique>> = RefCell::default();
}

/// Rend la politique d'avant quand elle s'en va, même par une panique.
struct Rendre(Arc<Politique>);

impl Drop for Rendre {
    fn drop(&mut self) {
        JOUEE.with(|p| *p.borrow_mut() = self.0.clone());
    }
}

/// **Joue `quoi` sur un poste ainsi réglé**.
pub(crate) fn jouer<T>(reglage: &str, quoi: impl FnOnce() -> T) -> T {
    let neuve = Arc::new(Politique::lire(reglage));
    let _rendre = Rendre(JOUEE.with(|p| p.replace(neuve)));
    quoi()
}

fn toutes_coupees(p: &Politique) -> bool {
    Sortie::TOUTES.into_iter().all(|s| p.coupe(s))
}

#[test]
fn test_politique_1_chaque_ligne_ne_coupe_que_sa_sortie() {
    for s in Sortie::TOUTES {
        let p = Politique::lire(&format!("# le parc\r\n\r\n  {} = coupe \r\n", s.nom()));
        for autre in Sortie::TOUTES {
            assert_eq!(p.coupe(autre), autre == s, "{s:?} réglée, {autre:?} jugée");
        }
        assert!(p.annonce().is_some_and(|a| a.contains(s.en_clair())));
    }
}

#[test]
fn test_politique_2_tout_coupe_tout() {
    let p = Politique::lire("\u{feff}tout=coupe\n");
    assert!(toutes_coupees(&p) && p.faute.is_none());
}

#[test]
fn test_politique_3_ce_qui_ne_se_comprend_pas_ferme_tout_et_se_dit() {
    for (texte, dit) in [
        ("partage=coupe\npartge=coupe", "ligne 2"),
        ("partage=permis", "ligne 1"),
        ("partage", "ligne 1"),
        ("tout=non", "ligne 1"),
        ("Partage=coupe", "ligne 1"),
        ("{\"partage\": \"coupe\"}", "ligne 1"),
        ("", "ne dit rien"),
        ("# à remplir\n", "ne dit rien"),
    ] {
        let p = Politique::lire(texte);
        assert!(toutes_coupees(&p), "{texte:?} laisse sortir");
        assert!(
            p.annonce().is_some_and(|a| a.contains(dit)),
            "{texte:?} se tait"
        );
        assert!(p.raison().contains(dit) && p.compte_rendu().contains(dit));
    }
}

#[test]
fn test_politique_4_personne_n_a_regle_ce_poste() {
    let p = Politique::de(Ok(None));
    assert!(Sortie::TOUTES.into_iter().all(|s| !p.coupe(s)));
    assert_eq!(p.annonce(), None);
    assert!(p.compte_rendu().contains("absent"));
}

/// Seule l'absence ouvre : un fichier interdit, un dossier à sa place, des octets qui ne sont pas du texte, un lien
/// rompu ferment tout.
#[cfg(unix)]
#[test]
fn test_politique_5_un_fichier_qui_ne_se_lit_pas_ferme_tout() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let dossier = std::env::temp_dir().join(format!("glucose-politique-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(dossier.join("un-dossier")).expect("un dossier");
    let juger = |nom: &str| Politique::de(lire_le_fichier(&dossier.join(nom)));

    assert_eq!(juger("absent"), Politique::default());
    std::fs::write(dossier.join("juste"), "journal=coupe").expect("écrit");
    assert_eq!(juger("juste"), Politique::lire("journal=coupe"));

    std::fs::write(dossier.join("octets"), [0xff, 0xfe, 0x00]).expect("écrit");
    std::fs::write(dossier.join("interdit"), "journal=coupe").expect("écrit");
    std::fs::set_permissions(dossier.join("interdit"), PermissionsExt::from_mode(0o000))
        .expect("fermé");
    symlink(dossier.join("nulle-part"), dossier.join("rompu")).expect("un lien");
    let mut illisibles = vec!["un-dossier", "octets", "rompu", "juste/dessous"];
    // SAFETY: `geteuid` ne lit que l'identité du processus. L'administrateur, lui, lit tout.
    if unsafe { libc::geteuid() } != 0 {
        illisibles.push("interdit");
    }
    for nom in illisibles {
        let p = juger(nom);
        assert!(
            toutes_coupees(&p) && p.faute.is_some(),
            "{nom} laisse sortir"
        );
    }
    let _ = std::fs::remove_dir_all(&dossier);
}

#[test]
fn test_politique_6_un_passe_ne_se_donne_qu_a_ce_qui_n_est_pas_coupe() {
    jouer("partage=coupe", || {
        assert!(demander(Sortie::Partage).is_err_and(|e| e.contains("ton organisation")));
        assert!(demander(Sortie::Journal).is_ok());
    });
    assert!(
        demander(Sortie::Partage).is_ok(),
        "la politique jouée est rendue"
    );
}

/// **Un serveur de cette machine qui compte ses visites** et raccroche : son adresse, sans le schéma, et le compte.
fn compteur() -> (String, Arc<AtomicUsize>) {
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let ou = ecoute.local_addr().expect("son adresse").to_string();
    let visites = Arc::new(AtomicUsize::new(0));
    let compte = visites.clone();
    std::thread::spawn(move || {
        for visite in ecoute.incoming() {
            compte.fetch_add(1, Ordering::SeqCst);
            drop(visite);
        }
    });
    (ou, visites)
}

/// **Compté sur le réseau, porte par porte et sortie par sortie** : coupée, personne ne vient ; permise, quelqu'un
/// vient — sans quoi le compteur serait aveugle.
#[test]
fn test_politique_7_une_sortie_coupee_n_atteint_jamais_le_serveur() {
    use crate::plateforme::{echanger, envoyer, telecharger, websocket, Requete, Verbe};
    type Porte = fn(Sortie, &str) -> Option<String>;
    let portes: [Porte; 4] = [
        |s, ou| telecharger(s, &format!("http://{ou}/"), 100).err(),
        |s, ou| envoyer(s, &format!("http://{ou}/"), Verbe::Deposer, b"{}").err(),
        |s, ou| {
            let requete = Requete {
                sortie: s,
                verbe: "GET",
                url: &format!("http://{ou}/"),
                en_tetes: &[],
                corps: &[],
                attente: std::time::Duration::from_secs(5),
            };
            echanger(&requete, 100).err()
        },
        |s, ou| websocket::ouvrir(s, &format!("ws://{ou}/"), &[]).err(),
    ];
    for (i, porte) in portes.into_iter().enumerate() {
        for sortie in Sortie::TOUTES {
            for reglage in [
                format!("{}=coupe", sortie.nom()),
                "tout=coupe".into(),
                "ouvre=tout".into(),
            ] {
                let (ou, visites) = compteur();
                let refus = jouer(&reglage, || porte(sortie, &ou)).expect("un refus");
                assert!(
                    refus.starts_with("coupé"),
                    "porte {i}, {sortie:?} : {refus}"
                );
                assert_eq!(
                    visites.load(Ordering::SeqCst),
                    0,
                    "porte {i}, {sortie:?}, {reglage}"
                );
            }
        }
        let (ou, visites) = compteur();
        jouer("partage=coupe", || porte(Sortie::Journal, &ou));
        assert!(
            visites.load(Ordering::SeqCst) > 0,
            "porte {i} : le compteur est aveugle"
        );
    }
}

/// Le nom du serveur ne se demande pas non plus : la question sortirait de la machine.
#[test]
fn test_politique_8_le_refus_vient_avant_le_nom_du_serveur() {
    let refus = jouer("tout=coupe", || {
        crate::plateforme::telecharger(Sortie::ImagesDuWeb, "http://nulle-part.invalid/", 100)
    });
    assert!(refus.is_err_and(|e| e.starts_with("coupé")));
}

/// La page de l'institution et le modèle de Windows nomment chaque sortie comme le réglage les lit.
#[test]
fn test_politique_9_la_page_et_le_modele_de_windows_disent_les_memes_noms() {
    let depot = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lire = |f: &str| std::fs::read_to_string(depot.join(f)).expect("un fichier du dépôt");
    let page = lire("INSTITUTION.md");
    let modele = lire("outils/installeur/politique/Glucose.admx");
    for nom in Sortie::TOUTES.map(Sortie::nom).into_iter().chain([TOUT]) {
        assert!(
            page.contains(&format!("| `{nom}` |")),
            "{nom} manque à la page"
        );
        assert!(
            modele.contains(&format!("valueName=\"{nom}\"")),
            "{nom} manque au modèle"
        );
    }
    assert_eq!(
        modele.matches("valueName=").count(),
        Sortie::TOUTES.len() + 1
    );
    assert_eq!(
        modele
            .matches("<enabledValue><string>coupe</string>")
            .count(),
        Sortie::TOUTES.len() + 1
    );
}

/// Un serveur de cette machine qui garde la première demande qu'il reçoit, et y répond.
fn qui_se_presente(porte: impl FnOnce(&str)) -> String {
    use std::io::{Read, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let ou = ecoute.local_addr().expect("son adresse").to_string();
    let fil = std::thread::spawn(move || {
        let (mut flux, _) = ecoute.accept().expect("une visite");
        let (mut lu, mut morceau) = (Vec::new(), [0; 1024]);
        while !lu.windows(4).any(|f| f == b"\r\n\r\n") {
            match flux.read(&mut morceau) {
                Ok(n) if n > 0 => lu.extend_from_slice(&morceau[..n]),
                _ => break,
            }
        }
        let _ =
            flux.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        String::from_utf8_lossy(&lu).to_lowercase()
    });
    porte(&ou);
    let demande = fil.join().expect("lue");
    let nom = demande.lines().find_map(|l| l.strip_prefix("user-agent:"));
    nom.unwrap_or_default().trim().to_string()
}

/// **Un nom de navigateur, pour une image du web seulement** (fiche 692) : partout ailleurs, « Glucose ». Lu sur le réseau.
#[test]
fn nom_692_glucose_ne_se_dit_chrome_que_pour_une_image() {
    use crate::plateforme::{echanger, envoyer, telecharger, Requete, Verbe};
    for sortie in Sortie::TOUTES {
        let image = sortie == Sortie::ImagesDuWeb;
        let url = |ou: &str| format!("http://{ou}/");
        let noms = [
            qui_se_presente(|ou| drop(telecharger(sortie, &url(ou), 100))),
            qui_se_presente(|ou| drop(envoyer(sortie, &url(ou), Verbe::Deposer, b"{}"))),
            qui_se_presente(|ou| {
                let requete = Requete {
                    sortie,
                    verbe: "GET",
                    url: &url(ou),
                    en_tetes: &[],
                    corps: &[],
                    attente: std::time::Duration::from_secs(5),
                };
                drop(echanger(&requete, 100));
            }),
        ];
        for nom in noms {
            assert_eq!(nom.contains("chrome"), image, "{sortie:?} : {nom}");
            assert!(nom.ends_with("glucose"), "{sortie:?} : {nom}");
        }
    }
}
