//! RIDEAU-2 — les languettes des rideaux (fiche 277).

use super::*;

const ECRAN: (f32, f32) = (1600.0, 900.0);

fn ui_avec(r: Rideaux) -> UiState {
    UiState {
        rideaux: Some(r),
        ..UiState::default()
    }
}

/// **Les languettes collent au bord droit**, l'une sous l'autre ; un clic sur chacune dit son
/// geste, à côté d'elles le clic continue sa descente.
#[test]
fn rideau_2_les_languettes_au_bord_droit_repondent_au_clic() {
    let ui = ui_avec(Rideaux::d_une_membrane(
        vec![("tableau-r".into(), Some((255, 0, 0)))],
        glucose_core::types::MembraneMode::Classic,
    ));
    let p = places(&ui, ECRAN);
    assert_eq!(p.len(), 4, "le rideau, « + », puis minimiser et étirer");
    assert!(
        p.iter().all(|b| (b.0 + b.2 - ECRAN.0).abs() < 0.01),
        "collées au bord droit"
    );
    assert!(
        p[1].1 > p[0].1 + p[0].3,
        "l'une sous l'autre, sans se toucher"
    );
    let centre = |b: Boite| (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
    assert_eq!(
        clic(centre(p[0]), ECRAN, &ui),
        Some(UiAction::OuvrirLeRideau("tableau-r".into()))
    );
    assert_eq!(
        clic(centre(p[1]), ECRAN, &ui),
        Some(UiAction::CreerUnRideau)
    );
    assert_eq!(
        clic(centre(p[2]), ECRAN, &ui),
        Some(UiAction::ChangerLeMode(
            glucose_core::types::MembraneMode::Minimized
        ))
    );
    assert_eq!(
        clic(centre(p[3]), ECRAN, &ui),
        Some(UiAction::ChangerLeMode(
            glucose_core::types::MembraneMode::Stretched
        ))
    );
    assert_eq!(clic((p[0].0 - 5.0, p[0].1 + 5.0), ECRAN, &ui), None);
    let retour = ui_avec(Rideaux::d_un_rideau());
    let b = places(&retour, ECRAN)[0];
    assert_eq!(
        clic(centre(b), ECRAN, &retour),
        Some(UiAction::RevenirALaMembrane)
    );
    assert_eq!(
        clic(centre(b), ECRAN, &UiState::default()),
        None,
        "sans rideaux, rien"
    );
}

/// **La bande** a la largeur de sa part, au bord droit ; son bord intérieur se prend pour la
/// tirer, son corps fait glisser vers le premier autre espace ; le curseur dit la part, bornée.
#[test]
fn rideau_bande_largeur_de_la_part_bord_a_tirer_corps_qui_glisse() {
    let mut r = Rideaux::d_une_membrane(
        vec![("tableau-r".into(), None)],
        glucose_core::types::MembraneMode::Classic,
    );
    r.part = 0.25;
    let ui = ui_avec(r);
    let (x, y, w, h) = bande(&ui, ECRAN).expect("la bande");
    assert!(
        (w - 400.0).abs() < 0.01 && (x + w - ECRAN.0).abs() < 0.01,
        "1/4, au bord droit"
    );
    assert!(h > 0.0 && y >= ui.header_height());
    let milieu = y + h / 2.0;
    assert_eq!(
        clic((x, milieu), ECRAN, &ui),
        Some(UiAction::PrendreLaBande)
    );
    assert_eq!(
        clic((x + 60.0, y + 1.0), ECRAN, &ui),
        Some(UiAction::OuvrirLeRideau("tableau-r".into())),
        "le corps de la bande"
    );
    assert_eq!(
        clic((x - 50.0, milieu), ECRAN, &ui),
        None,
        "hors de la bande"
    );
    assert!((part_au_curseur(1200.0, 1600.0) - 0.25).abs() < 1e-6);
    assert_eq!(part_au_curseur(0.0, 1600.0), 0.5, "bornée à 1/2");
    assert_eq!(part_au_curseur(1600.0, 1600.0), 0.05, "bornée à 1/20");
}

/// **Sans rideau, pas de bande** : le seul « + » ; ni bord à tirer, ni corps qui crée un rideau
/// par mégarde.
#[test]
fn rideau_sans_rideau_pas_de_bande() {
    let mut r = Rideaux::d_une_membrane(vec![], glucose_core::types::MembraneMode::Classic);
    r.part = 0.25;
    let ui = ui_avec(r);
    assert_eq!(bande(&ui, ECRAN), None);
    assert_eq!(bord(&ui, ECRAN), None);
    assert_eq!(
        clic((800.0, 400.0), ECRAN, &ui),
        None,
        "hors du « + », le clic descend"
    );
}

/// **La bande nomme l'autre espace** : en focus, « rideau de Lina » à sa couleur ; dans le rideau,
/// le titre de la membrane.
#[test]
fn rideau_bande_nomme_l_autre_espace() {
    use glucose_core::curtain_model::CurtainOwner;
    use glucose_core::types::Annotation;
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Chimie".into());
    }
    store.add_annotation(&tableau, m);
    let moi = CurtainOwner {
        id: "lina".into(),
        name: "Lina".into(),
        color: "#ff0d4b".into(),
    };
    let rideau = store.creer_un_rideau("m", moi, 7).expect("la membrane");
    store.set_active_board_id(&tableau);
    let mut ui = UiState::default();
    decider(&mut ui, &store, Some("m"));
    let r = ui.rideaux.as_ref().expect("la bande");
    assert_eq!(
        r.autre,
        Some(("rideau de Lina".into(), Some((255, 13, 75))))
    );
    store.set_active_board_id(&rideau);
    decider(&mut ui, &store, None);
    let r = ui.rideaux.as_ref().expect("dans le rideau");
    assert_eq!(r.autre.as_ref().map(|a| a.0.as_str()), Some("Chimie"));
}

