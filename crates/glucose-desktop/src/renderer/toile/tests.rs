use crate::params::{Pointer, SceneOverlay};
use crate::present::{banc_gpu, bandes::Bandes};
use crate::renderer::card::{CardLayout, CORNER_RADIUS};
use crate::renderer::{Regard, Renderer};
use crate::ui::UiState;
use glucose_core::membrane_forme::Arrondi;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, Viewport};
use tiny_skia::{Color, Pixmap};

const TAILLE: (u32, u32) = (900, 700);

/// Un texte arrondi, une photo droite, une photo verrouillée, et ce qui est choisi parmi elles.
fn document(echelle: f64, choisis: &[&str]) -> Store {
    let mut store = Store::new("Choix");
    let board = store.project.active_board_id.clone();
    let mut texte = Annotation::text("carte", 60.3, 40.7, "De l'eau");
    if let Annotation::Text { width, height, .. } = &mut texte {
        (*width, *height) = (Some(260.0), Some(120.0));
    }
    store.add_annotation(&board, texte);
    for (id, x) in [("photo", 320.6), ("serree", 60.2)] {
        let mut photo = BoardImage::new(id.to_string(), x, 230.4, 180.0, 140.0);
        photo.locked = id == "serree";
        store.add_image(&board, photo);
    }
    if let Some(b) = store.active_board_mut() {
        b.viewport = Viewport {
            x: 10.2,
            y: 60.9,
            scale: echelle,
        };
    }
    store.clear_selection();
    for id in choisis {
        match *id {
            "carte" => store.select_annotation(id.to_string(), true),
            _ => store.select_image(id.to_string(), true),
        }
    }
    store
}

fn par_le_processeur(store: &Store) -> Pixmap {
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut image = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    Renderer::new().render(
        &mut image.as_mut(),
        store,
        &mut UiState::new(),
        SceneOverlay::sans_rien(&guides),
        Pointer { x: 0.0, y: 0.0 },
        Regard::immobile(),
    );
    image
}

/// La couche du dessus, et l'image que la carte graphique compose s'il y en a une.
fn par_la_carte(store: &Store) -> (Pixmap, Option<Pixmap>) {
    let guides = glucose_core::smart_align::SnapGuides::default();
    let neuf = || Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let (mut dessous, mut dessus, mut renderer) = (neuf(), neuf(), Renderer::new());
    let confie = renderer.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut UiState::new(), Pointer { x: 0.0, y: 0.0 }),
        SceneOverlay::sans_rien(&guides),
        Regard::immobile(),
    );
    let image = banc_gpu::carte().and_then(|(peripherique, file)| {
        banc_gpu::composer_les_cinq_temps(
            (&peripherique, &file),
            TAILLE,
            &confie,
            (&dessous, &dessus),
            &|cle| confie.pixels(&renderer, cle),
        )
    });
    (dessus, image)
}

/// **Choisir un nœud n'écrit rien dans la couche du dessus**, et son cadre se voit pareil sur les deux voies : un texte aux
/// coins ronds, une photo, une photo verrouillée, un groupe ; de près, à sa taille et de loin.
#[test]
fn cadre_443_choisir_ne_charge_pas_la_couche_du_dessus() {
    let choix: [&[&str]; 4] = [&["carte"], &["photo"], &["serree"], &["carte", "photo"]];
    for echelle in [0.21, 1.0, 1.7] {
        let nu = par_le_processeur(&document(echelle, &[]));
        for choisis in choix {
            let nom = format!("{choisis:?} à {echelle}");
            let store = document(echelle, choisis);
            let (dessus, image) = par_la_carte(&store);
            assert!(Bandes::relever(&dessus).vides(), "{nom} : la couche porte");
            let Some(image) = image else { continue };
            let attendue = par_le_processeur(&store);
            assert!(
                banc_gpu::canaux_hors_tolerance(&nu, &attendue, 3) > 100,
                "aveugle : {nom} ne se voit pas"
            );
            let (_, sans) = par_la_carte(&document(echelle, &[]));
            let sans = sans.expect("la carte vient de composer");
            let (pire, de_trop) = banc_gpu::au_dela_d_un_cran((&nu, &sans), (&attendue, &image));
            eprintln!("{nom} : le cadre s'écarte de {pire} au plus");
            assert_eq!(de_trop, 0, "{nom} : {pire} au plus");
        }
    }
}

/// Un seul texte choisi, haut de `hauteur`, son coin en (60, 120) à l'écran.
fn un_texte_choisi(echelle: f64, hauteur: f64) -> Store {
    let mut store = Store::new("Contour");
    let board = store.project.active_board_id.clone();
    let mut texte = Annotation::text("carte", 0.0, 0.0, "a");
    if let Annotation::Text { width, height, .. } = &mut texte {
        (*width, *height) = (Some(110.0), Some(hauteur));
    }
    store.add_annotation(&board, texte);
    store.active_board_mut().expect("un tableau").viewport = Viewport {
        x: 60.3,
        y: 120.6,
        scale: echelle,
    };
    store.select_annotation("carte".into(), false);
    store
}

