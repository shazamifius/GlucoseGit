//! COLONNES-1 dans le document : l'arbre gardé, chacun dans sa membrane, un seul geste.

use super::ADisposer;
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::store::Store;
use crate::types::Annotation;

/// Pose, comme un agent, un nœud de cette hauteur sous le contenu de `dans` (MEMB-7 fait grandir
/// les parentes).
fn poser(store: &mut Store, board: &str, id: &str, dans: Option<&str>, h: f64, membrane: bool) {
    let (x, y) = store.place_pour_un_agent(board, dans).expect("une place");
    store
        .geste_d_agent(|s| {
            if let Some(m) = dans {
                s.agrandir_la_membrane_pour(board, m, Rect::new(x, y, 240.0, h))?;
            }
            let n = if membrane {
                Annotation::membrane(id, x, y, 240.0, h)
            } else {
                let mut t = Annotation::text(id, x, y, id);
                if let Annotation::Text { width, height, .. } = &mut t {
                    (*width, *height) = (Some(240.0), Some(h));
                }
                t
            };
            s.poser_pour_un_agent(board, n, dans)
        })
        .expect("posé");
}

/// Un article empilé : six paragraphes, une section de quatre, une section vide.
fn un_article() -> (Store, String) {
    let mut store = Store::new("colonnes");
    let board = store.project.active_board_id.clone();
    poser(&mut store, &board, "article", None, 80.0, true);
    for i in 0..6 {
        let id = format!("p{i}");
        poser(
            &mut store,
            &board,
            &id,
            Some("article"),
            80.0 + 37.0 * f64::from(i),
            false,
        );
    }
    poser(&mut store, &board, "section", Some("article"), 80.0, true);
    for i in 0..4 {
        let id = format!("s{i}");
        poser(&mut store, &board, &id, Some("section"), 120.0, false);
    }
    poser(&mut store, &board, "vide", Some("article"), 90.0, true);
    store.journal.clear();
    (store, board)
}

fn boite(store: &Store, board: &str, id: &str) -> Rect {
    store.project.annotation(board, id).expect(id).bounds()
}

fn membrane_de(store: &Store, board: &str, id: &str) -> Option<String> {
    store
        .project
        .annotation(board, id)
        .and_then(Annotation::membrane_id)
        .map(str::to_string)
}

/// **Disposer garde l'arbre, met chacun dans sa membrane, approche la proportion, et se défait
/// d'un seul geste.** La preuve à l'envers : avant, l'article était une colonne bien plus haute que
/// large.
#[test]
fn colonnes_1_disposer_un_article_dans_le_document() {
    let (mut store, board) = un_article();
    let ids = [
        "p0", "p1", "p2", "p3", "p4", "p5", "section", "s0", "s1", "s2", "s3", "vide",
    ];
    let arbre: Vec<_> = ids.iter().map(|i| membrane_de(&store, &board, i)).collect();
    let avant = store.project.clone();
    let coin = (
        boite(&store, &board, "article").left,
        boite(&store, &board, "article").top,
    );
    let a = boite(&store, &board, "article");
    assert!(a.height > 2.0 * a.width, "empilé : {a:?}");

    store.begin_live_edit();
    let n = store.disposer_en_colonnes(&board, "article", 1.6);
    store.end_live_edit();
    assert_eq!(n, ids.len(), "chaque nœud rangé");
    let apres: Vec<_> = ids.iter().map(|i| membrane_de(&store, &board, i)).collect();
    assert_eq!(apres, arbre, "l'arbre ne change pas");
    let a = boite(&store, &board, "article");
    assert_eq!((a.left, a.top), coin, "son coin ne bouge pas");
    assert!(
        (a.width / a.height).ln().abs() < (1.6f64).ln() + 0.7,
        "la proportion approche celle de l'écran : {a:?}"
    );
    for id in ids {
        let parent = membrane_de(&store, &board, id).expect("une membrane");
        let (p, r) = (boite(&store, &board, &parent), boite(&store, &board, id));
        assert!(
            p.left + MARGE_DE_MEMBRANE <= r.left + 1e-9
                && p.top + MARGE_DE_MEMBRANE <= r.top + 1e-9
                && r.right() <= p.right() - MARGE_DE_MEMBRANE + 1e-9
                && r.bottom() <= p.bottom() - MARGE_DE_MEMBRANE + 1e-9,
            "{id} dans {parent}, sous son titre : {r:?} dans {p:?}"
        );
    }
    assert_eq!(
        boite(&store, &board, "vide").width,
        240.0,
        "vide : sa taille"
    );
    // L'ordre de lecture : chaque paragraphe vient après le précédent — dessous dans sa colonne, ou
    // dans une colonne à droite.
    for i in 1..6 {
        let (a, b) = (
            boite(&store, &board, &format!("p{}", i - 1)),
            boite(&store, &board, &format!("p{i}")),
        );
        assert!(
            (b.left == a.left && b.top > a.top) || b.left > a.left,
            "p{i} vient après p{} : {b:?} après {a:?}",
            i - 1
        );
    }

    assert!(store.undo(), "un seul geste");
    assert_eq!(store.project, avant, "et il se défait exactement");
}

