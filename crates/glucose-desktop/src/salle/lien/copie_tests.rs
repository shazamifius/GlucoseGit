//! La copie des lettres : le même retour, qu'elles viennent d'ici ou de la salle.

use super::super::mots::{geste, message};
use super::super::{relier, Lien, Nouvelle};
use super::*;
use crate::agents::json::Json;
use crate::agents::Boite;
use crate::epreuve::Dossier;
use crate::plateforme::websocket::Canal;
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::salle::morceaux::MORCEAU;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Un morceau tel que la salle le rend : son nom, et son scellé en base64.
type Rendu = (String, String);

/// Le relais : ce qu'il garde, et ce qu'on lui a demandé.
#[derive(Default)]
struct Relais {
    gardes: Vec<Rendu>,
    demandes: Vec<u64>,
    /// Un geste d'un autre, parti avant la réponse.
    devance: Option<u64>,
}

struct Connexion(Arc<Mutex<Relais>>, VecDeque<String>);

fn numerote(n: usize, (l, o): &Rendu) -> String {
    geste(l, o).replacen('{', &format!("{{\"n\":{n},"), 1)
}

impl Canal for Connexion {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        let m = Json::lire(texte).expect("du JSON");
        if m.get("t").and_then(Json::as_str) != Some("depuis") {
            return Ok(());
        }
        let n = m.get("n").and_then(Json::as_f64).expect("un numéro") as usize;
        let mut r = self.0.lock().unwrap();
        r.demandes.push(n as u64);
        if let Some(d) = r.devance.take() {
            self.1
                .push_back(numerote(d as usize, &r.gardes[d as usize - 1]));
        }
        let suite = r.gardes.iter().enumerate().skip(n);
        self.1.extend(suite.map(|(i, g)| numerote(i + 1, g)));
        let a_jour = vec![("t", Json::texte("a_jour")), ("complet", Json::Bool(true))];
        self.1.push_back(message(a_jour));
        Ok(())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        self.1.pop_front().map(Some).ok_or("coupé".into())
    }
}

fn un_fil(copies: Option<&Path>) -> (Lien, Fil) {
    let boite = Boite::nouvelle(Arc::new(|| {}));
    let (lien, mut fil) = relier("http://127.0.0.1:9", Code::neuf([3; 32]), 0, boite);
    fil.copies = copies.map(Path::to_path_buf);
    fil.prendre_la_copie();
    (lien, fil)
}

/// Une lettre de Bob, scellée ; `lourde`, elle part en deux morceaux.
fn une_lettre(k: usize, lourde: bool) -> Vec<Rendu> {
    let nom = "Bob".repeat(if lourde { MORCEAU / 3 + 1 } else { 1 });
    let lettre = Lettre {
        marque: format!("b{k}"),
        appareil: String::new(),
        nom,
        couleur: 0,
        main: glucose_core::store::journal::Main::Humain,
        corps: Corps::Geste(Default::default()),
    };
    let (_lien, fil) = un_fil(None);
    fil.sceller(&format!("b{k}-1"), &lettre.ecrire())
        .expect("scellée")
}

fn un_relais(lettres: std::ops::Range<usize>) -> Arc<Mutex<Relais>> {
    let gardes = lettres.flat_map(|k| une_lettre(k, false)).collect();
    Arc::new(Mutex::new(Relais {
        gardes,
        ..Default::default()
    }))
}

/// **Se relie jusqu'au premier « à jour »**, comme le fil après chaque coupure : ce que la boucle a reçu, dans l'ordre.
fn revenir(relais: &Arc<Mutex<Relais>>, copies: Option<&Path>) -> Vec<String> {
    let (lien, mut fil) = un_fil(copies);
    let mut dites = Vec::new();
    for _ in 0..4 {
        fil.servir(Box::new(Connexion(Arc::clone(relais), VecDeque::new())));
        dites.extend(lien.relever().into_iter().map(|n| match n {
            Nouvelle::Lettre {
                n,
                id,
                lettre,
                vive,
            } => format!("{n} {id} {} {vive}", lettre.marque),
            Nouvelle::AJour(n) => format!("à jour {n}"),
            Nouvelle::Trou(n) => format!("trou {n}"),
            _ => "autre".into(),
        }));
        if dites.iter().any(|d| d.starts_with("à jour")) {
            break;
        }
    }
    dites
}

