//! GLISSER-1 : un glisser s'écrit en une translation, et le fichier rejoue l'écran au bit près.

use super::*;
use crate::monde::pas::vecteur;
use crate::store::journal::Bouts;
use crate::store::journal::Transaction;
use crate::types::BoardImage;

const B: &str = "main";

/// Une photo « a », une carte « t », et une flèche « f » qui part de la photo : la photo et la
/// carte sont sélectionnées, la flèche n'a que son origine qui suit.
fn magasin() -> Store {
    let mut store = Store::new("glisser");
    store.add_image(B, BoardImage::new("a", 0.1, 0.2, 100.0, 80.0));
    store.add_annotation(B, Annotation::text("t", 0.3, 0.7, "carte"));
    let mut f = Annotation::arrow("f", 50.1, 40.3, 400.7, 90.9);
    if let Annotation::Arrow { source_id, .. } = &mut f {
        *source_id = Some("a".into());
    }
    store.add_annotation(B, f);
    // Une flèche emportée en entier, avec un coude : il suit aussi.
    let mut g = Annotation::arrow("g", 10.3, 20.9, 300.1, 30.7);
    if let Annotation::Arrow { waypoints, .. } = &mut g {
        waypoints.push(crate::types::Point2D { x: 150.3, y: 60.7 });
    }
    store.add_annotation(B, g);
    // Une flèche libre qui arrive sur la carte : sa cible suit.
    let mut h = Annotation::arrow("h", 500.9, 500.1, 0.9, 1.3);
    if let Annotation::Arrow { target_id, .. } = &mut h {
        *target_id = Some("t".into());
    }
    store.add_annotation(B, h);
    store.clear_selection();
    store.select_image("a".into(), false);
    store.selected_annotation_ids = (vec!["t".into(), "g".into()]).into();
    store.journal.prendre_les_ecrits();
    store
}

/// Les déplacements totaux d'un glisser : des nombres qui ne s'additionnent pas exactement.
fn totaux() -> impl Iterator<Item = (f64, f64)> {
    (1..=60).map(|k| (0.1 * f64::from(k) + 0.013, -0.07 * f64::from(k)))
}

/// **Un glisser s'écrit en une translation, qui rejoue l'écran au bit près.** Pendant le geste,
/// chaque pas est lisible — l'écran et les flèches en ont besoin ; publié, il n'en reste qu'une
/// translation, du départ à l'arrivée. Et l'ancienne façon — un pas par mouvement, rejoué pas
/// à pas — posait les nœuds ailleurs que l'écran : l'épreuve le montre, sans quoi elle ne
/// prouverait rien.
#[test]
fn test_glisser_1_un_glisser_s_ecrit_en_une_translation_qui_rejoue_l_ecran() {
    let mut store = magasin();
    let depart = store.project.clone();
    store.begin_live_edit();
    for total in totaux() {
        store.glisser_la_selection(B, total);
    }
    assert_eq!(
        store.journal.en_cours().map(|(_, e)| e.len()),
        Some(60),
        "pendant le geste, chaque pas se lit"
    );
    store.end_live_edit();

    let publies = store.journal.prendre_les_ecrits();
    assert_eq!(publies.len(), 1);
    let dernier = totaux().last().unwrap_or_default();
    match &publies[0].edits[..] {
        [Edit::Translation {
            delta,
            images,
            annotations,
            bouts,
            ..
        }] => {
            assert_eq!(*delta, vecteur(dernier), "du départ à l'arrivée");
            assert_eq!((images.len(), annotations.len(), bouts.len()), (1, 2, 2));
        }
        autre => panic!("une seule translation attendue : {autre:?}"),
    }
    let mut rejoue = depart.clone();
    assert!(publies[0].apply(&mut rejoue));
    assert_eq!(
        rejoue, store.project,
        "le fichier rejoue l'écran, au bit près"
    );

    // L'ancienne façon : un pas par mouvement, et chacun rejoué à la suite.
    let mut pas_a_pas = depart;
    let mut avant = (0.0, 0.0);
    for total in totaux() {
        let mut t = Transaction::default();
        t.push(Edit::Translation {
            board: B.into(),
            delta: (total.0 - avant.0, total.1 - avant.1),
            images: vec![0],
            annotations: vec![0, 2],
            folders: vec![],
            bouts: vec![
                (
                    1,
                    Bouts {
                        origine: true,
                        cible: false,
                    },
                ),
                (
                    3,
                    Bouts {
                        origine: false,
                        cible: true,
                    },
                ),
            ],
        });
        assert!(t.apply(&mut pas_a_pas));
        avant = total;
    }
    assert_ne!(
        pas_a_pas, store.project,
        "pas à pas, la carte et la flèche finissaient un ulp à côté de l'écran"
    );
}

/// **Un glisser revenu à son point de départ ne laisse rien** : ni geste, ni version, et chaque
/// chose exactement où elle était.
#[test]
fn test_glisser_1_revenu_au_depart_ne_laisse_rien() {
    let mut store = magasin();
    let depart = store.project.clone();
    let (version, profondeur) = (store.version, store.undo_depth());
    store.begin_live_edit();
    for total in totaux() {
        store.glisser_la_selection(B, total);
    }
    store.glisser_la_selection(B, (0.0, 0.0));
    store.end_live_edit();
    assert_eq!(store.project, depart);
    assert_eq!((store.version, store.undo_depth()), (version, profondeur));
}

