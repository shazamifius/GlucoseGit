use super::*;
use tiny_skia::Pixmap;

const COTE: u32 = 200;

/// L'opacité peinte en `(x, y)`, un fantôme de cent sur soixante posé en `la` pour ce que la main
/// tient en `ici`.
fn opacites(la: (f64, f64), ici: (f64, f64), rayon: f32) -> impl Fn(u32, u32) -> u8 {
    let mut pixmap = Pixmap::new(COTE, COTE).expect("une surface");
    let tenu = Tenu {
        boite: Rect::new(ici.0, ici.1, 100.0, 60.0),
        rayon,
    };
    let place = Rect::new(la.0, la.1, 100.0, 60.0);
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    let theme = Theme::default();
    dessiner(&mut pixmap.as_mut(), &theme, (place, Some(tenu)), &vue);
    move |x, y| pixmap.pixel(x, y).expect("un pixel").alpha()
}

#[test]
fn la_silhouette_depasse_du_cote_ou_elle_propose_et_ne_couvre_pas_ce_qu_on_tient() {
    let la = opacites((40.0, 50.0), (46.0, 50.0), 0.0);
    let pale = (Theme::default().rubberband_stroke.alpha() * 255.0).round() as u8;
    // Six pixels à gauche, pleins et de la même force sur toute la hauteur.
    for y in 52..108 {
        for x in 42..45 {
            assert!(la(x, y).abs_diff(pale) <= 1, "({x}, {y}) : {}", la(x, y));
        }
    }
    // Ce que la main tient se lit comme avant, jusqu'à son bord droit ; dehors, rien.
    for x in (47..138).chain(142..145) {
        assert_eq!(la(x, 80), 0, "x = {x}");
    }
    assert_eq!(la(30, 80), 0);
    // Le trait fait le tour de la place entière, à travers ce qu'on tient aussi.
    assert!(la(139, 80) > 0 || la(140, 80) > 0);
}

#[test]
fn la_silhouette_a_les_coins_du_noeud() {
    // Le coin d'un nœud rond n'est pas peint ; celui d'un nœud droit l'est.
    assert_eq!(opacites((40.0, 50.0), (46.0, 56.0), 28.0)(42, 52), 0);
    assert!(opacites((40.0, 50.0), (46.0, 56.0), 0.0)(42, 52) > 0);
    // Au bord de ce qu'on tient, où passe une bande, rien ne le recouvre.
    assert_eq!(opacites((40.0, 50.0), (46.0, 50.0), 28.0)(50, 80), 0);
    // Dans l'arrondi de ce qu'on tient, le fantôme se voit : la main n'y cache rien.
    assert!(opacites((40.0, 50.0), (43.0, 50.0), 28.0)(50, 58) > 0);
}

#[test]
fn les_bandes_couvrent_tout_hors_du_coeur_et_une_seule_fois() {
    let (la, ici) = ((40.0, 50.0, 100.0, 60.0), (46.4, 53.2, 100.0, 60.0));
    let coeur = au_coeur(ici, 12.0);
    let dans = |(x, y, l, h): Boite, (px, py): (f32, f32)| {
        (x..x + l).contains(&px) && (y..y + h).contains(&py)
    };
    for y in 50..110 {
        for x in 40..140 {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let combien = bandes(la, coeur).iter().filter(|b| dans(**b, p)).count();
            assert_eq!(combien, usize::from(!dans(coeur, p)), "{p:?}");
        }
    }
}
