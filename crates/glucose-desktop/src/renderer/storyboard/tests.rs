//! Les épreuves du dessin des cases du storyboard (STORYBOARD-1) : le cadre, la bande, le
//! numéro, aux couleurs de Glucose Tauri, par la voie processeur.

use crate::params::{Pointer, SceneOverlay};
use crate::renderer::{Regard, Renderer};
use crate::ui::UiState;
use glucose_core::store::storyboard::{Format, Grille, DESCRIPTION};
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1440, 900);

/// Un storyboard de huit cases, vu à l'échelle 1 depuis l'origine.
fn document() -> Store {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    store.set_viewport(&board, vue);
    let grille = Grille {
        format: Format::Cinema,
        largeur: 300.0,
        colonnes: 4,
        ecart: 24.0,
    };
    // Centrée sur l'écran, comme avant FANTOME-1 : son coin s'en déduit.
    let (l, h) = grille.etendue(grille.nombre_initial(), DESCRIPTION);
    store.poser_le_storyboard(&board, grille, (720.0 - l / 2.0, 480.0 - h / 2.0));
    store.clear_selection();
    store
}

fn rendre(store: &Store) -> Pixmap {
    let mut image = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let guides = glucose_core::smart_align::SnapGuides::default();
    Renderer::new().render(
        &mut image.as_mut(),
        store,
        &mut UiState::new(),
        SceneOverlay::sans_rien(&guides),
        Pointer { x: -1.0, y: -1.0 },
        Regard::immobile(),
    );
    image
}

fn rgb(image: &Pixmap, (x, y): (f64, f64)) -> (u8, u8, u8) {
    let p = image.pixel(x as u32, y as u32).expect("dans l'image");
    (p.red(), p.green(), p.blue())
}

/// **Le cadre en `#1a1a1a`, la bande en `#111`, le badge en `#222` à 0,9** — les couleurs de
/// Tauri, là où elles se posent ; et le numéro s'écrit dans le badge.
#[test]
fn test_une_case_se_dessine_aux_couleurs_de_tauri() {
    let store = document();
    let board = store.project.active_board_id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[1].clone();
    let image = rendre(&store);
    let milieu = (case.x + case.width / 2.0, case.y + case.height / 2.0);
    assert_eq!(rgb(&image, milieu), (0x1a, 0x1a, 0x1a), "le cadre");
    let bande = (
        case.x + case.width / 2.0,
        case.y + case.height + DESCRIPTION - 4.0,
    );
    assert_eq!(rgb(&image, bande), (0x11, 0x11, 0x11), "la bande");
    // Le badge, en (4, h + 4), 24 × 18 : son coin est du gris du badge, son milieu porte
    // l'encre claire du numéro « 2 ».
    let coin = (case.x + 5.0, case.y + case.height + 5.0);
    let (r, _, _) = rgb(&image, coin);
    assert!((0x1f..=0x22).contains(&r), "le badge : {r:#x}");
    let encre = (0..24)
        .flat_map(|dx| (0..18).map(move |dy| (dx, dy)))
        .map(|(dx, dy)| {
            let at = (
                case.x + 4.0 + f64::from(dx),
                case.y + case.height + 4.0 + f64::from(dy),
            );
            rgb(&image, at).0
        })
        .filter(|r| *r > 0x50)
        .count();
    assert!(
        encre > 5,
        "le numéro s'écrit dans son badge : {encre} pixels clairs"
    );
}

/// **La description s'écrit dans la bande**, à droite du numéro, et seulement là.
#[test]
fn test_la_description_s_ecrit_dans_la_bande() {
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[0].clone();
    let sans = rendre(&store);
    store.ecrire_dans_la_case(
        &board,
        &case.id,
        glucose_core::store::storyboard::Texte::Description,
        "Plan large",
    );
    let avec = rendre(&store);
    let mut changes = Vec::new();
    for y in 0..ECRAN.1 {
        for x in 0..ECRAN.0 {
            if sans.pixel(x, y) != avec.pixel(x, y) {
                changes.push((f64::from(x), f64::from(y)));
            }
        }
    }
    assert!(!changes.is_empty(), "la description ne s'écrit pas");
    let bas = case.y + case.height;
    let dans_la_bande = |&(x, y): &(f64, f64)| {
        x >= case.x + 28.0 && x <= case.x + case.width && y >= bas && y <= bas + DESCRIPTION
    };
    assert!(
        changes.iter().all(dans_la_bande),
        "elle déborde de sa bande"
    );
}

