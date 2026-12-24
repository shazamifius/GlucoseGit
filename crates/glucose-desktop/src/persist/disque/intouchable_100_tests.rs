//! **🐞 100 : un document qu'on ne peut pas écrire sur place n'a pas de chemin où enregistrer**
//! (fiche 327 ; les épreuves, 11/12 7 h 10). Ctrl+S copiait le brouillon par-dessus un
//! document dont un geste ne se rejoue pas : ce que le fichier gardait après lui était perdu.

use super::futur_tests::{ajouter, document, poser};
use super::tests::{application, dossier, image_suivante, rouvrir};
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, geste::Geste, nature};
use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::types::Annotation;
use std::path::Path;

/// Un geste qui ne se rejoue pas (il retire un nœud jamais posé), puis du travail après lui.
fn abimer(chemin: &Path) {
    let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    let board = o.projet.active_board_id.clone();
    let geste = |edit| Geste {
        instant: 0,
        auteur: 0,
        transaction: Transaction { edits: vec![edit] },
    };
    let fantome = Annotation::text("fantome", 0.0, 0.0, "jamais posé");
    let apres = Annotation::text("apres-lui", 0.0, 0.0, "le travail d'après");
    for edit in [
        Edit::Annotation {
            board: board.clone(),
            slot: Slot::removed(0, fantome),
        },
        Edit::Annotation {
            board,
            slot: Slot::inserted(1, apres),
        },
    ] {
        ajouter(
            chemin,
            nature::GESTE,
            &histoire::contenu_geste(&geste(edit)),
        );
    }
}

fn empreinte(chemin: &Path) -> [u8; 32] {
    sha256(&std::fs::read(chemin).unwrap())
}

/// Le message reste jusqu'au geste (aucune minuterie), et dit s'il est au jaune d'alerte.
fn reste(app: &crate::app::GlucoseApp) -> (bool, bool) {
    let t = app.ui.current_toast.as_ref().expect("l'ouverture parle");
    (t.vie == crate::ui::toast::Vie::JusquAuGeste, t.alerte)
}

/// Ctrl+S après un rejeu incomplet ne change pas un octet de l'original : il demande un nom, et
/// le travail fait après se retrouve dans le fichier nommé.
#[test]
fn ctrl_s_ne_recouvre_pas_un_document_qui_ne_se_rejoue_pas() {
    let d = dossier("intouchable-100");
    let chemin = document(&d);
    abimer(&chemin);
    let avant = empreinte(&chemin);
    let mut app = rouvrir(&d, &chemin);
    assert_eq!(
        reste(&app),
        (true, true),
        "il reste, au jaune : ce sont ses données"
    );
    poser(&mut app, "fait-apres", false);
    let nomme = d.join("nomme.glucose");
    crate::dialogue::epreuve::choisir(Some(vec![nomme.clone()]));
    app.save_project();
    app.suivre_les_fichiers_choisis();
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    drop(app);
    assert_eq!(empreinte(&chemin), avant, "l'original, octet pour octet");
    let relu = rouvrir(&d, &nomme);
    let b = &relu.store.project.active_board_id;
    assert!(
        relu.store.project.annotation(b, "fait-apres").is_some(),
        "le travail fait après est dans le fichier nommé"
    );
}

/// Même choisi exprès, son chemin refuse d'être recouvert.
#[test]
fn enregistrer_sous_son_propre_nom_est_refuse() {
    let d = dossier("intouchable-100-sous");
    let chemin = document(&d);
    abimer(&chemin);
    let avant = empreinte(&chemin);
    let mut app = rouvrir(&d, &chemin);
    poser(&mut app, "fait-apres", false);
    app.save_to(chemin.clone());
    let dit = app
        .ui
        .current_toast
        .as_ref()
        .expect("il parle")
        .message
        .clone();
    assert!(dit.contains("autre nom"), "{dit}");
    drop(app);
    assert_eq!(empreinte(&chemin), avant);
}

fn brouillons(d: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(d.join("brouillons"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "glucose"))
        .collect();
    v.sort();
    v
}