/// **Une languette de mode dit son état à sa forme** : le mode présent a
/// son signe plein, l'autre un contour — le nombre de pixels d'encre de sa languette change dès
/// que le mode change, et le signe éteint redevient creux.
#[test]
fn rideau_mode_2_la_languette_dit_son_etat_a_sa_forme() {
    use glucose_core::types::MembraneMode::{Classic, Minimized, Stretched};
    let (typo, theme) = (Typography::new(), Theme::dark());
    let encre = |mode| {
        let mut ui = ui_avec(Rideaux::d_une_membrane(Vec::new(), mode));
        tenir(&mut ui, &typo, &theme, ECRAN);
        let p = places(&ui, ECRAN);
        let cache = ui.rideaux_cache.as_ref().expect("dessiné");
        let (ox, oy) = cache.origine;
        let pixels = |b: Boite| {
            let mut n = 0;
            for y in (b.1 - oy) as u32..(b.1 - oy + b.3) as u32 {
                for x in (b.0 - ox) as u32..(b.0 - ox + b.2) as u32 {
                    let c = cache.pixmap.pixel(x, y).expect("dans le tampon");
                    n += usize::from(c.red() > 200 && c.green() > 200 && c.blue() > 200);
                }
            }
            n
        };
        // Languettes : « + » (0), minimiser (1), étirer (2).
        assert!(pixels(p[0]) >= 30, "« + » tracé, du même blanc");
        (pixels(p[1]), pixels(p[2]))
    };
    let (mini_eteinte, etire_eteinte) = (encre(Classic).0, encre(Classic).1);
    let (mini_allumee, etire_ici) = encre(Minimized);
    let (_, etire_allumee) = encre(Stretched);
    assert!(
        mini_allumee > mini_eteinte + 10,
        "minimiser plein quand allumée"
    );
    assert!(
        etire_allumee > etire_eteinte + 10,
        "étirer plein quand allumée"
    );
    assert_eq!(etire_ici, etire_eteinte, "l'autre reste creux");
}