/// **`Échap` rend chaque départ exact** — là où défaire les pas un à un laissait des ulps.
#[test]
fn test_glisser_1_echap_rend_les_departs_exacts() {
    let mut store = magasin();
    let depart = store.project.clone();
    store.begin_live_edit();
    for total in totaux() {
        store.glisser_la_selection(B, total);
    }
    assert!(store.cancel_live_edit());
    assert_eq!(store.project, depart);
    assert!(!store.in_live_edit());
}

/// **Deux glissers dans un même geste** : le premier se ferme en sa translation quand le second
/// commence, et le geste publié rejoue l'écran.
#[test]
fn test_glisser_1_deux_glissers_dans_un_geste() {
    let mut store = magasin();
    let depart = store.project.clone();
    store.begin_live_edit();
    for total in totaux() {
        store.glisser_la_selection(B, total);
    }
    // Une autre sélection : un autre glisser, qui part de là où le premier a laissé la photo.
    store.clear_selection();
    store.select_image("a".into(), false);
    store.rename_board(B, "renommé");
    for total in totaux() {
        store.glisser_la_selection(B, (total.1, total.0));
    }
    store.end_live_edit();
    let publies = store.journal.prendre_les_ecrits();
    assert_eq!(publies.len(), 1);
    assert_eq!(
        publies[0].edits.len(),
        3,
        "une translation, un nom, une translation"
    );
    let mut rejoue = depart;
    assert!(publies[0].apply(&mut rejoue));
    assert_eq!(rejoue, store.project);
}

/// **Un dossier se glisse avec le reste**, de son départ plus le total, au bit près.
#[test]
fn test_glisser_1_un_dossier_suit_le_glisser() {
    let mut store = magasin();
    let mut d = crate::types::CanvasFolder::new("d", "dossier", "c");
    (d.x, d.y) = (100.0, 200.0);
    store.project.boards[0].folders.push(d);
    store.clear_selection();
    store.selected_folder_ids = vec!["d".to_string()].into();
    store.begin_live_edit();
    store.glisser_la_selection(B, (10.0, 5.0));
    store.glisser_la_selection(B, (13.0, 9.0));
    let d = &store.project.boards[0].folders[0];
    assert_eq!((d.x, d.y), (113.0, 209.0));
}

/// **Chaque pas dit ce qu'il ajoute** au précédent, et un pas qui n'ajoute rien n'est pas écrit.
#[test]
fn test_glisser_1_chaque_pas_est_la_difference_des_totaux() {
    let mut store = magasin();
    store.begin_live_edit();
    store.glisser_la_selection(B, (10.0, 5.0));
    store.glisser_la_selection(B, (10.0, 5.0));
    store.glisser_la_selection(B, (13.0, 9.0));
    let pas: Vec<(f64, f64)> = store
        .journal
        .en_cours()
        .map(|(_, e)| e.to_vec())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| match e {
            Edit::Translation { delta, .. } => Some(*delta),
            _ => None,
        })
        .collect();
    assert_eq!(pas, [(10.0, 5.0), (3.0, 4.0)]);
}

/// **`Échap` avec d'autres éditions derrière le glisser** les défait toutes, dans l'ordre, et
/// rend le projet tel qu'il était.
#[test]
fn test_glisser_1_echap_defait_aussi_ce_qui_suit_le_glisser() {
    let mut store = magasin();
    let depart = store.project.clone();
    store.begin_live_edit();
    store.glisser_la_selection(B, (10.0, 5.0));
    store.rename_board(B, "renommé");
    let ecrits = store.journal.en_cours().map_or(0, |(_, e)| e.len());
    store.abandonner_le_glisser();
    assert_eq!(
        store.journal.en_cours().map_or(0, |(_, e)| e.len()),
        ecrits,
        "le nom reste derrière une translation, que le journal défait avec lui"
    );
    assert!(store.cancel_live_edit());
    // Défait par la translation inverse : à quelques ulps près ; seul `Échap` sans rien derrière
    // rend les départs au bit près.
    let (avant, apres) = (
        &depart.boards[0].images[0],
        &store.project.boards[0].images[0],
    );
    assert!((avant.x - apres.x).abs() < 1e-9 && (avant.y - apres.y).abs() < 1e-9);
    assert_eq!(store.project.boards[0].name, depart.boards[0].name);
}

/// **🐞 193 : ce qui glisse s'arrête au bord du monde**, comme au clavier (fiche 405 § 6.4). Une
/// carte à 250 du bord, glissée de 400 vers lui : elle s'arrête au bord, ne revient pas en arrière,
/// et la translation publiée est celle qui l'y laisse.
#[test]
fn bug_193_ce_qui_glisse_s_arrete_au_bord_du_monde() {
    use crate::monde::MONDE;
    let mut store = Store::new("glisser");
    let x0 = MONDE - 250.0;
    store.add_annotation(B, Annotation::text("t", x0, 0.0, "carte"));
    store.clear_selection();
    store.selected_annotation_ids = (vec!["t".into()]).into();
    store.begin_live_edit();
    for k in 1..=8 {
        store.glisser_la_selection(B, (50.0 * f64::from(k), 0.0));
    }
    store.end_live_edit();
    let apres = boite(&store, "t");
    assert!(
        (apres.right() - MONDE).abs() < 1e-6,
        "elle va jusqu'au bord, pas au-delà : {apres:?}"
    );
    assert!(store.undo());
    assert_eq!(boite(&store, "t").left, x0, "un Ctrl+Z la rend à sa place");
}

fn boite(store: &Store, id: &str) -> crate::geometry::Rect {
    (store.project.boards.iter().find(|b| b.id == B))
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}