/// Une membrane qui ne porte rien, ou qui n'existe pas, ne range rien — et n'écrit rien.
#[test]
fn colonnes_1_rien_a_ranger() {
    let (mut store, board) = un_article();
    let avant = store.project.clone();
    assert_eq!(store.disposer_en_colonnes(&board, "vide", 1.6), 0);
    assert_eq!(store.disposer_en_colonnes(&board, "personne", 1.6), 0);
    assert_eq!(
        store.disposer_en_colonnes(&board, "p0", 1.6),
        0,
        "un texte ne porte rien"
    );
    assert_eq!(store.project, avant);
}

/// **TITRE-1 dans le document** : les membranes d'un article portent leur titre, et « Disposer en
/// colonnes » réserve au-dessus de chacune ce que son nom prend en plus d'un titre ordinaire —
/// aucun ne couvre le bloc du dessus, ni le bandeau de l'article.
#[test]
fn titre_1_disposer_ne_laisse_aucun_nom_couvrir_son_voisin() {
    use crate::membrane_titre::{elevation, surcroit, ELEVATION};
    let (mut store, board) = un_article();
    for i in 0..14 {
        let id = format!("t{i}");
        poser(&mut store, &board, &id, Some("section"), 140.0, false);
    }
    for id in ["article", "section", "vide"] {
        store.update_annotation(&board, id, |a| {
            if let Annotation::Membrane { text, .. } = a {
                *text = Some(format!("Le titre de {id}"));
            }
        });
    }
    store.disposer_en_colonnes(&board, "article", 1.6);
    let parent = boite(&store, &board, "article");
    let section = boite(&store, &board, "section");
    assert!(
        surcroit(section.width, section.height) > 10.0,
        "l'épreuve exerce un grand titre : {section:?}"
    );
    let mut enfants: Vec<Rect> = ["p0", "p1", "p2", "p3", "p4", "p5", "section", "vide"]
        .iter()
        .map(|id| boite(&store, &board, id))
        .collect();
    enfants.sort_by(|a, b| a.left.total_cmp(&b.left).then(a.top.total_cmp(&b.top)));
    for (k, r) in enfants.iter().enumerate() {
        let dessus = match k.checked_sub(1).map(|j| enfants[j]) {
            Some(a) if a.left == r.left => a.bottom() + MARGE_DE_MEMBRANE,
            _ => parent.top + MARGE_DE_MEMBRANE,
        };
        if *r == section {
            let haut_du_titre = r.top - elevation(r.width, r.height) + ELEVATION;
            assert!(haut_du_titre >= dessus - 1e-9, "le titre couvre {dessus}");
        }
    }
}

/// Un texte de cette boîte.
fn texte(id: &str, r: (f64, f64, f64, f64)) -> Annotation {
    let mut t = Annotation::text(id, r.0, r.1, id);
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.2), Some(r.3));
    }
    t
}

fn photo(id: &str, r: (f64, f64, f64, f64), membrane: Option<&str>) -> crate::types::BoardImage {
    let mut i = crate::types::BoardImage::new(id, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0, r.2, r.3);
    i.membrane_id = membrane.map(str::to_string);
    i
}

