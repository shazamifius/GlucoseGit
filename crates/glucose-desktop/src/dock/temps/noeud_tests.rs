//! Les crans de la réglette d'un seul nœud, et la place de ses deux onglets.

use super::super::*;

fn ui(seul: bool) -> TempsUi {
    let noeud = NoeudVu {
        id: "a".into(),
        points: vec![2, 5, 9],
        seul,
        ..NoeudVu::default()
    };
    TempsUi {
        gestes: vec![0; 10],
        noeud: Some(noeud),
        ..TempsUi::default()
    }
}

fn cadre(scale: f32) -> ScaledRect {
    ScaledRect {
        x: 100.0,
        y: 60.0,
        w: 324.0 * scale,
        h: 800.0 * scale,
        scale,
    }
}

fn clic(ui: &TempsUi, x: f32, y: f32) -> Option<TempsIntent> {
    click_temps_panel(ui, &layout_temps_panel(cadre(1.0), ui), Pointer { x, y })
}

/// **À pas égaux, du premier geste du nœud au présent** ; entre deux de ses gestes, le curseur est au dernier passé.
#[test]
fn ce_noeud_4_ses_crans_sont_ses_gestes() {
    let mut u = ui(true);
    let r = layout_temps_panel(cadre(1.0), &u).reglette;
    let points: Vec<_> = (0..=3)
        .map(|i| clic(&u, r.x + 0.5 + (r.w - 1.0) * i as f32 / 3.0, r.y + 5.0))
        .collect();
    let attendus = [2, 5, 9, 10].map(|k| Some(TempsIntent::Reglette(k)));
    assert_eq!(points, attendus);
    let crans = [2, 3, 5, 8, 9].map(|k| {
        u.regarde = Some(k);
        u.cran()
    });
    assert_eq!(crans, [0, 0, 1, 1, 2]);
    u.regarde = Some(7);
    assert_eq!((u.voisin(false), u.voisin(true)), (5, 9));
    u.regarde = Some(1);
    assert_eq!(
        (u.cran(), u.voisin(false), u.voisin(true)),
        (0, 1, 2),
        "avant sa naissance"
    );
    u.regarde = None;
    assert_eq!(u.cran(), 3, "le présent est au bout");
}

/// **Les deux onglets ne décalent rien** : la réglette, la liste et le pied sont où ils étaient, et ils ne se chevauchent pas.
#[test]
fn ce_noeud_5_les_onglets_ne_decalent_rien() {
    for echelle in [1.0, 1.5] {
        let (avec, sans) = (
            ui(false),
            TempsUi {
                noeud: None,
                ..ui(false)
            },
        );
        let [l, vide] = [&avec, &sans].map(|u| layout_temps_panel(cadre(echelle), u));
        assert_eq!(
            (l.reglette, l.liste_y, l.pied),
            (vide.reglette, vide.liste_y, vide.pied)
        );
        assert!(vide.noeud.is_none());
        let o = l.noeud.expect("les onglets");
        assert!(o.tout.x + o.tout.w <= o.lui.x);
        assert!(o.lui.y >= l.badge.y + l.badge.h && o.lui.y + o.lui.h <= l.reglette.y);
        assert!(o.lui.x + o.lui.w < l.reglette.x + l.reglette.w);
    }
    let u = ui(false);
    let o = layout_temps_panel(cadre(1.0), &u).noeud.unwrap();
    let au = |r: WidgetRect| clic(&u, r.x + r.w / 2.0, r.y + r.h / 2.0);
    assert_eq!(au(o.lui), Some(TempsIntent::CeNoeud(true)));
    assert_eq!(au(o.tout), Some(TempsIntent::CeNoeud(false)));
}

/// **Un onglet n'apparaît que s'il montre quelque chose** ; et le bouton dit que toute la page revient, pas le nœud seul.
#[test]
fn ce_noeud_6_rien_a_montrer_pas_d_onglet() {
    let mut u = ui(false);
    assert_eq!(paint::restaurer_quoi(&u), "Restaurer cet état");
    u.noeud.as_mut().unwrap().seul = true;
    assert_eq!(paint::restaurer_quoi(&u), "Restaurer tout le document");
    let n = u.noeud.as_mut().unwrap();
    (n.seul, n.points) = (false, Vec::new());
    assert!(layout_temps_panel(cadre(1.0), &u).noeud.is_none());
}
