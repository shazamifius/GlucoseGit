use super::*;
use crate::types::{BoardImage, CanvasFolder};

fn fleche(id: &str, de: Option<&str>, vers: Option<&str>) -> Annotation {
    let mut a = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut a
    {
        (*source_id, *target_id) = (de.map(Into::into), vers.map(Into::into));
    }
    a
}

/// a → b ← i(photo) → d(dossier) ; m → n, à part ; s seul, avec une flèche libre et une vers un absent.
fn scene(choisis: &[&str]) -> Store {
    let mut s = Store::new("relies");
    let b = &mut s.project.boards[0];
    for id in ["a", "b", "m", "n", "s"] {
        b.annotations.push(Annotation::text(id, 0.0, 0.0, id));
    }
    b.annotations.extend([
        fleche("ab", Some("a"), Some("b")),
        fleche("ib", Some("i"), Some("b")),
        fleche("id", Some("i"), Some("d")),
        fleche("mn", Some("m"), Some("n")),
        fleche("libre", Some("s"), None),
        fleche("absent", Some("s"), Some("parti")),
    ]);
    b.images.push(BoardImage::new("i", 0.0, 0.0, 9.0, 9.0));
    b.folders.push(CanvasFolder::new("d", "Dossier", "absent"));
    s.set_selected_annotation_ids(choisis.iter().map(|c| c.to_string()).collect());
    s
}

fn choix(s: &Store) -> Vec<&str> {
    let tous = s.selected_annotation_ids.iter();
    let tous = tous
        .chain(&*s.selected_image_ids)
        .chain(&*s.selected_folder_ids);
    tous.map(String::as_str).collect()
}

/// **De proche en proche, dans les deux sens** : par la photo jusqu'au dossier, sans prendre l'autre
/// groupe ; ce qui était choisi reste devant ; et il n'y a plus rien à ajouter.
#[test]
fn relies_504_de_proche_en_proche_dans_les_deux_sens() {
    for depart in ["a", "b", "ab", "id"] {
        let mut s = scene(&[depart]);
        assert!(s.peut_choisir_les_relies(), "{depart}");
        assert_eq!(s.choisir_les_relies(), 6, "{depart}");
        let mut pris = choix(&s);
        assert_eq!(pris[0], depart);
        pris.sort_unstable();
        assert_eq!(pris, ["a", "ab", "b", "d", "i", "ib", "id"], "{depart}");
        assert!(!s.peut_choisir_les_relies());
        assert_eq!(s.choisir_les_relies(), 0);
    }
    // Depuis deux groupes, les deux ; le document, lui, ne change pas.
    let mut s = scene(&["a", "m"]);
    let avant = s.project.clone();
    assert_eq!(s.choisir_les_relies(), 8);
    assert_eq!(s.project, avant);
}

/// **Rien de relié, rien à offrir** : un nœud dont les flèches ne mènent nulle part, ou aucun choix.
#[test]
fn relies_504_une_fleche_sans_ses_deux_bouts_ne_relie_rien() {
    for depart in [&[][..], &["s"], &["libre"], &["absent"]] {
        let mut s = scene(depart);
        assert!(!s.peut_choisir_les_relies(), "{depart:?}");
        assert_eq!(s.choisir_les_relies(), 0);
        assert_eq!(choix(&s), depart);
    }
}

/// **Le fil d'un seul nœud choisi** : ses textes, par la photo et dans les deux sens, jamais ceux d'à côté.
#[test]
fn fil_681_les_textes_du_fil_du_seul_choisi() {
    let mut s = scene(&["c"]);
    let b = &mut s.project.boards[0];
    b.annotations.push(Annotation::text("c", 0.0, 0.0, "c"));
    b.annotations.push(fleche("dc", Some("d"), Some("c")));
    assert_eq!(
        s.textes_du_fil(),
        ["a", "b", "c"],
        "par le dossier, puis la photo"
    );
    assert_eq!(scene(&["b"]).textes_du_fil(), ["a", "b"]);
    assert_eq!(scene(&["n"]).textes_du_fil(), ["m", "n"]);
    let mut photo = scene(&[]);
    photo.selected_image_ids.push("i".into());
    assert_eq!(photo.textes_du_fil(), ["a", "b"], "depuis la photo");
    for sans in [&[][..], &["s"], &["ab"], &["a", "b"], &["a", "m"]] {
        assert!(scene(sans).textes_du_fil().is_empty(), "{sans:?}");
    }
}
