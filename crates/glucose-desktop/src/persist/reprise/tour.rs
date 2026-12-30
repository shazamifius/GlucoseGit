//! **🐞 493 — un seul lancement décide à la fois.**
//!
//! Deux Glucose lancés presque ensemble (un double-clic de trop) se croisaient : le second demandait qui tient le document
//! avant que le premier l'ait pris, ou frappait avant que sa porte existe ([`super::super::attention`]). Il ouvrait alors une
//! fenêtre vide, qui disait le document déjà ouvert.
//!
//! Un lancement prend donc son tour **avant** de décider ([`super::seconde::decider`]), et le rend quand sa porte est ouverte :
//! le suivant trouve toujours soit personne, soit quelqu'un qui répond. C'est un verrou du système : il réveille celui qui
//! attend, et se rend seul si le premier tombe. Rien n'y est écrit.

use crate::chemins;
use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

/// Le tour d'un lancement : le lâcher le rend.
#[derive(Debug)]
pub struct Tour(File);

impl Tour {
    /// **Attend son tour**, au plus `patience` : un lancement figé ne doit empêcher personne d'ouvrir. `None` : le tour n'est
    /// pas venu, ou ce disque ne connaît pas les verrous. Le lancement continue sans lui.
    pub fn prendre(dossier: &Path, patience: Duration) -> Option<Self> {
        std::fs::create_dir_all(dossier).ok()?;
        let fichier = (OpenOptions::new().create(true).truncate(false).write(true))
            .open(dossier.join(chemins::LANCEMENT))
            .ok()?;
        // Sur un fil : un verrou du système n'a pas d'attente à durée bornée. Venu trop tard, le tour se rend tout seul.
        let (dit, venu) = channel();
        std::thread::spawn(move || {
            if fichier.lock().is_ok() {
                let _ = dit.send(Self(fichier));
            }
        });
        venu.recv_timeout(patience).ok()
    }
}

/// Le rendre, et pas seulement fermer : un programme lancé à cet instant tient une copie du fichier (🐞 441).
impl Drop for Tour {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::super::seconde::{decider, Lancement};
    use super::*;
    use crate::epreuve::Dossier;
    use crate::persist::disque::tests::{application, image_suivante, noter};

    const LONGUE: Duration = Duration::from_secs(10);
    const COURTE: Duration = Duration::from_millis(200);

    /// **Le second est lancé avant que le premier ait rien ouvert** : il attend, puis lui rend la main.
    #[test]
    fn bug_493_deux_lancements_ensemble_n_ouvrent_qu_une_fenetre() {
        let d = Dossier::nouveau("493");
        let chemin = d.join("carnet.glucose");
        let tour = Tour::prendre(&d, LONGUE);
        assert!(tour.is_some(), "personne d'autre ne se lance");

        let (chez, demande) = (d.to_path_buf(), Some(chemin.clone()));
        let second = std::thread::spawn(move || {
            let tour = Tour::prendre(&chez, LONGUE);
            (tour.is_some(), decider(&chez, demande, LONGUE))
        });
        std::thread::sleep(COURTE);
        assert!(!second.is_finished(), "il attend son tour");

        let mut app = application(&d);
        app.disque.attention.dossier = d.join(chemins::ATTENTION);
        app.lancement.tour = tour;
        noter(&mut app, "c1", "une idée");
        app.save_to(chemin.clone());
        image_suivante(&mut app);
        while !second.is_finished() {
            app.suivre_l_attention();
            std::thread::sleep(Duration::from_millis(2));
        }
        let rendu = (true, Lancement::RendreLaMain(chemin));
        assert_eq!(second.join().unwrap(), rendu);
    }

    /// Un lancement figé n'empêche pas d'ouvrir ; le tour lâché revient au suivant, même après une attente abandonnée.
    #[test]
    fn bug_493_un_lancement_fige_n_empeche_pas_d_ouvrir() {
        let d = Dossier::nouveau("493");
        let fige = Tour::prendre(&d, LONGUE);
        assert!(fige.is_some());
        let debut = std::time::Instant::now();
        assert!(Tour::prendre(&d, COURTE).is_none(), "le tour est pris");
        assert!(
            debut.elapsed() < LONGUE / 2,
            "il n'attend pas pour toujours"
        );
        drop(fige);
        assert!(Tour::prendre(&d, LONGUE).is_some(), "le tour est rendu");
    }
}
