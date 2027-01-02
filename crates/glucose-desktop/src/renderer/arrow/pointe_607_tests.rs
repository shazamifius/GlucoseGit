//! **Le sens d'une flèche se lit** (🐞 607) : un inconnu n'a vu qu'un petit rond, et ne savait pas d'où partait le lien.

use super::*;
use glucose_core::arrow::trace::morceaux;

fn fleche(points: &[(f64, f64)], selectionnee: bool) -> Fleche {
    Fleche {
        morceaux: morceaux(points, false),
        teintes: aspect::teintes((237, 94, 94), (94, 94, 237)),
        epaisseur: aspect::EPAISSEUR,
        selectionnee,
        en_lumiere: true,
        presence: 1.0,
        estompe: 1.0,
        double_sens: false,
    }
}

fn vue(z: f64) -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        scale: z,
    }
}

/// À toute échelle, choisie ou non, la pointe se détache du trait et reste dans la moitié de la flèche.
#[test]
fn pointe_607_elle_se_lit_a_toute_taille() {
    for z in [0.05, 0.2, 0.5, 1.0, 3.0, 20.0] {
        for a_l_ecran in [24.0, 60.0, 400.0] {
            for choisie in [false, true] {
                let long = a_l_ecran / z;
                let f = fleche(&[(0.0, 0.0), (long, 0.0)], choisie);
                let pointes = f.pointes(&vue(z), WorldScale::new(z, 1.0));
                let [[haut, bas]] = pointes[..] else {
                    panic!("{} pointes", pointes.len());
                };
                for [x, y, bx, by] in [haut, bas] {
                    assert!((x - a_l_ecran).abs() < 1e-6 && y.abs() < 1e-6, "au bout");
                    let longueur = (bx - x).hypot(by - y);
                    assert!(longueur >= 8.9, "{longueur} px à {z}, {a_l_ecran} px");
                    assert!(longueur <= a_l_ecran / 2.0 + 1e-6);
                    assert!(bx < x, "elle s'ouvre vers l'arrière");
                    assert!(by.abs() >= 4.4, "elle s'écarte du trait de {} px", by.abs());
                }
                assert!(haut[3] * bas[3] < 0.0, "un trait de chaque côté");
            }
        }
    }
}

/// Une courbe qui arrive par le haut a sa pointe tournée vers le bas : elle suit le trait, pas la ligne droite entre les deux bouts.
#[test]
fn pointe_607_elle_suit_la_courbe() {
    let mut f = fleche(&[(0.0, 0.0), (1.0, 0.0)], false);
    f.morceaux = vec![Morceau::Courbe {
        de: (0.0, 0.0),
        c1: (200.0, 0.0),
        c2: (200.0, 0.0),
        a: (200.0, 200.0),
    }];
    let pointes = f.pointes(&vue(1.0), WorldScale::new(1.0, 1.0));
    for [_, y, _, by] in pointes[0] {
        assert!(by < y - 5.0, "elle s'ouvre vers le haut");
    }
}

/// **De très loin, les pointes d'un vrai document** : tout son tableau à l'écran, au PC puis au téléphone, à regarder.
/// `GLUCOSE_607=<copie.glucose> GLUCOSE_607_ICI=<dossier> cargo test -p glucose-desktop --lib -- --ignored pointe_607_de_loin`
#[test]
#[ignore = "demande la copie d'un document"]
fn pointe_607_de_loin_sur_un_vrai_document() {
    let (copie, ici) = (
        std::env::var("GLUCOSE_607"),
        std::env::var("GLUCOSE_607_ICI"),
    );
    let (copie, ici) = (copie.expect("une copie"), ici.expect("un dossier"));
    let mut app = crate::app::GlucoseApp::new();
    app.open_from(copie.into());
    for (nom, ecran) in [
        ("ordinateur", (1_920, 1_080)),
        ("telephone", (1_080, 2_400)),
    ] {
        let b = app.store.project.active_board_id.clone();
        let boite = app.store.content_bounds(&b).expect("un tableau plein");
        let (l, h) = (f64::from(ecran.0), f64::from(ecran.1));
        let scale = ((l - 80.0) / boite.width).min((h - 200.0) / boite.height);
        let vue = Viewport {
            x: l / 2.0 - (boite.left + boite.width / 2.0) * scale,
            y: h / 2.0 - (boite.top + boite.height / 2.0) * scale,
            scale,
        };
        for (loin, vue) in [("tout", vue), ("moitie", au_milieu(vue, (l, h), 3.0))] {
            app.store.set_viewport(&b, vue);
            app.pixmap = None;
            app.une_image_sans_fenetre(ecran);
            app.une_image_sans_fenetre(ecran);
            let image = app.pixmap.as_ref().expect("une image");
            let sortie = std::path::Path::new(&ici).join(format!("loin-{nom}-{loin}.png"));
            image.save_png(&sortie).expect("écrite");
            println!("{} : échelle {:.4}", sortie.display(), vue.scale);
        }
    }
}

/// La même vue, `fois` plus près, autour du milieu de l'écran.
fn au_milieu(vue: Viewport, (l, h): (f64, f64), fois: f64) -> Viewport {
    let c = (l / 2.0, h / 2.0);
    Viewport {
        x: c.0 - (c.0 - vue.x) * fois,
        y: c.1 - (c.1 - vue.y) * fois,
        scale: vue.scale * fois,
    }
}
