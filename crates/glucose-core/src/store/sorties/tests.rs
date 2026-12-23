use super::*;
use crate::miroir_disque::source_en_attente;
use crate::types::{Annotation, AssetRef, BoardImage, CanvasFolder};

const PHOTO: &str = "/photos/a.png";

fn photo(id: &str, src: &str) -> BoardImage {
    let mut img = BoardImage::new(id, 0.0, 0.0, 9.0, 9.0);
    img.src = Some(src.into());
    img.asset = Some(AssetRef::Link {
        href: src.into(),
        sha256: None,
        size_bytes: None,
    });
    img
}

/// Un miroir de `/photos` et sa photo, puis un dossier du document. Une clé se donne à un chemin.
/// Rend le tableau d'où l'on part, et celui du miroir.
fn scene() -> (Store, String, String) {
    let mut s = Store::new("sorties");
    let ici = s.active_board_id().to_string();
    let mut f = CanvasFolder::new("f", "photos", "");
    f.mirror_source = Some(source_en_attente("/photos", None));
    s.create_folder_with_content(&ici, f, Vec::new());
    let miroir = s.tableau_du_dossier(&ici, "f").expect("là").to_string();
    s.add_image(&miroir, photo("a", PHOTO));
    s.journal.clear();
    s.cles = Cles::donnees_par(|c| c.starts_with('/').then(|| format!("cle:{c}")));
    (s, ici, miroir)
}

fn cle(s: &Store, tableau: &str, id: &str) -> String {
    let img = s.image(tableau, id).expect("la photo");
    img.src.clone().expect("sa clé")
}

/// **Quel que soit le chemin, elle prend sa clé dans le geste qui la sort** : un seul `Ctrl+Z` la rend
/// au disque, et la refaire rend la même.
#[test]
fn sortie_516_une_photo_sortie_prend_sa_cle_dans_le_meme_geste() {
    type Sortir = fn(&mut Store, &str, &str) -> (String, String);
    let chemins: [(&str, Sortir); 4] = [
        ("posée", |s, ici, _| {
            s.add_image(ici, photo("copie", PHOTO));
            (ici.into(), "copie".into())
        }),
        ("rangée dans un dossier du document", |s, _, miroir| {
            s.create_folder_with_content(miroir, CanvasFolder::new("g", "tri", ""), Vec::new());
            s.journal.clear();
            s.ranger_dans_un_dossier(miroir, "g", &["a"])
                .expect("rangée");
            let dedans = s.tableau_du_dossier(miroir, "g").expect("là");
            (dedans.to_string(), "a".into())
        }),
        ("d'un tableau entier", |s, ici, _| {
            s.mutate_board_layout(ici, |b| b.images.push(photo("copie", PHOTO)));
            (ici.into(), "copie".into())
        }),
        ("dans un geste qui continue", |s, ici, _| {
            s.begin_live_edit();
            s.add_image(ici, photo("copie", PHOTO));
            s.update_image(ici, "copie", |i| i.x = 40.0);
            s.end_live_edit();
            (ici.into(), "copie".into())
        }),
    ];
    for (nom, sortir) in chemins {
        let (mut s, ici, miroir) = scene();
        let (ou, id) = sortir(&mut s, &ici, &miroir);
        assert_eq!(cle(&s, &ou, &id), format!("cle:{PHOTO}"), "{nom}");
        let sortie = s.image(&ou, &id).cloned().expect("sortie");
        assert_eq!(sortie.asset, None, "{nom} : son lien disait son chemin");
        assert_eq!(s.undo_depth(), 1, "{nom} : un seul geste");
        assert!(s.undo());
        assert_eq!(cle(&s, &miroir, "a"), PHOTO, "{nom} : rendue au disque");
        assert!(s.redo());
        assert_eq!(s.image(&ou, &id), Some(&sortie), "{nom} : refaite");
    }
}

/// Une vidéo gardée à côté qui entre au document prend la sienne ; qui y reste garde son chemin.
#[test]
fn sortie_516_une_video_mise_dans_le_document_prend_sa_cle() {
    let (mut s, ici, _) = scene();
    let mut film = photo("v", "/films/v.mp4");
    (film.is_video, film.video.a_cote) = (true, true);
    s.add_image(&ici, film);
    assert_eq!(cle(&s, &ici, "v"), "/films/v.mp4", "à côté");
    assert_eq!(s.mettre_dans_le_document(&ici, &["v".into()]), 1);
    assert_eq!(cle(&s, &ici, "v"), "cle:/films/v.mp4");
}

/// **Ce qui ne sort pas garde sa clé** : dans son dossier, déplacée ou dupliquée, elle montre le disque ;
/// dehors depuis avant, la déplacer n'est pas la sortir (un autre participant a pu l'y mettre).
#[test]
fn sortie_516_ce_qui_ne_sort_pas_garde_sa_cle() {
    let (mut s, ici, miroir) = scene();
    s.update_image(&miroir, "a", |i| i.x = 70.0);
    s.add_image(&miroir, photo("double", PHOTO));
    assert_eq!(cle(&s, &miroir, "a"), PHOTO);
    assert_eq!(cle(&s, &miroir, "double"), PHOTO);
    let donner = std::mem::take(&mut s.cles);
    s.add_image(&ici, photo("d-un-autre", PHOTO));
    s.cles = donner;
    s.update_image(&ici, "d-un-autre", |i| i.x = 70.0);
    s.add_annotation(&ici, Annotation::text("t", 0.0, 0.0, "à côté"));
    assert_eq!(cle(&s, &ici, "d-un-autre"), PHOTO);
}
