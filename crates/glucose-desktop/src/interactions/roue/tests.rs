//! Les épreuves de la roue de couleur (ROUE-1, fiche 99) : par les vrais gestes — le clic, le
//! glisser, la molette, les touches — sur une membrane choisie.

use super::*;
use glucose_core::couleur::roue::point_de;
use glucose_core::types::Annotation;
use winit::keyboard::{Key, ModifiersState, NamedKey};

const ECRAN: (f32, f32) = (1440.0, 900.0);

/// Une application au tableau vide, l'accueil éteint, une membrane sans couleur choisie.
pub(super) fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&tableau, Annotation::membrane("m", 0.0, 0.0, 320.0, 240.0));
    app.store.select_annotation("m".into(), false);
    // Le décor n'est pas un geste de l'épreuve : sans cela, « rien à défaire » serait déjà faux,
    // et « un geste à défaire » déjà vrai — aveugle.
    app.store.journal.clear();
    app
}

pub(super) fn ecran(app: &GlucoseApp) -> ScreenFrame {
    app.screen_frame(ECRAN.0, ECRAN.1)
}

pub(super) fn couleur(app: &GlucoseApp) -> Option<String> {
    app.store.couleurs_choisies()[0].map(str::to_string)
}

/// La roue placée, telle que le clic la lit.
pub(super) fn plat(app: &GlucoseApp) -> crate::ui::roue::RoueAPlat {
    let e = ecran(app);
    let roue = app.ui.roue.as_ref().expect("la roue");
    let visible = app.ui.ecran_visible((e.width, e.height));
    let typo = &app.renderer.typography;
    let sous = crate::ui::roue::sous_la_roue(roue, &app.store, typo, (visible, e.scale))
        .expect("sous la roue");
    placer(sous, (e.width, e.height), e.scale, roue.opacite.is_some())
}

/// Le point de l'écran d'un point du disque, en fractions de son rayon.
pub(super) fn sur_le_disque(app: &GlucoseApp, (dx, dy): (f64, f64)) -> (f32, f32) {
    let (x, y, d) = plat(app).disque;
    let r = d / 2.0;
    (x + r + dx as f32 * r, y + r + dy as f32 * r)
}

pub(super) fn presser_sur_le_disque(app: &mut GlucoseApp, point: (f64, f64)) {
    let ici = sur_le_disque(app, point);
    presser(app, ici);
}

/// Le curseur va là — le vrai chemin de la souris, et du doigt.
pub(super) fn aller(app: &mut GlucoseApp, (x, y): (f32, f32)) {
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x),
        f64::from(y),
    ));
}

/// Le bouton gauche presse là, par le vrai chemin de la souris.
pub(super) fn presser(app: &mut GlucoseApp, ici: (f32, f32)) {
    aller(app, ici);
    app.handle_mouse_down(winit::event::MouseButton::Left, ECRAN.0, ECRAN.1);
}

pub(super) fn lacher(app: &mut GlucoseApp) {
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// Une touche, par le chemin de ce qui passe avant tout.
pub(super) fn touche(app: &mut GlucoseApp, nommee: NamedKey) {
    app.prendre_la_touche(&Key::Named(nommee), true, None);
}

/// **Glisser dans le disque colore ce qui est choisi, en direct ; valider en fait un seul
/// geste** — un `Ctrl+Z` rend la couleur d'avant.
#[test]
fn roue_1_glisser_colore_en_direct_et_valider_fait_un_seul_geste() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    let rose = PlaceDansLaRoue {
        clarte: 0.7,
        teinte: 0.0,
        saturation: 1.0,
    };
    presser_sur_le_disque(&mut app, point_de(rose));
    let posee = couleur(&app).expect("une couleur, en direct");
    for i in 1..=20 {
        let p = sur_le_disque(
            &app,
            point_de(PlaceDansLaRoue {
                teinte: f64::from(i) * 0.05,
                ..rose
            }),
        );
        aller(&mut app, p);
    }
    lacher(&mut app);
    assert!(
        app.ui.roue.as_ref().is_some_and(|r| r.glisse.is_none()),
        "lâchée, ouverte"
    );
    assert_ne!(
        couleur(&app).as_deref(),
        Some(posee.as_str()),
        "le glisser change la couleur"
    );
    app.valider_la_roue();
    assert!(app.ui.roue.is_none(), "valider ferme la roue");
    app.annuler();
    assert_eq!(
        couleur(&app),
        None,
        "un seul Ctrl+Z rend la couleur d'avant"
    );
}

