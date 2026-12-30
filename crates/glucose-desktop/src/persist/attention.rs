//! **Ramener la fenêtre qui tient le document** (🐞 56, fiche 289 ; sa porte, fiche 386).
//!
//! Une fenêtre qui trouve un document tenu par une autre ne peut pas l'ouvrir ; se taire
//! laisserait croire qu'il ne s'est rien passé. Elle **frappe à la porte** de ce document : la
//! fenêtre qui l'écrit tient une porte locale à son nom — une prise Unix sous Linux et macOS,
//! un tuyau nommé sous Windows, la même que celle des agents (`agents::porte`) — et un mot
//! suffit : elle demande l'attention de l'utilisateur (la barre des tâches clignote, sans voler
//! le focus). Le système réveille la porte à la connexion : aucun fil ne guette, rien ne
//! tourne tant que personne ne frappe (avant le 16/12, un fichier-signal relu toutes les 500 ms).

use crate::agents::porte::{self, Flux, Porte};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Le nom de la porte d'un document : il dérive du chemin canonique (FNV-1a, écrit ici plutôt
/// que `DefaultHasher`, dont rien ne promet qu'il soit pareil d'une version à l'autre — deux
/// Glucose de versions différentes doivent se comprendre). Sous Linux et macOS, une prise dans
/// le dossier de l'application, nommée de l'empreinte seule : le chemin d'une prise a un plafond
/// (104 octets sous macOS, 108 sous Linux), et le dossier temporaire d'un Mac en prend déjà 49 ;
/// sous Windows, un tuyau propre à ce compte.
pub fn nom(dossier: &Path, document: &Path) -> Option<String> {
    let canonique = std::fs::canonicalize(document).unwrap_or_else(|_| document.to_path_buf());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for octet in canonique.to_string_lossy().bytes() {
        h = (h ^ u64::from(octet)).wrapping_mul(0x0100_0000_01b3);
    }
    nom_de_la_porte(dossier, &format!("{h:016x}"))
}

#[cfg(all(unix, not(target_os = "android")))]
fn nom_de_la_porte(dossier: &Path, empreinte: &str) -> Option<String> {
    let _ = std::fs::create_dir_all(dossier);
    Some(dossier.join(empreinte).to_string_lossy().into_owned())
}

#[cfg(windows)]
fn nom_de_la_porte(_dossier: &Path, empreinte: &str) -> Option<String> {
    porte::nom_de_ce_compte(&format!("attention-{empreinte}"))
}

/// Le téléphone n'a qu'une fenêtre : personne à qui frapper.
#[cfg(target_os = "android")]
fn nom_de_la_porte(_dossier: &Path, _empreinte: &str) -> Option<String> {
    None
}

/// Ce qu'on dit à la porte : « je voulais ouvrir ce que tu tiens »…
const FRAPPE: &str = "frappe";
/// … ou « dis-moi seulement quand tu auras fini » : personne n'est dérangé (🐞 209).
const ATTENTE: &str = "attente";
/// Ce que la porte répond : à une frappe, quand la **boucle** l'a vue, pas le fil de la porte.
const VU: &str = "vu";

/// **Au-delà, une fenêtre qui ne répond pas est figée** : le seuil de Windows lui-même
/// (`IsHungAppWindow`, cinq secondes), pris partout.
pub const FIGEE: Duration = Duration::from_secs(5);

fn dire_a_la_porte(dossier: &Path, tenu: &Path, mot: &str) -> Option<Flux> {
    let mut flux = porte::connecter(&nom(dossier, tenu)?).ok()?;
    writeln!(flux, "{mot}").ok()?;
    Some(flux)
}

/// **Prévient la fenêtre qui tient ce document**, sans attendre sa réponse : une fenêtre ouverte
/// ne se fige pas pour une autre. Vrai si sa porte s'est ouverte.
pub fn prevenir(dossier: &Path, tenu: &Path) -> bool {
    dire_a_la_porte(dossier, tenu, FRAPPE).is_some()
}

/// **Prévient la fenêtre qui tient ce document, et attend qu'elle l'ait vu** — au plus
/// `patience` : son fil de porte répondrait encore quand elle est figée, sa boucle non.
pub fn demander(dossier: &Path, tenu: &Path, patience: Duration) -> bool {
    let Some(flux) = dire_a_la_porte(dossier, tenu, FRAPPE) else {
        return false;
    };
    // Sur un fil : un tuyau de Windows n'a pas de lecture à durée bornée.
    let (dit, entendu) = channel();
    std::thread::spawn(move || {
        let _ = dit.send(a_repondu(&mut BufReader::new(flux)));
    });
    entendu.recv_timeout(patience).unwrap_or(false)
}

