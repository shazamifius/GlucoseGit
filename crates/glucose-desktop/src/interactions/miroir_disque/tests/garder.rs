//! « Garder ses photos dans le document » (fiches 504 et 512), sur de vrais fichiers.

use super::*;
use crate::commandes::Commande;
use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};
use crate::persist::objets::Source;

/// Garde, et attend que le dossier soit lu et le document écrit.
fn garder(app: &mut GlucoseApp) {
    assert!(app.executer(Commande::GarderLesPhotos));
    attendre(app);
    image_suivante(app);
}

/// Lâche ce dossier et le choisit, sans y entrer. Rend le tableau qu'il montre.
fn lache_et_choisit(app: &mut GlucoseApp, dossier: &Path) -> String {
    app.drop_files(&[dossier.to_path_buf()]);
    let ici = app.store.active_board_id().to_string();
    let f = app.store.board(&ici).expect("ici").folders[0].clone();
    app.store.clear_selection();
    app.store.selected_folder_ids.push(f.id);
    f.child_board_id
}

/// La clé de la seule photo de ce tableau.
fn cle(app: &GlucoseApp, tableau: &str) -> String {
    let b = app.store.board(tableau).expect("le dossier");
    assert_eq!(b.images.len(), 1);
    b.images[0].src.clone().expect("sa clé")
}

fn lue(app: &GlucoseApp, tableau: &str) -> Option<Vec<u8>> {
    app.disque.objets.lire(&cle(app, tableau))
}

fn dit(app: &GlucoseApp) -> String {
    let toast = app.ui.current_toast.as_ref();
    toast.map(|t| t.message.clone()).unwrap_or_default()
}

/// **De bout en bout** : la photo du miroir s'écrit dans le fichier, le dossier du disque part, et le
/// document rouvert la montre encore. Son chemin n'y reste pas.
#[test]
fn garder_504_le_dossier_parti_le_document_garde_ses_photos() {
    let bac = Bac::garni("garder");
    let d = dossier("garder-504");
    let fichier = d.join("garde.glucose");
    let mut app = application(&d);
    app.save_to(fichier.clone());
    lache_et_entre(&mut app, &bac.0);
    image_suivante(&mut app);
    let ici = app.store.active_board_id().to_string();
    let photo = bac.0.join("photo.png").to_string_lossy().into_owned();
    let octets = std::fs::read(&photo).expect("la photo");
    assert_eq!(cle(&app, &ici), photo, "le témoin : liée");
    garder(&mut app);
    let gardee = cle(&app, &ici);
    assert!(app.disque.objets.est_scellee(&gardee), "elle est entrée");
    assert!(!gardee.contains(&*bac.0.to_string_lossy()), "{gardee}");
    assert!(!app.s_applique(Commande::GarderLesPhotos), "c'est fait");
    // Rendu au disque d'un seul Ctrl+Z, il se garde encore.
    assert!(app.executer(Commande::Annuler));
    assert_eq!(cle(&app, &ici), photo);
    assert!(app.s_applique(Commande::GarderLesPhotos), "rendu");
    garder(&mut app);
    // Le disque change : ce dossier ne le suit plus.
    let avant = contenu(&app);
    bac.png("tard.png");
    revenir(&mut app);
    assert_eq!(contenu(&app), avant);
    assert!(app.fermer_le_document());
    drop(app);
    drop(bac);
    let relu = rouvrir(&d, &fichier);
    assert_eq!(lue(&relu, &ici).as_deref(), Some(&octets[..]));
}

/// **Gardée, rendue au disque, puis retouchée là-bas** (🐞 242) : le dossier montre le fichier
/// d'aujourd'hui, et le garder encore l'enregistre ; la photo d'alors reste sous le geste d'alors.
#[test]
fn garder_512_la_photo_changee_apres_un_ctrl_z_se_voit_et_s_enregistre() {
    let bac = Bac::garni("garder-512");
    let d = dossier("garder-512");
    let fichier = d.join("garde.glucose");
    let mut app = application(&d);
    app.save_to(fichier.clone());
    lache_et_entre(&mut app, &bac.0);
    let ici = app.store.active_board_id().to_string();
    let photo = bac.0.join("photo.png");
    let ancienne = std::fs::read(&photo).expect("la photo");
    garder(&mut app);
    assert!(app.executer(Commande::Annuler));
    image_suivante(&mut app);
    bac.png_de("photo.png", 9, 9);
    let neuve = std::fs::read(&photo).expect("la photo retouchée");
    assert!(app.executer(Commande::Retablir));
    assert!(
        lue(&app, &ici) == Some(ancienne),
        "refaire rend celle d'alors"
    );
    assert!(app.executer(Commande::Annuler));
    revenir(&mut app);
    assert!(lue(&app, &ici) == Some(neuve.clone()), "l'ancienne se voit");
    garder(&mut app);
    assert!(app.fermer_le_document());
    drop(app);
    drop(bac);
    let relu = rouvrir(&d, &fichier);
    assert!(lue(&relu, &ici) == Some(neuve), "l'ancienne s'enregistre");
}