fn demandes(relais: &Arc<Mutex<Relais>>) -> Vec<u64> {
    std::mem::take(&mut relais.lock().unwrap().demandes)
}

/// Le seul fichier de ce dossier.
fn le_fichier(d: &Path) -> PathBuf {
    let mut tous = std::fs::read_dir(d).expect("le dossier");
    let un = tous.next().expect("une copie").expect("lue").path();
    assert!(tous.next().is_none());
    un
}

/// **Avec la copie, le même retour, et seule la suite se demande** ; elle s'allonge de ce qui arrive.
#[test]
fn copie_570_le_meme_retour_et_seulement_la_suite() {
    let d = Dossier::nouveau("copie-570");
    let relais = un_relais(0..5);
    assert_eq!(revenir(&relais, Some(&d)), revenir(&relais, None));
    assert_eq!(demandes(&relais), [0, 0]);
    let neuves = (5..8).flat_map(|k| une_lettre(k, false));
    relais.lock().unwrap().gardes.extend(neuves);
    for depuis in [4, 7] {
        let avec = revenir(&relais, Some(&d));
        assert_eq!(demandes(&relais), [depuis]);
        assert_eq!(avec, revenir(&relais, None));
        assert_eq!(avec.len(), 9);
        demandes(&relais);
    }
}

/// **Une lettre à cheval sur la fin de la copie** arrive entière.
#[test]
fn copie_570_une_lettre_en_deux_morceaux_se_finit_dans_la_salle() {
    let d = Dossier::nouveau("copie-570-deux");
    let relais = un_relais(0..1);
    let lourde = une_lettre(1, true);
    assert_eq!(lourde.len(), 2);
    relais.lock().unwrap().gardes.push(lourde[0].clone());
    revenir(&relais, Some(&d));
    relais.lock().unwrap().gardes.push(lourde[1].clone());
    demandes(&relais);
    let avec = revenir(&relais, Some(&d));
    assert_eq!(demandes(&relais), [1]);
    assert_eq!(avec, revenir(&relais, None));
    assert_eq!(avec.len(), 3);
}

/// **Coupée à chaque octet, ou un octet changé, n'importe où** : toujours le même retour, sans rien dire deux fois.
#[test]
fn copie_570_coupee_ou_abimee_n_importe_ou() {
    let d = Dossier::nouveau("copie-570-abimee");
    let relais = un_relais(0..4);
    let voulu = revenir(&relais, Some(&d));
    let chemin = le_fichier(&d);
    let juste = std::fs::read(&chemin).expect("la copie");
    for i in 0..juste.len() {
        for coupe in [true, false] {
            let mut octets = juste.clone();
            if coupe {
                octets.truncate(i);
            } else {
                octets[i] ^= 0x21;
            }
            std::fs::write(&chemin, &octets).expect("abîmée");
            assert_eq!(
                revenir(&relais, Some(&d)),
                voulu,
                "octet {i}, coupée : {coupe}"
            );
            assert_eq!(std::fs::read(&chemin).expect("refaite"), juste, "octet {i}");
        }
    }
}

/// **Une salle effacée puis remplie sous le même code** : plus longue, pareille ou plus courte, rien de l'ancienne ne se dit.
#[test]
fn copie_570_une_autre_salle_sous_le_meme_code() {
    for longueur in 0..7 {
        let d = Dossier::nouveau("copie-570-autre");
        revenir(&un_relais(0..4), Some(&d));
        let autre = un_relais(10..10 + longueur);
        assert_eq!(
            revenir(&autre, Some(&d)),
            revenir(&autre, None),
            "{longueur}"
        );
        demandes(&autre);
        revenir(&autre, Some(&d));
        assert_eq!(demandes(&autre), [longueur.saturating_sub(1) as u64]);
    }
}

/// **Un geste d'un autre arrive avant la réponse** : il attend son tour, et ne passe pas pour une autre salle.
#[test]
fn copie_570_un_geste_arrive_avant_la_reponse() {
    let d = Dossier::nouveau("copie-570-devance");
    let relais = un_relais(0..4);
    revenir(&relais, Some(&d));
    relais.lock().unwrap().gardes.extend(une_lettre(4, false));
    let voulu = revenir(&relais, None);
    demandes(&relais);
    relais.lock().unwrap().devance = Some(5);
    assert_eq!(revenir(&relais, Some(&d)), voulu);
    assert_eq!(demandes(&relais), [3]);
}

