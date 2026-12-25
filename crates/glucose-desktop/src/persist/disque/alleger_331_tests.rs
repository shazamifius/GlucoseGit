//! **Alléger le fichier** (fiche 331) : le scribe récrit le document à
//! côté, compare, range l'original entier, puis prend le neuf à sa place. Un geste tapé pendant
//! se retrouve dans le neuf ; ses images se lisent, avant comme après la réouverture ; une
//! récriture qui ne dit pas la même chose ne remplace rien ; un fichier qui ne s'écrit pas sur
//! place ne s'allège pas.

use super::tests::{application, dossier, image_suivante, noter, png, rouvrir};
use crate::app::GlucoseApp;
use glucose_core::persist::histoire;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) fn ranges(d: &Path) -> Vec<Vec<u8>> {
    let Ok(lus) = std::fs::read_dir(d.join("brouillons").join("recuperation")) else {
        return Vec::new();
    };
    lus.flatten()
        .map(|e| std::fs::read(e.path()).unwrap())
        .collect()
}

fn message(app: &GlucoseApp) -> String {
    app.ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default()
}

/// Les images suivantes, jusqu'à la réponse du scribe.
pub(super) fn attendre(app: &mut GlucoseApp) {
    let debut = Instant::now();
    while app.disque.allegement.is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(30),
            "le scribe répond"
        );
        app.consigner();
        app.suivre_l_allegement();
        std::thread::sleep(Duration::from_millis(2));
    }
    image_suivante(app);
}

/// Un document nommé : des textes, des instantanés posés à la main entre des caméras qui bougent
/// — ce que l'allègement replace —, puis une image scellée, qui change donc de place. Rend l'application, le chemin et la
/// clé de l'image avec ses octets.
pub(super) fn un_document(d: &Path, nom: &str) -> (GlucoseApp, PathBuf, (String, Vec<u8>)) {
    let chemin = d.join(nom);
    let source = png(d, "photo.png", 120);
    let octets = std::fs::read(&source).unwrap();
    let mut app = application(d);
    app.save_to(chemin.clone());
    for i in 0..12 {
        noter(
            &mut app,
            &format!("t{i}"),
            "une idée parmi d'autres, assez longue",
        );
        image_suivante(&mut app);
        let b = &mut app.store.project.boards[0];
        b.viewport.x = f64::from(i) * 10.0;
        let e = app.disque.ecriture.as_mut().unwrap();
        e.instantane(&app.store.project);
        image_suivante(&mut app);
    }
    // Après ce qui rapetisse : l'image change de place dans le fichier allégé.
    app.importer_des_fichiers(std::slice::from_ref(&source));
    image_suivante(&mut app);
    let cle = super::tests::cle_posee(&app, &source);
    std::fs::remove_file(&source).unwrap();
    (app, chemin, (cle, octets))
}

/// **Tout est gardé, et un geste tapé pendant se retrouve dans le fichier neuf, rouvert** : le
/// scribe est retenu, l'allègement demandé, un texte posé ; relâché, il récrit, compare, range,
/// remplace, puis écrit le texte à la suite du neuf. L'original est rangé entier ; l'image se lit
/// dans le neuf tout de suite et après réouverture ; le message dit avant, après, et où.
#[test]
fn test_331_alleger_garde_tout_et_un_geste_tape_pendant_se_retrouve() {
    let d = dossier("alleger-331");
    let (mut app, chemin, (cle, octets)) = un_document(&d, "lourd.glucose");
    let original = std::fs::read(&chemin).unwrap();

    let relache = app.disque.ecriture.as_ref().unwrap().retenir();
    app.alleger_le_fichier();
    noter(&mut app, "pendant", "tapé pendant l'allègement");
    app.consigner();
    relache.send(()).unwrap();
    attendre(&mut app);

    let dit = message(&app);
    assert!(
        dit.contains("est allégé") && dit.contains("gardé dans"),
        "{dit}"
    );
    assert_eq!(
        ranges(&d),
        vec![original.clone()],
        "l'original, rangé entier"
    );
    let neuf = std::fs::metadata(&chemin).unwrap().len();
    assert!(neuf < original.len() as u64, "{} → {neuf}", original.len());
    assert_eq!(
        app.disque.objets.lire(&cle).as_deref(),
        Some(&octets[..]),
        "l'image se lit à sa nouvelle place"
    );
    noter(&mut app, "apres", "écrit après l'allègement");
    image_suivante(&mut app);
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert!(
        o.abimees.is_empty() && o.fin_ignoree == 0,
        "le neuf suit sa chaîne"
    );

    assert!(app.fermer_le_document());
    let autre = rouvrir(&d, &chemin);
    assert_eq!(autre.store.project, app.store.project, "rouvert, le même");
    let ids: Vec<String> = autre.store.project.boards[0]
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect();
    assert!(ids.contains(&"pendant".to_string()), "{ids:?}");
    assert_eq!(autre.disque.objets.lire(&cle).as_deref(), Some(&octets[..]));
}

