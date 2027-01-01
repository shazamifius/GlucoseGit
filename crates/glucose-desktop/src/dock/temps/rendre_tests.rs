//! « Restaurer ce bloc » : ce que la ligne dit, où elle se pose, et ce que chaque clic demande.

use super::super::*;
use super::{en_mots, CORPS};
use crate::typography::{Face, Typography};
use glucose_core::store::{Quoi, Rendu, RienARendre};

const RIENS: [RienARendre; 5] = [
    RienARendre::PasLa,
    RienARendre::Pareil,
    RienARendre::CadreSeul,
    RienARendre::TableauParti,
    RienARendre::BoutParti,
];

fn rend(quoi: Quoi, pour_tous: bool) -> Result<Rendu, RienARendre> {
    Ok(Rendu { quoi, pour_tous })
}

fn ui(seul: bool, rendu: Option<Result<Rendu, RienARendre>>) -> TempsUi {
    let noeud = NoeudVu {
        id: "a".into(),
        points: vec![2, 5, 9],
        seul,
        rendu,
        ..NoeudVu::default()
    };
    TempsUi {
        gestes: vec![0; 10],
        regarde: Some(5),
        noeud: Some(noeud),
        ..TempsUi::default()
    }
}

fn cadre(scale: f32) -> ScaledRect {
    ScaledRect {
        x: 100.0,
        y: 60.0,
        w: crate::dock::TabId::Temps.default_width() * scale,
        h: 800.0 * scale,
        scale,
    }
}

fn au_milieu(ui: &TempsUi, r: WidgetRect) -> Option<TempsIntent> {
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    click_temps_panel(ui, &layout_temps_panel(cadre(1.0), ui), Pointer { x, y })
}

/// **Le bouton ambre rend le nœud, celui d'à côté tout le document** ; sans rien à rendre, l'ambre n'est plus un bouton. À tout le
/// document, rien ne change.
#[test]
fn rendre_571_chaque_bouton_fait_ce_qu_il_dit() {
    let u = ui(true, Some(rend(Quoi::Contenu, false)));
    let l = layout_temps_panel(cadre(1.0), &u);
    let (ambre, tout) = (l.boutons.unwrap().1, l.du_noeud.expect("la ligne").tout);
    assert_eq!(au_milieu(&u, ambre), Some(TempsIntent::RestaurerLeNoeud));
    assert_eq!(au_milieu(&u, tout), Some(TempsIntent::Restaurer));
    for rien in RIENS.map(|r| Some(Err(r))).into_iter().chain([None]) {
        let u = ui(true, rien);
        assert_eq!(au_milieu(&u, ambre), None, "{rien:?}");
        assert_eq!(au_milieu(&u, tout), Some(TempsIntent::Restaurer));
    }
    let u = ui(false, None);
    assert!(layout_temps_panel(cadre(1.0), &u).du_noeud.is_none());
    assert_eq!(au_milieu(&u, ambre), Some(TempsIntent::Restaurer));
    let mut u = ui(true, None);
    u.regarde = None;
    assert!(
        layout_temps_panel(cadre(1.0), &u).du_noeud.is_none(),
        "au présent"
    );
}

/// **Rien ne se chevauche, et chaque phrase tient entière** : la ligne est sous les boutons, le détail et la liste sous elle.
#[test]
fn rendre_571_la_ligne_tient_a_sa_place() {
    let typo = Typography::new();
    let revient = [
        Quoi::Contenu,
        Quoi::Place,
        Quoi::Retour { copie: false },
        Quoi::Retour { copie: true },
    ];
    let toutes = (revient
        .iter()
        .flat_map(|q| [rend(*q, false), rend(*q, true)]))
    .chain(RIENS.map(Err))
    .collect::<Vec<_>>();
    for s in [1.0, 1.5, 2.75] {
        let u = ui(true, Some(rend(Quoi::Contenu, false)));
        let l = layout_temps_panel(cadre(s), &u);
        let (maintenant, _) = l.boutons.unwrap();
        let ligne = l.du_noeud.unwrap();
        assert!(ligne.tout.y >= maintenant.y + maintenant.h);
        assert!(l.detail_y >= ligne.tout.y + ligne.tout.h);
        assert!(l.liste_y >= l.detail_y + LIGNE_DU_DETAIL * s);
        assert!(ligne.phrase.x + ligne.phrase.w <= ligne.tout.x);
        assert!(ligne.tout.x + ligne.tout.w <= l.reglette.x + l.reglette.w + 0.01);
        for rendu in &toutes {
            let (phrase, attention) = en_mots(*rendu);
            let (large, _) = typo.measure_text(phrase, CORPS * s, Face::Regular);
            let place = ligne.phrase.w;
            assert!(large <= place, "« {phrase} » : {large} dans {place}, à {s}");
            let secret = matches!(rendu, Ok(r) if r.pour_tous);
            assert_eq!(attention, secret, "{rendu:?}");
        }
        let (large, _) = typo.measure_text("Tout le document", CORPS * s, Face::Regular);
        assert!(large <= ligne.tout.w);
    }
}

/// **Ce que tous liront ne se clique pas par habitude** : le bouton change de mots et perd son ambre. Partout ailleurs, il le garde.
#[test]
fn rendre_571_pour_tous_le_bouton_change() {
    let theme = crate::theme::Theme::dark();
    let typo = Typography::new();
    let ambre = theme.temps.ambre.to_color_u8();
    let loin = Pointer { x: -1.0, y: -1.0 };
    let montre = |u: &TempsUi| {
        let mut pixmap = tiny_skia::Pixmap::new(500, 900).unwrap();
        let brush = crate::dock::paint::Brush::nouveau((&typo, &theme), 1.0, loin, (0.0, 0.0));
        paint::render_temps_panel(&mut pixmap.as_mut(), &brush, cadre(1.0), u);
        let r = layout_temps_panel(cadre(1.0), u).boutons.unwrap().1;
        let coin = pixmap.pixel((r.x + r.w / 2.0) as u32, (r.y + 3.0) as u32);
        let p = coin.unwrap().demultiply();
        let la = (p.red(), p.green(), p.blue()) == (ambre.red(), ambre.green(), ambre.blue());
        (paint::restaurer_quoi(u), la)
    };
    let cas = [
        (
            ui(true, Some(rend(Quoi::Contenu, true))),
            ("Restaurer pour tous", false),
        ),
        (
            ui(true, Some(rend(Quoi::Contenu, false))),
            ("Restaurer seulement ceci", true),
        ),
        (
            ui(false, Some(rend(Quoi::Contenu, true))),
            ("Restaurer cet état", true),
        ),
        (
            ui(true, Some(Err(RienARendre::Pareil))),
            ("Restaurer seulement ceci", false),
        ),
    ];
    for (u, attendu) in cas {
        assert_eq!(montre(&u), attendu);
    }
}
