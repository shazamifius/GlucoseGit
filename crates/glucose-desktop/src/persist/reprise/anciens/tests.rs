//! **Trois brouillons, un lancement** (fiche 743) : un se rouvre, les autres sont dans la liste, et ce qui n'est pas entier attend.

use crate::app::GlucoseApp;
use crate::persist::close::tests::fermer;
use crate::persist::disque::tests::{dossier, image_suivante, noter};
use crate::persist::documents::les_documents;
use std::path::{Path, PathBuf};

fn chez(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(d);
    app.guetter_les_chutes();
    app
}

/// Un travail sans nom laissé par un plantage ; rend son brouillon.
fn plantage(d: &Path, id: &str) -> PathBuf {
    let mut app = chez(d);
    noter(&mut app, id, "sans nom");
    image_suivante(&mut app);
    let la = app.disque.ecriture.as_ref().map(|e| e.chemin.clone());
    drop(app);
    std::thread::sleep(std::time::Duration::from_millis(15));
    la.expect("un brouillon")
}

fn porte(d: &Path, chemin: &Path, id: &str) -> bool {
    let app = crate::persist::disque::tests::rouvrir(d, chemin);
    let b = &app.store.project.active_board_id;
    app.store.project.annotation(b, id).is_some()
}

#[test]
fn anciens_743_ils_se_rangent_sous_leur_date_et_restent_entiers() {
    let d = dossier("anciens-743");
    for id in ["a", "b", "c"] {
        plantage(&d, id);
    }
    let mut app = chez(&d);
    app.retrouver_le_travail(None);
    assert!(app.project_path.is_none(), "le dernier se rouvre");
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("2 anciens travaux sans nom"), "{dit}");
    let documents = app.disque.documents.clone();
    assert!(fermer(&mut app));
    drop(app);
    assert!(les_documents(&d.join("brouillons")).is_empty());
    let ranges = les_documents(&documents);
    assert_eq!(ranges.len(), 3, "{ranges:?}");
    for id in ["a", "b", "c"] {
        assert!(ranges.iter().any(|r| porte(&d, r, id)), "{id}");
    }
}

/// **Ce qui n'est pas entier, tenu ailleurs, ou tombé ne bouge pas.** Chacun seul, à côté du plus récent, qui se rouvre.
#[test]
fn anciens_743_ce_qui_attend_reste_brouillon() {
    for cas in ["frappe", "attente", "tenu", "tombe"] {
        let d = dossier(&format!("anciens-743-{cas}"));
        let ancien = plantage(&d, "ancien");
        let frappe = crate::persist::scribe::chemin_de_saisie(&d.join("brouillons"), &ancien);
        let attente = crate::persist::scribe::abri::chemin_des_textes(&frappe);
        let mut ailleurs = None;
        match cas {
            "frappe" => std::fs::write(&frappe, b"ce qu'on tapait").unwrap(),
            "attente" => std::fs::write(attente, b"ce que le disque refusait").unwrap(),
            "tenu" => {
                let mut o = std::fs::OpenOptions::new();
                ailleurs = Some(crate::persist::verrou::ouvrir_seul(&mut o, &ancien).unwrap());
            }
            _ => std::fs::write(
                d.join("en-ouverture.txt"),
                format!("{}\n", ancien.display()),
            )
            .unwrap(),
        }
        plantage(&d, "recent");
        let date = std::fs::metadata(&ancien).unwrap().modified().unwrap();
        let mut app = chez(&d);
        // Directement : au lancement, un brouillon tenu n'arrive pas jusqu'ici.
        let n = app.ranger_les_anciens(&[(date, ancien.clone())]);
        assert_eq!((n, ancien.exists()), (0, true), "{cas}");
        assert!(les_documents(&app.disque.documents).is_empty(), "{cas}");
        drop(ailleurs);
    }
}