/// **`Échap` annule tout ce que la roue a fait, sans rien laisser à défaire.**
#[test]
fn roue_1_echap_annule_sans_trace() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    presser_sur_le_disque(&mut app, (0.5, 0.0));
    assert!(couleur(&app).is_some());
    lacher(&mut app);
    touche(&mut app, NamedKey::Escape);
    assert_eq!(couleur(&app), None);
    assert!(app.ui.roue.is_none());
    assert!(!app.store.can_undo(), "rien à défaire");
}

/// **`Ctrl` cale la teinte tous les 30°.**
#[test]
fn roue_1_ctrl_cale_la_teinte() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    app.modifiers = ModifiersState::CONTROL;
    presser_sur_le_disque(&mut app, (0.6, -0.25));
    let teinte = app.ui.roue.as_ref().expect("ouverte").place.teinte;
    let douzieme = teinte / (std::f64::consts::PI / 6.0);
    assert!(
        (douzieme - douzieme.round()).abs() < 1e-9,
        "teinte {teinte}"
    );
}

/// **`Maj` affine** : le même mouvement de la main ne déplace la place que d'un dixième.
#[test]
fn roue_1_maj_affine_d_un_dixieme() {
    let deplacement = |mods: ModifiersState| {
        let mut app = app();
        assert!(app.ouvrir_la_roue());
        app.modifiers = mods;
        let depart = sur_le_disque(&app, (0.0, 0.0));
        presser(&mut app, depart);
        aller(&mut app, (depart.0 + 40.0, depart.1));
        app.ui.roue.as_ref().expect("ouverte").place.saturation
    };
    let (plein, fin) = (
        deplacement(ModifiersState::empty()),
        deplacement(ModifiersState::SHIFT),
    );
    assert!(plein > 0.0);
    assert!(
        (fin * 10.0 - plein).abs() < 1e-9,
        "{fin} × 10 contre {plein}"
    );
}

/// **La molette sur la roue change la clarté d'une différence à peine visible par cran**, et le
/// canevas ne bouge pas.
#[test]
fn roue_1_la_molette_change_la_clarte_d_une_difference_a_peine_visible() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    let avant = app.ui.roue.as_ref().expect("ouverte").place.clarte;
    let vue = app.store.viewport();
    let (x, y, d) = plat(&app).disque;
    aller(&mut app, (x + d / 2.0, y + d / 2.0));
    app.handle_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -2.0));
    let apres = app.ui.roue.as_ref().expect("ouverte").place.clarte;
    assert!(
        (avant - apres - 2.0 * DIFFERENCE_A_PEINE_VISIBLE).abs() < 1e-12,
        "{avant} → {apres}"
    );
    assert_eq!(app.store.viewport(), vue);
}

/// **`Retour arrière` rend « Par défaut »**, la roue restant ouverte.
#[test]
fn roue_1_retour_arriere_rend_par_defaut() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    presser_sur_le_disque(&mut app, (0.5, 0.2));
    assert!(couleur(&app).is_some());
    lacher(&mut app);
    touche(&mut app, NamedKey::Backspace);
    assert_eq!(couleur(&app), None);
    assert!(app.ui.roue.is_some());
}

