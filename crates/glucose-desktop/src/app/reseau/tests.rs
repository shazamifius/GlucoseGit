//! Glucose lancé sans réseau, puis le réseau qui revient (🐞 490) : par un serveur local qui raccroche tant qu'il est coupé,
//! et qui reçoit la recherche de version comme le journal technique.

use super::Reseau;
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::mise_a_jour::cycle::{Cause, Source, Veille, CLE, ENTRE_DEUX_RETOURS};
use crate::mise_a_jour::installation::Installation;
use crate::mise_a_jour::version::Version;
use crate::telemetrie::accord::{nouvel_identifiant, Accord};
use crate::telemetrie::Telemetrie;
use crate::ui::ligne_de_mise_a_jour::Ligne;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const QUATORZE: &str = "2.0.4-beta.14";
const QUINZE: &str = "2.0.4-beta.15";

/// Le bout du fil : coupé ou non, la version publiée, et ce qui a frappé à la porte.
struct Fil {
    coupe: bool,
    version: &'static str,
    demandes: Vec<String>,
}

struct Poste {
    app: GlucoseApp,
    fil: Arc<Mutex<Fil>>,
    racine: String,
    _dossier: Dossier,
}

fn servir(fil: &Arc<Mutex<Fil>>) -> String {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let racine = format!("http://127.0.0.1:{}", ecoute.local_addr().unwrap().port());
    let fil = Arc::clone(fil);
    std::thread::spawn(move || {
        for flux in ecoute.incoming().flatten() {
            let mut lecteur = BufReader::new(&flux);
            let (mut premiere, mut ligne, mut longueur) = (String::new(), String::new(), 0);
            let _ = lecteur.read_line(&mut premiere);
            while lecteur.read_line(&mut ligne).is_ok_and(|n| n > 2) {
                let bas = ligne.to_ascii_lowercase();
                if let Some(l) = bas.strip_prefix("content-length:") {
                    longueur = l.trim().parse().unwrap_or(0);
                }
                ligne.clear();
            }
            let _ = lecteur.read_exact(&mut vec![0; longueur]);
            let mut fil = fil.lock().unwrap();
            let chemin = premiere.split_whitespace().nth(1).unwrap_or("");
            fil.demandes.push(chemin.to_string());
            if fil.coupe {
                continue;
            }
            let corps = manifeste(fil.version);
            let n = corps.len();
            let _ = (&flux).write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{corps}"
                )
                .as_bytes(),
            );
        }
    });
    racine
}

fn manifeste(version: &str) -> String {
    format!(
        "{{\"version\":\"{version}\",\"notes\":\"\",\"platforms\":{{\"{}\":\
         {{\"signature\":\"x\",\"url\":\"http://127.0.0.1:9/glucose.exe\"}}}}}}",
        crate::mise_a_jour::plateforme()
    )
}

impl Poste {
    /// Glucose s'ouvre, le réseau coupé ou non ; une session d'avant attend de partir, avec son accord.
    fn ouvrir(nom: &str, coupe: bool, version: &'static str) -> Self {
        let fil = Arc::new(Mutex::new(Fil {
            coupe,
            version,
            demandes: Vec::new(),
        }));
        let racine = servir(&fil);
        let dossier = Dossier::nouveau(nom);
        let journal = dossier.join(crate::boite_noire::DOSSIER);
        std::fs::create_dir_all(&journal).expect("le journal");
        let debut = "{\"type\":\"debut\",\"instant_ms\":0,\"epoque_ms\":1}\n";
        std::fs::write(journal.join("2026-12-30 16h57m00 (1).txt"), debut).expect("une session");
        let accord = Accord {
            envoyer: Some(true),
            installation: nouvel_identifiant(),
            depuis: 0,
        };
        accord.retenir(&dossier).expect("retenu");
        let mut app = GlucoseApp::new();
        let source = Source {
            adresse: format!("{racine}/latest.json"),
            courante: Version::lire(QUATORZE).unwrap(),
            cle: CLE.into(),
        };
        let installeurs = dossier.join("installeurs");
        app.lancement.mise_a_jour = Some(Veille::commencer_a(
            source,
            installeurs,
            Arc::new(|| {}),
            Installation::Nsis,
        ));
        app.lancement.telemetrie =
            Telemetrie::habiter_avec(dossier.to_path_buf(), None, Some(racine.clone()));
        Self {
            app,
            fil,
            racine,
            _dossier: dossier,
        }
    }

    fn un_tour(&mut self) {
        self.app.suivre_la_mise_a_jour();
        self.app.refaire_ce_que_le_reseau_a_manque();
        std::thread::sleep(Duration::from_millis(5));
    }

    /// La boucle tourne pendant ce temps : ce qui devait arriver est arrivé.
    fn laisser_passer(&mut self) {
        let fin = Instant::now() + Duration::from_millis(400);
        while Instant::now() < fin {
            self.un_tour();
        }
    }