/// **Attend que le Glucose qui tient ce document finisse**, sans le déranger (🐞 209) : la
/// connexion se coupe avec lui. Faux si personne n'a répondu — il n'y a rien à attendre.
pub fn attendre_la_fin(dossier: &Path, tenu: &Path) -> bool {
    let Some(flux) = dire_a_la_porte(dossier, tenu, ATTENTE) else {
        return false;
    };
    let mut lecteur = BufReader::new(flux);
    let repondu = a_repondu(&mut lecteur);
    if repondu {
        attendre_le_depart(&mut lecteur);
    }
    repondu
}

fn a_repondu(lecteur: &mut impl BufRead) -> bool {
    matches!(porte::lire_une_ligne(lecteur), Ok(Some(l)) if l == VU)
}

/// Lit jusqu'à ce que l'autre bout parte.
fn attendre_le_depart(lecteur: &mut impl BufRead) {
    while let Ok(Some(_)) = porte::lire_une_ligne(lecteur) {}
}

/// Les frappes que la boucle n'a pas encore vues : à chacune, de quoi lui répondre.
type Frappes = Arc<Mutex<Vec<Sender<()>>>>;

/// Sert une connexion : une attente reste branchée en silence ; tout le reste est une frappe —
/// une connexion vide aussi, celle d'un Glucose d'avant la fiche 446.
fn servir(flux: impl Read + Write, frappes: &Frappes, reveiller: impl Fn()) {
    let mut lecteur = BufReader::new(flux);
    let mot = porte::lire_une_ligne(&mut lecteur).ok().flatten();
    if mot.as_deref() != Some(ATTENTE) {
        let (vu, vue) = channel();
        let mut liste = frappes.lock().unwrap_or_else(PoisonError::into_inner);
        liste.push(vu);
        drop(liste);
        reveiller();
        if vue.recv().is_err() {
            return;
        }
    }
    if writeln!(lecteur.get_mut(), "{VU}").is_ok() {
        attendre_le_depart(&mut lecteur);
    }
}

/// La porte d'une application : ce qu'elle tient et sa porte, et qui a frappé.
#[derive(Debug)]
pub struct Attention {
    pub dossier: PathBuf,
    tenu: Option<(PathBuf, Option<Porte>)>,
    frappes: Frappes,
}

impl Attention {
    pub fn nouveau(dossier: PathBuf) -> Self {
        Self {
            dossier,
            tenu: None,
            frappes: Arc::default(),
        }
    }

    /// Dit ce que cette fenêtre tient (rien : `None`). En changer ferme l'ancienne porte et ouvre
    /// la nouvelle ; `reveil` sort la boucle de son sommeil quand on frappe.
    pub fn tenir(&mut self, tenu: Option<&Path>, reveil: impl Fn() + Send + 'static) {
        if self.tenu.as_ref().map(|t| t.0.as_path()) == tenu {
            return;
        }
        self.tenu = None;
        // Qui a frappé à l'ancienne porte sans être vu n'aura pas de réponse : ce qu'il voulait n'est
        // plus tenu ici. Sans cela, son fil attendait pour toujours, et sous Windows sa connexion
        // gardait l'ancien nom occupé.
        (self.frappes.lock().unwrap_or_else(PoisonError::into_inner)).clear();
        let Some(tenu) = tenu else {
            return;
        };
        let (frappes, reveil) = (Arc::clone(&self.frappes), Mutex::new(reveil));
        let porte = nom(&self.dossier, tenu).and_then(|n| {
            let porte = Porte::ouvrir_pour(&n, move |flux| {
                servir(flux, &frappes, || {
                    (reveil.lock().unwrap_or_else(PoisonError::into_inner))();
                });
            });
            if porte.is_none() {
                crate::dire!("[Glucose] attention : la porte de ce document ne s'ouvre pas ({n})");
            }
            porte
        });
        self.tenu = Some((tenu.to_path_buf(), porte));
    }

    /// Une autre fenêtre a-t-elle frappé depuis la dernière fois ? Se lit une fois, et lui répond.
    pub fn a_ete_demandee(&self) -> bool {
        let frappes =
            std::mem::take(&mut *self.frappes.lock().unwrap_or_else(PoisonError::into_inner));
        for vu in &frappes {
            let _ = vu.send(());
        }
        !frappes.is_empty()
    }
}

impl Drop for Attention {
    fn drop(&mut self) {
        self.tenir(None, || {});
    }
}