/// **Un clic hors de la roue la valide**, sans désélectionner : il ne va pas plus loin.
#[test]
fn roue_1_un_clic_dehors_valide_sans_deselectionner() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    presser_sur_le_disque(&mut app, (-0.4, 0.4));
    lacher(&mut app);
    let posee = couleur(&app);
    presser(&mut app, (5.0, 300.0));
    lacher(&mut app);
    assert!(app.ui.roue.is_none());
    assert_eq!(couleur(&app), posee);
    assert!(app.store.selected_annotation_ids.contains("m"));
    assert!(app.store.can_undo(), "validée : un geste à défaire");
}

/// **Sans rien de colorable, la roue ne s'ouvre pas.**
#[test]
fn roue_1_rien_de_colorable_pas_de_roue() {
    let mut app = app();
    app.store.clear_selection();
    assert!(!app.ouvrir_la_roue());
}

/// **La case de la roue, au bout de la barre de couleur, l'ouvre** — au clic comme au doigt.
#[test]
fn roue_1_la_case_de_la_barre_ouvre_la_roue() {
    let mut app = app();
    let e = ecran(&app);
    let barre = crate::ui::couleurs::layout_barre_de_couleur(
        &app.store,
        &app.renderer.typography,
        app.ui.ecran_visible((e.width, e.height)),
        e.scale,
    )
    .expect("la barre");
    let (x, y, w, h) = barre
        .cases
        .iter()
        .find(|c| c.roue)
        .expect("la case de la roue")
        .rect;
    let ici = Pointer {
        x: x + w / 2.0,
        y: y + h / 2.0,
    };
    presser(&mut app, (ici.x, ici.y));
    lacher(&mut app);
    assert!(app.ui.roue.is_some(), "la roue s'ouvre");
    assert_eq!(couleur(&app), None, "l'ouvrir ne colore rien");
}

/// **La roue se dessine** : au centre du disque, le gris de sa clarté ; le curseur va du clair, en
/// haut, au sombre, en bas.
#[test]
fn roue_1_la_roue_se_dessine() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    let clarte = app.ui.roue.as_ref().expect("ouverte").place.clarte;
    let roue = plat(&app);
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    let image = app.pixmap.as_ref().expect("une image");
    let pixel = |x: f32, y: f32| {
        let p = image.pixels()[y as usize * image.width() as usize + x as usize].demultiply();
        Oklch::des_octets((p.red(), p.green(), p.blue()))
    };
    let (x, y, d) = roue.disque;
    let centre = pixel(x + d / 2.0, y + d / 2.0);
    assert!(
        !centre.a_une_teinte(),
        "le centre est gris : chroma {}",
        centre.c
    );
    assert!(
        (centre.l - clarte).abs() < 0.02,
        "à la clarté de la roue : {} contre {clarte}",
        centre.l
    );
    let (cx, cy, cw, ch) = roue.curseur;
    let (haut, bas) = (
        pixel(cx + cw / 2.0, cy + 2.0),
        pixel(cx + cw / 2.0, cy + ch - 2.0),
    );
    assert!(
        haut.l > 0.9 && bas.l < 0.1,
        "du clair au sombre : {} → {}",
        haut.l,
        bas.l
    );
}

/// Une lettre tapée, par le chemin de ce qui passe avant tout.
fn lettre(app: &mut GlucoseApp, c: &str) {
    app.prendre_la_touche(&Key::Character(c.into()), true, None);
}

