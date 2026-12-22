//! L'export en planches (P2.7, fiche 68), de bout en bout : chaque planche est le canevas, et le
//! PDF porte ces planches mêmes, octet pour octet.

use super::*;
use crate::epreuve::Dossier;
use glucose_core::store::storyboard::{Format, Grille};
use glucose_core::types::{BoardImage, Reglage};
use std::time::{Duration, Instant};

/// Une photo unie de 100 × 100, écrite dans le dossier, posée centrée en `centre`.
fn poser(app: &mut GlucoseApp, dossier: &Dossier, (id, rvb): (&str, [u8; 3]), centre: (f64, f64)) {
    let fichier = dossier.join(format!("{id}.png"));
    let [r, v, b] = rvb;
    image::RgbaImage::from_pixel(100, 100, image::Rgba([r, v, b, 255]))
        .save(&fichier)
        .expect("une photo d'épreuve");
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new(id, centre.0, centre.1, 60.0, 60.0);
    img.original_width = 100.0;
    img.original_height = 100.0;
    app.disque
        .objets
        .poser_un_fichier(&fichier.to_string_lossy());
    img.src = Some(fichier.to_string_lossy().into_owned());
    app.store.add_image(&board, img);
}

/// Un storyboard de sept cases sur trois colonnes, une photo rouge dans la première et une
/// bleue dans la dernière ; rend son nom.
fn storyboard(dossier: &Dossier) -> (GlucoseApp, String) {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let board = app.store.project.active_board_id.clone();
    let grille = Grille {
        format: Format::Classique,
        largeur: 120.0,
        colonnes: 3,
        ecart: 20.0,
    };
    let d = app
        .store
        .disposition_au_clic((&board, None), grille, (50.0, 40.0));
    let d = glucose_core::store::storyboard::Disposition { nombre: 7, ..d };
    let sb = app.store.disposer((&board, None), d).expect("posé");
    let cases: Vec<_> = app.store.cases(&board, &sb).into_iter().cloned().collect();
    let centre =
        |c: &glucose_core::types::StoryboardPanel| (c.x + c.width / 2.0, c.y + c.height / 2.0);
    poser(
        &mut app,
        dossier,
        ("rouge", [220, 30, 30]),
        centre(&cases[0]),
    );
    poser(
        &mut app,
        dossier,
        ("bleu", [40, 60, 230]),
        centre(&cases[6]),
    );
    app.store.clear_selection();
    app.ui.storyboard.courant = Some(sb.clone());
    (app, sb)
}

/// Attend que l'export ait fini, en relevant ce que son fil dit, comme la boucle.
fn attendre(app: &mut GlucoseApp) {
    let debut = Instant::now();
    while app.attentes.export.is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(120),
            "l'export ne finit pas"
        );
        app.suivre_l_export();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Le pixel de cette planche où tombe ce point du monde — placé d'après le rectangle que la loi
/// du noyau donne à la planche, et non d'après la vue du rendu : une vue fausse, lue par
/// elle-même, se lirait juste (fiche 68).
fn pixel(image: &image::RgbImage, planche: (f64, f64, f64, f64), (x, y): (f64, f64)) -> [u8; 3] {
    let (px, py) = ((x - planche.0) * ECHELLE, (y - planche.1) * ECHELLE);
    assert!(px >= 0.0 && py >= 0.0, "le point est dans la planche");
    image.get_pixel(px as u32, py as u32).0
}