impl crate::app::GlucoseApp {
    /// **Chaque tour** : tient la porte de ce que cette fenêtre écrit — un document, un brouillon,
    /// ou, encore vierge, le dossier des brouillons où le sien naîtra (🐞 208) — et, si une autre a
    /// frappé, fait clignoter la barre des tâches (sans voler le focus) et le dit.
    pub(crate) fn suivre_l_attention(&mut self) {
        // Une fenêtre qui se ferme ne tient plus rien : une relance ne doit pas lui rendre la main.
        let tenu = (!self.ui.fermer_la_fenetre).then(|| {
            let ecriture = self.disque.ecriture.as_ref();
            ecriture.map_or_else(|| self.disque.brouillons.clone(), |e| e.chemin.clone())
        });
        let reveil = self.lancement.reveil.clone();
        self.disque.attention.tenir(tenu.as_deref(), move || {
            if let Some(proxy) = &reveil {
                let _ = proxy.send_event(());
            }
        });
        // Qui se lance maintenant trouvera quelqu'un qui répond (🐞 493).
        self.lancement.tour = None;
        if !self.disque.attention.a_ete_demandee() {
            return;
        }
        if let Some(fenetre) = self.window.as_ref() {
            fenetre.request_user_attention(Some(winit::window::UserAttentionType::Informational));
        }
        let nomme = self.disque.ecriture.as_ref().filter(|e| !e.brouillon);
        let dit = match nomme.and_then(|e| e.chemin.file_stem()) {
            Some(nom) => format!(
                "Une autre fenêtre de Glucose a voulu ouvrir « {} » : c'est ici qu'il s'écrit",
                nom.to_string_lossy()
            ),
            None => "Glucose est déjà ouvert : c'est cette fenêtre".to_string(),
        };
        self.ui.ajouter_au_toast(dit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ga-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Attend au plus deux secondes que `fait` devienne vrai ; rend le temps qu'il a fallu.
    fn attendre(fait: &AtomicBool) -> Option<Duration> {
        let debut = Instant::now();
        while !fait.load(Ordering::SeqCst) {
            if debut.elapsed() > Duration::from_secs(2) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Some(debut.elapsed())
    }

    fn tenue(d: &Path, doc: &Path) -> (Attention, Arc<AtomicBool>) {
        let reveils = Arc::new(AtomicBool::new(false));
        let r = Arc::clone(&reveils);
        let mut a = Attention::nouveau(d.to_path_buf());
        a.tenir(Some(doc), move || r.store(true, Ordering::SeqCst));
        (a, reveils)
    }

    /// **La prise d'une épreuve tient dans le chemin qu'un Mac accepte** : 103 octets, dont son dossier temporaire prend déjà
    /// 49. Trop longue, elle ne s'ouvrait pas, et l'épreuve attendait une frappe qui ne pouvait pas venir.
    #[cfg(unix)]
    #[test]
    fn la_prise_d_une_epreuve_tient_dans_le_chemin_d_un_mac() {
        let d = crate::chemins::dossier_hors_lancement().join(crate::chemins::ATTENTION);
        let prise = PathBuf::from(nom(&d, &d.join("a.glucose")).expect("un nom"));
        let a_nous = prise.strip_prefix(std::env::temp_dir()).expect("dedans");
        assert!(49 + a_nous.as_os_str().len() <= 103, "{}", a_nous.display());
    }

    /// **La porte réveille la boucle dès qu'on frappe**, sans guet : bien avant le demi-seconde
    /// du fichier-signal d'avant, et la demande se lit une fois.
    #[test]
    fn test_56_frapper_reveille_la_boucle_sans_guet() {
        let d = dossier("frapper");
        let doc = d.join("doc.glucose");
        let (a, reveils) = tenue(&d, &doc);
        assert!(!a.a_ete_demandee(), "personne n'a frappé");
        assert!(prevenir(&d, &doc), "la porte répond");
        let delai = attendre(&reveils).expect("la boucle n'a pas été réveillée");
        assert!(delai < Duration::from_millis(250), "réveillée en {delai:?}");
        assert!(a.a_ete_demandee());
        assert!(!a.a_ete_demandee(), "la demande se lit une fois");
        drop(a);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Une porte par document** : frapper à celle d'un autre ne réveille personne.
    #[test]
    fn test_56_la_porte_d_un_autre_document_n_est_pas_la_notre() {
        let d = dossier("autre");
        let (a, reveils) = tenue(&d, &d.join("a.glucose"));
        assert!(!prevenir(&d, &d.join("b.glucose")), "personne ne tient b");
        assert!(attendre(&reveils).is_none(), "a n'a pas été réveillée");
        assert!(!a.a_ete_demandee());
        drop(a);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Changer de document ferme la porte de l'ancien** : y frapper ne répond plus, et une
    /// autre fenêtre peut la prendre ; fermer l'application la ferme aussi.
    #[test]
    fn test_56_changer_de_document_ferme_l_ancienne_porte() {
        let d = dossier("changer");
        let (a_doc, b_doc) = (d.join("a.glucose"), d.join("b.glucose"));
        let (mut a, reveils) = tenue(&d, &a_doc);
        a.tenir(Some(&b_doc), || {});
        assert!(!prevenir(&d, &a_doc), "l'ancienne porte est fermée");
        let (autre, autres_reveils) = tenue(&d, &a_doc);
        assert!(prevenir(&d, &a_doc), "une autre fenêtre la tient");
        assert!(attendre(&autres_reveils).is_some());
        assert!(
            !reveils.load(Ordering::SeqCst),
            "l'ancienne fenêtre n'est pas réveillée"
        );
        a.tenir(None, || {});
        assert!(!prevenir(&d, &b_doc), "ne plus rien tenir ferme la porte");
        drop((a, autre));
        assert!(!prevenir(&d, &a_doc), "fermer l'application ferme sa porte");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Une fenêtre figée ne passe pas pour prévenue** : son fil de porte entend, sa boucle ne
    /// voit rien ; dès qu'elle voit, celle qui frappe le sait (🐞 208).
    #[test]
    fn test_208_seule_la_boucle_repond_a_une_frappe() {
        let d = dossier("vu");
        let doc = d.join("doc.glucose");
        let (a, reveils) = tenue(&d, &doc);
        assert!(!demander(&d, &doc, Duration::from_millis(200)), "figée");
        assert!(a.a_ete_demandee(), "elle le voit en revenant");

        reveils.store(false, Ordering::SeqCst);
        let (d2, doc2) = (d.clone(), doc.clone());
        let frappe = std::thread::spawn(move || demander(&d2, &doc2, Duration::from_secs(10)));
        attendre(&reveils).expect("réveillée");
        assert!(a.a_ete_demandee());
        assert!(frappe.join().unwrap(), "la boucle a vu");
        drop(a);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Une fenêtre qui lâche ce qu'elle tient libère qui y frappait** : il l'apprend tout de
    /// suite, sans épuiser sa patience.
    #[test]
    fn test_208_lacher_un_document_libere_qui_y_frappait() {
        let d = dossier("lache");
        let doc = d.join("doc.glucose");
        let (mut a, reveils) = tenue(&d, &doc);
        let (dit, entendu) = channel();
        let (d2, doc2) = (d.clone(), doc.clone());
        std::thread::spawn(move || dit.send(demander(&d2, &doc2, Duration::from_secs(60))));
        attendre(&reveils).expect("réveillée");
        a.tenir(None, || {});
        assert_eq!(entendu.recv_timeout(FIGEE), Ok(false), "libéré, pas vu");
        drop(a);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Une porte fermée ne retient personne**, même quand un visiteur d'avant y est encore
    /// branché : sous Windows, le nom reste alors occupé, et la frappe suivante attendait sans fin.
    #[test]
    fn test_209_une_porte_fermee_ne_retient_personne() {
        let d = dossier("fermee");
        let doc = d.join("doc.glucose");
        let (mut a, _reveils) = tenue(&d, &doc);
        let mut reste = dire_a_la_porte(&d, &doc, ATTENTE).expect("la porte répond");
        assert!(a_repondu(&mut BufReader::new(&mut reste)));
        a.tenir(None, || {});
        // Sur un fil : sans sa garde, la frappe ne finirait pas.
        let (dit, entendu) = channel();
        let (d2, doc2) = (d.clone(), doc.clone());
        std::thread::spawn(move || dit.send(prevenir(&d2, &doc2)));
        assert_eq!(
            entendu.recv_timeout(FIGEE),
            Ok(false),
            "personne ne la tient"
        );
        drop((reste, a));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Attendre la fin d'un Glucose ne le dérange pas** (🐞 209) ; sans personne, rien à attendre.
    #[test]
    fn test_209_attendre_ne_frappe_pas() {
        let d = dossier("attente");
        let doc = d.join("doc.glucose");
        assert!(!attendre_la_fin(&d, &doc), "personne ne tient ce document");
        let (a, reveils) = tenue(&d, &doc);
        let (d2, doc2) = (d.clone(), doc.clone());
        let attente = std::thread::spawn(move || attendre_la_fin(&d2, &doc2));
        assert!(attendre(&reveils).is_none(), "la boucle dort");
        assert!(!a.a_ete_demandee(), "personne n'a frappé");
        assert!(!attente.is_finished(), "l'autre vit : on attend");
        drop(a);
        let _ = std::fs::remove_dir_all(&d);
    }
}