fn milieu((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

/// **Le code tapé se pose exactement**, en direct ; seuls des chiffres hexadécimaux s'écrivent ;
/// `Entrée` referme le champ, la roue restant ouverte — et `Échap` l'annule ensuite.
#[test]
fn roue_1_le_code_tape_se_pose_exactement() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    let code = plat(&app).code;
    presser(&mut app, milieu(code));
    lacher(&mut app);
    for c in ["f", "z", "f", "#", "8", "8", "0", "0"] {
        lettre(&mut app, c);
    }
    assert_eq!(
        couleur(&app).as_deref(),
        Some("#ff8800"),
        "le code, au bit près"
    );
    touche(&mut app, NamedKey::Enter);
    let roue = app.ui.roue.as_ref().expect("la roue reste ouverte");
    assert!(roue.code.is_none(), "Entrée referme le champ");
    touche(&mut app, NamedKey::Escape);
    assert_eq!(couleur(&app), None, "puis Échap annule la roue");
}

/// Un clic sur le bouton de la pipette.
fn armer(app: &mut GlucoseApp) {
    let bouton = milieu(plat(app).pipette);
    presser(app, bouton);
    lacher(app);
}

/// Une membrane colorée « source », à droite de la choisie, la vue posée à l'origine.
fn avec_une_source(couleur: &str) -> GlucoseApp {
    let mut app = app();
    let tableau = app.store.project.active_board_id.clone();
    let mut source = Annotation::membrane("source", 600.0, 100.0, 320.0, 240.0);
    if let Annotation::Membrane { color, .. } = &mut source {
        *color = Some(couleur.to_string());
    }
    app.store.add_annotation(&tableau, source);
    app.store.select_annotation("m".into(), false);
    let vue = glucose_core::types::Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&tableau, vue);
    app.store.journal.clear();
    // Le clic trouve les nœuds par l'index que l'image construit : une image, comme la boucle.
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    app
}

/// **La pipette prend la couleur que porte un nœud** — celle d'une membrane —, se désarme, et la
/// roue reste ouverte.
#[test]
fn roue_1_la_pipette_prend_la_couleur_d_une_membrane() {
    let mut app = avec_une_source("#20c0ff");
    assert!(app.ouvrir_la_roue());
    armer(&mut app);
    assert!(app.ui.roue.as_ref().is_some_and(|r| r.pipette), "armée");
    presser(&mut app, (760.0, 220.0));
    lacher(&mut app);
    assert_eq!(couleur(&app).as_deref(), Some("#20c0ff"));
    let roue = app.ui.roue.as_ref().expect("la roue reste ouverte");
    assert!(!roue.pipette, "désarmée");
}

/// **Sur une photo, la pipette prend sa couleur moyenne** — le sommet de sa pyramide.
#[test]
fn roue_1_la_pipette_prend_la_couleur_moyenne_d_une_photo() {
    use crate::renderer::magasin::Entree;
    use crate::renderer::photo::Pyramide;
    let mut app = avec_une_source("#20c0ff");
    let mut unie = tiny_skia::Pixmap::new(16, 9).expect("une image");
    for bloc in unie.data_mut().as_chunks_mut::<4>().0 {
        *bloc = [200, 60, 30, 255];
    }
    let cache = &mut app.renderer.magasin.cache;
    cache.insert(
        "unie.png".into(),
        Entree::pour_test(Pyramide::nouvelle(unie)),
    );
    let tableau = app.store.project.active_board_id.clone();
    let mut img = glucose_core::types::BoardImage::new("photo", 600.0, 450.0, 200.0, 200.0);
    img.src = Some("unie.png".into());
    app.store.add_image(&tableau, img);
    app.store.selected_image_ids.clear();
    app.store.select_annotation("m".into(), false);
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    assert!(app.ouvrir_la_roue());
    armer(&mut app);
    presser(&mut app, (700.0, 550.0));
    lacher(&mut app);
    assert_eq!(couleur(&app).as_deref(), Some("#c83c1e"));
}