/// **Chaque planche est le canevas** : une image par planche, à la taille des planches ; la
/// photo rouge au centre de la première case de la première, la bleue au centre de la dernière
/// case de la dernière — chacune à sa place dans sa planche.
#[test]
fn test_p2_7_les_planches_en_images_sont_le_canevas() {
    let dossier = Dossier::nouveau("planches-png");
    let (mut app, sb) = storyboard(&dossier);
    let board = app.store.project.active_board_id.clone();
    // Un autre storyboard juste sous la dernière rangée : il tombe dans le rectangle de la
    // dernière planche, et n'y doit pas être (vu sur l'aperçu, fiche 68).
    let d = app.store.disposition_actuelle(&board, &sb).expect("rangé");
    let sous = (d.origine.0, d.origine.1 + 3.0 * d.grille.pas(d.bande).1);
    let autre = app
        .store
        .poser_le_storyboard(&board, d.grille, sous)
        .expect("un autre");
    let sa_case = app.store.cases(&board, &autre)[0].clone();
    let au_milieu = (sa_case.x + sa_case.width / 2.0, sa_case.y + 10.0);
    let planches = preparer(&app, &sb).expect("des planches");
    let nombre = planches.vues.len();
    assert!(nombre >= 2, "sept cases font plusieurs planches : {nombre}");
    let chemin = dossier.join("planches.png");
    app.exporter_les_planches_vers(chemin.clone());
    attendre(&mut app);
    let cases: Vec<_> = app.store.cases(&board, &sb).into_iter().cloned().collect();
    let centre = |k: usize| {
        let c = &cases[k];
        (c.x + c.width / 2.0, c.y + c.height / 2.0)
    };
    let page = |k: usize| {
        let image = image::open(chemin_de_la_planche(&chemin, k, nombre))
            .expect("une planche lisible")
            .to_rgb8();
        assert_eq!(
            (image.width(), image.height()),
            (planches.largeur, planches.hauteur)
        );
        image
    };
    let rectangles = d.planches();
    assert_eq!(rectangles.len(), nombre);
    assert_eq!(pixel(&page(0), rectangles[0], centre(0)), [220, 30, 30]);
    let derniere = nombre - 1;
    let bleu = pixel(&page(derniere), rectangles[derniere], centre(6));
    assert_eq!(
        bleu,
        [40, 60, 230],
        "la dernière case, sur la dernière planche"
    );
    let r = rectangles[derniere];
    assert!(
        au_milieu.1 > r.1 && au_milieu.1 < r.1 + r.3,
        "l'autre storyboard tombe bien dans la dernière planche"
    );
    assert_eq!(
        pixel(&page(derniere), r, au_milieu),
        rvb(Theme::papier().bg_canvas),
        "le fond de la feuille, et non l'autre storyboard"
    );
}

/// Une couleur du thème, en rouge, vert, bleu.
fn rvb(c: tiny_skia::Color) -> [u8; 3] {
    let c = c.to_color_u8();
    [c.red(), c.green(), c.blue()]
}

/// **Le papier des planches se choisit dans le panneau** (fiche 205) : claires à la naissance —
/// la feuille blanche, le cadre d'une case vide en gris clair —, sombres d'un clic sur le
/// sélecteur — le canevas tel qu'on le voit —, claires de nouveau par `Ctrl+Z`. Les photos ne
/// changent jamais : la couleur appartient au contenu.
#[test]
fn planche_205_le_papier_des_planches_se_choisit_et_se_defait() {
    use crate::dock::storyboard::StoryboardIntent;
    let dossier = Dossier::nouveau("planches-papier");
    let (mut app, sb) = storyboard(&dossier);
    let board = app.store.project.active_board_id.clone();
    let d = app.store.disposition_actuelle(&board, &sb).expect("rangé");
    let premiere = d.planches()[0];
    let cases: Vec<_> = app.store.cases(&board, &sb).into_iter().cloned().collect();
    let centre = |k: usize| {
        let c = &cases[k];
        (c.x + c.width / 2.0, c.y + c.height / 2.0)
    };
    // Dans l'écart entre les deux premières cases : la feuille seule.
    let entre = (cases[0].x + cases[0].width + 10.0, centre(0).1);
    let exporter = |app: &mut GlucoseApp, nom: &str| {
        let chemin = dossier.join(nom);
        app.exporter_les_planches_vers(chemin.clone());
        attendre(app);
        let page = chemin_de_la_planche(&chemin, 0, d.planches().len());
        let image = image::open(page).expect("une planche").to_rgb8();
        (
            pixel(&image, premiere, entre),
            pixel(&image, premiere, centre(1)),
            pixel(&image, premiere, centre(0)),
        )
    };
    let papier = Theme::papier();
    let claires = (
        rvb(papier.bg_canvas),
        rvb(papier.storyboard.cadre),
        [220, 30, 30],
    );
    assert_eq!(
        exporter(&mut app, "claires.png"),
        claires,
        "claires à la naissance"
    );
    let clair = |c: [u8; 3]| c.iter().all(|&v| v >= 200);
    assert!(
        clair(claires.0) && clair(claires.1),
        "une feuille claire : {claires:?}"
    );
    let dit = |app: &GlucoseApp| {
        let lecture = crate::dock::storyboard::lecture::Lecture::du(&app.store, &sb, None);
        lecture.expect("le panneau lit le storyboard").planche
    };
    assert_eq!(dit(&app).nom(), "Claires", "le sélecteur le dit");

    app.suivre_le_panneau_du_storyboard(StoryboardIntent::Regler(Reglage::Planche(
        dit(&app).suivante(),
    )));
    assert_eq!(dit(&app).nom(), "Sombres", "le sélecteur a tourné");
    let ecran = &app.renderer.theme;
    let sombres = (
        rvb(ecran.bg_canvas),
        rvb(ecran.storyboard.cadre),
        [220, 30, 30],
    );
    assert_ne!(sombres.0, claires.0, "les deux papiers diffèrent");
    assert_eq!(
        exporter(&mut app, "sombres.png"),
        sombres,
        "sombres d'un clic"
    );

    app.store.undo();
    assert_eq!(
        exporter(&mut app, "rendues.png"),
        claires,
        "Ctrl+Z rend le papier"
    );
}