fn dans(mut a: Annotation, m: &str) -> Annotation {
    a.set_membrane_id(Some(m.to_string()));
    a
}

fn propre(store: &Store, board: &str) {
    let c = store.verifier_le_tableau(board).expect("vérifié");
    assert!(c.chevauchements.is_empty(), "{:?}", c.chevauchements);
    assert!(c.appartenances.is_empty(), "{:?}", c.appartenances);
}

/// Un tableau en désordre : l'article, un voisin collé à sa droite, une minimisée pleine, une photo penchée, un dossier.
fn un_tableau() -> (Store, String) {
    let (mut store, board) = un_article();
    let a = boite(&store, &board, "article");
    let voisin = texte("voisin", (a.right() + 40.0, a.top, 300.0, 200.0));
    store.add_annotation(&board, voisin);
    let (x, y) = (a.right() + 900.0, a.top + 50.0);
    let mut mini = Annotation::membrane("mini", x, y, 300.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut mini {
        *mode = crate::types::MembraneMode::Minimized;
    }
    store.add_annotation(&board, mini);
    let large = texte("large", (x + 40.0, y + 40.0, 2000.0, 900.0));
    store.add_annotation(&board, dans(large, "mini"));
    let mut penchee = photo("penchee", (x + 100.0, y + 700.0, 400.0, 100.0), None);
    penchee.rotation = 0.7;
    store.add_image(&board, penchee);
    store.journal.clear();
    (store, board)
}

/// **Le tableau entier se range** (fiche 488) : rien ne se couvre, l'article garde son dedans, la minimisée sa taille et ce
/// qu'elle porte ; un second appui ne bouge rien ; un seul `Ctrl+Z`.
#[test]
fn colonnes_2_tout_le_tableau_se_range() {
    let (mut store, board) = un_tableau();
    let avant = store.project.clone();
    let ecart = |s: &Store, a: &str, b: &str| {
        let (a, b) = (boite(s, &board, a), boite(s, &board, b));
        (b.left - a.left, b.top - a.top, a.width, a.height)
    };
    let gardes = [("article", "s2"), ("mini", "large")];
    let voulu = gardes.map(|(m, n)| ecart(&store, m, n));
    assert!(store.tableau_a_ranger(&board));
    store.begin_live_edit();
    assert_eq!(store.disposer_le_tableau(&board, 1.6), 4);
    store.end_live_edit();
    propre(&store, &board);
    for (i, (m, n)) in gardes.into_iter().enumerate() {
        let fait = ecart(&store, m, n);
        assert!((fait.0 - voulu[i].0).abs() < 1e-6 && (fait.1 - voulu[i].1).abs() < 1e-6);
        assert_eq!(
            (fait.2, fait.3),
            (voulu[i].2, voulu[i].3),
            "{m} garde sa taille"
        );
    }
    let range = store.project.clone();
    assert_ne!(range, avant);
    store.disposer_le_tableau(&board, 1.6);
    assert_eq!(store.project, range, "déjà rangé");
    assert_eq!(store.undo_depth(), 1, "un seul geste");
    assert!(store.undo());
    assert_eq!(store.project, avant);
}

/// **La membrane qui s'élargit écarte ses voisins**, et ne touche ni à la taille d'une minimisée ni à sa place dans l'ordre
/// au second appui.
#[test]
fn colonnes_3_la_membrane_rangee_ecarte_ses_voisins() {
    let (mut store, board) = un_tableau();
    let voisin = boite(&store, &board, "voisin");
    store.disposer_en_colonnes(&board, "article", 1.6);
    let article = boite(&store, &board, "article");
    assert!(article.right() > voisin.left, "elle est venue sur sa place");
    assert!(!article.overlaps(boite(&store, &board, "voisin")));
    propre(&store, &board);
    let range = store.project.clone();
    store.disposer_en_colonnes(&board, "article", 1.6);
    assert_eq!(store.project, range, "déjà rangée");
    // La minimisée rangée garde son cadre ; son contenu y tient toujours.
    let mini = boite(&store, &board, "mini");
    store.disposer_en_colonnes(&board, "mini", 1.6);
    assert_eq!(boite(&store, &board, "mini"), mini);
}

/// **Une minimisée dans la membrane rangée** part avec ce qu'elle porte, à sa taille.
#[test]
fn colonnes_4_une_minimisee_se_deplace_d_un_bloc() {
    let (mut store, board) = un_tableau();
    let a = boite(&store, &board, "article");
    let mut m = dans(
        Annotation::membrane("petite", a.left + 40.0, a.bottom() - 60.0, 90.0, 50.0),
        "article",
    );
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = crate::types::MembraneMode::Minimized;
    }
    store.add_annotation(&board, m);
    let (x, y) = (a.left + 80.0, a.bottom() - 20.0);
    store.add_annotation(&board, dans(texte("fond", (x, y, 900.0, 900.0)), "petite"));
    store.disposer_en_colonnes(&board, "article", 1.6);
    let (p, f) = (
        boite(&store, &board, "petite"),
        boite(&store, &board, "fond"),
    );
    assert_eq!((p.width, p.height), (90.0, 50.0));
    assert!((f.left - p.left - 40.0).abs() < 1e-6 && (f.top - p.top - 40.0).abs() < 1e-6);
    assert_ne!(p.top, a.bottom() - 60.0, "elle a bougé");
}