/// **PIPETTE-4 — sur une photo, la pipette prend le pixel exact visé**, pas la moyenne : la moitié
/// gauche rouge, la droite bleue ; et le miroir retourne ce que le clic touche.
#[test]
fn pipette_4_sur_une_photo_le_pixel_sous_le_curseur() {
    use crate::renderer::magasin::Entree;
    use crate::renderer::photo::Pyramide;
    let mut app = avec_une_source("#20c0ff");
    let mut deux = tiny_skia::Pixmap::new(16, 9).expect("une image");
    for (i, bloc) in deux
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        *bloc = match (i % 16 < 8, i / 16 >= 5) {
            (true, false) => [255, 0, 0, 255],
            (true, true) => [0, 255, 0, 255],
            _ => [0, 0, 255, 255],
        };
    }
    app.renderer.magasin.cache.insert(
        "deux.png".into(),
        Entree::pour_test(Pyramide::nouvelle(deux)),
    );
    let tableau = app.store.project.active_board_id.clone();
    let mut img = glucose_core::types::BoardImage::new("photo", 600.0, 450.0, 200.0, 200.0);
    img.src = Some("deux.png".into());
    app.store.add_image(&tableau, img);
    app.store.selected_image_ids.clear();
    app.store.select_annotation("m".into(), false);
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    assert!(app.ouvrir_la_roue());
    for (x, y, attendu) in [
        (540.0, 450.0, "#ff0000"),
        (660.0, 450.0, "#0000ff"),
        (540.0, 520.0, "#00ff00"),
    ] {
        armer(&mut app);
        presser(&mut app, (x, y));
        lacher(&mut app);
        assert_eq!(couleur(&app).as_deref(), Some(attendu), "à ({x}, {y})");
    }
    if let Some(i) = app
        .store
        .active_board_mut()
        .and_then(|b| b.images.iter_mut().find(|i| i.id == "photo"))
    {
        i.miroir = true;
    }
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    armer(&mut app);
    presser(&mut app, (540.0, 450.0));
    lacher(&mut app);
    assert_eq!(couleur(&app).as_deref(), Some("#0000ff"), "retournée");
}

/// **Un nœud sans couleur choisie n'en donne pas** : sa lueur symbiotique ne dit rien.
#[test]
fn roue_1_la_pipette_ne_prend_rien_d_un_noeud_sans_couleur() {
    let mut app = avec_une_source("#20c0ff");
    assert!(app.ouvrir_la_roue());
    armer(&mut app);
    presser(&mut app, (160.0, 220.0));
    lacher(&mut app);
    assert_eq!(
        couleur(&app),
        None,
        "la membrane choisie, sans couleur, n'en donne pas"
    );
    assert!(
        app.ui.roue.as_ref().is_some_and(|r| !r.pipette),
        "désarmée, ouverte"
    );
}

/// **Le disque ne se redessine qu'au-delà d'une demi-différence à peine visible de clarté** :
/// glisser le curseur ne refait pas le disque à chaque pixel ; l'anneau et l'aperçu, eux, suivent.
#[test]
fn roue_1_le_disque_ne_se_refait_qu_au_dela_d_une_demi_difference_visible() {
    let mut app = app();
    assert!(app.ouvrir_la_roue());
    let pixels = |app: &GlucoseApp| {
        app.ui
            .roue
            .as_ref()
            .expect("ouverte")
            .disque
            .data()
            .to_vec()
    };
    let depart = app.ui.roue.as_ref().expect("ouverte").place;
    let avant = pixels(&app);
    let pres = DIFFERENCE_A_PEINE_VISIBLE / 5.0;
    app.poser_la_place(PlaceDansLaRoue {
        clarte: depart.clarte + pres,
        ..depart
    });
    assert_eq!(
        pixels(&app),
        avant,
        "un cinquième de différence visible : le même disque"
    );
    assert!(
        (app.ui.roue.as_ref().expect("ouverte").place.clarte - depart.clarte - pres).abs() < 1e-12
    );
    let loin = DIFFERENCE_A_PEINE_VISIBLE / 2.0;
    app.poser_la_place(PlaceDansLaRoue {
        clarte: depart.clarte + loin,
        ..depart
    });
    assert_ne!(
        pixels(&app),
        avant,
        "une demi-différence visible : le disque se refait"
    );
}