/// **La case choisie porte le contour blanc de Tauri**, à deux unités de son cadre — dans la
/// couche du dessus, par-dessus l'image qu'elle porte. Non choisie, rien.
#[test]
fn test_la_case_choisie_porte_son_contour() {
    let store = document();
    let board = store.project.active_board_id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[1].clone();
    let rendre_avec = |choisie: Option<String>| {
        let mut image = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
        let guides = glucose_core::smart_align::SnapGuides::default();
        let mut ui = UiState::new();
        ui.storyboard.choisie = choisie;
        Renderer::new().render(
            &mut image.as_mut(),
            &store,
            &mut ui,
            SceneOverlay::sans_rien(&guides),
            Pointer { x: -1.0, y: -1.0 },
            Regard::immobile(),
        );
        image
    };
    let au_contour = (case.x + case.width / 2.0, case.y - 1.5);
    let sans = rgb(&rendre_avec(None), au_contour);
    let avec = rgb(&rendre_avec(Some(case.id.clone())), au_contour);
    assert!(sans.0 < 0x40, "sans choix, le canevas : {sans:?}");
    assert!(avec.0 > 0xa0, "choisie, le contour blanc : {avec:?}");
    // P2, proposition 3 (fiche 66) : ses deux « + », au milieu de ses bords — le croisement de
    // leurs traits, clair, là où la géométrie que le clic lit les place.
    let boite = super::boite_a_l_ecran(&case, &store.viewport());
    let [gauche, droite] = super::plus(boite, UiState::new().scale());
    let milieu_de = |(x, y, w, h): (f32, f32, f32, f32)| (x + w / 2.0, y + h / 2.0);
    let mi_hauteur = boite.1 + boite.3 / 2.0;
    assert_eq!(
        milieu_de(gauche),
        (boite.0, mi_hauteur),
        "au milieu du bord gauche"
    );
    assert_eq!(
        milieu_de(droite),
        (boite.0 + boite.2, mi_hauteur),
        "et du droit"
    );
    for (x, y, w, h) in [gauche, droite] {
        let milieu = (f64::from(x + w / 2.0), f64::from(y + h / 2.0));
        let sans = rgb(&rendre_avec(None), milieu);
        let avec = rgb(&rendre_avec(Some(case.id.clone())), milieu);
        assert!(sans.0 < 0x40, "sans choix, pas de « + » : {sans:?}");
        assert!(avec.0 > 0xa0, "choisie, le « + » : {avec:?}");
    }
}

/// **Le plan s'écrit par son sigle, dans la bande, après le numéro** (fiche 67) — et la
/// description passe après lui au lieu de le recouvrir.
#[test]
fn test_le_plan_s_ecrit_par_son_sigle_apres_le_numero() {
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[0].clone();
    let encre = |image: &Pixmap| {
        // Juste après le badge (4 + 24), sur la hauteur du badge.
        (0..24)
            .flat_map(|dx| (0..18).map(move |dy| (dx, dy)))
            .filter(|&(dx, dy)| {
                let at = (
                    case.x + 34.0 + f64::from(dx),
                    case.y + case.height + 4.0 + f64::from(dy),
                );
                rgb(image, at).0 > 0x50
            })
            .count()
    };
    let sans = rendre(&store);
    assert_eq!(
        encre(&sans),
        0,
        "sans plan ni description : la bande est vide là"
    );
    let plan = Some(glucose_core::store::storyboard::Plan::TresGros);
    store.choisir_le_plan(&board, &case.id, plan);
    let avec = rendre(&store);
    assert!(
        encre(&avec) > 5,
        "« TGP » s'écrit : {} pixels",
        encre(&avec)
    );
}

