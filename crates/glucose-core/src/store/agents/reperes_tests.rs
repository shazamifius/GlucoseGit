//! Un repère dit d'un nœud ce que sa description en dit (🐞 340).

use super::*;
use crate::hasard::Hasard;
use crate::types::{BoardImage, CanvasFolder};

/// **La description est le modèle** : même ordre, mêmes boîtes, mêmes membranes, sur un tableau tiré au sort,
/// flèches, titres et hauteurs montrées compris.
#[test]
fn bug_340_un_repere_dit_la_meme_place_que_la_description() {
    for graine in 0..200 {
        let mut h = Hasard::de(graine);
        let mut s = Store::new("repères");
        let t = s.project.active_board_id.clone();
        s.active_board_mut()
            .expect("un tableau")
            .annotations
            .clear();
        for n in 0..30 {
            let (x, y) = (h.reel() * 3000.0, h.reel() * 3000.0);
            let id = format!("n{n}");
            match h.sous(6) {
                0 => s.add_image(&t, BoardImage::new(&id, x, y, 80.0, 60.0)),
                1 => {
                    let mut m = Annotation::membrane(&id, x, y, 500.0, 400.0);
                    if let Annotation::Membrane { text, .. } = &mut m {
                        *text =
                            [None, Some(String::new()), Some("Titre".into())][h.sous(3)].clone();
                    }
                    s.add_annotation(&t, m);
                }
                2 => s.add_annotation(&t, Annotation::arrow(&id, x, y, y, x)),
                3 => s.add_annotation(&t, Annotation::sticky(&id, x, y, "note")),
                4 => s.create_folder(&t, CanvasFolder::new(&id, "dossier", "")),
                _ => {
                    s.add_annotation(&t, Annotation::text(&id, x, y, "un texte"));
                    if h.sous(2) == 0 {
                        s.hauteurs_montrees.insert(id, 333.0);
                    }
                }
            }
        }
        let decrits = s.decrire_pour_un_agent(&t).expect("décrit");
        let attendus: Vec<_> = (decrits.iter())
            .filter(|d| d.sorte != Sorte::Fleche)
            .map(|d| {
                (
                    d.id.as_str(),
                    d.sorte,
                    d.boite,
                    d.vue(),
                    d.membrane.as_deref(),
                )
            })
            .collect();
        let reperes = s.reperes(&t).expect("les repères");
        let dits: Vec<_> = (reperes.iter())
            .map(|r| (r.id, r.sorte, r.boite, r.vue(), r.membrane))
            .collect();
        assert_eq!(dits, attendus, "graine {graine}");
        // Son rang est celui de la présentation, le même que lit la carte des réductions.
        let b = s.board(&t).expect("le tableau");
        let presentes: Vec<&str> = (b.images.iter().map(|i| i.id.as_str()))
            .chain(b.annotations.iter().map(Annotation::id))
            .chain(b.folders.iter().map(|f| f.id.as_str()))
            .collect();
        for r in &reperes {
            assert_eq!(presentes[r.rang as usize], r.id, "graine {graine}");
        }
    }
}

/// **Poser, répondre et chercher une place ne tracent aucune flèche**, combien qu'il y en ait.
#[test]
fn bug_340_poser_un_noeud_ne_trace_aucune_fleche() {
    use crate::arrow::TRACEES;
    use crate::store::agents::Maison;
    let mut s = Store::new("tracés");
    let t = s.project.active_board_id.clone();
    s.active_board_mut()
        .expect("un tableau")
        .annotations
        .clear();
    for n in 0..20 {
        let x = f64::from(n) * 400.0;
        s.add_annotation(&t, Annotation::text(format!("n{n}"), x, 0.0, "un texte"));
    }
    for n in 1..20 {
        let mut f = Annotation::arrow(format!("f{n}"), 0.0, 0.0, 1.0, 1.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut f
        {
            *source_id = Some(format!("n{}", n - 1));
            *target_id = Some(format!("n{n}"));
        }
        s.add_annotation(&t, f);
    }
    s.decrire_pour_un_agent(&t).expect("décrit");
    assert!(TRACEES.get() >= 19, "aveugle : décrire trace chaque flèche");
    TRACEES.set(0);
    let voulue = Rect::new(800.0, 0.0, 300.0, 80.0);
    let place = s
        .place_libre(&t, voulue, Maison::OuIlTombe, &["neuf"])
        .expect("une place");
    s.place_pour_un_agent(&t, None).expect("une place");
    s.place_pour_une_reponse(&t, "n3", (300.0, 80.0))
        .expect("une réponse");
    s.poser_pour_un_agent(&t, Annotation::text("neuf", place.x, place.y, "neuf"), None)
        .expect("posé");
    assert_eq!(TRACEES.get(), 0);
}