/// **Deux fenêtres dans la même salle** : une seule tient la copie, l'autre redemande tout, et n'y touche pas.
#[test]
fn copie_570_deux_fenetres_une_seule_copie() {
    let d = Dossier::nouveau("copie-570-deux-fenetres");
    let relais = un_relais(0..4);
    revenir(&relais, Some(&d));
    let (_lien, premiere) = un_fil(Some(&d));
    let avant = std::fs::metadata(le_fichier(&d)).expect("là").len();
    demandes(&relais);
    assert_eq!(revenir(&relais, Some(&d)), revenir(&relais, None));
    assert_eq!(demandes(&relais), [0, 0]);
    balayer(&d, &[]);
    assert_eq!(std::fs::metadata(le_fichier(&d)).expect("là").len(), avant);
    drop(premiere);
}

/// **Le disque refuse** : la copie en reste là, tout arrive quand même, et la suivante repart d'où elle s'est arrêtée.
#[test]
fn copie_570_un_disque_plein_ne_prend_rien_a_personne() {
    let d = Dossier::nouveau("copie-570-plein");
    let relais = un_relais(0..2);
    revenir(&relais, Some(&d));
    relais.lock().unwrap().gardes.extend(une_lettre(2, false));
    let voulu = revenir(&relais, None);
    let (lien, mut fil) = un_fil(Some(&d));
    let EtatDeLaCopie::AVerifier(c) = &mut fil.copie else {
        panic!("la copie d'avant");
    };
    // Un fichier ouvert pour être lu refuse d'écrire, comme un disque plein.
    let lu_seulement = std::fs::File::open(&c.chemin).expect("lu seulement");
    c.fichier = lu_seulement.into();
    fil.servir(Box::new(Connexion(Arc::clone(&relais), VecDeque::new())));
    assert!(matches!(fil.copie, EtatDeLaCopie::Sans));
    assert_eq!(lien.relever().len(), voulu.len());
    drop(fil);
    demandes(&relais);
    assert_eq!(revenir(&relais, Some(&d)), voulu);
    assert_eq!(demandes(&relais), [1]);
}

/// **Le cache vidé pendant qu'on s'en sert** : rien ne se perd, et la fois d'après redemande tout.
#[test]
#[cfg(unix)]
fn copie_570_le_cache_vide_pendant_qu_on_s_en_sert() {
    let d = Dossier::nouveau("copie-570-vide");
    let relais = un_relais(0..4);
    let voulu = revenir(&relais, Some(&d));
    let (lien, mut fil) = un_fil(Some(&d));
    std::fs::remove_dir_all(&*d).expect("vidé");
    fil.servir(Box::new(Connexion(Arc::clone(&relais), VecDeque::new())));
    assert_eq!(lien.relever().len(), voulu.len());
    drop(fil);
    demandes(&relais);
    assert_eq!(revenir(&relais, Some(&d)), voulu);
    assert_eq!(demandes(&relais), [0]);
}

/// **Elle s'en va avec sa raison d'être** : la salle effacée ou qui nous refuse, le document qui n'est plus là.
#[test]
fn copie_570_elle_ne_survit_ni_a_sa_salle_ni_a_son_document() {
    let d = Dossier::nouveau("copie-570-part");
    let relais = un_relais(0..2);
    let reste = || std::fs::read_dir(&*d).expect("le dossier").count();
    revenir(&relais, Some(&d));
    let (_lien, mut fil) = un_fil(Some(&d));
    fil.jeter_la_copie();
    assert_eq!(reste(), 0);
    drop(fil);
    revenir(&relais, Some(&d));
    std::fs::write(d.join("un-autre.txt"), "à lui").expect("un autre fichier");
    balayer(&d, &[Code::neuf([3; 32]).salle()]);
    assert_eq!(reste(), 2);
    balayer(&d, &[Code::neuf([4; 32]).salle()]);
    assert_eq!(reste(), 1);
}

