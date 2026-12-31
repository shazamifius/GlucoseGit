//! Un fichier du disque ne se lit que si la main d'ici l'a posé : par un document reçu, par un
//! dossier, par un document de Tauri. Le canevas partagé a la sienne (`collaborer::photos`).

use super::est_dans;
use crate::app::GlucoseApp;
use crate::persist::disque::tests::{
    application, cle_posee, dossier, image_suivante, png, rouvrir,
};
use crate::persist::objets::Source;
use crate::ui::question::Reponse;
use glucose_core::types::BoardImage;
use std::path::Path;

fn cle(chemin: &Path) -> String {
    chemin.to_string_lossy().into_owned()
}

/// Pose un nœud qui nomme ce fichier, sans que la main d'ici l'ait déposé.
fn nommer(app: &mut GlucoseApp, chemin: &Path) {
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("nommee", 5000.0, 5000.0, 80.0, 60.0);
    img.src = Some(cle(chemin));
    app.store.add_image(&board, img);
}

/// **Un document reçu qui nomme un fichier d'ici ne le lit pas** : ouvert, regardé, enregistré, il
/// ne porte pas ses octets. La photo reste à sa place, introuvable, et se retrouve à la main.
#[test]
fn ici_1_un_document_recu_ne_lit_pas_le_fichier_qu_il_nomme() {
    let d = dossier("ici-document-recu");
    let (temoin, posee) = (png(&d, "temoin.png", 7), png(&d, "posee.png", 9));
    let document = d.join("recu.glucose");
    let mut app = application(&d);
    app.save_to(document.clone());
    nommer(&mut app, &temoin);
    app.drop_files(std::slice::from_ref(&posee));
    image_suivante(&mut app);
    assert!(
        app.disque.objets.est_scellee(&cle_posee(&app, &posee)),
        "le témoin du dépôt"
    );
    drop(app);

    let mut app = rouvrir(&d, &document);
    app.sceller_ce_qui_attend();
    image_suivante(&mut app);
    let objets = std::sync::Arc::clone(&app.disque.objets);
    assert_eq!(objets.source(&cle(&temoin)), None);
    assert_eq!(objets.lire(&cle(&temoin)), None, "ni lu");
    assert_eq!(objets.debut(&cle(&temoin), 4), None, "ni regardé");
    let octets = std::fs::read(&temoin).expect("le témoin");
    let porte = |document: &Path| {
        let tout = std::fs::read(document).expect("le document");
        tout.windows(octets.len()).any(|f| f == octets)
    };
    assert!(!porte(&document), "ni scellé");

    app.renderer.magasin.echoue(cle(&temoin));
    let board = app.store.project.active_board_id.clone();
    let nommee = app
        .store
        .image(&board, "nommee")
        .expect("à sa place")
        .clone();
    let cadre = app.renderer.magasin.cadre(&nommee);
    assert_eq!(cadre.texte, "Introuvable : temoin.png");
    app.store.selected_image_ids = vec!["nommee".to_string()].into();
    assert!(app.s_applique(crate::commandes::Commande::RetrouverLeFichier));
    app.relier_au_fichier(&board, "nommee", &temoin);
    image_suivante(&mut app);
    assert!(
        objets.est_scellee(&cle_posee(&app, &temoin)),
        "choisi à la main, il entre"
    );
    assert!(porte(&document));
}

/// **Un dossier que cet appareil n'a pas posé ne se lit pas** ; posé ici, il se relit au lancement
/// suivant, et ses photos se montrent sans se sceller.
#[test]
fn ici_2_un_dossier_ne_se_lit_que_la_ou_il_a_ete_pose() {
    let d = dossier("ici-dossier");
    let bac = d.join("bac");
    std::fs::create_dir_all(&bac).expect("le dossier");
    let photo = png(&bac, "photo.png", 3);
    let document = d.join("dossier.glucose");
    let ouvrir = |poste: &str, neuf: bool| {
        let mut app = application(&d);
        app.disque.dossiers_poses = d.join(poste);
        match neuf {
            true => {
                app.save_to(document.clone());
                app.drop_files(std::slice::from_ref(&bac));
            }
            false => app.open_from(document.clone()),
        }
        while app.store.miroir_ouvert().is_some() {
            app.store.exit_folder();
        }
        let id = app.store.active_board().expect("ici").folders[0].id.clone();
        app.store.try_enter_folder(&id).expect("on entre");
        app.lire_le_miroir_ou_l_on_entre();
        app
    };
    let mut app = ouvrir("chez-lui.txt", true);
    app.attendre_les_miroirs();
    image_suivante(&mut app);
    let dehors = Some(Source::Dehors(photo.clone()));
    assert_eq!(app.disque.objets.source(&cle(&photo)), dehors);
    app.store.exit_folder();
    app.save_to(document.clone());
    drop(app);

    let mut ailleurs = ouvrir("ailleurs.txt", false);
    assert!(!ailleurs.miroirs.lit(), "rien ne part lire le disque");
    assert_eq!(ailleurs.disque.objets.source(&cle(&photo)), None);
    ailleurs.sceller_ce_qui_attend();
    image_suivante(&mut ailleurs);
    assert!(!ailleurs.disque.objets.est_scellee(&cle(&photo)));
    drop(ailleurs);

    let mut app = ouvrir("chez-lui.txt", false);
    assert_eq!(
        app.disque.objets.source(&cle(&photo)),
        dehors,
        "dès l'ouverture"
    );
    assert!(app.miroirs.lit(), "et le dossier se relit");
    app.attendre_les_miroirs();
}