/// Un brouillon abîmé rouvert deux fois ne laisse pas deux brouillons de plus : rangé entier dès
/// que son remplaçant naît, il ne se rouvre plus. Le message de la reprise se lit.
#[test]
fn un_brouillon_abime_rouvert_deux_fois() {
    let d = dossier("intouchable-100-brouillon");
    let abime = d.join("brouillons").join("abime.glucose");
    std::fs::create_dir_all(d.join("brouillons")).unwrap();
    std::fs::copy(document(&d), &abime).unwrap();
    abimer(&abime);
    let avant = empreinte(&abime);
    for tour in 0..2 {
        let mut app = application(&d);
        app.retrouver_le_travail(None);
        // Le premier tour rouvre l'abîmé, au jaune ; le second, le brouillon sain qui l'a remplacé.
        assert_eq!(
            reste(&app),
            (true, tour == 0),
            "il reste, au jaune : ce sont ses données"
        );
        let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
        if tour == 0 {
            let dit = dit.unwrap_or_default();
            assert!(
                dit.contains("une partie est abîmée"),
                "il dit pourquoi, simplement : {dit}"
            );
        }
        app.ui.current_toast = None; // lu : ce qui suit se dit seul
        poser(&mut app, &format!("tour-{tour}"), false);
        image_suivante(&mut app);
        if tour == 0 {
            let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
            assert!(
                dit.unwrap_or_default().contains("gardé entier"),
                "il dit où"
            );
            assert!(reste(&app).0, "son adresse se lit : elle reste");
        }
        assert!(app.fermer_le_document());
    }
    assert_eq!(brouillons(&d).len(), 1, "{:?}", brouillons(&d));
    let ranges: Vec<_> = std::fs::read_dir(d.join("brouillons").join("recuperation"))
        .unwrap()
        .flatten()
        .map(|e| empreinte(&e.path()))
        .collect();
    assert!(ranges.contains(&avant), "rangé entier, jamais effacé");
}

/// **Rangé, un brouillon abîmé garde ses photos lisibles**, et le neuf les prend : il se rangeait pendant que le neuf y lisait.
#[test]
fn un_brouillon_abime_se_range_avec_ses_photos() {
    use super::tests::{cle_posee, png};
    let d = dossier("intouchable-100-photos");
    let photo = png(&d, "photo.png", 90);
    let octets = std::fs::read(&photo).unwrap();
    let mut app = application(&d);
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    image_suivante(&mut app);
    let cle = cle_posee(&app, &photo);
    let abime = app.disque.ecriture.as_ref().unwrap().chemin.clone();
    assert!(app.fermer_le_document());
    drop(app);
    std::fs::remove_file(&photo).unwrap();
    abimer(&abime);
    let mut app = application(&d);
    app.retrouver_le_travail(None);
    poser(&mut app, "neuf", false);
    image_suivante(&mut app);
    assert!(!abime.exists(), "rangé");
    assert_eq!(app.disque.objets.lire(&cle).as_ref(), Some(&octets));
    let neuf = app.disque.ecriture.as_ref().unwrap().chemin.clone();
    assert!(app.fermer_le_document());
    let mut o = std::fs::File::open(&neuf).unwrap();
    let o = histoire::ouvrir(&mut o).unwrap();
    assert!(o.liens.contains_key(&cle), "et dans le neuf");
}

/// **Renommer un document qui ne s'écrit pas sur place n'efface pas l'ancien** : lui seul a ce qui ne se montre pas.
#[test]
fn renommer_un_document_abime_garde_l_ancien() {
    let d = dossier("intouchable-100-renommer");
    let chemin = document(&d);
    abimer(&chemin);
    let avant = empreinte(&chemin);
    let mut app = rouvrir(&d, &chemin);
    poser(&mut app, "neuf", false);
    app.consigner();
    app.renommer_le_document(&chemin, "Autre");
    assert_eq!(empreinte(&chemin), avant);
    assert!(d.join("Autre.glucose").exists());
}
