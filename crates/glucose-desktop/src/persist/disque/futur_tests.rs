//! **🐞 97 : une version plus ancienne ne recouvre jamais le travail d'une plus récente** (fiche
//! 324).
//!
//! Chaque geste s'écrit au plus petit schéma qui le dit. Une version qui ne connaissait pas celui
//! d'un geste rejouait l'histoire jusqu'à lui, puis écrivait un instantané de cet état ancien :
//! le travail plus récent était recouvert sans un mot. La loi : l'en-tête dit le plus haut schéma
//! écrit (toute version d'avant le refuse), un geste trop récent arrête l'ouverture, et rien ne
//! s'écrit après un rejeu incomplet. Ces épreuves passent par la vraie application.

use super::tests::{application, dossier, image_suivante, rouvrir};
use glucose_core::persist::container::entete_du_schema;
use glucose_core::persist::histoire::{self, geste::Geste, nature};
use glucose_core::persist::{DOCUMENT_VERSION, LIBRE_DEPUIS};
use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::types::Annotation;
use std::path::{Path, PathBuf};

/// Un texte au schéma le plus ancien (sa largeur est la sienne), ou libre (schéma 9).
pub(super) fn poser(app: &mut crate::app::GlucoseApp, id: &str, libre_ici: bool) {
    let b = app.store.project.active_board_id.clone();
    let mut t = Annotation::text(id, 0.0, 0.0, "un texte");
    if let Annotation::Text { libre, .. } = &mut t {
        *libre = libre_ici;
    }
    app.store.add_annotation(&b, t);
    image_suivante(app);
}

fn entete(chemin: &Path) -> [u8; 4] {
    let o = std::fs::read(chemin).unwrap();
    [o[8], o[9], o[10], o[11]]
}

/// Un document enregistré et fermé, d'un geste au schéma le plus ancien.
pub(super) fn document(d: &Path) -> PathBuf {
    let chemin = d.join("futur.glucose");
    let mut app = application(d);
    app.save_to(chemin.clone());
    poser(&mut app, "ancien", false);
    assert!(app.fermer_le_document());
    chemin
}

/// Ajoute une entrée à la suite de l'histoire, chaînée comme le scribe l'aurait fait.
pub(super) fn ajouter(chemin: &Path, nature: u8, contenu: &[u8]) {
    let mut o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    let mut octets = std::fs::read(chemin).unwrap();
    octets.truncate(usize::try_from(o.fin).unwrap());
    octets.extend(o.chaine.encadrer(nature, contenu));
    std::fs::write(chemin, octets).unwrap();
}

/// Rouvre, et exige le refus, sans un octet changé, même après un geste et une fermeture.
fn exiger_le_refus(d: &Path, chemin: &Path, mots: &str) {
    let avant = std::fs::read(chemin).unwrap();
    let mut autre = rouvrir(d, chemin);
    let toast = autre.ui.current_toast.as_ref().expect("l'ouverture parle");
    assert!(toast.message.contains(mots), "{}", toast.message);
    assert_ne!(
        autre.project_path.as_deref(),
        Some(chemin),
        "le fichier n'est pas adopté"
    );
    poser(&mut autre, "apres", false);
    let _ = autre.fermer_le_document();
    drop(autre);
    assert!(
        std::fs::read(chemin).unwrap() == avant,
        "le fichier, octet pour octet"
    );
}