/// **PIPETTE-1 — viser la lueur d'un texte coloré prend sa couleur** (sa note du 23/11 : son papier
/// est gris, sa couleur se voit autour de lui) : dans le vide, cinquante sous sa boîte — au-delà de
/// l'étalement (trente), là où seul le flou porte encore sa couleur —, la pipette prend son bleu ;
/// deux cent quarante plus bas, hors de sa lueur, rien. **L'envers** : le sommet de l'arbitre, la
/// loi d'avant, n'y trouvait que le vide.
#[test]
fn pipette_1_viser_la_lueur_d_un_texte_prend_sa_couleur() {
    let mut app = avec_un_texte_bleu();
    assert!(
        app.pick_candidate_at(1150.0, 410.0).is_none(),
        "l'envers : sous la lueur, l'arbitre ne voit que le vide"
    );
    assert!(app.ouvrir_la_roue());
    armer(&mut app);
    presser(&mut app, (1150.0, 600.0));
    lacher(&mut app);
    assert_eq!(couleur(&app), None, "hors de sa lueur, rien");
    armer(&mut app);
    presser(&mut app, (1150.0, 410.0));
    lacher(&mut app);
    assert_eq!(
        couleur(&app).as_deref(),
        Some("#2a8cf9"),
        "sa lueur, son bleu"
    );
}

/// La source de la roue, et un texte bleu de 300 × 60 en (1000, 300) ; la membrane « m » choisie.
fn avec_un_texte_bleu() -> GlucoseApp {
    let mut app = avec_une_source("#20c0ff");
    let tableau = app.store.project.active_board_id.clone();
    let mut bleu = Annotation::text("bleu", 1000.0, 300.0, "Un texte bleu.");
    if let Annotation::Text {
        width,
        height,
        color,
        ..
    } = &mut bleu
    {
        (*width, *height, *color) = (Some(300.0), Some(60.0), Some("#2a8cf9".into()));
    }
    app.store.add_annotation(&tableau, bleu);
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    app
}

/// Ce que la pipette armée viserait, selon la roue.
fn vise(app: &GlucoseApp) -> Option<Option<(u8, u8, u8)>> {
    app.ui.roue.as_ref().and_then(|r| r.vise)
}

/// Ce que dit le champ du code de la roue ouverte.
fn code_dit(app: &GlucoseApp) -> String {
    crate::ui::roue::texte_du_code(app.ui.roue.as_ref().expect("la roue ouverte"))
}

/// La couleur que la case « après » de la roue dessinée montre, en son milieu.
fn case_apres(app: &GlucoseApp) -> (u8, u8, u8) {
    let mut pixmap = tiny_skia::Pixmap::new(ECRAN.0 as u32, ECRAN.1 as u32).expect("pixmap");
    let e = ecran(app);
    let barre = crate::ui::couleurs::layout_barre_de_couleur(
        &app.store,
        &app.renderer.typography,
        app.ui.ecran_visible((e.width, e.height)),
        e.scale,
    )
    .expect("la barre de couleur");
    let roue = app.ui.roue.as_ref().expect("la roue ouverte");
    let outils = (&app.renderer.typography, &crate::theme::Theme::dark());
    let lieu = ((e.width, e.height), e.scale);
    crate::ui::roue::draw_roue(&mut pixmap.as_mut(), roue, barre.rect, outils, lieu);
    let (x, y) = milieu(plat(app).apres);
    let p = pixmap.pixel(x as u32, y as u32).expect("dans l'écran");
    (p.red(), p.green(), p.blue())
}

