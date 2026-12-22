//! Les lois du dessin des dossiers. La première est celle qui manquait : qu'il y ait des
//! pixels.

use super::*;
use crate::renderer::domain::DomainTints;
use crate::theme::Theme;
use crate::typography::Typography;
use glucose_core::types::{CanvasFolder, Viewport};
use tiny_skia::Pixmap;

/// Un tableau portant un dossier à une place et une taille connues.
fn store_avec_dossier(x: f64, y: f64, w: f64, h: f64) -> Store {
    let mut store = Store::new("test");
    let mut f = CanvasFolder::new("fold-1", "Recherches", "board-enfant");
    f.x = x;
    f.y = y;
    f.width = w;
    f.height = h;
    f.color = "#60a5fa".into();
    if let Some(board) = store.project.boards.first_mut() {
        board.folders.push(f);
        board.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    store
}

/// Dessine le tableau dans un pixmap noir et rend le nombre de pixels encrés.
fn encre(store: &Store) -> (Pixmap, usize) {
    let mut pixmap = Pixmap::new(800, 600).expect("pixmap");
    pixmap.fill(Color::from_rgba8(0, 0, 0, 255));
    let typography = Typography::new();
    let theme = Theme::dark();
    let tints = DomainTints::default();
    let kit = PaintKit {
        typography: &typography,
        math: &crate::renderer::math::MathRenderer::new(),
        mises_en_page: &Default::default(),
        tints: &tints,
        theme: &theme,
        sens: &Default::default(),
        defilement: &Default::default(),
    };
    let vp = store.viewport();
    let rangs = glucose_core::quadtree::tous_les_rangs(
        store.active_board().expect("la preuve a un tableau actif"),
    );
    let mut index = glucose_core::quadtree::SpatialHash::new(1000.0);
    if let Some(b) = store.active_board() {
        index.index_board(b);
    }
    let pass = ViewPass {
        board: store.active_board(),
        vp,
        visibles: &rangs,
        vues: &[],
        index: &index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    };
    draw_folders(kit, &mut pixmap.as_mut(), store, pass);
    let n = pixmap
        .pixels()
        .iter()
        .filter(|p| p.red() > 0 || p.green() > 0 || p.blue() > 0)
        .count();
    (pixmap, n)
}

/// **Un dossier laisse des pixels.** C'est le test qui manquait : le renderer ne lisait pas
/// `board.folders`, et un « portail vers un univers complet » n'avait aucune existence visible.
#[test]
fn test_un_dossier_laisse_des_pixels() {
    let store = store_avec_dossier(100.0, 100.0, 300.0, 200.0);
    let (_, encres) = encre(&store);
    assert!(
        encres > 500,
        "{encres} pixels encrés : le dossier doit se voir"
    );

    // Et un tableau sans dossier n'en laisse aucun : c'est bien le dossier qu'on voit.
    let vide = Store::new("vide");
    let (_, rien) = encre(&vide);
    assert_eq!(rien, 0);
}

/// Le cadre est là où le dossier est, et pas ailleurs : ses quatre bords portent de l'encre,
/// et le canevas autour reste vierge.
#[test]
fn test_le_cadre_tombe_sur_les_bords_du_dossier() {
    let store = store_avec_dossier(100.0, 100.0, 300.0, 200.0);
    let (pixmap, _) = encre(&store);
    let encre_en = |x: u32, y: u32| {
        let p = pixmap.pixel(x, y).expect("dans le pixmap");
        p.red() > 0 || p.green() > 0 || p.blue() > 0
    };

    // Le milieu de chaque bord : le pointillé peut tomber sur un vide, donc on regarde une
    // bande de quelques pixels plutôt qu'un point unique.
    let bande = |xs: std::ops::Range<u32>, y: u32| xs.into_iter().any(|x| encre_en(x, y));
    let colonne = |x: u32, ys: std::ops::Range<u32>| ys.into_iter().any(|y| encre_en(x, y));
    assert!(bande(240..260, 100), "bord haut");
    assert!(bande(240..260, 300), "bord bas");
    assert!(colonne(100, 190..210), "bord gauche");
    assert!(colonne(400, 190..210), "bord droit");

    // Loin du dossier, rien.
    assert!(!encre_en(50, 50), "au-dessus à gauche");
    assert!(!encre_en(700, 500), "en bas à droite");
}

/// Le bandeau se sépare du corps à la hauteur exacte que `hit_priority` utilise pour décider
/// qu'un clic tombe dessus. Dessin et clic lisent la même constante, donc ne peuvent pas
/// diverger.
#[test]
fn test_le_bandeau_partage_la_constante_du_picking() {
    assert_eq!(pick_consts::FOLDER_HEADER, 38.0);
    let store = store_avec_dossier(100.0, 100.0, 300.0, 200.0);
    let (pixmap, _) = encre(&store);
    // Le corps entier est teinté à 2,5 % : compter les pixels « encrés » ne distingue rien,
    // puisqu'ils le sont tous. C'est l'INTENSITÉ qu'il faut regarder — la séparation est un
    // trait à 14 %, six fois plus dense que le corps qu'elle traverse.
    let intensite = |y: u32| -> u32 {
        (110..390)
            .map(|x| pixmap.pixel(x, y).expect("dans le pixmap").blue() as u32)
            .sum()
    };
    let a_la_separation = intensite(100 + pick_consts::FOLDER_HEADER as u32);
    let dans_le_corps = intensite(250);
    assert!(
        a_la_separation > dans_le_corps * 3,
        "séparation {a_la_separation} contre corps {dans_le_corps} : le bandeau doit se voir"
    );
    assert!(dans_le_corps > 0, "le corps est bien teinté, lui aussi");
}

/// Les mesures du cadre sont celles de la fiche 06 § 8.1.
#[test]
fn test_les_metriques_sont_celles_de_la_fiche() {
    assert_eq!(CORNER_RADIUS, 10.0);
    assert_eq!((MIN_WIDTH, MIN_HEIGHT), (180.0, 120.0));
    assert_eq!(BORDER_WIDTH, (1.0, 1.4));
    assert_eq!(BORDER_DASH, (3.0, 5.0));
    assert_eq!(GLOW, (3.0, 13.0, 1.5, 89));
    assert_eq!(ICON, (12.0, 11.0));
    assert_eq!((TITLE, TITLE_MAX_CHARS), ((34.0, 23.0, 14.0), 28));
    assert_eq!(BADGE, (38.0, 11.0, 30.0, 16.0, 8.0));
    assert_eq!(
        (BADGE_STROKE, BADGE_FONT, BADGE_BASELINE),
        (0.8, 10.0, 11.5)
    );

    // Les opacités de la fiche sont en pourcentage ; le rendu les veut sur 255. La conversion
    // est vérifiée ici plutôt que recopiée de tête.
    let pourcent = |p: f64| (p * 255.0).round() as u8;
    // Le corps : 2,5 % à la naissance ; choisi, sa loi (OPACITE-1) — `tests/opacite.rs`.
    assert_eq!(OPACITE_DE_NAISSANCE, pourcent(0.025));
    assert_eq!(BORDER_ALPHA, (pourcent(0.14), pourcent(0.45)));
    assert_eq!(ICON_ALPHA, (pourcent(0.45), pourcent(0.70)));
    assert_eq!(BADGE_ALPHA, (pourcent(0.18), pourcent(0.40)));
    assert_eq!(GLOW.3, pourcent(0.35));
    assert_eq!(TITLE_ALPHA, (pourcent(0.55), pourcent(0.85)));
    assert_eq!(BADGE_TEXT_ALPHA, pourcent(0.95));
}

/// Un dossier plus petit que le minimum de la fiche est dessiné au minimum : en deçà, le
/// bandeau de 38 px mangerait le corps.
#[test]
fn test_un_dossier_trop_petit_est_dessine_au_minimum() {
    let mut f = CanvasFolder::new("f", "n", "b");
    f.width = 10.0;
    f.height = 5.0;
    let layout = Layout::new(&f, WorldScale::new(1.0, 1.0));
    assert_eq!((layout.width, layout.height), (MIN_WIDTH, MIN_HEIGHT));
    assert!(
        layout.header < layout.height,
        "le bandeau laisse de la place au corps"
    );
}

/// Un titre trop long est tronqué sur les **caractères**, pas sur les octets : couper au milieu
/// d'un caractère accentué produirait une chaîne qui n'est plus du texte.
#[test]
fn test_le_titre_est_tronque_sur_les_caracteres_pas_les_octets() {
    assert_eq!(truncate("court", 28), "court");
    let long = "é".repeat(40);
    let coupe = truncate(&long, 28);
    assert_eq!(coupe.chars().count(), 28);
    assert!(coupe.ends_with('…'));
    assert_eq!(coupe.chars().filter(|&c| c == 'é').count(), 27);

    // Exactement à la limite, rien n'est coupé.
    let pile = "a".repeat(28);
    assert_eq!(truncate(&pile, 28), pile);
    assert_eq!(truncate(&"a".repeat(29), 28).chars().count(), 28);
}

/// Un dossier entièrement hors de l'écran n'est pas dessiné — la loi L1, appliquée ici sans
/// index spatial puisque l'index ne connaît pas les dossiers.
#[test]
fn test_un_dossier_hors_champ_n_est_pas_dessine() {
    let store = store_avec_dossier(50_000.0, 50_000.0, 300.0, 200.0);
    let (_, encres) = encre(&store);
    assert_eq!(encres, 0);
}

/// Un dossier sélectionné se distingue : plus d'encre qu'au repos, halo et trait plein compris.
#[test]
fn test_un_dossier_selectionne_se_distingue() {
    let store = store_avec_dossier(100.0, 100.0, 300.0, 200.0);
    let (_, au_repos) = encre(&store);

    let mut choisi = store.clone();
    choisi.selected_folder_ids = vec!["fold-1".to_string()].into();
    let (_, selectionne) = encre(&choisi);
    assert!(
        selectionne > au_repos,
        "{selectionne} pixels sélectionné contre {au_repos} au repos"
    );
}

/// **Très dézoomé, rien ne se tait** (GRIS-2, fiche 96) : le cadre reste, et le nom montre le gris de
/// son encre — un dossier nommé et un dossier sans nom ne se dessinent pas pareil. Jusqu'ici, sous
/// le seuil de détail, le bandeau se taisait.
#[test]
fn test_gris_2_tres_dezoome_rien_ne_se_tait() {
    let loin = |nom: &str| {
        let mut store = store_avec_dossier(10.0, 10.0, 3_000.0, 2_000.0);
        if let Some(board) = store.project.boards.first_mut() {
            board.folders[0].name = nom.into();
            board.viewport = Viewport {
                x: 0.0,
                y: 0.0,
                scale: 0.1,
            };
        }
        encre(&store)
    };
    assert!(
        !WorldScale::new(0.1, 1.0).draws_detail(),
        "0,1 est sous le seuil de détail"
    );
    let (nomme, encres) = loin("Recherches et lectures");
    assert!(encres > 100, "{encres} : le cadre se dessine encore");
    let (sans_nom, _) = loin("");
    assert_ne!(
        nomme.data(),
        sans_nom.data(),
        "de loin, le nom montre le gris de son encre"
    );
}

/// **De loin, un dossier choisi garde sa lueur** (GRIS-2, fiche 96). Juste sous le seuil (0,19), son
/// bord haut posé au milieu d'un pixel (100,5) : le trait du cadre reste dans la rangée 100, la
/// lueur — trois unités au-dessus, d'une épaisseur et demie — atteint seule la rangée 99, entre les
/// poignées (le cadre va de 190 à 760, la poignée du milieu est en 475). Compter les pixels encrés
/// ne suffisait pas : un dossier choisi en a plus par son seul trait.
#[test]
fn test_gris_2_de_loin_un_dossier_choisi_garde_sa_lueur() {
    let zoom = 0.19;
    assert!(!WorldScale::new(zoom, 1.0).draws_detail());
    let rangee_99 = |choisi: bool| {
        let mut store = store_avec_dossier(1_000.0, 100.5 / zoom, 3_000.0, 2_000.0);
        if let Some(board) = store.project.boards.first_mut() {
            board.viewport = Viewport {
                x: 0.0,
                y: 0.0,
                scale: zoom,
            };
        }
        if choisi {
            store.selected_folder_ids = vec!["fold-1".to_string()].into();
        }
        let (p, _) = encre(&store);
        (250..420)
            .map(|x| p.pixel(x, 99).map_or(0, |c| c.blue()))
            .max()
            .unwrap_or(0)
    };
    assert_eq!(rangee_99(false), 0, "au repos, rien au-dessus du cadre");
    assert!(
        rangee_99(true) > 0,
        "de loin, la lueur d'un dossier choisi se voit au-dessus de son cadre"
    );
}

// ── La minimap ───────────────────────────────────────────────────────────────

/// Un tableau qui ne contient QUE des dossiers a quand même une minimap : ses bornes les
/// comptent. Sans cela, elles restaient infinies et la minimap disparaissait entièrement.
#[test]
fn test_un_tableau_de_dossiers_seuls_a_une_minimap() {
    let store = store_avec_dossier(1_000.0, 800.0, 300.0, 200.0);
    let mm = crate::ui::layout_minimap(
        &store,
        1440.0,
        900.0,
        1.0,
        crate::ui::visible::Visible::nu((1440.0, 900.0)),
    )
    .expect("un tableau de dossiers doit avoir une minimap");
    // Les bornes englobent le dossier, marge de 200 px comprise.
    assert!(
        mm.min_x <= 1_000.0 && mm.max_x >= 1_300.0,
        "{:?}",
        (mm.min_x, mm.max_x)
    );
    assert!(
        mm.min_y <= 800.0 && mm.max_y >= 1_000.0,
        "{:?}",
        (mm.min_y, mm.max_y)
    );
}

/// Le dossier laisse une trace dans la minimap, à sa couleur — c'est ce qui le distingue d'une
/// membrane, dessinée en gris.
#[test]
fn test_un_dossier_laisse_une_trace_coloree_dans_la_minimap() {
    let store = store_avec_dossier(0.0, 0.0, 600.0, 400.0);
    let theme = Theme::dark();

    let trace = |store: &Store| {
        let mut pixmap = Pixmap::new(1_440, 900).expect("pixmap");
        pixmap.fill(Color::from_rgba8(0, 0, 0, 255));
        crate::ui::minimap::render_minimap(
            &mut pixmap.as_mut(),
            store,
            (&theme, &crate::renderer::sens::SensDesTextes::default()),
            (1_440.0, 900.0),
            (1.0, crate::ui::visible::Visible::nu((1_440.0, 900.0))),
            &mut None,
        );
        // La minimap occupe le coin bas-droit : on n'y regarde que là.
        let mut bleus = 0usize;
        for y in 760..890 {
            for x in 1_230..1_430 {
                let p = pixmap.pixel(x, y).expect("dans le pixmap");
                // #60a5fa est bien plus bleu que rouge ; aucun gris de la chrome ne l'est.
                if p.blue() as i32 - p.red() as i32 > 30 {
                    bleus += 1;
                }
            }
        }
        bleus
    };

    let avec = trace(&store);
    let sans = trace(&Store::new("vide"));
    assert!(
        avec > sans,
        "{avec} pixels bleus avec le dossier, {sans} sans"
    );
    assert!(avec > 20, "{avec} : le contour du dossier doit se voir");
}

// ── Le badge dit ce que le dossier contient ────────────────────────────────

/// L'étiquette du badge, pour toute la gamme que sa largeur permet.
#[test]
fn test_the_badge_label_covers_its_whole_range() {
    let mut buf = [0u8; BADGE_CHIFFRES];
    assert_eq!(badge_label(0, &mut buf), "0");
    assert_eq!(badge_label(7, &mut buf), "7");
    assert_eq!(badge_label(42, &mut buf), "42");
    assert_eq!(badge_label(999, &mut buf), "999");
    assert_eq!(badge_label(1000, &mut buf), "999+");
    assert_eq!(badge_label(usize::MAX, &mut buf), "999+");
}

/// Le compte est celui du tableau enfant, et il ne compte pas les flèches.
#[test]
fn test_the_count_is_the_child_board_content() {
    use glucose_core::types::{Annotation, Board, BoardImage};

    let mut store = Store::new("compte");
    let mut enfant = Board::new("enfant", "Enfant");
    enfant
        .images
        .push(BoardImage::new("i", 0.0, 0.0, 10.0, 10.0));
    enfant
        .annotations
        .push(Annotation::text("t", 0.0, 0.0, "une note"));
    enfant
        .annotations
        .push(Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    store.project.boards.push(enfant);

    // Une image et une note : la flèche relie, elle ne se range pas.
    assert_eq!(store.folder_child_count("enfant"), 2);
    // Un dossier dont le tableau n'existe pas encore ne compte rien, et ne panique pas.
    assert_eq!(store.folder_child_count("fantome"), 0);
}

mod opacite;

/// **🐞 181 — le bord tireté d'un dossier immense** (fiche 418, l'ordre du chef de 23 h 27) : un
/// dossier de 10⁷ unités vu à l'échelle 1 (plus d'un million de tirets) dont le bord du haut
/// traverse l'image. tiny-skia refusait ce tireté entier : le bord disparaissait sans un mot. Le
/// dossier passe par la même coupe que la photo absente, et cette épreuve garde qu'il y passe.
#[test]
fn bug_181_le_bord_d_un_dossier_immense_garde_ses_tirets() {
    let mut f = CanvasFolder::new("f", "n", "b");
    (f.width, f.height) = (1.0e7, 1.0e7);
    let scale = WorldScale::new(1.0, 1.0);
    let layout = Layout::new(&f, scale);
    let etat = Etat {
        tint: (0x60, 0xa5, 0xfa),
        opacite: 255,
        selected: false,
        scale,
        compte: 0,
    };
    let typographie = Typography::new();
    let mut image = Pixmap::new(800, 600).expect("pixmap");
    image.fill(Color::from_rgba8(0, 0, 0, 255));
    let mut pixels = Pixels {
        pixmap: &mut image.as_mut(),
        typographie: &typographie,
    };
    dessiner(&mut pixels, &f, (-5.0e6, 100.0), &layout, &etat);
    // Le rang 99 est au-dessus du corps : seul le bord y laisse de l'encre.
    let encres = (0..800)
        .filter(|&x| image.pixel(x, 99).expect("dans l'image").blue() > 0)
        .count();
    // Des tirets (3, 5) : trois pixels sur huit, plus un bout anticrénelé ; un trait plein en
    // prendrait 800, un bord refusé 0.
    assert!(
        (250..=450).contains(&encres),
        "le bord du haut, tireté : {encres} pixels encrés sur 800"
    );
}
