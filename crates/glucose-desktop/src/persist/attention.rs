//! **Ramener la fenêtre qui tient le document** (🐞 56, fiche 289 ; sa porte, fiche 386).
//!
//! Une fenêtre qui trouve un document tenu par une autre ne peut pas l'ouvrir ; se taire
//! laisserait croire qu'il ne s'est rien passé. Elle **frappe à la porte** de ce document : la
//! fenêtre qui l'écrit tient une porte locale à son nom — une prise Unix sous Linux et macOS,
//! un tuyau nommé sous Windows, la même que celle des agents (`agents::porte`) — et une connexion
//! suffit : elle demande l'attention de l'utilisateur (la barre des tâches clignote, sans voler
//! le focus). Le système réveille la porte à la connexion : aucun fil ne guette, rien ne
//! tourne tant que personne ne frappe (avant le 16/12, un fichier-signal relu toutes les 500 ms).

use crate::agents::porte::{self, Porte};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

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

/// **Frappe à la porte de la fenêtre qui tient ce document** ; vrai si elle a répondu.
pub fn demander(dossier: &Path, document: &Path) -> bool {
    nom(dossier, document).is_some_and(|n| porte::connecter(&n).is_ok())
}

/// La porte d'une application : le document qu'elle tient et sa porte, et si on a frappé.
#[derive(Debug)]
pub struct Attention {
    pub dossier: PathBuf,
    tenu: Option<(PathBuf, Option<Porte>)>,
    demandee: Arc<AtomicBool>,
}

impl Attention {
    pub fn nouveau(dossier: PathBuf) -> Self {
        Self {
            dossier,
            tenu: None,
            demandee: Arc::default(),
        }
    }

    /// Dit quel document cette fenêtre tient (aucun : `None`). Changer de document ferme la
    /// porte de l'ancien et ouvre celle du nouveau ; `reveil` sort la boucle de son sommeil
    /// quand on frappe.
    pub fn tenir(&mut self, document: Option<&Path>, reveil: impl Fn() + Send + 'static) {
        if self.tenu.as_ref().map(|t| t.0.as_path()) == document {
            return;
        }
        self.tenu = None;
        let Some(doc) = document else {
            return;
        };
        let (demandee, reveil) = (Arc::clone(&self.demandee), Mutex::new(reveil));
        let porte = nom(&self.dossier, doc).and_then(|n| {
            let porte = Porte::ouvrir_pour(&n, move |_flux| {
                demandee.store(true, Ordering::SeqCst);
                (reveil.lock().unwrap_or_else(PoisonError::into_inner))();
            });
            if porte.is_none() {
                crate::dire!("[Glucose] attention : la porte de ce document ne s'ouvre pas ({n})");
            }
            porte
        });
        self.tenu = Some((doc.to_path_buf(), porte));
    }

    /// Une autre fenêtre a-t-elle frappé depuis la dernière fois ? Se lit une fois.
    pub fn a_ete_demandee(&self) -> bool {
        self.demandee.swap(false, Ordering::SeqCst)
    }
}

impl crate::app::GlucoseApp {
    /// **Chaque tour** : dit au guetteur le document que cette fenêtre écrit, et si une autre
    /// a frappé, fait clignoter la barre des tâches (sans voler le focus) et le dit.
    pub(crate) fn suivre_l_attention(&mut self) {
        let tenu = self
            .disque
            .ecriture
            .as_ref()
            .filter(|e| !e.brouillon)
            .map(|e| e.chemin.clone());
        let reveil = self.lancement.reveil.clone();
        self.disque.attention.tenir(tenu.as_deref(), move || {
            if let Some(proxy) = &reveil {
                let _ = proxy.send_event(());
            }
        });
        if !self.disque.attention.a_ete_demandee() {
            return;
        }
        if let Some(fenetre) = self.window.as_ref() {
            fenetre.request_user_attention(Some(winit::window::UserAttentionType::Informational));
        }
        let nom = tenu
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.ui.ajouter_au_toast(format!(
            "Une autre fenêtre de Glucose a voulu ouvrir « {nom} » : c'est ici qu'il s'écrit"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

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

    /// **La porte réveille la boucle dès qu'on frappe**, sans guet : bien avant le demi-seconde
    /// du fichier-signal d'avant, et la demande se lit une fois.
    #[test]
    fn test_56_frapper_reveille_la_boucle_sans_guet() {
        let d = dossier("frapper");
        let doc = d.join("doc.glucose");
        let (a, reveils) = tenue(&d, &doc);
        assert!(!a.a_ete_demandee(), "personne n'a frappé");
        assert!(demander(&d, &doc), "la porte répond");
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
        assert!(!demander(&d, &d.join("b.glucose")), "personne ne tient b");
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
        assert!(!demander(&d, &a_doc), "l'ancienne porte est fermée");
        let (autre, autres_reveils) = tenue(&d, &a_doc);
        assert!(demander(&d, &a_doc), "une autre fenêtre la tient");
        assert!(attendre(&autres_reveils).is_some());
        assert!(
            !reveils.load(Ordering::SeqCst),
            "l'ancienne fenêtre n'est pas réveillée"
        );
        a.tenir(None, || {});
        assert!(!demander(&d, &b_doc), "ne plus rien tenir ferme la porte");
        drop((a, autre));
        assert!(!demander(&d, &a_doc), "fermer l'application ferme sa porte");
        let _ = std::fs::remove_dir_all(&d);
    }
}