/// **PIPETTE-2 — armée, la roue montre ce qu'elle prendrait** (sa note du 23/11 : *« pour que ce
/// soit visible »*) : sur la lueur du texte bleu, son bleu — dans la case « après » et le code —,
/// et la croix au curseur ; dans le vide, « Aucune » ; sur la roue, elle ne vise rien ; un
/// clic la désarme, et la roue cesse de viser. **L'envers** : désarmée, la souris ne vise rien, le
/// code dit la couleur posée et le curseur reste la flèche.
#[test]
fn pipette_2_armee_la_roue_montre_ce_qu_elle_prendrait() {
    use winit::window::CursorIcon;
    let mut app = avec_un_texte_bleu();
    assert!(app.ouvrir_la_roue());
    aller(&mut app, (1150.0, 410.0));
    assert_eq!(vise(&app), None, "désarmée, elle ne vise rien");
    assert_eq!(code_dit(&app), crate::ui::couleurs::PAR_DEFAUT);
    assert_eq!(app.current_cursor(), CursorIcon::Default);
    armer(&mut app);
    aller(&mut app, (1150.0, 410.0));
    assert_eq!(
        vise(&app),
        Some(Some((0x2a, 0x8c, 0xf9))),
        "sa lueur, son bleu"
    );
    assert_eq!(
        code_dit(&app),
        "#2a8cf9",
        "le code dit ce qu'elle prendrait"
    );
    assert_eq!(app.current_cursor(), CursorIcon::Crosshair, "la croix vise");
    assert_eq!(
        case_apres(&app),
        (0x2a, 0x8c, 0xf9),
        "la case « après » le montre"
    );
    aller(&mut app, (1150.0, 600.0));
    assert_eq!(vise(&app), Some(None), "dans le vide, rien à prendre — dit");
    assert_eq!(code_dit(&app), crate::ui::roue::RIEN_A_PRENDRE);
    let sur_la_roue = milieu(plat(&app).code);
    aller(&mut app, sur_la_roue);
    assert_eq!(vise(&app), None, "sur la roue, elle ne vise rien");
    assert_eq!(app.current_cursor(), CursorIcon::Default);
    aller(&mut app, (1150.0, 600.0));
    presser(&mut app, (1150.0, 600.0));
    lacher(&mut app);
    assert_eq!(vise(&app), None, "le clic la désarme");
    assert_eq!(app.current_cursor(), CursorIcon::Default);
}

/// **« Aucune » tient dans le champ du code**, à toutes les échelles de l'interface (ECHELLE-1, de
/// 50 à 300 %) : un libellé qui déborde passe sous le bouton de la pipette — « Rien à prendre »,
/// le premier choisi, y prenait 83 pixels sur 72.
#[test]
fn pipette_2_rien_a_prendre_tient_dans_le_code() {
    let app = app();
    let typo = &app.renderer.typography;
    for echelle in [0.5_f32, 1.0, 1.1, 1.25, 1.5, 2.0, 3.0] {
        let s = crate::theme::clamp_ui_scale(echelle);
        let (_, _, largeur, _) = placer((0.0, 800.0, 400.0, 40.0), ECRAN, echelle, false).code;
        let texte = typo
            .measure_text(
                crate::ui::roue::RIEN_A_PRENDRE,
                12.0 * s,
                crate::typography::Face::Regular,
            )
            .0;
        assert!(
            texte + 4.0 * s <= largeur,
            "à {echelle} : {texte} + la marge dépasse {largeur}"
        );
    }
}

/// Un texte de 300 × 60 sans couleur choisie, en `(x, y)`.
fn poser_un_texte_sans_couleur(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64)) {
    let tableau = app.store.project.active_board_id.clone();
    let mut texte = Annotation::text(id, x, y, "Un texte sans couleur choisie.");
    if let Annotation::Text { width, height, .. } = &mut texte {
        (*width, *height) = (Some(300.0), Some(60.0));
    }
    app.store.add_annotation(&tableau, texte);
}

