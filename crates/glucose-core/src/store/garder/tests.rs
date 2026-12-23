use super::*;
use crate::miroir_disque::source_en_attente;
use crate::types::BoardImage;

/// Un miroir de `/photos`, choisi : une photo de ce dossier, une vidéo gardée à côté, une photo d'ailleurs
/// et un sous-dossier.
fn scene() -> (Store, String) {
    let mut s = Store::new("garder");
    let actif = s.active_board_id().to_string();
    let mut f = CanvasFolder::new("f", "photos", "");
    f.mirror_source = Some(source_en_attente("/photos", None));
    let id = s.create_folder_with_content(&actif, f, Vec::new());
    let enfant = s
        .tableau_du_dossier(&actif, &id)
        .expect("son tableau")
        .to_string();
    for (nom, src) in [
        ("a", "/photos/a.png"),
        ("v", "/photos/v.mp4"),
        ("x", "/x/x.png"),
    ] {
        let mut img = BoardImage::new(nom, 0.0, 0.0, 9.0, 9.0);
        img.src = Some(src.into());
        img.video.a_cote = nom == "v";
        s.add_image(&enfant, img);
    }
    let mut sous = CanvasFolder::new("sous", "sous", "");
    sous.mirror_source = Some(source_en_attente("/photos/sous", None));
    s.create_folder_with_content(&enfant, sous, Vec::new());
    s.clear_selection();
    s.selected_folder_ids.push(id);
    (s, enfant)
}

/// **Il devient un dossier du document**, de dehors comme de dedans : la photo de ce dossier entre, pas
/// la vidéo qu'il a choisi de laisser à côté ; son sous-dossier reste un miroir ; un `Ctrl+Z` rend tout.
#[test]
fn garder_504_le_miroir_devient_un_dossier_du_document() {
    for dedans in [false, true] {
        let (mut s, enfant) = scene();
        if dedans {
            s.clear_selection();
            assert!(s.photos_a_garder().is_empty(), "rien de choisi, dehors");
            s.try_enter_folder("f").expect("un dossier");
            assert_eq!(s.active_board_id(), enfant);
        }
        let avant = s.project.clone();
        assert_eq!(s.photos_a_garder().len(), 1);
        let garde = s.garder_les_photos().expect("une photo");
        assert_eq!(garde.nom, "photos");
        assert_eq!(garde.photos, ["/photos/a.png"]);
        assert_eq!(garde.sous_dossiers, 1);
        let disque = tableaux_du_disque(&s.project);
        assert_eq!(
            disque.values().copied().collect::<Vec<_>>(),
            ["/photos/sous"]
        );
        assert!(s.photos_a_garder().is_empty(), "c'est fait");
        assert_eq!(s.garder_les_photos(), None);
        assert!(s.undo());
        assert_eq!(s.project, avant, "un seul geste");
    }
}