/// **Une photo verrouillée reste**, comme la membrane qui en porte une ; le reste descend dessous, et le cadre les contient.
#[test]
fn colonnes_5_une_photo_verrouillee_ne_bouge_pas() {
    let (mut store, board) = un_tableau();
    let a = boite(&store, &board, "article");
    let ici = (a.left + 40.0, a.top + 40.0, 500.0, 300.0);
    let mut fixe = photo("fixe", ici, Some("article"));
    fixe.locked = true;
    store.add_image(&board, fixe);
    let photo_a = |s: &Store| s.image(&board, "fixe").expect("là").bounds();
    let place = photo_a(&store);
    store.disposer_en_colonnes(&board, "article", 1.6);
    assert_eq!(photo_a(&store), place);
    let cadre = boite(&store, &board, "article");
    assert!(cadre.contains_rect(place));
    propre(&store, &board);
    // Au tableau : l'article qui la porte est un mur à son tour.
    store.disposer_le_tableau(&board, 1.6);
    assert_eq!(photo_a(&store), place);
    assert_eq!(boite(&store, &board, "article"), cadre);
    propre(&store, &board);
    let range = store.project.clone();
    store.disposer_le_tableau(&board, 1.6);
    assert_eq!(store.project, range, "déjà rangé");
}

/// **Ce qui s'offre** : rien pour un tableau d'un seul nœud, tout pour un tableau de deux ; un nœud choisi hors de toute membrane,
/// rien ; entré dans une membrane, elle.
#[test]
fn colonnes_7_ce_qui_se_range() {
    let (mut store, board) = un_article();
    assert_eq!(store.a_disposer(), ADisposer::Rien, "un seul nœud");
    store.add_annotation(&board, texte("seul", (9000.0, 0.0, 100.0, 80.0)));
    store.clear_selection();
    assert_eq!(store.a_disposer(), ADisposer::Tableau);
    store.select_annotation("seul".to_string(), false);
    assert_eq!(store.a_disposer(), ADisposer::Rien);
    store.clear_selection();
    store.focus = Some("section".to_string());
    let elle = ADisposer::Membranes(vec!["section".to_string()]);
    assert_eq!(store.a_disposer(), elle);
}

/// **Un tableau se range de gauche à droite** : ce qui était à droite, même plus haut, ne passe pas à gauche.
#[test]
fn colonnes_8_le_tableau_garde_sa_gauche_et_sa_droite() {
    let mut store = Store::new("gauche");
    let board = store.project.active_board_id.clone();
    let places = [("c", 1600.0, -90.0), ("a", 0.0, 0.0), ("b", 800.0, -40.0)];
    for (id, x, y) in places {
        store.add_annotation(&board, texte(id, (x, y, 300.0, 500.0)));
    }
    store.disposer_le_tableau(&board, 3.0);
    let x = ["a", "b", "c"].map(|id| boite(&store, &board, id).left);
    assert!(x[0] < x[1] && x[1] < x[2], "{x:?}");
    propre(&store, &board);
}