/// **PIPETTE-3 — un texte sans couleur choisie donne celle de sa famille** (sa note du 23/11 :
/// *« la couleur exacte d'un bloc de texte »* — celle que sa lueur montre) : dans sa boîte comme
/// dans sa lueur, la pipette prend la couleur que l'IA lui donne, exactement celle que la lueur
/// peint ; un texte seul, dont la lueur est grise, ne donne rien — dit « Aucune ». **L'envers** :
/// la loi d'avant ne lisait que la couleur choisie, et ce texte n'en porte pas.
#[test]
fn pipette_3_un_texte_sans_couleur_donne_celle_de_sa_famille() {
    use crate::parente::AvisDUnNoeud;
    let mut app = avec_un_texte_bleu();
    poser_un_texte_sans_couleur(&mut app, "famille", (1000.0, 560.0));
    poser_un_texte_sans_couleur(&mut app, "seul", (1000.0, 760.0));
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    let tableau = app.store.project.active_board_id.clone();
    let avis = |famille: Option<usize>| AvisDUnNoeud {
        famille,
        teinte: famille.map(|_| 1.0),
        surete: if famille.is_some() { 1.0 } else { 0.0 },
        parent: None,
    };
    let avis = [("famille", avis(Some(0))), ("seul", avis(None))]
        .into_iter()
        .map(|(id, a)| (id.to_string(), a))
        .collect();
    app.renderer.sens_des_textes =
        crate::renderer::sens::SensDesTextes::avec_l_avis(&tableau, avis);
    let sens = &app.renderer.sens_des_textes;
    let la_famille = app.store.project.annotation(&tableau, "famille").unwrap();
    let peinte = sens.lueur(la_famille).0;
    assert_ne!(peinte, sens.gris(), "sa lueur montre une couleur");
    assert_eq!(
        app.store.couleur_du_noeud("famille"),
        None,
        "l'envers : la loi d'avant n'avait rien à prendre"
    );
    assert!(app.ouvrir_la_roue());
    armer(&mut app);
    aller(&mut app, (1150.0, 590.0));
    assert_eq!(vise(&app), Some(Some(peinte)), "dans sa boîte, sa famille");
    aller(&mut app, (1150.0, 670.0));
    assert_eq!(vise(&app), Some(Some(peinte)), "dans sa lueur, sa famille");
    aller(&mut app, (1150.0, 790.0));
    assert_eq!(vise(&app), Some(None), "un texte seul ne donne rien");
    assert_eq!(code_dit(&app), crate::ui::roue::RIEN_A_PRENDRE);
    presser(&mut app, (1150.0, 670.0));
    lacher(&mut app);
    let hex = glucose_core::couleur::roue::hex(peinte);
    assert_eq!(couleur(&app), Some(hex), "le clic la pose, exacte");
}

/// **VALEURS-1** : la roue dit les valeurs RGB/HSV de la couleur posée, ou de celle que la pipette
/// vise ; la ligne tient dans la roue à toutes les échelles.
#[test]
fn valeurs_1_la_roue_dit_rgb_et_hsv_et_tient() {
    let mut app = app();
    app.ouvrir_la_roue();
    let roue = app.ui.roue.as_mut().expect("la roue");
    roue.apres = Some((255, 0, 128));
    roue.vise = None;
    assert_eq!(
        crate::ui::roue::texte_des_valeurs(roue).as_deref(),
        Some("RGB 255 0 128  HSV 330 100 100")
    );
    roue.vise = Some(Some((0, 0, 255)));
    assert_eq!(
        crate::ui::roue::texte_des_valeurs(roue).as_deref(),
        Some("RGB 0 0 255  HSV 240 100 100"),
        "la pipette qui vise l'emporte"
    );
    roue.vise = Some(None);
    assert_eq!(crate::ui::roue::texte_des_valeurs(roue), None);
    let typo = &app.renderer.typography;
    for echelle in [0.5_f32, 1.0, 1.5, 2.0, 3.0] {
        let s = crate::theme::clamp_ui_scale(echelle);
        let plat = placer((0.0, 800.0, 400.0, 40.0), ECRAN, echelle, false);
        let (x, y, largeur, hauteur) = plat.valeurs;
        let texte = typo
            .measure_text(
                "RGB 255 255 255  HSV 359 100 100",
                10.0 * s,
                crate::typography::Face::Regular,
            )
            .0;
        assert!(
            texte + 2.0 * s <= largeur,
            "à {echelle} : {texte} dépasse {largeur}"
        );
        let (rx, ry, rl, rh) = plat.rect;
        assert!(
            x >= rx && x + largeur <= rx + rl && y + hauteur <= ry + rh,
            "dans la roue"
        );
    }
}