/// **🐞 85 — chaque languette dit son nom et son effet au survol** : une bulle à sa gauche, dont
/// la phrase dit ce que le geste fait ; pointeur ailleurs, plus de bulle.
#[test]
fn rideau_85_la_languette_survolee_dit_son_nom_et_son_effet() {
    use crate::params::Pointer;
    let mut ui = ui_avec(Rideaux::d_une_membrane(
        vec![("tableau-r".into(), Some((255, 0, 0)))],
        glucose_core::types::MembraneMode::Classic,
    ));
    let typo = Typography::new();
    let theme = Theme::dark();
    let p = places(&ui, ECRAN);
    // Chaque languette dit quelque chose de différent, et la phrase n'est pas le nom.
    let dits: Vec<_> = ui
        .rideaux
        .as_ref()
        .unwrap()
        .languettes
        .iter()
        .map(|(g, _)| infobulle::dire(g, None, false))
        .collect();
    for (nom, phrase) in &dits {
        assert!(
            !nom.is_empty() && phrase.len() > nom.len(),
            "{nom} : {phrase}"
        );
    }
    let noms: std::collections::HashSet<_> = dits.iter().map(|d| d.0).collect();
    assert_eq!(noms.len(), dits.len(), "autant de noms que de languettes");
    assert_eq!(dits[2].0, "Minimiser");
    assert!(dits[2].1.contains("rapetisse"), "{}", dits[2].1);
    assert_eq!(dits[3].0, "Étirer");
    // Sur « minimiser » : une bulle, à sa gauche. Ailleurs : aucune.
    let sur = Pointer {
        x: p[2].0 + p[2].2 / 2.0,
        y: p[2].1 + p[2].3 / 2.0,
    };
    infobulle::tenir(&mut ui, &typo, &theme, (ECRAN, sur));
    let c = ui.infobulle_cache.as_ref().expect("la bulle de minimiser");
    let m = infobulle::morceau(&ui).expect("un morceau à poser");
    let crate::ui::chrome::Morceau::Tampon {
        origine, pixmap, ..
    } = m
    else {
        panic!("un tampon");
    };
    assert!(
        origine.0 + pixmap.width() as f32 <= p[2].0,
        "à gauche de la languette"
    );
    assert!(c.dessins == 1);
    // Et l'image entière la tient elle-même, et la pose par-dessus tout le reste de la chrome.
    ui.infobulle_cache = None;
    let mut noms = Vec::new();
    let store = glucose_core::store::Store::new("Projet");
    crate::ui::chrome::parcourir(
        &store,
        &mut ui,
        (
            &typo,
            &theme,
            &crate::renderer::sens::SensDesTextes::default(),
        ),
        (ECRAN, sur),
        |m| {
            if let crate::ui::chrome::Morceau::Tampon { nom, .. } = m {
                noms.push(nom);
            }
        },
    );
    assert_eq!(noms.last(), Some(&"infobulle-rideaux"), "{noms:?}");
    let ailleurs = Pointer { x: 10.0, y: 10.0 };
    infobulle::tenir(&mut ui, &typo, &theme, (ECRAN, ailleurs));
    assert!(
        ui.infobulle_cache.is_none(),
        "pointeur ailleurs : plus de bulle"
    );
}

/// **🐞 104 : la bulle n'est plus « écrasée »** : le nom et la phrase, lus dans
/// les pixels de la bulle, sont deux bandes d'encre. Mesuré le 11/12 : avant, 6 pixels d'air et
/// un nom de 12 pixels d'encre (corps 13), une phrase de 13 (corps 12) ; après, 10, 13 et 14.
#[test]
fn rideau_104_la_bulle_a_de_l_air_entre_ses_lignes() {
    use crate::params::Pointer;
    let mut ui = ui_avec(Rideaux::d_une_membrane(
        vec![("tableau-r".into(), Some((255, 0, 0)))],
        glucose_core::types::MembraneMode::Classic,
    ));
    let (typo, theme) = (Typography::new(), Theme::dark());
    let p = places(&ui, ECRAN);
    let sur = Pointer {
        x: p[2].0 + p[2].2 / 2.0,
        y: p[2].1 + p[2].3 / 2.0,
    };
    infobulle::tenir(&mut ui, &typo, &theme, (ECRAN, sur));
    let bulle = &ui.infobulle_cache.as_ref().expect("la bulle").pixmap;
    let fond = bulle.pixel(bulle.width() / 2, 2).unwrap();
    // Les rangées qui portent de l'encre, bord exclu.
    let encre: Vec<bool> = (2..bulle.height() - 2)
        .map(|y| (4..bulle.width() - 4).any(|x| bulle.pixel(x, y) != Some(fond)))
        .collect();
    let mut bandes: Vec<(usize, usize)> = Vec::new();
    for (y, &e) in encre.iter().enumerate() {
        match (e, bandes.last_mut()) {
            (true, Some(b)) if b.1 + 1 == y => b.1 = y,
            (true, _) => bandes.push((y, y)),
            _ => {}
        }
    }
    assert_eq!(bandes.len(), 2, "le nom, puis la phrase : {bandes:?}");
    let air = bandes[1].0 - bandes[0].1 - 1;
    assert!(
        air >= 9,
        "de l'air entre les lignes : {air} pixels ({bandes:?})"
    );
    let nom = bandes[0].1 - bandes[0].0 + 1;
    assert!(
        nom >= 13,
        "le nom, au corps 14 : {nom} pixels d'encre ({bandes:?})"
    );
    let phrase = bandes[1].1 - bandes[1].0 + 1;
    assert!(
        phrase >= 14,
        "la phrase, au corps 13 : {phrase} pixels ({bandes:?})"
    );
}