/// **Le PDF porte une page par planche, et chaque page est la planche même** : l'image d'une
/// page a les octets compressés de la planche en PNG, au bit près.
#[test]
fn test_p2_7_le_pdf_porte_les_planches_memes() {
    let dossier = Dossier::nouveau("planches-pdf");
    let (mut app, sb) = storyboard(&dossier);
    let nombre = preparer(&app, &sb).expect("des planches").vues.len();
    let images = dossier.join("planches.png");
    app.exporter_les_planches_vers(images.clone());
    attendre(&mut app);
    let pdf = dossier.join("planches.pdf");
    app.exporter_les_planches_vers(pdf.clone());
    attendre(&mut app);
    let octets = std::fs::read(&pdf).expect("le PDF");
    assert!(octets.starts_with(b"%PDF-1.4"));
    let compter = |motif: &[u8]| octets.windows(motif.len()).filter(|w| *w == motif).count();
    assert_eq!(compter(b"/Type /Page "), nombre, "une page par planche");
    for k in 0..nombre {
        let png = std::fs::read(chemin_de_la_planche(&images, k, nombre)).expect("la planche");
        let planche = crate::persist::export::pdf::planche(&png).expect("un PNG RVB");
        assert_eq!(
            compter(&planche.idat),
            1,
            "la planche {k} est dans le PDF, telle quelle"
        );
    }
}

/// **Les noms des planches** : celui qu'on a choisi pour une seule, numérotés pour plusieurs.
#[test]
fn test_p2_7_le_nom_de_chaque_planche() {
    let choisi = Path::new("dossier").join("scene 1.png");
    assert_eq!(chemin_de_la_planche(&choisi, 0, 1), choisi);
    assert_eq!(
        chemin_de_la_planche(&choisi, 2, 3),
        Path::new("dossier").join("scene 1-3.png")
    );
}

