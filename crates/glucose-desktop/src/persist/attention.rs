//! **Ramener la fenêtre qui tient le document** (🐞 56, fiche 289).
//!
//! Une fenêtre qui trouve un document tenu par une autre ne peut pas l'ouvrir ; se taire
//! laisserait croire qu'il ne s'est rien passé. Elle dépose donc un **signal** — un fichier vide,
//! nommé par le chemin du document — dans le dossier de l'application ; la fenêtre qui tient le
//! document le trouve, le retire, et demande l'attention de l'utilisateur (la barre des tâches
//! clignote, sans voler le focus). Retirer le fichier est l'accusé : un seul lecteur le gagne.
//!
//! Sans socket ni dépendance, donc pareil sous Linux, Mac et Windows. Un fil de fond le guette,
//! pour que la boucle d'images ne se réveille que le jour où quelqu'un frappe à la porte.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Le guet : assez vif pour qu'un clic sur un document tenu se sente répondu, assez lent pour
/// ne rien coûter — un `remove_file` par demi-seconde, sur un fil qui dort le reste du temps.
const GUET: Duration = Duration::from_millis(500);

/// Le fichier-signal d'un document : son nom dérive du chemin canonique (FNV-1a, écrit ici
/// plutôt que `DefaultHasher`, dont rien ne promet qu'il soit pareil d'une version à l'autre —
/// deux Glucose de versions différentes doivent se comprendre).
pub fn signal(dossier: &Path, document: &Path) -> PathBuf {
    let canonique = std::fs::canonicalize(document).unwrap_or_else(|_| document.to_path_buf());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for octet in canonique.to_string_lossy().bytes() {
        h = (h ^ u64::from(octet)).wrapping_mul(0x0100_0000_01b3);
    }
    dossier.join(format!("{h:016x}.signal"))
}

/// Frappe à la porte de la fenêtre qui tient ce document.
pub fn demander(dossier: &Path, document: &Path) {
    let _ = std::fs::create_dir_all(dossier);
    let _ = std::fs::write(signal(dossier, document), b"");
}

/// Quelqu'un a-t-il frappé ? Retirer le signal est la réponse : vrai pour un seul lecteur.
pub fn relever(dossier: &Path, document: &Path) -> bool {
    std::fs::remove_file(signal(dossier, document)).is_ok()
}

/// Le guetteur d'une application : le document qu'elle tient, et si on l'a demandé.
#[derive(Debug)]
pub struct Attention {
    pub dossier: PathBuf,
    tenu: Arc<Mutex<Option<PathBuf>>>,
    demandee: Arc<AtomicBool>,
    fil_lance: bool,
}

impl Attention {
    pub fn nouveau(dossier: PathBuf) -> Self {
        Self {
            dossier,
            tenu: Arc::default(),
            demandee: Arc::default(),
            fil_lance: false,
        }
    }

    /// Dit au guetteur quel document cette fenêtre tient (aucun : `None`). Le fil naît à la
    /// première fois qu'il y en a un ; `reveil` sort la boucle de son sommeil.
    pub fn tenir(&mut self, document: Option<&Path>, reveil: impl Fn() + Send + 'static) {
        {
            let mut tenu = self.tenu.lock().unwrap_or_else(PoisonError::into_inner);
            if tenu.as_deref() == document {
                return;
            }
            *tenu = document.map(Path::to_path_buf);
        }
        if document.is_some() && !self.fil_lance {
            self.fil_lance = true;
            let (dossier, tenu, demandee) = (
                self.dossier.clone(),
                Arc::clone(&self.tenu),
                Arc::clone(&self.demandee),
            );
            let _ = std::thread::Builder::new()
                .name("glucose-attention".into())
                .spawn(move || {
                    // Seul le guetteur tient encore `tenu` quand l'application a disparu.
                    while Arc::strong_count(&tenu) > 1 {
                        std::thread::sleep(GUET);
                        let doc = tenu.lock().unwrap_or_else(PoisonError::into_inner).clone();
                        if doc.is_some_and(|d| relever(&dossier, &d)) {
                            demandee.store(true, Ordering::SeqCst);
                            reveil();
                        }
                    }
                });
        }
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

    fn dossier(nom: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("glucose-attention-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// **Un signal ne se lit qu'une fois, et seulement pour son document.**
    #[test]
    fn test_un_signal_ne_se_relit_pas_et_ne_sert_qu_a_son_document() {
        let d = dossier("une-fois");
        let (a, b) = (d.join("a.glucose"), d.join("b.glucose"));
        assert!(!relever(&d, &a), "personne n'a frappé");
        demander(&d, &a);
        assert!(
            !relever(&d, &b),
            "le signal d'un autre document n'est pas le nôtre"
        );
        assert!(relever(&d, &a));
        assert!(
            !relever(&d, &a),
            "retirer le signal est l'accusé : un seul lecteur"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Le guetteur tient la porte** : le signal déposé pour le document tenu est vu, la
    /// boucle réveillée, et la demande se lit une fois.
    #[test]
    fn test_le_guetteur_voit_la_demande_et_reveille_la_boucle() {
        let d = dossier("guet");
        let doc = d.join("doc.glucose");
        let reveils = Arc::new(AtomicBool::new(false));
        let r = Arc::clone(&reveils);
        let mut a = Attention::nouveau(d.clone());
        a.tenir(Some(&doc), move || r.store(true, Ordering::SeqCst));
        demander(&d, &doc);
        let debut = std::time::Instant::now();
        while !reveils.load(Ordering::SeqCst) && debut.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            reveils.load(Ordering::SeqCst),
            "la boucle n'a pas été réveillée"
        );
        assert!(a.a_ete_demandee());
        assert!(!a.a_ete_demandee(), "la demande se lit une fois");
        let _ = std::fs::remove_dir_all(&d);
    }
}