/// **Un mur loin de tout** : le cadre va jusqu'à la photo verrouillée, et la membrane qui la porte ne rejoint pas les autres.
#[test]
fn colonnes_10_un_mur_loin_de_tout_reste_dans_son_cadre() {
    let mut store = Store::new("murs");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("loin", (-9000.0, -9000.0, 300.0, 200.0)));
    let m = Annotation::membrane("m", 0.0, 0.0, 3000.0, 3000.0);
    store.add_annotation(&board, m);
    for (id, y) in [("t0", 100.0), ("t1", 1500.0)] {
        let t = texte(id, (100.0, y, 300.0, 200.0));
        store.add_annotation(&board, dans(t, "m"));
    }
    let mut fixe = photo("fixe", (2400.0, 2400.0, 500.0, 500.0), Some("m"));
    fixe.locked = true;
    let place = fixe.bounds();
    store.add_image(&board, fixe);
    store.disposer_en_colonnes(&board, "m", 1.6);
    let cadre = boite(&store, &board, "m");
    assert!(cadre.contains_rect(place), "{cadre:?}");
    assert!(
        boite(&store, &board, "t1").top < 1500.0,
        "le reste se range"
    );
    store.disposer_le_tableau(&board, 1.6);
    assert_eq!(boite(&store, &board, "m"), cadre, "un mur à son tour");
    assert_eq!(store.image(&board, "fixe").expect("là").bounds(), place);
    propre(&store, &board);
}

/// **Une photo penchée prend la place de la boîte qui l'englobe** : couchée d'un quart de tour, ce qui la suit descend sous elle.
#[test]
fn colonnes_11_une_photo_penchee_compte_avec_son_angle() {
    let mut store = Store::new("penchée");
    let board = store.project.active_board_id.clone();
    let mut penchee = photo("penchee", (0.0, 0.0, 400.0, 100.0), None);
    penchee.rotation = std::f64::consts::FRAC_PI_2;
    store.add_image(&board, penchee);
    store.add_annotation(&board, texte("suite", (0.0, 900.0, 300.0, 200.0)));
    store.disposer_le_tableau(&board, 0.1);
    let p = store.image(&board, "penchee").expect("là").bounds();
    let s = boite(&store, &board, "suite");
    assert!(s.top >= p.bottom() && s.top < 900.0, "{p:?} puis {s:?}");
}

/// **Deux mille membranes l'une dans l'autre**, sur la pile d'un petit fil : Disposer range les premières, et celles du fond
/// suivent la leur, leur dedans intact (fiche 624).
#[test]
fn colonnes_12_des_membranes_sans_fin_ne_debordent_pas() {
    const N: usize = 2_000;
    let mut store = Store::new("colonnes");
    let board = store.project.active_board_id.clone();
    let membranes = (0..N).map(|i| {
        let (coin, cote) = (60.0 * i as f64, 120.0 * (N - i) as f64);
        let m = Annotation::membrane(format!("m{i}"), coin, coin, cote, cote);
        match i.checked_sub(1) {
            Some(p) => dans(m, &format!("m{p}")),
            None => m,
        }
    });
    let tableau = store.project.boards.iter_mut().find(|b| b.id == board);
    tableau.expect("un tableau").annotations.extend(membranes);
    let avant = |s: &Store, i: usize| boite(s, &board, &format!("m{i}"));
    let ecart = |s: &Store| avant(s, N - 1).left - avant(s, N - 2).left;
    let petit = std::thread::Builder::new()
        .name("une_petite_pile".into())
        .stack_size(256 << 10);
    let (tableau, mut range) = (board.clone(), store.clone());
    let range = petit
        .spawn(move || {
            range.disposer_en_colonnes(&tableau, "m0", 1.6);
            range
        })
        .expect("un fil")
        .join()
        .expect("aucune panique");
    assert_ne!(
        avant(&range, 1),
        avant(&store, 1),
        "les premières se rangent"
    );
    assert_eq!(ecart(&range), ecart(&store), "le fond suit d'un bloc");
}