/// Le canevas vert, le papier rouge, le ruban blanc : combien de points du papier dépassent du ruban, et combien du canevas
/// se voient dedans. Il faut un vert franc : une lettre claire en a un cran de plus que de rouge.
fn hors_du_ruban(image: &Pixmap, forme: &Arrondi, demi: f32) -> (usize, usize) {
    let (mut dehors, mut dedans) = (0, 0);
    for (i, p) in image.pixels().iter().enumerate() {
        let (x, y) = (i as u32 % image.width(), i as u32 / image.width());
        let d = forme.distance(x as f32 + 0.5, y as f32 + 0.5);
        dehors += usize::from(d > demi + 1.0 && p.red() > p.green());
        dedans += usize::from(d < -demi - 1.0 && p.green() > p.red().saturating_add(40));
    }
    (dehors, dedans)
}

/// **Le ruban est-il sur ce bord ?** Son bleu, que ni le papier ni le canevas n'ont, là où passe son milieu ; les poignées en
/// cachent une part.
fn ruban_en_place(image: &Pixmap, forme: &Arrondi) -> bool {
    let (mut vus, mut tous) = (0, 0);
    for (i, p) in image.pixels().iter().enumerate() {
        let (x, y) = (i as u32 % image.width(), i as u32 / image.width());
        if forme.distance(x as f32 + 0.5, y as f32 + 0.5).abs() < 0.25 {
            tous += 1;
            vus += usize::from(p.blue() > 60);
        }
    }
    vus * 2 > tous
}

/// Un moteur au papier rouge et au ruban blanc sur un canevas vert, et de quoi juger son image.
struct Juge {
    renderer: Renderer,
    carte: Option<(wgpu::Device, wgpu::Queue)>,
}

impl Juge {
    fn nouveau() -> Self {
        let mut renderer = Renderer::new();
        renderer.theme.bg_canvas = Color::from_rgba8(0, 180, 0, 255);
        renderer.theme.card_paper = Color::from_rgba8(255, 0, 0, 255);
        renderer.theme.selection_frame = Color::WHITE;
        // L'interface écrit en bleu : ni le papier, ni le canevas.
        renderer.theme.text_primary = Color::from_rgba8(0, 0, 255, 255);
        let carte = banc_gpu::carte();
        Self { renderer, carte }
    }

    /// L'image de cette vue, sur les deux voies : le fond tient dans son ruban, sans trou.
    fn juger(&mut self, store: &Store, (densite, regard): (f32, Regard), haut: f32, nom: &str) {
        let guides = glucose_core::smart_align::SnapGuides::default();
        let neuf = || Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
        let vue = store.active_board().expect("un tableau").viewport;
        let e = vue.scale as f32;
        let (x, y) = (vue.x as f32, vue.y as f32);
        let forme = Arrondi::nouveau(x, y, 110.0 * e, haut * e, CORNER_RADIUS * e);
        let mut ui = UiState::new();
        ui.scale_factor = densite;
        let voir = |image: &Pixmap, voie: &str| {
            let ecarts = hors_du_ruban(image, &forme, densite);
            assert_eq!(ecarts, (0, 0), "{voie}, {nom} : dehors, dedans");
            assert!(ruban_en_place(image, &forme), "{voie}, {nom} : le ruban");
        };
        let rien = || SceneOverlay::sans_rien(&guides);
        let souris = Pointer { x: 0.0, y: 0.0 };
        let r = &mut self.renderer;
        let mut image = neuf();
        r.render(&mut image.as_mut(), store, &mut ui, rien(), souris, regard);
        voir(&image, "processeur");
        let Some((peripherique, file)) = &self.carte else {
            return;
        };
        let (mut dessous, mut dessus) = (neuf(), neuf());
        let confie = r.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            store,
            (&mut ui, souris),
            rien(),
            regard,
        );
        let image = banc_gpu::composer_les_cinq_temps(
            (peripherique, file),
            TAILLE,
            &confie,
            (&dessous, &dessus),
            &|cle| confie.pixels(r, cle),
        )
        .expect("la carte graphique compose l'image");
        voir(&image, "carte graphique");
    }
}

