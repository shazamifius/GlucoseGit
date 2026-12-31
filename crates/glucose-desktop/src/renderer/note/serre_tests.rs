//! **Un post-it plus petit que son texte**, côté dessin (536, fiche 706).

use super::*;
use crate::app::GlucoseApp;
use crate::renderer::card::signe::etiquettes;
use glucose_core::text::Selection;
use glucose_core::types::Viewport;
use tiny_skia::Pixmap;

const TEXTE: &str = "a1\nb2\nc3\nd4\ne5\nf6\ng7\nh8";
/// Le coin du papier à l'écran, à l'échelle 1.
const COIN: (f64, f64) = (300.0, 300.0);

/// Un seul post-it de 160 × `hauteur`, défilé jusqu'à `premiere`.
fn seul(texte: &str, hauteur: f64, premiere: usize) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let mut p = Annotation::sticky("p", 0.0, 0.0, texte);
    if let Annotation::Sticky { width, height, .. } = &mut p {
        (*width, *height) = (Some(160.0), Some(hauteur));
    }
    app.store.add_annotation(&board, p);
    app.store.clear_selection();
    let vue = Viewport {
        x: COIN.0,
        y: COIN.1,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let voulue = Fenetre {
        premiere,
        ..Fenetre::default()
    };
    (app.renderer.defilement).montrer("p", Fenetre::default(), voulue);
    app
}

fn image(app: &mut GlucoseApp) -> Pixmap {
    app.une_image_sans_fenetre((900, 700));
    app.pixmap.clone().expect("une image")
}

/// Les pixels qui diffèrent dans ces rangées du papier.
fn differents(a: &Pixmap, b: &Pixmap, rangees: std::ops::Range<u32>) -> usize {
    let (x0, y0) = (COIN.0 as u32, COIN.1 as u32);
    rangees
        .flat_map(|y| (4..156).map(move |x| (x0 + x, y0 + y)))
        .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
        .count()
}

/// **Défilé, il montre ses lignes et rien d'autre** : au pixel près, celles d'un post-it qui ne porterait qu'elles.
#[test]
fn bug_536_un_post_it_defile_montre_les_lignes_de_sa_fenetre() {
    let defile = image(&mut seul(TEXTE, 60.0, 3));
    let seules = image(&mut seul("d4\ne5", 60.0, 0));
    let en_haut = image(&mut seul(TEXTE, 60.0, 0));
    // Entre les deux traits du signe : les deux lignes de 16,9 sous la marge de 10.
    assert_eq!(differents(&defile, &seules, 12..43), 0, "ses lignes");
    assert!(
        differents(&defile, &en_haut, 12..43) > 0,
        "le cas n'est pas exercé"
    );
    assert!(differents(&defile, &seules, 0..11) > 0, "le compte du haut");
    assert!(differents(&defile, &seules, 45..59) > 0, "le compte du bas");
}

/// **Le curseur se voit sur la dernière ligne d'un post-it serré** : on ne tape jamais dans le noir.
#[test]
fn bug_536_le_curseur_reste_visible_dans_un_post_it_serre() {
    let mut app = seul(TEXTE, 60.0, 6);
    app.start_text_edit("p".into(), TEXTE.into());
    let mut a_la_phase = |visible: bool| {
        let s = app.editing_session.as_mut().expect("en saisie");
        s.selection = Selection::at(TEXTE.len());
        s.curseur_visible = visible;
        image(&mut app)
    };
    let (avec, sans) = (a_la_phase(true), a_la_phase(false));
    assert!(
        differents(&avec, &sans, 27..44) > 0,
        "sur la seconde des deux lignes"
    );
    assert_eq!(differents(&avec, &sans, 12..26), 0, "et pas ailleurs");
}

/// **La hauteur qui montre tout montre tout, et une ligne de moins le dit** ; ce qu'il ne montre pas est compté, et ses
/// étiquettes ne sortent pas du papier — même trop bas pour une ligne.
#[test]
fn bug_536_le_compte_est_exact_a_toute_hauteur() {
    let typo = Typography::new();
    for n in 1..=40_usize {
        let texte = vec!["mot"; n].join("\n");
        let h = hauteur_du_papier(&typo, &texte, 160.0, 0.0) as f32;
        let p = papier_de((160.0, h), (texte.as_str(), n), 0);
        assert!(!p.fenetre.coupee(), "{n} lignes dans {h}");
        for (h, premiere) in [(h - 1.0, 0), (h / 2.0, 3), (36.0, 0), (20.0, 2), (12.0, 0)] {
            let p = papier_de((160.0, h), (texte.as_str(), n), premiere);
            let f = p.fenetre;
            assert!(f.coupee(), "{n} lignes dans {h}");
            let caches: usize = etiquettes(&p).iter().map(|e| e.1).sum();
            assert_eq!(caches + f.visibles, n);
            for (_, _, (_, y, _, haut)) in etiquettes(&p) {
                assert!(
                    y >= 0.0 && haut > 0.0 && y + haut <= h + 1e-3,
                    "{h} : {y} {haut}"
                );
            }
        }
    }
    // Un papier vide et minuscule n'a rien à compter.
    assert!(etiquettes(&papier_de((160.0, 20.0), ("", 1), 0)).is_empty());
}

/// **L'export SVG montre la même chose** : les lignes de sa fenêtre, et le compte des autres.
#[test]
fn bug_536_l_export_svg_dit_les_lignes_cachees() {
    let mut app = seul("premiere\ndeuxieme\ntroisieme\nquatrieme", 60.0, 1);
    let vue = app.store.viewport();
    let svg = app
        .renderer
        .rendre_en_svg((&app.store, &mut app.ui), vue, (900, 700), &mut |_| None);
    for (mots, dits) in [
        ("premiere", false),
        ("deuxieme", true),
        ("troisieme", true),
        ("quatrieme", false),
        ("↑ 1 LIGNE", true),
        ("↓ 1 LIGNE", true),
    ] {
        assert_eq!(svg.contains(mots), dits, "{mots}");
    }
}
