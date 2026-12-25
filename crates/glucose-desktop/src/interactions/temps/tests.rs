//! Les épreuves de la Time Machine du côté de l'application : sa molette (🐞 108).

use crate::app::GlucoseApp;
use crate::dock::temps::{layout_temps_panel, JalonVu, Rangee};
use crate::dock::TabId;

/// Une Time Machine ouverte à droite, avec `n` jalons, et le cadre de son contenu à l'écran.
fn machine_aux_jalons(n: usize) -> (GlucoseApp, crate::params::ScaledRect) {
    let mut app = GlucoseApp::new();
    app.dock_manager.droite = vec![TabId::Temps];
    app.dock_manager.temps.jalons = (0..n)
        .map(|k| JalonVu {
            apres: k,
            libelle: format!("jalon {k}"),
            nomme: true,
            instant: 0,
            date: None,
        })
        .collect();
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(l, h);
    let (_, cadre) = crate::dock::cadres_ouverts(&app.dock_manager, &app.store, ecran)
        .into_iter()
        .find(|(t, _)| *t == TabId::Temps)
        .expect("ouverte");
    app.mouse_pos = (f64::from(cadre.x + 5.0), f64::from(cadre.y + 5.0));
    (app, cadre)
}

/// **🐞 108 — « + Marquer un jalon » reste à l'écran, quel que soit le nombre de jalons** : la
/// liste montre ce qui tient au-dessus du pied et le dit ; la molette descend vers les plus
/// anciens d'une ligne par cran, jusqu'au premier, et remonte jusqu'au plus récent. Défilée au
/// pixel (TIROIR-6), la Time Machine posait son pied sous tous ses jalons, hors de l'écran.
#[test]
fn bug_108_le_pied_reste_a_l_ecran_et_la_molette_montre_les_anciens() {
    const JALONS: usize = 60;
    let (mut app, cadre) = machine_aux_jalons(JALONS);
    let (_, hauteur) = app.taille_de_la_fenetre();
    let l = layout_temps_panel(cadre, &app.dock_manager.temps);
    assert!(
        l.pied.y + l.pied.h <= hauteur,
        "le pied à {} sous un écran de {hauteur}",
        l.pied.y + l.pied.h
    );
    let montrees = l.lignes.len();
    assert!(montrees > 0 && montrees < JALONS, "{montrees} montrés");
    assert_eq!(l.cachees, JALONS - montrees, "ce qui est caché se dit");
    assert_eq!(
        l.lignes[0].2,
        Rangee::Jalon(JALONS - 1),
        "le plus récent d'abord"
    );
    for _ in 0..JALONS {
        assert!(
            app.molette_sur_la_machine(crate::dock::molette::cran(-1.0)),
            "la molette est à elle"
        );
    }
    assert_eq!(
        app.dock_manager.temps.decalage,
        JALONS - montrees,
        "arrêtée au premier"
    );
    let l = layout_temps_panel(cadre, &app.dock_manager.temps);
    assert_eq!(
        l.lignes.last().map(|r| r.2),
        Some(Rangee::Jalon(0)),
        "le premier se voit"
    );
    assert_eq!(l.lignes.len(), montrees, "autant de lignes, plus bas");
    assert!(l.pied.y + l.pied.h <= hauteur, "le pied, toujours");
    app.molette_sur_la_machine(crate::dock::molette::cran(1.0));
    let l = layout_temps_panel(cadre, &app.dock_manager.temps);
    assert_eq!(
        l.lignes.last().map(|r| r.2),
        Some(Rangee::Jalon(1)),
        "un cran remonte d'un"
    );
    for _ in 0..JALONS {
        app.molette_sur_la_machine(crate::dock::molette::cran(1.0));
    }
    let l = layout_temps_panel(cadre, &app.dock_manager.temps);
    assert_eq!(
        l.lignes[0].2,
        Rangee::Jalon(JALONS - 1),
        "borné au plus récent"
    );
}

/// **🐞 108 — une liste montrée entière laisse passer la molette** (TIROIR-6) : elle n'a rien à
/// faire défiler, le canevas derrière la reçoit.
#[test]
fn bug_108_une_liste_entiere_laisse_passer_la_molette() {
    let (mut app, _) = machine_aux_jalons(2);
    assert!(!app.molette_sur_la_machine(crate::dock::molette::cran(-1.0)));
    assert_eq!(app.dock_manager.temps.decalage, 0);
}

/// **🐞 111 — la loi des listes, sur la Time Machine** : treize quarts de ligne au pavé, chacun
/// trop petit pour en faire une, en font trois, ni plus ni moins ; un cran de molette fait
/// toujours une ligne.
#[test]
fn bug_111_les_jalons_au_pave_font_la_somme() {
    use crate::dock::molette::{cran, pave};
    let (mut app, cadre) = machine_aux_jalons(60);
    let s = crate::theme::clamp_ui_scale(cadre.scale);
    let quart = f64::from(crate::dock::temps::LIGNE * s) / 4.0;
    for _ in 0..13 {
        assert!(app.molette_sur_la_machine(pave(-quart)));
    }
    assert_eq!(app.dock_manager.temps.decalage, 3, "treize quarts : trois");
    app.molette_sur_la_machine(cran(-1.0));
    assert_eq!(app.dock_manager.temps.decalage, 4, "un cran : une");
}
