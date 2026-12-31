//! Les gardes de REVENIR que le singe disait aveugles (cargo-mutants).

use super::*;

fn mk_sticky(id: &str, text: &str) -> Annotation {
    Annotation::Sticky {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        width: Some(160.0),
        height: Some(120.0),
        text: text.to_string(),
        font_size: None,
        color: None,
        bg_color: None,
        cursor_pos: None,
        operator: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    }
}

fn mk_arrow(id: &str, source_id: Option<&str>, target_id: Option<&str>) -> Annotation {
    Annotation::Arrow {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        x2: 100.0,
        y2: 0.0,
        text: None,
        font_size: None,
        color: None,
        arrow_type: None,
        arrow_bidirectional: false,
        predicate: None,
        stroke_width: None,
        waypoints: Vec::new(),
        source_id: source_id.map(|s| s.to_string()),
        target_id: target_id.map(|t| t.to_string()),
        source_block_id: None,
        target_block_id: None,
        source_text_sel: None,
        target_text_sel: None,
        long_text: None,
        target_board_id: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    }
}

fn photo(id: &str) -> BoardImage {
    BoardImage::new(id, 0.0, 0.0, 10.0, 10.0)
}

/// **Seul ce qui est en conflit se garde à côté** — photos et notes, jamais les flèches.
#[test]
fn revenir_2_seuls_les_noeuds_en_conflit_ont_une_version_d_ici() {
    let mut ici = Project::new("x");
    ici.boards[0].images = vec![photo("a"), photo("b")];
    ici.boards[0].annotations = vec![
        mk_sticky("n", "t"),
        mk_sticky("m", "t"),
        mk_arrow("f", None, None),
    ];
    let conflits = ["a", "n", "f"].map(String::from);
    let noms: Vec<String> = versions_d_ici(&ici, &conflits)
        .into_iter()
        .map(|(_, v)| match v {
            Version::Photo(i) => i.id,
            Version::Note(a) => a.id().to_string(),
        })
        .collect();
    assert_eq!(noms, ["a", "n"]);
}

/// **Chaque version se pose au bout de sa liste, sur son tableau** : les photos comptent les
/// photos déjà posées là, les notes les notes.
#[test]
fn revenir_2_les_versions_se_posent_a_la_suite_chacune_dans_sa_liste() {
    let mut fusionne = Project::new("x");
    fusionne.boards[0].images = vec![photo("a")];
    fusionne.boards[0].annotations = vec![mk_sticky("n", "t")];
    let mut second = fusionne.boards[0].clone();
    second.id = "deux".into();
    fusionne.boards.push(second);
    let principal = fusionne.boards[0].id.clone();
    let p = |b: &str| (b.to_string(), Version::Photo(photo("a")));
    let n = |b: &str| (b.to_string(), Version::Note(mk_sticky("n", "t")));
    let versions = vec![
        p(&principal),
        n(&principal),
        p("deux"),
        p(&principal),
        n(&principal),
    ];
    let rangs: Vec<(String, bool, usize)> = Store::new("x")
        .poser_a_cote(versions, &mut fusionne)
        .into_iter()
        .map(|e| match e {
            Edit::Image { board, slot } => (board, true, slot.index),
            Edit::Annotation { board, slot } => (board, false, slot.index),
            autre => panic!("{autre:?}"),
        })
        .collect();
    let la = |b: &str, photo, rang| (b.to_string(), photo, rang);
    assert_eq!(
        rangs,
        [
            la(&principal, true, 1),
            la(&principal, false, 1),
            la("deux", true, 1),
            la(&principal, true, 2),
            la(&principal, false, 2),
        ]
    );
}

/// **Dans le doute, ma version se garde** (🐞 449) : une photo n'a pas de mots, elle n'est pas pour autant une note vidée. Croisée en
/// entier, elle se pose à côté ; la note que j'ai vidée, non.
#[test]
fn revenir_449_une_photo_croisee_en_entier_se_garde() {
    let mut s = Store::new("x");
    let t = s.project.boards[0].id.clone();
    s.add_image(&t, BoardImage::new("photo", 0.0, 0.0, 120.0, 90.0));
    s.add_annotation(&t, mk_sticky("videe", " "));
    s.add_annotation(&t, mk_sticky("ecrite", "mes mots"));
    let ancetre = s.project.clone();
    let mut fusion = fondre_le_document(&ancetre, &ancetre, &ancetre);
    fusion.croises = ["photo", "videe", "ecrite"]
        .map(|id| (id.to_string(), vec!["le tout"]))
        .into();
    let versions = s.ce_qui_se_pose_a_cote(&fusion, &ancetre, &ancetre);
    let mut noms: Vec<&str> = versions.iter().map(|v| v.1.nom()).collect();
    noms.sort_unstable();
    assert_eq!(noms, ["ecrite", "photo"]);
}

/// **Une version posée à côté est une copie** (🐞 566) : ce qui n'était vrai qu'à sa place ne la suit pas, le reste si.
#[test]
fn revenir_566_a_cote_rien_ne_garde_ce_qui_tenait_a_sa_place() {
    use crate::store::journal::reserve::tests::{decrit, mensonge, noms};
    let mut s = Store::new("x");
    let t = s.project.boards[0].id.clone();
    let mut img = photo("p");
    img.reserve = decrit("n", 0.0, "mots").reserve().clone();
    let versions = vec![
        (t.clone(), Version::Note(decrit("n", 0.0, "mots"))),
        (t, Version::Photo(img)),
    ];
    let mut fusionne = s.project.clone();
    s.poser_a_cote(versions, &mut fusionne);
    let b = &fusionne.boards[0];
    assert_eq!(noms(&b.annotations[0]), ["seul", "traduction"]);
    assert_eq!(b.images[0].reserve, *b.annotations[0].reserve());
    assert_eq!(mensonge(&fusionne), None);
}