/// Un sous-dossier d'un dossier posé se lit ; un voisin, ou un chemin qui remonte, non.
#[test]
fn ici_3_un_sous_dossier_suit_son_dossier() {
    let poses = ["/a/b"];
    assert!(est_dans("/a/b", &poses));
    assert!(est_dans("/a/b/c", &poses));
    assert!(!est_dans("/a/bc", &poses));
    assert!(!est_dans("/a", &poses));
    assert!(!est_dans("/a/b/../c", &poses));
    assert!(!est_dans("/a/b", &[]));
}

/// **Un document de Tauri ne fait lire que son dossier `objects/`** : le chemin qu'il nomme reste à
/// retrouver à la main.
#[test]
fn ici_4_un_document_de_tauri_ne_lit_que_ses_objets() {
    use crate::tauri::localiser;
    use glucose_core::persist::tauri::projet::Provenance::Chemin;
    let d = dossier("ici-tauri");
    std::fs::create_dir_all(d.join("objects")).expect("objects");
    let objet = png(&d.join("objects"), "o.png", 1);
    let voisin = png(&d, "voisin.png", 2);
    let ou = |c: &str| localiser(&Chemin(c.to_string()), Some(&d), None);
    assert_eq!(ou("objects/o.png"), Some(objet));
    assert_eq!(ou(&cle(&voisin)), None, "absolu");
    assert_eq!(ou("voisin.png"), None, "à côté");
    std::fs::create_dir_all(d.join("autre")).expect("un voisin");
    png(&d.join("autre"), "o.png", 3);
    assert_eq!(ou("autre/o.png"), None, "un autre dossier");
    assert_eq!(ou("objects/../voisin.png"), None, "en remontant");
}

/// **Une tuile venue d'ailleurs demande avant de montrer son fichier**, avec son chemin entier ; un
/// programme ou un chemin de réseau ne s'ouvre pas du tout. Posée ici, elle ne demande rien.
#[test]
fn ici_6_une_tuile_d_ailleurs_demande() {
    let d = dossier("ici-tuile");
    let mut app = application(&d);
    app.disque.dossiers_poses = d.join("poses.txt");
    let absent = cle(&d.join("nulle-part").join("a.zip"));
    let questionne = |app: &mut GlucoseApp, chemin: &str| {
        app.ouvrir_la_tuile(chemin);
        let (q, _) = app.ui.question.take()?;
        assert!(q.texte.contains(chemin), "le chemin entier");
        assert_eq!(q.choix[q.focus].1, Reponse::Annuler, "Annuler d'abord");
        Some(q.choix.len())
    };
    assert_eq!(questionne(&mut app, &absent), Some(2), "elle demande");
    app.repondre_a_la_tuile(&absent, Reponse::Annuler);
    assert_eq!(questionne(&mut app, &absent), Some(2), "et redemande");
    app.repondre_a_la_tuile(&absent, Reponse::Oui);
    assert_eq!(questionne(&mut app, &absent), None, "accordé une fois");
    let dans = |nom: &str| cle(&d.join(nom));
    for refusee in [
        dans("a.exe"),
        dans("A.LNK"),
        dans("a.bat. "),
        dans("a.desktop"),
        dans("userSetup.py"),
        dans("a\".zip"),
        "\\\\serveur\\partage\\a.zip".to_string(),
        "//serveur/partage/a.zip".to_string(),
        "smb://serveur/a.zip".to_string(),
        "a.zip".to_string(),
        String::new(),
    ] {
        assert_eq!(questionne(&mut app, &refusee), Some(1), "{refusee}");
        app.repondre_a_la_tuile(&refusee, Reponse::Oui);
        assert_eq!(questionne(&mut app, &refusee), Some(1), "{refusee}");
    }
    let posee = dans("nulle-part/ici.exe");
    app.retenir_une_tuile_posee(&posee);
    assert_eq!(questionne(&mut app, &posee), None, "posée ici");
}