/// **Le numéro d'une case, dans la bande ou dans le coin, compté seul ou en séquence** (fiche
/// 206), par les sélecteurs du panneau et sur la planche exportée : dans la bande, le badge est
/// sous le cadre et le coin montre la photo ; dans le coin, le badge passe **par-dessus la
/// photo**, et la bande n'a plus que sa feuille ; en séquence, la liste et le titre disent
/// « 1.1 ».
#[test]
fn numero_206_le_numero_passe_dans_le_coin_et_se_compte_en_sequence() {
    use crate::dock::storyboard::{Contenu, StoryboardIntent};
    use glucose_core::types::{Numerotation, PlaceDuNumero};
    let dossier = Dossier::nouveau("planches-numero");
    let (mut app, sb) = storyboard(&dossier);
    let board = app.store.project.active_board_id.clone();
    let d = app.store.disposition_actuelle(&board, &sb).expect("rangé");
    let premiere = d.planches()[0];
    let case = app.store.cases(&board, &sb)[0].clone();
    // La photo rouge couvre sa case, comme une image lâchée qui s'y ajuste.
    if let Some(b) = app.store.active_board_mut() {
        let rouge = b
            .images
            .iter_mut()
            .find(|i| i.id == "rouge")
            .expect("posée");
        (rouge.x, rouge.y) = (case.x, case.y);
        (rouge.width, rouge.height) = (case.width, case.height);
    }
    // Un point dans le badge du coin, et un dans celui de la bande.
    let coin = (case.x + 6.0, case.y + 6.0);
    let bande = (case.x + 6.0, case.y + case.height + 6.0);
    let exporter = |app: &mut GlucoseApp, nom: &str| {
        let chemin = dossier.join(nom);
        app.exporter_les_planches_vers(chemin.clone());
        attendre(app);
        let page = chemin_de_la_planche(&chemin, 0, d.planches().len());
        let image = image::open(page).expect("une planche").to_rgb8();
        (
            pixel(&image, premiere, coin),
            pixel(&image, premiere, bande),
        )
    };
    let papier = Theme::papier();
    let (au_coin, sous) = exporter(&mut app, "bande.png");
    assert_eq!(
        au_coin,
        [220, 30, 30],
        "dans la bande, le coin montre la photo"
    );
    assert_ne!(
        sous,
        rvb(papier.storyboard.bande),
        "le badge est dans la bande"
    );

    let regler = |r| StoryboardIntent::Regler(r);
    app.suivre_le_panneau_du_storyboard(regler(Reglage::Place(PlaceDuNumero::Coin)));
    let (au_coin, sous) = exporter(&mut app, "coin.png");
    assert!(
        au_coin[1] > 150,
        "dans le coin, le badge clair couvre la photo rouge : {au_coin:?}"
    );
    assert_eq!(
        sous,
        rvb(papier.storyboard.bande),
        "la bande n'a plus de badge"
    );

    let numeros = |app: &GlucoseApp| {
        let contenu = Contenu::du(&app.store, &app.ui.storyboard);
        contenu
            .cases
            .iter()
            .map(|c| c.1.clone())
            .take(2)
            .collect::<Vec<_>>()
    };
    assert_eq!(numeros(&app), ["1", "2"], "comptés seuls à la naissance");
    app.suivre_le_panneau_du_storyboard(regler(Reglage::Numerotation(Numerotation::Sequence)));
    assert_eq!(numeros(&app), ["1.1", "1.2"], "en séquence");
    let lue = crate::dock::storyboard::Lecture::du(&app.store, &sb, Some(&case.id));
    let titre = lue.and_then(|l| l.case).map(|c| c.numero);
    assert_eq!(titre.as_deref(), Some("1.1"), "la case lue dit le même");
    app.store.undo();
    assert_eq!(numeros(&app), ["1", "2"], "Ctrl+Z les rend seuls");
}

/// **🐞 204** : un texte que rien ne plafonne plus garde dans la planche la hauteur qu'il montre — une
/// bande ne dessine que les nœuds dont la boîte la touche.
#[test]
fn bug_204_une_planche_porte_le_texte_a_la_hauteur_montree() {
    use crate::persist::export::montree_204_tests::{demandee, sans_la_photo};
    let mut app = sans_la_photo();
    let board = app.store.project.active_board_id.clone();
    let grille = Grille {
        largeur: 400.0,
        colonnes: 1,
        ..Default::default()
    };
    (app.store).poser_le_storyboard(&board, grille, (-50.0, -20.0));
    let sb = app.store.project.boards[0].storyboards[0].id.clone();
    let planches = preparer(&app, &sb).expect("des planches");
    let tableau = planches.store.active_board().expect("le tableau");
    let t = (tableau.annotations.iter().find(|a| a.id() == "t")).expect("dans sa case");
    assert_eq!(t.rect().expect("sa boîte").height, demandee(&app));
}
