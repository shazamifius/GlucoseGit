//! Une photo qui sort de son dossier du disque prend une clé à elle (🐞 242), sur de vrais fichiers.

use super::*;
use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};
use glucose_core::types::BoardImage;

/// La seule photo de ce tableau.
fn photo(app: &GlucoseApp, tableau: &str) -> BoardImage {
    let b = app.store.board(tableau).expect("le tableau");
    assert_eq!(b.images.len(), 1, "{tableau}");
    b.images[0].clone()
}

fn octets(app: &GlucoseApp, tableau: &str) -> Vec<u8> {
    let cle = photo(app, tableau).src.expect("sa clé");
    app.disque.objets.lire(&cle).expect("ses octets")
}

fn copier(app: &mut GlucoseApp, tableau: &str, couper: bool) {
    let id = photo(app, tableau).id;
    app.store.set_selected_image_ids(vec![id]);
    app.copy_selection(couper);
    app.suivre_les_echanges(true);
}

fn coller(app: &mut GlucoseApp) {
    app.paste_from_clipboard();
    app.suivre_les_echanges(true);
}

/// **Sortie, elle reste telle qu'elle était ; son dossier, lui, montre la photo d'aujourd'hui.** Par le
/// presse-papiers comme par un geste du document, et encore dans le document rouvert.
#[test]
fn sortie_516_une_photo_retouchee_se_voit_dans_son_dossier() {
    for par_copie in [true, false] {
        let bac = Bac::neuf(&format!("sortie-{par_copie}"));
        let fichier = bac.png("photo.png");
        let hier = std::fs::read(&fichier).expect("hier");
        let d = dossier(&format!("sortie-516-{par_copie}"));
        let document = d.join("a.glucose");
        let mut app = application(&d);
        app.save_to(document.clone());
        let canevas = app.store.active_board_id().to_string();
        lache_et_entre(&mut app, &bac.0);
        image_suivante(&mut app);
        let miroir = app.store.active_board_id().to_string();
        if par_copie {
            copier(&mut app, &miroir, false);
            // Retouchée entre la copie et le collage : ce qu'on colle est ce qu'on a copié.
            bac.png_de("photo.png", 9, 9);
            app.store.exit_folder();
            coller(&mut app);
        } else {
            let mut sortie = photo(&app, &miroir);
            sortie.id = "sortie".into();
            let avant = sortie.src.clone().expect("son chemin");
            crate::renderer::magasin::tests::poser_entree(
                &mut app.renderer.magasin,
                &avant,
                8,
                1,
                0,
            );
            app.store.add_image(&canevas, sortie);
            image_suivante(&mut app);
            let cle = photo(&app, &canevas).src.expect("sa clé");
            let suivie = app.renderer.magasin.cache.contains_key(&cle);
            assert!(suivie, "ses pixels la suivent");
            bac.png_de("photo.png", 9, 9);
            app.store.exit_folder();
        }
        image_suivante(&mut app);
        let aujourd_hui = std::fs::read(&fichier).expect("aujourd'hui");
        assert_ne!(hier, aujourd_hui, "le témoin");
        let chemin = fichier.to_string_lossy();
        let sortie = photo(&app, &canevas);
        assert!(!format!("{sortie:?}").contains(&*chemin), "{sortie:?}");
        let noms = app.disque.objets.noms();
        assert_eq!(noms.de(&sortie), Some("photo.png"), "elle garde son nom");
        assert_eq!(octets(&app, &canevas), hier, "{par_copie} : dehors");
        assert_eq!(octets(&app, &miroir), aujourd_hui, "{par_copie} : dedans");
        assert!(app.fermer_le_document());
        drop(app);
        drop(bac);
        let relu = rouvrir(&d, &document);
        assert_eq!(octets(&relu, &canevas), hier, "{par_copie} : rouvert");
    }
}

/// **Coupée, puis collée** hors de son dossier : elle y arrive entière, même son fichier parti ; collée
/// dans son dossier, elle reste celle du disque.
#[test]
fn sortie_516_coupee_elle_arrive_entiere_et_revenue_elle_suit_le_disque() {
    let bac = Bac::neuf("sortie-coupee");
    let fichier = bac.png("photo.png");
    let hier = std::fs::read(&fichier).expect("hier");
    let mut app = application(&dossier("sortie-516-coupee"));
    let canevas = app.store.active_board_id().to_string();
    lache_et_entre(&mut app, &bac.0);
    image_suivante(&mut app);
    let miroir = app.store.active_board_id().to_string();
    copier(&mut app, &miroir, true);
    coller(&mut app);
    assert_eq!(photo(&app, &miroir).src.as_deref(), fichier.to_str());
    copier(&mut app, &miroir, true);
    app.store.exit_folder();
    std::fs::remove_file(&fichier).expect("le fichier part");
    coller(&mut app);
    image_suivante(&mut app);
    assert_eq!(octets(&app, &canevas), hier);
}

/// **Un autre document, collé ou ajouté**, ne donne pas ses chemins : ni celui d'une photo d'un
/// dossier, ni la clé d'une photo posée avant que les clés cessent d'être des chemins.
#[test]
fn sortie_516_un_autre_document_ne_donne_pas_ses_chemins() {
    use crate::persist::objets::Source;
    let d = dossier("sortie-516-ajout");
    let bac = Bac::neuf("sortie-ajout");
    let fichier = bac.png("photo.png");
    let hier = std::fs::read(&fichier).expect("hier");
    let chemin = fichier.to_string_lossy().into_owned();
    let mut ancien = application(&d);
    let document = d.join("ancien.glucose");
    ancien.save_to(document.clone());
    ancien
        .disque
        .objets
        .poser(&chemin, Source::Fichier(fichier));
    let mut img = BoardImage::new("vieille", 0.0, 0.0, 8.0, 6.0);
    img.src = Some(chemin.clone());
    let tableau = ancien.store.active_board_id().to_string();
    ancien.store.add_image(&tableau, img);
    image_suivante(&mut ancien);
    assert!(ancien.disque.objets.est_scellee(&chemin), "le témoin");
    copier(&mut ancien, &tableau, false);
    assert!(ancien.fermer_le_document());
    drop(ancien);

    let mut app = application(&d);
    let ici = app.store.active_board_id().to_string();
    coller(&mut app);
    assert_eq!(octets(&app, &ici), hier, "collée");
    app.ajouter_un_document(&document);
    let mut vues = 0;
    for b in &app.store.project.boards {
        for i in &b.images {
            let cle = i.src.as_deref().expect("sa clé");
            assert!(!cle.contains(&*bac.0.to_string_lossy()), "{cle}");
            assert_eq!(app.disque.objets.lire(cle).as_ref(), Some(&hier));
            vues += 1;
        }
    }
    assert_eq!(vues, 2, "collée, puis ajoutée");
}
