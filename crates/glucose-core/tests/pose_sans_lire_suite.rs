//! **Poser un nœud ne copie le texte d'aucun autre** (🐞 340) : ce qu'une pose prend en mémoire est le même,
//! à l'octet près, que les textes déjà là soient courts ou longs.

use glucose_core::geometry::Rect;
use glucose_core::store::agents::Maison;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static PRIS: Cell<usize> = const { Cell::new(0) };
}

/// L'allocateur du système, qui compte ce que chaque fil lui demande.
struct Compteur;

// SAFETY: chaque appel va tel quel à l'allocateur du système ; le compte est une case du fil, sans destructeur.
unsafe impl GlobalAlloc for Compteur {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = PRIS.try_with(|p| p.set(p.get() + l.size()));
        // SAFETY: les garanties de l'appelant sont celles que le système demande.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p` vient de `System.alloc`, avec le même `l`.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COMPTEUR: Compteur = Compteur;

/// Ce que prend chaque étape d'une pose, parmi deux cents textes de `longueur` octets.
fn ce_que_prend_une_pose(longueur: usize) -> [usize; 3] {
    let mut s = Store::new("pose");
    let t = s.project.active_board_id.clone();
    s.active_board_mut()
        .expect("un tableau")
        .annotations
        .clear();
    for n in 0..200 {
        let mut a = Annotation::text(
            format!("n{n}"),
            f64::from(n) * 300.0,
            0.0,
            "a".repeat(longueur),
        );
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(240.0), Some(60.0));
        }
        s.add_annotation(&t, a);
    }
    let mut neuf = Annotation::text("neuf", 0.0, 500.0, "neuf");
    if let Annotation::Text { width, height, .. } = &mut neuf {
        (*width, *height) = (Some(240.0), Some(60.0));
    }
    let voulue = Rect::new(600.0, 0.0, 240.0, 60.0);
    let depuis = PRIS.get();
    s.place_libre(&t, voulue, Maison::OuIlTombe, &["neuf"])
        .expect("une place");
    let place = PRIS.get();
    s.place_pour_une_reponse(&t, "n3", (240.0, 60.0))
        .expect("une réponse");
    let reponse = PRIS.get();
    s.geste_d_agent(|s| s.poser_pour_un_agent(&t, neuf, None))
        .expect("posé");
    [place - depuis, reponse - place, PRIS.get() - reponse]
}

#[test]
fn bug_340_poser_un_noeud_ne_copie_aucun_texte() {
    // Une première fois à blanc : ce qui ne se prend qu'une fois ne compte pas.
    ce_que_prend_une_pose(1);
    let courts = ce_que_prend_une_pose(1);
    assert!(courts.iter().all(|n| *n > 0), "aveugle : {courts:?}");
    assert_eq!(ce_que_prend_une_pose(20_000), courts);
}