/// **Posé dans un document, un fichier ne l'est pas dans un autre** : la photo et la vidéo du premier,
/// nommées dans le second, n'y sont ni lues ni servies. Le document renommé garde les siennes, et
/// celui qui les colle ailleurs les y pose.
#[test]
fn ici_9_ce_qui_est_pose_ne_vaut_que_dans_son_document() {
    let d = dossier("ici-documents");
    let (photo, film) = (png(&d, "photo.png", 7), png(&d, "film.png", 9));
    let (a, b) = (d.join("a.glucose"), d.join("b.glucose"));
    let mut app = application(&d);
    app.disque.videos_posees = d.join("videos.txt");
    app.disque.dossiers_poses = d.join("dossiers.txt");
    let nommer_le_film = |app: &mut GlucoseApp| {
        let board = app.store.project.active_board_id.clone();
        let mut img = BoardImage::new("film", 900.0, 0.0, 80.0, 60.0);
        (img.src, img.video.a_cote) = (Some(cle(&film)), true);
        img.is_video = true;
        app.store.add_image(&board, img);
    };
    let sert = |app: &GlucoseApp| {
        let registre = app.registre(&app.disque.videos_posees);
        crate::app::collaborer::videos_posees::tranche(&registre, &cle(&film), 0).is_some()
    };
    app.drop_files(std::slice::from_ref(&photo));
    app.retenir_une_video_posee(&cle(&film));
    nommer_le_film(&mut app);
    assert!(sert(&app), "avant tout fichier");
    app.save_to(a.clone());
    image_suivante(&mut app);
    assert!(app.disque.objets.est_scellee(&cle_posee(&app, &photo)) && sert(&app));

    app.adopter_un_document_vierge();
    nommer(&mut app, &photo);
    nommer_le_film(&mut app);
    app.save_to(b.clone());
    image_suivante(&mut app);
    app.sceller_ce_qui_attend();
    for c in [&photo, &film] {
        assert_eq!(app.disque.objets.source(&cle(c)), None, "{c:?}");
    }
    assert!(!sert(&app), "le film de l'autre document");

    app.open_from(a.clone());
    let dehors = Some(Source::Dehors(film.clone()));
    assert_eq!(app.disque.objets.source(&cle(&film)), dehors, "rouvert");
    let c = d.join("c.glucose");
    app.changer_le_nom_du_document(c.clone());
    assert!(sert(&app), "renommé");
    drop(app);
    let mut app = rouvrir(&d, &c);
    app.disque.videos_posees = d.join("videos.txt");
    app.reconnaitre_ce_qui_est_d_ici();
    assert_eq!(app.disque.objets.source(&cle(&film)), dehors, "et rouvert");
}

/// **Tué à n'importe quel octet, Glucose garde le nœud de la photo qu'il vient de recevoir** : le geste qui la pose s'écrit avant
/// ses octets (🐞 562). Le document coupé partout rend la photo entière, ou son nœud et son nom, qui se dit « Introuvable ».
/// Dès qu'un octet de la photo y est, son nœud y est.
#[test]
fn ici_10_une_photo_posee_puis_glucose_tue() {
    let d = dossier("ici-tue");
    let photo = png(&d, "photo.png", 7);
    let document = d.join("vivant.glucose");
    let mut app = application(&d);
    app.save_to(document.clone());
    let avant = std::fs::read(&document).expect("lu").len();
    app.drop_files(std::slice::from_ref(&photo));
    image_suivante(&mut app);
    let entier = std::fs::read(&document).expect("lu");
    assert!(entier.starts_with(&entier[..avant]) && entier.len() > avant);
    drop(app);
    std::fs::remove_file(&photo).expect("et le fichier a disparu depuis");
    let (mut entieres, mut nommees) = (0, 0);
    for fin in (avant..=entier.len()).rev() {
        use glucose_core::persist::histoire;
        let Ok(ouvert) = histoire::ouvrir(&mut std::io::Cursor::new(&entier[..fin])) else {
            continue;
        };
        let images: Vec<_> = ouvert.projet.toutes_les_images().collect();
        assert!(
            ouvert.objets.is_empty() || images.len() == 1,
            "coupé à {fin}"
        );
        for img in images {
            let src = img.src.as_deref().expect("une clé");
            let scelle = (ouvert.liens.get(src)).and_then(|e| ouvert.objets.get(e));
            if scelle.is_some_and(|t| t.longueur > 0) {
                entieres += 1;
            } else {
                assert_eq!(ouvert.noms.retenu(src), Some("photo.png"), "coupé à {fin}");
                nommees += 1;
            }
        }
    }
    assert!(entieres > 0, "entier, il la porte");
    assert!(nommees > 0, "coupé avant elle, son nœud le dit");
}

/// **Ce qui entre au document se montre** : un fichier posé ici qui n'est ni une image ni une vidéo
/// ne se scelle pas.
#[test]
fn ici_7_seul_ce_qui_se_montre_entre_au_document() {
    let d = dossier("ici-montre");
    let texte = d.join("texte.png");
    std::fs::write(&texte, b"rien qu'un texte").expect("un fichier");
    let mut app = application(&d);
    app.save_to(d.join("a.glucose"));
    let posee = app.disque.objets.poser_un_fichier(&cle(&texte));
    nommer(&mut app, Path::new(&posee));
    image_suivante(&mut app);
    assert!(!app.disque.objets.est_scellee(&posee));
    let bonne = png(&d, "bonne.png", 5);
    app.drop_files(std::slice::from_ref(&bonne));
    image_suivante(&mut app);
    assert!(app.disque.objets.est_scellee(&cle_posee(&app, &bonne)));
}