/// Le refus du relais (403) la jette ; une panne, un relais trop plein, non.
#[test]
fn copie_570_seul_un_refus_la_jette() {
    let dit =
        |r: &str| super::super::mots::dit_refuse(&format!("le serveur refuse l'ouverture : {r}"));
    assert!(dit("HTTP/1.1 403 Forbidden") && dit("403"));
    assert!(!dit("HTTP/1.1 503 dans 403 s") && !dit("HTTP/1.1 410 Gone"));
    assert!(!super::super::mots::dit_refuse("connexion : 403"));
}

/// **De tant à tant** : ces numéros-là, et eux seuls ; qui n'en veut plus arrête.
#[test]
fn copie_570_se_relit_de_tant_a_tant() {
    let d = Dossier::nouveau("copie-570-tranche");
    revenir(&un_relais(0..6), Some(&d));
    let mut copie = Copie::ouvrir(&d, &Code::neuf([3; 32]).salle()).expect("la copie");
    let mut lus = |de, a, assez| {
        let mut vus = Vec::new();
        let fin = copie.relire(de..=a, |n, _| {
            vus.push(n);
            n < assez
        });
        (vus, fin.expect("lue"))
    };
    assert_eq!(lus(3, 5, 99), (vec![3, 4, 5], 6));
    assert_eq!(lus(5, 60, 99), (vec![5, 6], 6));
    assert_eq!(lus(1, 6, 2), (vec![1, 2], 2));
}

/// Qui lit le fichier sans le code n'y lit aucun mot.
#[test]
fn copie_570_reste_scellee() {
    let d = Dossier::nouveau("copie-570-scellee");
    revenir(&un_relais(0..2), Some(&d));
    let octets = std::fs::read(le_fichier(&d)).expect("la copie");
    assert!(!octets.windows(3).any(|w| w == b"Bob"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let droits = std::fs::metadata(le_fichier(&d)).expect("ses droits");
        assert_eq!(droits.permissions().mode() & 0o077, 0);
    }
}

/// **Le code de la salle n'est ni dans la copie, ni dans son nom** : qui trouve ce fichier seul n'entre pas.
#[test]
fn copie_570_ne_dit_jamais_le_code() {
    let d = Dossier::nouveau("copie-570-code");
    revenir(&un_relais(0..2), Some(&d));
    let fichier = le_fichier(&d);
    let mut octets = std::fs::read(&fichier).expect("la copie");
    octets.extend(fichier.to_string_lossy().bytes());
    let code = Code::neuf([3; 32]);
    let ecrire = code.texte_ecrire().expect("il écrit");
    // Quarante-trois signes, sans ce qui les précède : le secret lui-même.
    let secret = |t: &str| t.as_bytes()[t.len() - 43..].to_vec();
    for tu in [
        secret(&code.texte_lire()),
        secret(&ecrire),
        code.cle().to_vec(),
    ] {
        assert!(!octets.windows(tu.len()).any(|w| w == tu));
    }
}

/// **Le scellé se garde en octets**, plus léger que ce que la salle a rendu, et se relit pareil.
#[test]
fn copie_570_pese_moins_que_ce_que_la_salle_rend() {
    let d = Dossier::nouveau("copie-570-poids");
    let gardes: Vec<Rendu> = une_lettre(0, true);
    let rendus: usize = gardes.iter().map(|(l, o)| l.len() + o.len()).sum();
    let relais = Arc::new(Mutex::new(Relais {
        gardes,
        ..Default::default()
    }));
    let de_la_salle = revenir(&relais, Some(&d));
    let pese = std::fs::metadata(le_fichier(&d)).expect("la copie").len() as usize;
    assert!(
        pese * 100 < rendus * 77,
        "{pese} octets pour {rendus} rendus"
    );
    assert_eq!(revenir(&relais, Some(&d)), de_la_salle);
}

/// Un morceau qui n'est pas du base64, au milieu comme à la fin : il ne se lit pas, d'ici comme de la salle.
#[test]
fn copie_570_un_morceau_qui_n_est_pas_du_base64() {
    for rang in [1, 2] {
        let d = Dossier::nouveau("copie-570-pas-base64");
        let relais = un_relais(0..3);
        relais.lock().unwrap().gardes[rang].1 = "é !".into();
        let de_la_salle = revenir(&relais, Some(&d));
        assert!(de_la_salle.contains(&format!("trou {}", rang + 1)));
        demandes(&relais);
        assert_eq!(revenir(&relais, Some(&d)), de_la_salle);
        assert_eq!(demandes(&relais), [2], "seul le dernier se redemande");
    }
}