/// **Un geste qu'une version encore en usage ne saurait pas lire monte l'en-tête**, avant de
/// s'écrire ; un geste au schéma le plus ancien le laisse ouvert à toutes.
#[test]
fn test_un_geste_neuf_monte_l_en_tete_et_l_ancien_le_laisse() {
    let d = dossier("futur-entete");
    let chemin = d.join("entete.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    poser(&mut app, "ancien", false);
    assert_eq!(
        entete(&chemin),
        [3, 0, 0, 0],
        "au schéma le plus ancien, la v3"
    );
    poser(&mut app, "libre", true);
    assert_eq!(
        entete(&chemin),
        entete_du_schema(LIBRE_DEPUIS),
        "un texte libre : le 9"
    );
    poser(&mut app, "encore", false);
    assert_eq!(
        entete(&chemin),
        entete_du_schema(LIBRE_DEPUIS),
        "il ne redescend jamais"
    );
    assert!(app.fermer_le_document());
    drop(app);
    let relu = rouvrir(&d, &chemin);
    assert_eq!(
        relu.project_path.as_deref(),
        Some(chemin.as_path()),
        "cette version le lit"
    );
}

/// **Un en-tête qui dit un schéma du futur** : refusé, sans un octet changé.
#[test]
fn test_un_en_tete_du_futur_est_refuse_sans_etre_touche() {
    let d = dossier("futur-dit");
    let chemin = document(&d);
    let mut octets = std::fs::read(&chemin).unwrap();
    octets[8..12].copy_from_slice(&entete_du_schema(DOCUMENT_VERSION + 1));
    std::fs::write(&chemin, octets).unwrap();
    exiger_le_refus(&d, &chemin, "mets Glucose à jour");
}

/// **Un geste du futur derrière un en-tête qui ne le dit pas** (un fichier d'une version d'avant
/// cette loi) : l'ouverture s'arrête avant tout rejeu, sans un octet changé.
#[test]
fn test_un_geste_du_futur_arrete_l_ouverture_sans_rien_ecrire() {
    let d = dossier("futur-geste");
    let chemin = document(&d);
    let mut contenu = (DOCUMENT_VERSION + 1).to_le_bytes().to_vec();
    contenu.extend([0u8; 24]);
    ajouter(&chemin, nature::GESTE, &contenu);
    exiger_le_refus(&d, &chemin, "mets Glucose à jour");
}

/// **Un geste qui ne se rejoue pas** (il retire un nœud qui n'existe pas) : le document s'ouvre
/// tel qu'avant lui, mais rien ne s'écrit dans le fichier — ni instantané, ni geste.
#[test]
fn test_rien_ne_s_ecrit_apres_un_rejeu_incomplet() {
    let d = dossier("futur-rejeu");
    let chemin = document(&d);
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    let board = o.projet.active_board_id.clone();
    let fantome = Annotation::text("fantome", 0.0, 0.0, "jamais posé");
    let g = Geste {
        instant: 0,
        auteur: 0,
        transaction: Transaction {
            edits: vec![Edit::Annotation {
                board,
                slot: Slot::removed(0, fantome),
            }],
        },
    };
    ajouter(&chemin, nature::GESTE, &histoire::contenu_geste(&g));
    let avant = std::fs::read(&chemin).unwrap();
    let mut autre = rouvrir(&d, &chemin);
    let toast = autre.ui.current_toast.as_ref().expect("l'ouverture parle");
    assert!(
        toast.message.contains("juste avant l'endroit abîmé"),
        "{}",
        toast.message
    );
    assert!(
        toast.message.contains("dans un nouveau fichier"),
        "{}",
        toast.message
    );
    poser(&mut autre, "apres", false);
    let _ = autre.fermer_le_document();
    drop(autre);
    assert!(
        std::fs::read(&chemin).unwrap() == avant,
        "le fichier, octet pour octet"
    );
}

/// **🐞 302 : un document qui se déploierait en un téraoctet ne s'ouvre pas**, le dit, et reste intact. Ce n'est pas un
/// document abîmé, qui s'ouvrirait à son dernier geste lisible et se recouvrirait ensuite.
#[test]
fn deploye_302_un_document_trop_grand_se_refuse_et_reste_intact() {
    let d = dossier("deploye-302");
    let chemin = document(&d);
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    let tableau = o.projet.active_board_id.clone();
    let texte = |plus: &str| {
        Some(Box::new(Annotation::text(
            "t",
            0.0,
            0.0,
            "long ".repeat(200) + plus,
        )))
    };
    let geste = |apres| {
        histoire::contenu_geste(&Geste {
            instant: 1,
            auteur: 1,
            transaction: Transaction {
                edits: vec![Edit::Annotation {
                    board: tableau.clone(),
                    slot: Slot {
                        index: 0,
                        before: texte(""),
                        after: apres,
                    },
                }],
            },
        })
    };
    // Deux gestes qui ne diffèrent que par la longueur de leur après : ce qui la précède leur est commun.
    let (un, deux) = (geste(texte("a")), geste(texte("bc")));
    let commun = un.iter().zip(&deux).take_while(|(a, b)| a == b).count();
    let mut w = glucose_core::persist::bytes::Writer::new();
    w.uvarint(1 << 40);
    w.uvarint(100 << 1 | 1);
    w.uvarint(0);
    let piege = [&un[..commun], &w.into_bytes()].concat();
    ajouter(&chemin, nature::GESTE, &piege);
    exiger_le_refus(&d, &chemin, "plus de mémoire");
}