    /// Combien de recherches de version, et combien d'envois du journal, ont frappé à la porte.
    fn demandes(&self) -> (usize, usize) {
        let fil = self.fil.lock().unwrap();
        let combien = |c: &str| fil.demandes.iter().filter(|d| *d == c).count();
        (combien("/latest.json"), combien("/v1/sessions"))
    }

    fn attendre(&mut self, voulu: (usize, usize)) {
        let fin = Instant::now() + Duration::from_secs(10);
        while self.demandes() != voulu {
            assert!(
                Instant::now() < fin,
                "{:?} au lieu de {voulu:?}, vers {}",
                self.demandes(),
                self.racine
            );
            self.un_tour();
        }
        self.laisser_passer();
        assert_eq!(self.demandes(), voulu, "rien de plus ne part");
    }

    fn le_reseau_revient(&mut self) {
        self.fil.lock().unwrap().coupe = false;
        self.app.lancement.reseau.suivre(false);
        self.app.lancement.reseau.suivre(true);
    }
}

/// **Sa photo du 30/12** : lancé sans réseau, Glucose se tait ; au retour, la recherche et le journal repartent seuls, une
/// fois, et la version parue se propose.
#[test]
fn bug_490_ce_que_le_reseau_a_fait_manquer_se_refait_a_son_retour() {
    let mut p = Poste::ouvrir("reseau-490", true, QUINZE);
    p.attendre((1, 1));
    assert_eq!(p.app.ui.mise_a_jour, None, "il n'a rien demandé");
    p.le_reseau_revient();
    p.attendre((2, 2));
    assert!(
        matches!(&p.app.ui.mise_a_jour, Some(Ligne::Proposee(v)) if v.version.to_string() == QUINZE),
        "{:?}",
        p.app.ui.mise_a_jour
    );
    p.le_reseau_revient();
    p.laisser_passer();
    assert_eq!(p.demandes(), (2, 2), "tout est passé : rien à refaire");
}

/// **Un retour ne vaut qu'une fois** : le lien se relie mais le reste ne passe toujours pas ; Glucose n'insiste pas.
#[test]
fn bug_490_un_retour_ne_se_rejoue_qu_une_fois() {
    let mut p = Poste::ouvrir("reseau-490-une-fois", true, QUINZE);
    p.attendre((1, 1));
    p.app.lancement.reseau.suivre(true);
    p.attendre((2, 2));
    p.app.lancement.reseau.suivre(true);
    p.laisser_passer();
    assert_eq!(
        p.demandes(),
        (2, 2),
        "un lien qui tient n'est pas un retour"
    );
}

/// **L'échec arrivé après le retour** : la recherche partie sans réseau rend son échec quand le lien est déjà relié.
#[test]
fn bug_490_un_echec_en_retard_se_refait_aussi() {
    let mut p = Poste::ouvrir("reseau-490-retard", true, QUINZE);
    p.app.lancement.reseau.suivre(true);
    p.attendre((2, 2));
}

/// **Ce qu'il a demandé, lui, se dit** : la ligne reste tant que le réseau manque, et s'en va seule à son retour.
#[test]
fn bug_490_ce_qu_il_a_demande_se_dit_puis_s_en_va() {
    let mut p = Poste::ouvrir("reseau-490-demande", true, QUATORZE);
    p.attendre((1, 1));
    p.app.lancement.mise_a_jour.as_ref().unwrap().reessayer();
    p.attendre((2, 1));
    let dit = Some(Ligne::Injoignable(Cause::Reseau));
    assert_eq!(p.app.ui.mise_a_jour, dit);
    p.le_reseau_revient();
    p.attendre((3, 2));
    assert_eq!(p.app.ui.mise_a_jour, None);
}

/// **Avec le réseau, rien ne se fait deux fois.**
#[test]
fn bug_490_avec_le_reseau_rien_ne_se_refait() {
    let mut p = Poste::ouvrir("reseau-490-present", false, QUATORZE);
    p.attendre((1, 1));
    p.le_reseau_revient();
    p.laisser_passer();
    assert_eq!(p.demandes(), (1, 1));
}

/// **La fenêtre qui repasse devant compte une fois par heure.**
#[test]
fn bug_490_la_fenetre_devant_compte_une_fois_par_heure() {
    let mut r = Reseau::default();
    r.revenir_devant();
    let premier = r.retour.expect("la première fois compte");
    r.revenir_devant();
    assert_eq!(r.retour, Some(premier), "dans l'heure, non");
    let vieux = Instant::now().checked_sub(ENTRE_DEUX_RETOURS);
    r.retour = Some(vieux.expect("une heure de passé"));
    r.revenir_devant();
    assert!(r.retour > vieux, "l'heure passée, oui");
}