/// **Sans être entré dans le dossier** : la commande s'offre dès qu'il est posé, le lit, et garde ce
/// qu'elle a lu ; un `Ctrl+Z` le rend au disque, déjà lu.
#[test]
fn garder_512_un_dossier_jamais_ouvert_se_garde() {
    let bac = Bac::garni("garder-ferme");
    let d = dossier("garder-512-ferme");
    let mut app = application(&d);
    app.save_to(d.join("ferme.glucose"));
    let dedans = lache_et_choisit(&mut app, &bac.0);
    assert!(app.s_applique(Commande::GarderLesPhotos), "tout de suite");
    garder(&mut app);
    assert!(app.disque.objets.est_scellee(&cle(&app, &dedans)));
    assert!(dit(&app).contains("1 photo(s)"), "{}", dit(&app));
    assert!(!app.s_applique(Commande::GarderLesPhotos), "c'est fait");
    // Un collage, entre-temps, fait relire ce qui est d'ici.
    app.reconnaitre_ce_qui_est_d_ici();
    assert!(app.executer(Commande::Annuler));
    assert!(app.s_applique(Commande::GarderLesPhotos), "rendu");
    let liee = cle(&app, &dedans);
    assert!(
        matches!(app.disque.objets.source(&liee), Some(Source::Dehors(_))),
        "au disque de nouveau"
    );
}

/// **Un dossier sans photo le dit**, reste un miroir, et ne se propose plus ; parti, il le dit aussi.
#[test]
fn garder_512_un_dossier_sans_photo_le_dit() {
    let bac = Bac::neuf("garder-vide");
    bac.ecrit("notes.md", b"# Mes notes");
    let mut app = app();
    let dedans = lache_et_choisit(&mut app, &bac.0);
    garder(&mut app);
    assert!(dit(&app).contains("aucune photo"), "{}", dit(&app));
    assert!(
        app.est_un_dossier_d_ici(&dedans),
        "il suit encore le disque"
    );
    assert!(!app.s_applique(Commande::GarderLesPhotos));
    bac.png("tard.png");
    let garni = Bac::garni("garder-parti");
    let mut app = self::app();
    lache_et_entre(&mut app, &garni.0);
    drop(garni);
    garder(&mut app);
    assert!(dit(&app).contains("ne se lit pas"), "{}", dit(&app));
}

/// **Un disque qui dort ne fige rien** : le tube nommé fait attendre qui l'ouvre, comme un partage
/// réseau. La commande rend la main pendant que le dossier se lit encore.
#[cfg(unix)]
#[test]
fn garder_512_le_dossier_se_lit_sur_un_fil_a_part() {
    let bac = Bac::garni("garder-tube");
    let tube = bac.0.join("tube.png");
    let fait = std::process::Command::new("mkfifo").arg(&tube).status();
    assert!(fait.is_ok_and(|s| s.success()), "un tube nommé");
    let mut app = app();
    lache_et_choisit(&mut app, &bac.0);
    // Personne n'ouvre le tube avant qu'on le dise — ou cinq secondes : figée, l'épreuve tombe.
    let (dire, ouvrir) = std::sync::mpsc::channel::<()>();
    let fige = std::thread::spawn(move || {
        let trop_tard = ouvrir.recv_timeout(std::time::Duration::from_secs(5));
        std::thread::spawn(
            move || while std::fs::OpenOptions::new().write(true).open(&tube).is_ok() {},
        );
        trop_tard.is_err()
    });
    assert!(app.s_applique(Commande::GarderLesPhotos));
    assert!(app.executer(Commande::GarderLesPhotos));
    let _ = dire.send(());
    assert!(
        !fige.join().expect("le fil"),
        "le fil de l'image a attendu le disque"
    );
    assert!(app.miroirs.lit(), "la lecture est en route");
    assert!(dit(&app).starts_with("Lecture de"), "{}", dit(&app));
    attendre(&mut app);
    assert!(dit(&app).contains("1 photo(s)"), "{}", dit(&app));
}

/// **Le dossier d'un autre appareil ne se propose pas**, lu ou non, et la commande n'en lit rien.
#[test]
fn garder_504_le_dossier_d_un_autre_ne_se_propose_pas() {
    for lu in [true, false] {
        let bac = Bac::garni("garder-autre");
        let mut app = app();
        match lu {
            true => lache_et_entre(&mut app, &bac.0),
            false => drop(lache_et_choisit(&mut app, &bac.0)),
        }
        assert!(app.s_applique(Commande::GarderLesPhotos));
        let mut projet = app.store.project.clone();
        projet.active_board_id = projet.boards[0].id.clone();
        let dossier = projet.boards[0].folders[0].id.clone();
        let mut chez_lui = self::app();
        chez_lui.store.load_project(projet);
        chez_lui.store.selected_folder_ids.push(dossier.clone());
        assert!(!chez_lui.s_applique(Commande::GarderLesPhotos));
        chez_lui.garder_les_photos();
        assert!(!chez_lui.miroirs.lit(), "rien ne se lit chez l'autre");
        chez_lui.store.try_enter_folder(&dossier).expect("on entre");
        assert!(!chez_lui.s_applique(Commande::GarderLesPhotos));
    }
}