/// Les pixels qui changent de `avant` à `apres`.
fn changes(avant: &Pixmap, apres: &Pixmap) -> Vec<(f64, f64)> {
    let mut changes = Vec::new();
    for y in 0..ECRAN.1 {
        for x in 0..ECRAN.0 {
            if avant.pixel(x, y) != apres.pixel(x, y) {
                changes.push((f64::from(x), f64::from(y)));
            }
        }
    }
    changes
}

/// **Un champ montré s'écrit dans sa rangée, sous la description** (fiche 209) : la bande
/// grandit d'une rangée du gris de la bande, et le texte du champ s'y écrit, à droite de son
/// nom, et seulement là ; caché, il ne s'écrit nulle part.
#[test]
fn champs_209_un_champ_montre_s_ecrit_dans_sa_rangee() {
    use glucose_core::store::storyboard::Texte;
    use glucose_core::types::Reglage;
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let sb = store.storyboards(&board)[0].id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[0].clone();
    let bas = case.y + case.height;
    let sans = rendre(&store);
    store.ecrire_dans_la_case(&board, &case.id, Texte::Champ(0), "Halte");
    assert!(
        changes(&sans, &rendre(&store)).is_empty(),
        "caché, le Dialogue ne s'écrit pas"
    );
    let montrer = Reglage::SousLesCases {
        champ: 0,
        montre: true,
    };
    store.regler_le_storyboard((&board, &sb), montrer);
    let montre = rendre(&store);
    let rangee = (case.x + case.width - 8.0, bas + 2.0 * DESCRIPTION - 4.0);
    assert_eq!(rgb(&montre, rangee), (0x11, 0x11, 0x11), "sa rangée");
    store.ecrire_dans_la_case(&board, &case.id, Texte::Champ(0), "");
    let vide = rendre(&store);
    let ecrit = changes(&vide, &montre);
    assert!(!ecrit.is_empty(), "le Dialogue ne s'écrit pas");
    let dans_sa_rangee = |&(x, y): &(f64, f64)| {
        x >= case.x + 40.0
            && x <= case.x + case.width
            && y >= bas + DESCRIPTION
            && y <= bas + 2.0 * DESCRIPTION
    };
    assert!(
        ecrit.iter().all(dans_sa_rangee),
        "il sort de sa rangée, ou passe sur son nom"
    );
    let nom = (0..36)
        .flat_map(|dx| (8..24).map(move |dy| (dx, dy)))
        .filter(|(dx, dy)| {
            let at = (
                case.x + 4.0 + f64::from(*dx),
                bas + DESCRIPTION + f64::from(*dy),
            );
            rgb(&vide, at).0 > 0x50
        })
        .count();
    assert!(nom > 5, "le nom du champ s'écrit au début de sa rangée");
}

/// **536 — une description trop longue dit qu'elle continue** (fiche 706) : le compte s'écrit à droite de la dernière
/// ligne montrée, dans la bande. Une suite de plus ne change que lui.
#[test]
fn bug_536_une_description_coupee_porte_son_compte() {
    use glucose_core::store::storyboard::Texte;
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let case = crate::epreuve::les_cases(&store, &board)[0].clone();
    let bas = case.y + case.height;
    let mut ecrire = |mots: usize| {
        let texte = "pluie ".repeat(mots);
        store.ecrire_dans_la_case(&board, &case.id, Texte::Description, texte.trim());
        rendre(&store)
    };
    // Soixante mots font déjà plus que les deux lignes de sa bande ; trois cents, bien plus.
    let ecart = changes(&ecrire(60), &ecrire(300));
    // Ses chiffres se tiennent contre le bord droit ; le texte s'arrête bien avant.
    let contre_le_bord = |&(x, _): &(f64, f64)| x > case.x + case.width - 44.0;
    assert!(ecart.iter().any(contre_le_bord), "coupé sans le dire");
    let au_compte = |&(x, y): &(f64, f64)| {
        x > case.x + case.width / 2.0
            && x <= case.x + case.width
            && y > bas
            && y <= bas + DESCRIPTION
    };
    assert!(
        ecart.iter().all(au_compte),
        "autre chose que le compte a changé"
    );
}