/// **Aucune languette qui n'ouvrirait rien** (🐞 145) : chez Bob, ni le rideau personnel d'Alice
/// (parti avant PARTAGE-3), ni un rideau partagé dont le tableau n'est pas encore arrivé ; le sien,
/// oui. Le rail lit les rideaux montrables, comme la bande.
#[test]
fn rideau_145_aucune_languette_qui_n_ouvre_rien() {
    use glucose_core::curtain_model::{create_curtain, CurtainOwner};
    use glucose_core::types::{Annotation, CurtainVisibility};
    let qui = |nom: &str| CurtainOwner {
        id: nom.into(),
        name: nom.into(),
        color: "#ff0d4b".into(),
    };
    let mut store = Store::new("P");
    store.proprietaire = Some("Bob".into());
    let tableau = store.project.active_board_id.clone();
    (store.project.boards).push(glucose_core::types::Board::new("t-alice", "Rideau"));
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { curtains, .. } = &mut m {
        let mut d_alice = create_curtain("c-alice", qui("Alice"), 1);
        d_alice.board_id = Some("t-alice".into());
        let mut en_route = create_curtain("c-partage", qui("Alice"), 2);
        en_route.visibility = CurtainVisibility::Shared;
        en_route.board_id = Some("pas-encore-arrive".into());
        curtains.extend([d_alice, en_route]);
    }
    store.add_annotation(&tableau, m);
    let mut ui = UiState::default();
    decider(&mut ui, &store, Some("m"));
    let r = ui.rideaux.as_ref().expect("le « + » reste");
    assert!(r.onglets.is_empty() && r.autre.is_none() && r.tableau.is_none());
    let sien = store
        .creer_un_rideau("m", qui("Bob"), 3)
        .expect("la membrane");
    store.set_active_board_id(&tableau);
    decider(&mut ui, &store, Some("m"));
    let r = ui.rideaux.as_ref().expect("la bande");
    assert_eq!(r.onglets.len(), 1, "le sien seul");
    assert_eq!(
        r.tableau.as_ref().map(|t| t.0.as_str()),
        Some(sien.as_str())
    );
}

/// **Le rideau d'un autre, venu avec un fichier copié ici, dit que c'est une copie** (🐞 315) : ce que Bob y écrit ne va pas chez
/// Alice. Chez elle, il porte son seul nom.
#[test]
fn rideau_315_la_copie_du_rideau_d_un_autre_se_dit() {
    use glucose_core::curtain_model::CurtainOwner;
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    let m = glucose_core::types::Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    store.add_annotation(&tableau, m);
    let alice = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0d4b".into(),
    };
    store.creer_un_rideau("m", alice, 1).expect("la membrane");
    store.set_active_board_id(&tableau);
    let nom_chez = |store: &mut Store, qui: Option<&str>| {
        store.proprietaire = qui.map(str::to_string);
        let mut ui = UiState::default();
        decider(&mut ui, store, Some("m"));
        let r = ui.rideaux.expect("la bande");
        (r.autre.expect("son titre").0, r.onglets[0].1.clone())
    };
    let dit = |a: &str, b: &str| (a.to_string(), b.to_string());
    let sien = dit("rideau de Alice", "Alice");
    assert_eq!(nom_chez(&mut store, Some("Alice")), sien);
    assert_eq!(
        nom_chez(&mut store, None),
        sien,
        "sans nom, rien à comparer"
    );
    let copie = dit("rideau de Alice, ta copie", "Alice, ta copie");
    assert_eq!(nom_chez(&mut store, Some("Bob")), copie);
}
