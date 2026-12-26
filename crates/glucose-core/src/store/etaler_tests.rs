//! 🐞 369 : retirer une minimisée ne fait sauter aucun nœud sous les yeux.

use super::*;
use crate::types::BoardImage;

fn membrane(id: &str, r: Rect, mode_voulu: MembraneMode, dans: Option<&str>) -> Annotation {
    let mut a = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { mode, .. } = &mut a {
        *mode = mode_voulu;
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn note(id: &str, (x, y): (f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, "des mots");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(600.0), Some(200.0));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn avec(annotations: Vec<Annotation>) -> (Store, String) {
    let mut s = Store::new("étaler");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = annotations;
    (s, b)
}

fn vraie(s: &Store, id: &str) -> Rect {
    (s.project.boards[0].annotation(id))
        .map(Annotation::bounds)
        .expect(id)
}

/// Où ce nœud se voit.
fn vue(s: &Store, id: &str) -> Rect {
    let carte = carte_des_reductions(&s.project.boards[0], None);
    crate::membrane_reduite::boite_dessinee(carte.as_ref(), id, vraie(s, id))
}

fn coin(s: &Store, id: &str) -> (f64, f64) {
    let r = vue(s, id);
    (r.left, r.top)
}

fn proches(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-6
}

const PETITE: Rect = Rect {
    left: 0.0,
    top: 0.0,
    width: 300.0,
    height: 200.0,
};

/// Deux notes, loin du coin de leur minimisée, et une voisine tout près.
fn scene() -> (Store, String) {
    avec(vec![
        membrane("m", PETITE, MembraneMode::Minimized, None),
        note("a", (1500.0, 900.0), Some("m")),
        note("b", (1500.0, 1200.0), Some("m")),
        note("voisine", (320.0, 0.0), None),
        note("loin", (9000.0, 0.0), None),
    ])
}

/// **Le coin reste où on le voyait, la voisine s'écarte, un seul `Ctrl+Z` rend tout.**
#[test]
fn etaler_369_ce_qu_elle_portait_reste_sous_les_yeux() {
    let (mut s, b) = scene();
    let avant = s.project.clone();
    let la = coin(&s, "a");
    assert!(!proches(la, (1500.0, 900.0)), "la scène exerce le cas");
    s.remove_annotations(&b, &["m"]);
    assert!(s.project.boards[0].annotation("m").is_none());
    assert!(
        proches(coin(&s, "a"), la),
        "{:?} au lieu de {la:?}",
        coin(&s, "a")
    );
    let (a, dessous) = (vraie(&s, "a"), vraie(&s, "b"));
    assert_eq!((a.width, a.height), (600.0, 200.0), "à sa vraie taille");
    assert!(
        proches((dessous.left - a.left, dessous.top - a.top), (0.0, 300.0)),
        "la même disposition"
    );
    let voisine = vraie(&s, "voisine");
    assert!(
        !voisine.overlaps(a) && !voisine.overlaps(dessous),
        "elle s'écarte : {voisine:?}"
    );
    assert_eq!(
        vraie(&s, "loin").left,
        9000.0,
        "ce qui ne gêne pas ne bouge pas"
    );
    assert!(s.undo());
    let places = |p: &crate::types::Project| -> Vec<Rect> {
        p.boards[0]
            .annotations
            .iter()
            .map(Annotation::bounds)
            .collect()
    };
    assert_eq!(places(&s.project), places(&avant), "un seul Ctrl+Z");
}

/// Une minimisée dans une minimisée : l'une part, puis l'autre ; ou les deux d'un coup. Le coin ne saute jamais.
#[test]
fn etaler_369_une_minimisee_dans_une_autre() {
    let deux = || {
        avec(vec![
            membrane("dehors", PETITE, MembraneMode::Minimized, None),
            membrane(
                "dedans",
                Rect::new(400.0, 300.0, 500.0, 400.0),
                MembraneMode::Minimized,
                Some("dehors"),
            ),
            note("a", (2000.0, 1800.0), Some("dedans")),
        ])
    };
    let (mut s, b) = deux();
    let la = coin(&s, "dedans");
    s.remove_annotations(&b, &["dehors"]);
    let titre = vue(&s, "dedans");
    assert!(
        proches((titre.left, titre.top), la),
        "{titre:?} au lieu de {la:?}"
    );
    let la = coin(&s, "a");
    s.remove_annotations(&b, &["dedans"]);
    assert!(proches(coin(&s, "a"), la));
    let (mut s, b) = deux();
    s.remove_annotations(&b, &["dehors", "dedans"]);
    assert_eq!(s.project.boards[0].annotations.len(), 1);
    assert!(s.undo());
    assert_eq!(s.project.boards[0].annotations.len(), 3, "un seul geste");
}

/// **Retirée seule de celle qui la porte, son contenu reste où on le voyait dedans** : la place se dit à l'échelle de la porteuse.
#[test]
fn etaler_369_la_porteuse_reste_minimisee() {
    let (mut s, b) = avec(vec![
        membrane("dehors", PETITE, MembraneMode::Minimized, None),
        membrane(
            "dedans",
            Rect::new(400.0, 300.0, 500.0, 400.0),
            MembraneMode::Minimized,
            Some("dehors"),
        ),
        note("a", (2000.0, 1800.0), Some("dedans")),
        note("b", (5000.0, 100.0), Some("dehors")),
    ]);
    let carte = carte_des_reductions(&s.project.boards[0], None).expect("deux minimisées");
    let dans_dehors = carte.de("dedans").expect("elle est réduite");
    let la = dans_dehors.depuis_le_monde(coin(&s, "a"));
    assert!(!proches(la, coin(&s, "a")), "la scène exerce le cas");
    s.remove_annotations(&b, &["dedans"]);
    let a = vraie(&s, "a");
    assert!(proches((a.left, a.top), la), "{a:?} au lieu de {la:?}");
    assert_eq!(vraie(&s, "dehors"), PETITE, "elle garde sa boîte");
}

/// **Supprimée pendant qu'on est dedans** (🐞 378) : on voit son contenu à sa place vraie, il y reste, et la voisine s'écarte.
#[test]
fn etaler_378_entre_dedans_personne_ne_saute() {
    let (mut s, b) = scene();
    s.focus = Some("m".into());
    let la = [vraie(&s, "a"), vraie(&s, "b")];
    s.remove_annotations(&b, &["m"]);
    assert_eq!([vraie(&s, "a"), vraie(&s, "b")], la);
    let voisine = vraie(&s, "voisine");
    assert!(la.iter().all(|r| !r.overlaps(voisine)), "{voisine:?}");
}

/// Au bord d'une étirée, elle la fait grandir ; une photo verrouillée voisine ne bouge pas.
#[test]
fn etaler_369_dans_une_etiree_et_pres_d_un_mur() {
    let (mut s, b) = avec(vec![
        membrane(
            "grande",
            Rect::new(-50.0, -50.0, 400.0, 300.0),
            MembraneMode::Stretched,
            None,
        ),
        membrane("m", PETITE, MembraneMode::Minimized, Some("grande")),
        note("a", (1500.0, 900.0), Some("m")),
    ]);
    let mut mur = BoardImage::new("mur", 3000.0, 100.0, 200.0, 200.0);
    mur.locked = true;
    s.project.boards[0].images.push(mur.clone());
    s.remove_annotations(&b, &["m"]);
    let (a, grande) = (vraie(&s, "a"), vraie(&s, "grande"));
    assert_eq!(
        s.project.boards[0]
            .annotation("a")
            .and_then(|a| a.membrane_id()),
        Some("grande")
    );
    assert!(
        grande.right() >= a.right() && grande.bottom() >= a.bottom(),
        "{grande:?} {a:?}"
    );
    assert_eq!(s.project.boards[0].images[0], mur);
}

/// Vide, ou d'un autre mode, rien d'autre ne bouge.
#[test]
fn etaler_369_les_autres_partent_comme_avant() {
    for mode in [MembraneMode::Classic, MembraneMode::Stretched] {
        let (mut s, b) = scene();
        if let Some(Annotation::Membrane { mode: m, .. }) =
            s.project.boards[0].annotations.first_mut()
        {
            *m = mode;
        }
        let avant = vraie(&s, "a");
        s.remove_annotations(&b, &["m"]);
        assert_eq!(vraie(&s, "a"), avant);
    }
    let (mut s, b) = avec(vec![
        membrane("m", PETITE, MembraneMode::Minimized, None),
        note("voisine", (320.0, 0.0), None),
    ]);
    s.remove_annotations(&b, &["m"]);
    assert_eq!(vraie(&s, "voisine").left, 320.0);
}