/// **Un fichier déjà allégé ne se remplace pas** : la seconde fois, sa récriture n'est pas plus
/// légère — pas un octet ne change, aucune seconde copie n'est rangée, aucun voisin ne traîne, et
/// le message le dit.
#[test]
fn test_331_un_fichier_deja_allege_ne_change_pas() {
    let d = dossier("alleger-331-deja");
    let (mut app, chemin, _) = un_document(&d, "deja.glucose");
    app.alleger_le_fichier();
    attendre(&mut app);
    assert!(message(&app).contains("est allégé"), "{}", message(&app));
    let allege = std::fs::read(&chemin).unwrap();
    app.ui.current_toast = None;
    app.alleger_le_fichier();
    attendre(&mut app);
    let dit = message(&app);
    assert!(
        dit.contains("déjà léger") && dit.contains("rien n'a changé"),
        "{dit}"
    );
    assert_eq!(
        std::fs::read(&chemin).unwrap(),
        allege,
        "pas un octet ne change"
    );
    assert_eq!(ranges(&d).len(), 1, "aucune seconde copie");
    let restes = std::fs::read_dir(&d)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(restes, 0, "aucun voisin ne traîne");
}

/// **Rien ne remplace l'original sans la comparaison** : un fichier récrit déchiré (l'épreuve le
/// demande par le nom du document) est refusé ; l'original reste à l'octet près, rien n'est
/// rangé, aucun voisin ne traîne, et l'écriture continue dans l'original.
#[test]
fn test_331_une_recriture_qui_differe_ne_remplace_rien() {
    let d = dossier("alleger-331-dechire");
    let (mut app, chemin, _) = un_document(&d, "a-dechirer.glucose");
    let original = std::fs::read(&chemin).unwrap();
    app.alleger_le_fichier();
    attendre(&mut app);
    let dit = message(&app);
    assert!(dit.contains("n'a pas été allégé"), "{dit}");
    assert_eq!(
        std::fs::read(&chemin).unwrap(),
        original,
        "l'original, intact"
    );
    assert!(ranges(&d).is_empty(), "rien n'est rangé");
    let restes: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(restes.is_empty(), "aucun voisin ne traîne : {restes:?}");
    noter(&mut app, "ensuite", "l'écriture continue");
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    let autre = rouvrir(&d, &chemin);
    assert_eq!(autre.store.project, app.store.project);
}

/// **Un fichier en lecture seule ne s'allège pas** (la loi de la fiche 327) : le message le dit,
/// pas un octet ne change, rien n'est rangé.
#[test]
fn test_331_un_fichier_en_lecture_seule_ne_s_allege_pas() {
    let d = dossier("alleger-331-lecture-seule");
    let (app, chemin, _) = un_document(&d, "fige.glucose");
    let mut app = app;
    assert!(app.fermer_le_document());
    let mut droits = std::fs::metadata(&chemin).unwrap().permissions();
    droits.set_readonly(true);
    std::fs::set_permissions(&chemin, droits).unwrap();
    let original = std::fs::read(&chemin).unwrap();
    let mut autre = rouvrir(&d, &chemin);
    assert!(
        autre.disque.intouchable.is_some(),
        "il ne s'écrit pas sur place"
    );
    autre.alleger_le_fichier();
    attendre(&mut autre);
    let dit = message(&autre);
    assert!(dit.contains("ne s'écrit pas sur place"), "{dit}");
    assert_eq!(std::fs::read(&chemin).unwrap(), original);
    assert!(ranges(&d).is_empty());
}

/// 🐞 328 — **un texte en cours de frappe confié dans le même tour qu'un allègement** s'accroche au fichier neuf : Glucose tué net
/// juste après, il revient.
#[test]
fn frappe_328_elle_suit_le_fichier_allege() {
    let d = dossier("frappe-328");
    let (mut app, chemin, _) = un_document(&d, "lourd.glucose");
    let relache = app.disque.ecriture.as_ref().unwrap().retenir();
    app.start_text_edit("t11".into(), "une idée".into());
    let taper = crate::interactions::text_edit::keys::Command::Insert(" que je tape".into());
    app.apply_text_command(taper, false);
    app.consigner();
    app.alleger_le_fichier();
    relache.send(()).unwrap();
    // Sans une touche de plus : elle la confierait de nouveau.
    let debut = Instant::now();
    while app.disque.allegement.is_some() {
        assert!(debut.elapsed() < Duration::from_secs(30));
        app.suivre_l_allegement();
        std::thread::sleep(Duration::from_millis(2));
    }
    app.disque
        .ecriture
        .as_ref()
        .unwrap()
        .synchroniser()
        .unwrap();
    // Tué net : rien ne se ferme.
    std::mem::forget(app);
    let copie = d.join("tue.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    let ou = |c: &Path| crate::persist::scribe::chemin_de_saisie(&d.join("brouillons"), c);
    std::fs::copy(ou(&chemin), ou(&copie)).unwrap();
    let relue = rouvrir(&d, &copie);
    let tape = relue.editing_session.as_ref().map(|s| s.buffer.clone());
    assert!(
        tape.is_some_and(|t| t.contains("que je tape")),
        "elle revient"
    );
}