/// **🐞 475 : le fond ne dépasse jamais du ruban, et ne laisse aucun trou.** Trop bas pour ses coins ou non, de loin comme de
/// près, à trois densités, sur les deux voies.
#[test]
fn bug_475_le_fond_tient_dans_son_ruban() {
    let mut juge = Juge::nouveau();
    for echelle in [0.5, 0.7, 1.0, 1.3, 1.6, 2.0, 2.5, 3.0, 4.1, 5.0] {
        for (densite, hauteur) in [(1.0, 40.0), (1.5, 90.0), (2.0, 52.0)] {
            let store = un_texte_choisi(echelle, hauteur);
            let haut = CardLayout::text_card(110.0, hauteur as f32, 1).height;
            let nom = format!("à {echelle} × {densite}, haut de {hauteur}");
            juge.juger(&store, (densite, Regard::immobile()), haut, &nom);
        }
    }
}

/// **🐞 475, pendant que la vue bouge** : la texture du repos sert encore, poussée de fractions de pixel puis étirée, et le
/// ruban se retrace à chaque image. Les deux gardent la même forme.
#[test]
fn bug_475_le_fond_tient_dans_son_ruban_quand_la_vue_bouge() {
    let mut juge = Juge::nouveau();
    for (depart, hauteur) in [(0.7, 40.0), (1.0, 40.0), (1.6, 52.0), (3.0, 90.0)] {
        let mut store = un_texte_choisi(depart, hauteur);
        let haut = CardLayout::text_card(110.0, hauteur as f32, 1).height;
        juge.juger(&store, (1.0, Regard::immobile()), haut, "au départ");
        let repos = store.active_board().map(|b| b.viewport);
        for pas in 1..12 {
            let regard = Regard {
                degradation_permise: pas % 2 == 0,
                en_mouvement: true,
                repos,
            };
            let vue = &mut store.active_board_mut().expect("un tableau").viewport;
            (vue.x, vue.y) = (vue.x + 7.37, vue.y + 3.21);
            if pas > 6 {
                vue.scale *= 1.05;
            }
            let nom = format!("parti de {depart}, pas {pas}");
            juge.juger(&store, (1.0, regard), haut, &nom);
        }
    }
}

/// **Pendant une lecture, le voile couvre les cadres** : ils restent dans la couche, sous lui.
#[test]
fn cadre_443_le_voile_d_une_lecture_couvre_les_cadres() {
    let store = document(1.0, &["carte"]);
    let mut renderer = Renderer::new();
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut suites = |lit: bool| {
        let mut ui = UiState::new();
        ui.lecture = lit.then(|| crate::interactions::lecture::Lecture {
            board: store.project.active_board_id.clone(),
            storyboard: String::new(),
            rang: 0,
            temps: crate::interactions::lecture::Temps::EnPause(0),
            vue_d_avant: store.viewport(),
        });
        let neuf = || Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
        let confie = renderer.rendre_les_couches(
            &mut neuf().as_mut(),
            &mut neuf().as_mut(),
            &store,
            (&mut ui, Pointer { x: 0.0, y: 0.0 }),
            SceneOverlay::sans_rien(&guides),
            Regard::immobile(),
        );
        let choix = crate::present::formes_gpu::Tranche::Choix;
        let suites = confie.formes.suites.iter().filter(|s| s.tranche == choix);
        suites.map(|s| s.primitives.len()).sum::<usize>()
    };
    assert!(suites(false) > 0, "aveugle : aucun cadre confié");
    assert_eq!(suites(true), 0);
}

/// **Un rectangle confié tombe sur la grille où le processeur le peint** : les mêmes points, ni voisin ni bord à moitié.
#[test]
fn cadre_443_un_rectangle_confie_couvre_les_points_peints() {
    for (x, y, w, h) in [
        (3.4, 5.6, 4.3, 2.7),
        (3.5, 5.5, 0.2, 6.5),
        (8.0, 9.0, 3.0, 3.0),
    ] {
        let rect = tiny_skia::Rect::from_xywh(x, y, w, h).expect("un rectangle");
        let blanc = tiny_skia::Color::WHITE;
        let mut image = Pixmap::new(20, 20).expect("un pixmap");
        super::Toile::from(&mut image.as_mut()).rectangle(rect, blanc);
        let peints = |i: usize| image.pixels()[i].alpha() == 255;
        let points: Vec<_> = (0..400).filter(|&i| peints(i)).collect();
        let prises = super::Prises::default();
        super::Toile::du_choix(&mut image.as_mut(), Some(&prises)).rectangle(rect, blanc);
        let crate::present::formes_gpu::Genre::Arrondi { forme, demi } = prises.take()[0].genre
        else {
            panic!("un arrondi");
        };
        let droit = glucose_core::membrane_forme::Arrondi::nouveau;
        let (gauche, haut) = (points[0] % 20, points[0] / 20);
        let (droite, bas) = (
            points[points.len() - 1] % 20 + 1,
            points[points.len() - 1] / 20 + 1,
        );
        let (l, t) = ((droite - gauche) as f32, (bas - haut) as f32);
        assert_eq!(demi, 0.0);
        assert_eq!(forme, droit(gauche as f32, haut as f32, l, t, 0.0));
    }
}
