//! Où le « + » se montre, et où il se tait.

use super::*;
use crate::arrow::node_rect;
use crate::store::Store;
use crate::types::BoardImage;

/// Une photo de 200 sur 200 centrée sur l'origine, et ce que `monter` ajoute.
fn cotes(zoom: f64, prise: f64, monter: impl FnOnce(&mut Store, &str)) -> Vec<Cote> {
    let mut store = Store::new("plus");
    let b = store.project.active_board_id.clone();
    store.add_image(&b, BoardImage::new("p", 0.0, 0.0, 200.0, 200.0));
    monter(&mut store, &b);
    let board = store.active_board().expect("le tableau");
    let nombre = board.images.len() + board.annotations.len() + board.folders.len();
    let rangs: Vec<u32> = (0..nombre as u32).collect();
    let boite = node_rect(board, "p").expect("sa boîte");
    let ou = |id: &str| node_rect(board, id);
    les_plus(board, &rangs, ("p", boite), (zoom, prise), ou, |_| true)
        .into_iter()
        .map(|p| p.cote)
        .collect()
}

#[test]
fn plus_666_quatre_cotes_quand_rien_ne_gene() {
    assert_eq!(cotes(1.0, PRISE_A_LA_SOURIS, |_, _| {}), Cote::TOUS);
}

/// Trop petit à l'écran pour porter ses poignées, il n'a pas de « + ».
#[test]
fn plus_666_un_noeud_minuscule_n_en_a_pas() {
    assert!(cotes(0.05, PRISE_A_LA_SOURIS, |_, _| {}).is_empty());
}

/// Une flèche liée prend son côté, qu'elle parte ou qu'elle arrive ; une flèche qui passe n'en prend aucun.
#[test]
fn plus_666_le_cote_d_une_fleche_est_pris() {
    let relie = |part: bool| {
        cotes(1.0, PRISE_A_LA_SOURIS, move |s, b| {
            s.add_image(b, BoardImage::new("q", 1000.0, 0.0, 200.0, 200.0));
            let mut f = Annotation::arrow("f", 100.0, 0.0, 900.0, 0.0);
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = &mut f
            {
                let (a, z) = if part { ("p", "q") } else { ("q", "p") };
                *source_id = Some(a.into());
                *target_id = Some(z.into());
            }
            s.add_annotation(b, f);
        })
    };
    assert_eq!(relie(true), [Cote::Dessous, Cote::Gauche, Cote::Dessus]);
    assert_eq!(relie(false), [Cote::Dessous, Cote::Gauche, Cote::Dessus]);
    let libre = cotes(1.0, PRISE_A_LA_SOURIS, |s, b| {
        s.add_annotation(b, Annotation::arrow("f", 120.0, -50.0, 160.0, 50.0));
    });
    assert_eq!(libre, Cote::TOUS);
}

/// Un voisin à 50 pixels : la souris passe, le doigt non. La membrane qui l'entoure ne gêne pas ; son bord, si.
#[test]
fn plus_666_il_ne_se_pose_pas_sur_un_voisin() {
    let voisin = |s: &mut Store, b: &str| {
        s.add_image(b, BoardImage::new("v", 250.0, 0.0, 200.0, 200.0));
    };
    assert_eq!(cotes(1.0, PRISE_A_LA_SOURIS, voisin), Cote::TOUS);
    assert_eq!(
        cotes(1.0, PRISE_AU_DOIGT, voisin),
        [Cote::Dessous, Cote::Gauche, Cote::Dessus]
    );
    let region = |droite: f64| {
        cotes(1.0, PRISE_A_LA_SOURIS, move |s, b| {
            s.add_annotation(
                b,
                Annotation::membrane("m", -400.0, -400.0, 400.0 + droite, 800.0),
            );
        })
    };
    assert_eq!(region(400.0), Cote::TOUS);
    assert_eq!(region(130.0), [Cote::Dessous, Cote::Gauche, Cote::Dessus]);
}

/// Le bloc né du « + » reçoit la flèche par le milieu du côté qui lui fait face.
#[test]
fn plus_666_le_bloc_neuf_fait_face() {
    let (l, h) = (80.0, 40.0);
    for c in Cote::TOUS {
        let (x, y) = c.poser((500.0, 300.0), (l, h));
        let face = match c {
            Cote::Droite => Cote::Gauche,
            Cote::Dessous => Cote::Dessus,
            Cote::Gauche => Cote::Droite,
            Cote::Dessus => Cote::Dessous,
        };
        assert_eq!(face.milieu(Rect::new(x, y, l, h)), (500.0, 300.0), "{c:?}");
    }
}

/// **Jamais zéro** (fiche 708) : entouré des quatre côtés, il garde le « + » du plus dégagé, à toutes les échelles où il a ses
/// poignées ; un seul côté libre suffit pour que les autres se taisent.
#[test]
fn neuve_708_entoure_il_en_garde_un() {
    // De grands voisins, tout près ; celui du dessous est un peu plus loin que les autres.
    let voisins = [(410.0, 0.0), (0.0, 500.0), (-410.0, 0.0), (0.0, -410.0)];
    for zoom in [0.2, 0.36, 0.5] {
        let entourer = |combien: usize| {
            cotes(zoom, PRISE_AU_DOIGT, |s, b| {
                for (k, (x, y)) in voisins.into_iter().take(combien).enumerate() {
                    s.add_image(b, BoardImage::new(format!("v{k}"), x, y, 600.0, 600.0));
                }
            })
        };
        assert_eq!(entourer(4), [Cote::Dessous], "à {zoom}");
        assert_eq!(entourer(3), [Cote::Dessus], "à {zoom} : le seul libre");
    }
}

/// Un côté où part déjà une flèche ne se choisit qu'en dernier ; un côté que l'écran ne montre pas, jamais.
#[test]
fn neuve_708_le_dernier_recours_evite_la_fleche_et_le_bord() {
    let mut store = Store::new("plus");
    let b = store.project.active_board_id.clone();
    store.add_image(&b, BoardImage::new("p", 0.0, 0.0, 200.0, 200.0));
    for (k, (x, y)) in [(260.0, 0.0), (0.0, 205.0), (-205.0, 0.0), (0.0, -205.0)]
        .into_iter()
        .enumerate()
    {
        store.add_image(&b, BoardImage::new(format!("v{k}"), x, y, 200.0, 200.0));
    }
    let mut f = Annotation::arrow("f", 100.0, 0.0, 160.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("p".into()), Some("v0".into()));
    }
    store.add_annotation(&b, f);
    let board = store.active_board().expect("le tableau");
    let boite = node_rect(board, "p").expect("sa boîte");
    let ou = |id: &str| node_rect(board, id);
    let rangs: Vec<u32> = (0..6).collect();
    let montres = |montrable: &dyn Fn(&Plus) -> bool| {
        let main = (0.5, PRISE_AU_DOIGT);
        let plus = les_plus(board, &rangs, ("p", boite), main, ou, montrable);
        plus.into_iter().map(|p| p.cote).collect::<Vec<_>>()
    };
    assert_eq!(
        montres(&|_| true),
        [Cote::Dessous],
        "pas la droite, la moins couverte : une flèche y est"
    );
    assert_eq!(montres(&|p| p.cote != Cote::Dessous), [Cote::Gauche]);
    assert_eq!(
        montres(&|p| p.cote == Cote::Droite),
        [Cote::Droite],
        "plutôt que rien"
    );
    assert!(montres(&|_| false).is_empty());
}
