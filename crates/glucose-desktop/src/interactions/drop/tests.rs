//! Le routage d'un fichier déposé : trois issues, un lot, une entrée d'annulation.
//!
//! Tout se joue sur de vrais fichiers, écrits dans un dossier temporaire : le classement
//! d'une image passe par le **décodeur**, et un test qui l'aurait simulé n'aurait rien
//! prouvé — c'est justement la divergence entre une liste d'extensions et le décodeur que
//! ce module supprime.

use super::*;
use glucose_core::types::Annotation;
use std::path::PathBuf;

/// Un dossier de travail à soi, effacé à la fin du test.
struct Bac(PathBuf);

impl Bac {
    fn neuf(nom: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("glucose-drop-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dossier de test");
        Self(dir)
    }

    fn ecrit(&self, nom: &str, contenu: &[u8]) -> PathBuf {
        let path = self.0.join(nom);
        std::fs::write(&path, contenu).expect("écriture de test");
        path
    }

    /// Un PNG minuscule mais **vrai** : c'est le décodeur qui doit le reconnaître.
    fn png(&self, nom: &str) -> PathBuf {
        let mut pixmap = tiny_skia::Pixmap::new(3, 2).expect("pixmap");
        pixmap.fill(tiny_skia::Color::from_rgba8(200, 30, 30, 255));
        self.ecrit(nom, &pixmap.encode_png().expect("png"))
    }

    fn sous_dossier(&self, nom: &str) -> PathBuf {
        let path = self.0.join(nom);
        std::fs::create_dir_all(&path).expect("sous-dossier de test");
        path
    }
}

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.journal.clear();
    app
}

fn annotations(app: &GlucoseApp) -> Vec<Annotation> {
    app.store
        .active_board()
        .map(|b| b.annotations.clone())
        .unwrap_or_default()
}

// ── Les trois issues ──────────────────────────────────────────────────────────

/// Un fichier de code devient une carte, avec son contenu dans un bloc marqué.
///
/// C'est le défaut corrigé, dit en une ligne : avant, un `.rs` déposé ne produisait qu'un
/// message d'erreur de décodeur d'images.
#[test]
fn test_a_source_file_becomes_a_card_carrying_its_content() {
    let bac = Bac::neuf("source");
    let path = bac.ecrit("module.rs", b"fn main() { let x = 1; }");
    let mut app = app();
    app.drop_files(std::slice::from_ref(&path));

    let posees = annotations(&app);
    assert_eq!(posees.len(), 1, "une carte, et une seule");
    let Annotation::Text { text, width, .. } = &posees[0] else {
        panic!("un fichier lisible doit donner une carte de texte, pas {posees:?}");
    };
    assert!(text.contains("module.rs"), "le titre porte le nom");
    assert!(
        text.contains("fn main() { let x = 1; }"),
        "le contenu y est"
    );
    assert!(
        text.contains("```rust"),
        "le bloc est marqué de son langage"
    );
    assert_eq!(*width, Some(READABLE_WIDTH));
}

/// Un Markdown se pose tel quel, sans se faire enrober dans un bloc de code.
#[test]
fn test_a_markdown_file_is_not_wrapped_in_a_code_block() {
    let bac = Bac::neuf("markdown");
    let path = bac.ecrit("notes.md", "# Mon titre\n\ndu texte".as_bytes());
    let mut app = app();
    app.drop_files(&[path]);

    let Annotation::Text { text, .. } = &annotations(&app)[0] else {
        panic!("une carte de texte");
    };
    assert!(text.contains("# Mon titre"));
    assert!(
        !text.contains("```"),
        "un Markdown ne s'enrobe pas : {text}"
    );
}

/// Une image se pose comme image — et c'est le **décodeur** qui l'a dit, pas son extension.
#[test]
fn test_an_image_is_recognised_by_its_header_not_its_extension() {
    let bac = Bac::neuf("image");
    // L'extension ment : le fichier s'appelle `.bin`, mais c'est un vrai PNG.
    let menteur = bac.png("photo.bin");
    let mut app = app();
    app.drop_files(&[menteur]);

    let images = app
        .store
        .active_board()
        .map(|b| b.images.len())
        .unwrap_or(0);
    assert_eq!(
        images, 1,
        "le décodeur reconnaît le PNG quelle que soit l'extension"
    );
    assert!(
        annotations(&app).is_empty(),
        "et il ne pose pas aussi un lanceur"
    );
}

/// Un fichier opaque devient une tuile teintée, qui porte le chemin du fichier.
#[test]
fn test_an_opaque_file_becomes_a_tinted_launcher() {
    let bac = Bac::neuf("opaque");
    let path = bac.ecrit("scene.blend", &[0u8, 1, 2, 3]);
    let mut app = app();
    app.drop_files(std::slice::from_ref(&path));

    let posees = annotations(&app);
    let Annotation::Sticky {
        text,
        bg_color,
        source_file,
        width,
        ..
    } = &posees[0]
    else {
        panic!("un fichier opaque doit donner une tuile, pas {posees:?}");
    };
    assert_eq!(text, "scene.blend", "la tuile porte le nom du fichier");
    assert_eq!(
        bg_color.as_deref(),
        Some("#e87d0d"),
        "la teinte de Blender, reprise de Glucose Tauri"
    );
    assert_eq!(source_file.as_deref(), Some(path.to_str().expect("chemin")));
    assert_eq!(*width, Some(LAUNCHER_SIZE.0));
}

/// Une extension inconnue prend la teinte neutre, et reste un lanceur utilisable.
#[test]
fn test_an_unknown_extension_still_gets_a_launcher() {
    let bac = Bac::neuf("inconnu");
    let path = bac.ecrit("chose.zzz", &[9u8; 16]);
    let mut app = app();
    app.drop_files(&[path]);

    let Annotation::Sticky { bg_color, .. } = &annotations(&app)[0] else {
        panic!("une tuile");
    };
    assert_eq!(bg_color.as_deref(), Some("#1a1a2e"));
}

/// Un **dossier** devient son miroir, jamais une carte : c'est `is_dir`
/// qui tranche, pas l'extension de son nom.
#[test]
fn test_a_folder_becomes_its_mirror_rather_than_a_markdown() {
    let bac = Bac::neuf("dossier");
    // Le nom porte une extension lisible, pour vérifier que c'est bien `is_dir` qui tranche
    // et non l'extension : un dossier nommé « travaux.md » n'est pas un Markdown.
    let dossier = bac.sous_dossier("travaux.md");
    let mut app = app();
    app.drop_files(std::slice::from_ref(&dossier));

    assert!(
        annotations(&app).is_empty(),
        "ni carte ni tuile : {:?}",
        annotations(&app)
    );
    let b = app.store.active_board().expect("le tableau");
    let miroir = b.folders.iter().find(|f| f.name == "travaux.md");
    let source = miroir.and_then(|f| f.mirror_source.as_ref());
    assert_eq!(
        source.map(|s| s.root_path.as_str()),
        dossier.to_str(),
        "son miroir (DISQUE-1)"
    );
}

// ── Le lot ────────────────────────────────────────────────────────────────────

/// Un lot se pose en cascade, et tient dans **une** entrée d'annulation.
///
/// winit émet un `DroppedFile` par fichier ; les accumuler puis les poser ensemble est ce
/// qui fait que huit fichiers déposés d'un geste se défont d'un seul `Ctrl+Z`, et non de
/// huit — et qu'ils ne se superposent pas tous au même point.
#[test]
fn test_a_batch_cascades_and_undoes_in_one_step() {
    let bac = Bac::neuf("lot");
    let lot = vec![
        bac.ecrit("un.md", b"premier"),
        bac.ecrit("deux.md", b"second"),
        bac.ecrit("trois.blend", &[0u8; 4]),
    ];
    let mut app = app();
    app.drop_files(&lot);

    let posees = annotations(&app);
    assert_eq!(posees.len(), 3);
    let points: Vec<(f64, f64)> = posees.iter().map(|a| (a.x(), a.y())).collect();
    for paire in points.windows(2) {
        assert!(
            (paire[1].0 - paire[0].0 - CASCADE).abs() < 1e-9,
            "la cascade n'avance pas de {CASCADE} : {points:?}"
        );
    }

    app.store.undo();
    assert!(
        annotations(&app).is_empty(),
        "un seul Ctrl+Z doit défaire le lot entier"
    );
}

/// Un lot vide ne fait rien — et surtout pas une entrée d'annulation ni un toast.
#[test]
fn test_an_empty_batch_does_nothing_at_all() {
    let mut app = app();
    let version = app.store.version;
    let toast = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    app.drop_files(&[]);
    assert_eq!(app.store.version, version, "aucune entree d'annulation");
    assert_eq!(
        app.ui.current_toast.as_ref().map(|t| t.message.clone()),
        toast,
        "et rien a dire : un lot vide n'est pas un echec"
    );
}

/// Un fichier illisible ne fait pas échouer le lot : il devient un lanceur.
#[test]
fn test_a_file_that_cannot_be_read_still_lands() {
    let bac = Bac::neuf("absent");
    let present = bac.ecrit("vrai.md", b"du texte");
    let absent = bac.0.join("jamais-ecrit.md");
    let mut app = app();
    app.drop_files(&[present, absent]);

    assert_eq!(
        annotations(&app).len(),
        1,
        "le fichier présent se pose, l'absent est signalé et passé"
    );
}

// ── Le lanceur, et ce qu'il promet ────────────────────────────────────────────

/// Un lanceur mène à son fichier ; une carte de texte, elle, s'édite.
///
/// Les deux portent un `source_file` — c'est vrai des deux, et c'est utile. La différence
/// est dans le **geste**, pas dans les données : une carte de texte a du texte à éditer,
/// une tuile n'a qu'un nom de fichier.
#[test]
fn test_only_a_tile_leads_to_its_file_a_card_is_edited() {
    let bac = Bac::neuf("geste");
    let mut app = app();
    app.drop_files(&[
        bac.ecrit("lisible.md", b"du texte"),
        bac.ecrit("o.blend", &[0]),
    ]);

    let posees = annotations(&app);
    let carte = posees
        .iter()
        .find(|a| matches!(a, Annotation::Text { .. }))
        .expect("une carte");
    let tuile = posees
        .iter()
        .find(|a| matches!(a, Annotation::Sticky { .. }))
        .expect("une tuile");

    assert!(
        app.store.launcher_target(carte.id()).is_none(),
        "une carte de texte n'est pas un lanceur : un double-clic doit l'ouvrir en édition"
    );
    assert!(
        app.store.launcher_target(tuile.id()).is_some(),
        "la tuile, elle, mène à son fichier"
    );
}

/// La table des teintes est triée et sans doublon — la dichotomie en dépend.
#[test]
fn test_the_accent_table_is_sorted_and_has_no_duplicate() {
    for paire in ACCENT.windows(2) {
        assert!(
            paire[0].0 < paire[1].0,
            "la table des teintes n'est pas triée : {:?} avant {:?}",
            paire[0].0,
            paire[1].0
        );
    }
}

/// Le compte-rendu d'un lot dit ce qui s'est passé, y compris ce qui a raté.
///
/// Un lot ne produit qu'**un** message : huit fichiers déposés ne doivent pas donner huit
/// toasts, et celui qui a raté s'y compte au lieu de s'annoncer seul au milieu des autres.
#[test]
fn test_the_batch_report_counts_both_what_landed_and_what_did_not() {
    assert_eq!(compte_rendu(1, 0), "1 élément posé");
    assert_eq!(compte_rendu(3, 0), "3 éléments posés");
    assert_eq!(compte_rendu(2, 1), "2 éléments posés, 1 illisible");
    assert_eq!(compte_rendu(1, 2), "1 élément posé, 2 illisibles");
    assert_eq!(compte_rendu(0, 4), "Aucun des 4 fichiers n'a pu être posé");
    assert_eq!(compte_rendu(0, 0), "", "un lot vide n'a rien à dire");
}

/// **DEPOT-WEB-2** — un raccourci Internet se pose en lien qu'on peut suivre, pas en carte qui
/// porte son nom de fichier.
///
/// C'est ce que l'utilisateur a vu le 23/09 en glissant deux épingles depuis Pinterest : deux
/// cartes « 1790160747344231500-0-fr.pinterest.com.url », ni image ni lien. Le fichier est ici
/// celui du terrain, aux octets près.
#[test]
fn test_a_web_shortcut_lands_as_a_link_not_as_its_file_name() {
    let bac = Bac::neuf("raccourci");
    let path = bac.ecrit(
        "1790160747344231500-0-fr.pinterest.com.url",
        b"[InternetShortcut]\r\nURL=https://fr.pinterest.com/pin/288441551156395185/\r\n",
    );
    let mut app = app();
    app.drop_files(std::slice::from_ref(&path));

    let posees = annotations(&app);
    assert_eq!(posees.len(), 1, "un raccourci, une carte");
    let Annotation::Text { text, .. } = &posees[0] else {
        panic!("un lien se pose en carte de texte, pas {posees:?}");
    };
    assert!(
        !text.contains(".url"),
        "la carte ne doit pas porter le nom du fichier : {text}"
    );
    // La preuve va jusqu'a ce que le clic emploie : une chaine bien formee en apparence ne
    // prouve pas qu'un lien s'ouvre.
    let debut = text.find("https://").expect("l'adresse est dans la carte");
    assert_eq!(
        crate::interactions::links::url_at(text, debut + 4).as_deref(),
        Some("https://fr.pinterest.com/pin/288441551156395185/"),
        "Ctrl+clic doit suivre l'epingle : {text}"
    );
}

/// **Un dépôt qui ne porte qu'une partie de ce qui était glissé le dit**, avec ce qui s'est posé.
#[test]
fn editeur_234_un_fichier_venu_seul_dit_que_les_autres_manquent() {
    let mut app = app();
    let recolte = crate::plateforme::moisson::Moisson {
        recus: vec![png_livre("main.png")],
        remarque: Some("les autres manquent".into()),
        ..Default::default()
    };
    app.poser_le_depot(None, &recolte);
    let dit = app.ui.toast_message();
    assert_eq!(dit, Some("1 élément posé — les autres manquent"));
}

// ── DEPOT-WEB-5 : l'annonce d'une image qui arrive ─────────────────────────────────────

/// Une livraison, telle que le fil du rapatriement l'envoie : des octets, en mémoire.
fn livraison(numero: u64, recus: Vec<Recu>) -> crate::plateforme::moisson::Depot {
    crate::plateforme::moisson::Depot::Pose {
        numero: Some(numero),
        moisson: crate::plateforme::moisson::Moisson {
            recus,
            ..Default::default()
        }
        .into(),
    }
}

/// Un PNG minuscule mais vrai, livré par une page.
fn png_livre(nom: &str) -> Recu {
    let mut pixmap = tiny_skia::Pixmap::new(3, 2).expect("pixmap");
    pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    Recu::nouveau(nom, pixmap.encode_png().expect("png")).expect("un reçu")
}

/// **Une image annoncée se pose là où on l'a lâchée, même si la vue a bougé pendant qu'elle
/// arrivait** — et son marqueur part dans la même image.
///
/// Avant l'annonce, le point de lâcher restait en pixels d'écran jusqu'à la livraison, et se
/// convertissait avec la vue **du moment de la livraison** : un déplacement pendant la seconde
/// d'attente envoyait l'image ailleurs sur le canevas.
#[test]
fn test_une_image_annoncee_se_pose_au_point_du_lacher() {
    use crate::plateforme::moisson::Depot;
    let mut app = app();
    app.recevoir_le_depot(Depot::EnChemin {
        numero: 7,
        ou: None,
        hote: Some("fr.pinterest.com".into()),
    });
    assert_eq!(app.depot.en_chemin.len(), 1, "le marqueur paraît au lâcher");
    let annonce = app.marqueurs_d_arrivee()[0].monde;

    // La vue part ailleurs pendant la seconde d'attente.
    let board = app.store.project.active_board_id.clone();
    let loin = glucose_core::types::Viewport {
        x: -5000.0,
        y: 3000.0,
        scale: 0.5,
    };
    app.store.set_viewport(&board, loin);
    app.recevoir_le_depot(livraison(7, vec![png_livre("epingle.png")]));

    assert!(
        app.depot.en_chemin.is_empty(),
        "le marqueur part avec la livraison"
    );
    let images = &app.store.active_board().expect("un tableau").images;
    assert_eq!(images.len(), 1);
    assert_eq!((images[0].x, images[0].y), annonce, "au point du lâcher");
}

/// **Une livraison vide retire aussi son marqueur** : sans elle, l'annonce resterait à l'écran
/// pour toujours. Et une livraison qu'aucune annonce n'attend ne retire rien.
#[test]
fn test_une_livraison_vide_retire_son_marqueur() {
    use crate::plateforme::moisson::Depot;
    let mut app = app();
    for numero in [1, 2] {
        app.recevoir_le_depot(Depot::EnChemin {
            numero,
            ou: None,
            hote: Some(String::new()),
        });
    }
    app.recevoir_le_depot(livraison(1, Vec::new()));
    assert_eq!(app.depot.en_chemin.len(), 1);
    assert_eq!(
        app.depot.en_chemin[0].numero, 2,
        "seule l'annonce livrée part"
    );
    app.recevoir_le_depot(livraison(99, Vec::new()));
    assert_eq!(
        app.depot.en_chemin.len(),
        1,
        "une livraison inconnue ne retire rien"
    );
}

// ── DEPOT-4 : ce qu'une page livre ne passe plus par le dossier temporaire ────────────────

/// **Une image livrée par une page se pose sans aucun fichier** : sa clé n'en désigne pas, et
/// ses octets se lisent du registre — jusqu'à ce que le scribe les scelle.
#[test]
fn test_une_image_livree_par_une_page_se_pose_sans_fichier() {
    let mut app = app();
    let recu = png_livre("photo.png");
    let octets = recu.octets.clone();
    app.deposer(&[], vec![recu], &[], (0.0, 0.0), None);
    let images = &app.store.active_board().expect("un tableau").images;
    assert_eq!(images.len(), 1);
    let cle = images[0].src.clone().expect("une clé");
    assert!(cle.starts_with("depot:"), "un nom, pas un chemin : {cle}");
    assert!(!std::path::Path::new(&cle).exists());
    assert_eq!(app.disque.objets.lire(&cle), Some(octets));
    assert_eq!(
        (images[0].original_width, images[0].original_height),
        (3.0, 2.0)
    );
}

/// **Ce qui n'est pas une image va dans les téléchargements**, et devient une tuile qui y
/// mène — comme si le navigateur l'y avait mis. Un nom déjà pris ne s'écrase pas.
#[test]
fn test_ce_qui_n_est_pas_une_image_va_dans_les_telechargements() {
    let bac = Bac::neuf("telechargements");
    let mut app = app();
    app.depot.telechargements = Some(bac.0.clone());
    let pdf = |octets: &[u8]| Recu::nouveau("rapport.pdf", octets.to_vec()).expect("un reçu");
    app.deposer(
        &[],
        vec![pdf(b"%PDF-1 premier"), pdf(b"%PDF-1 second")],
        &[],
        (0.0, 0.0),
        None,
    );
    let tuiles: Vec<String> = annotations(&app)
        .iter()
        .filter_map(|a| match a {
            Annotation::Sticky {
                source_file: Some(f),
                ..
            } => Some(f.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(tuiles.len(), 2, "deux tuiles : {:?}", annotations(&app));
    let premier = bac.0.join("rapport.pdf");
    let second = bac.0.join("rapport (1).pdf");
    assert_eq!(tuiles[0], premier.to_string_lossy());
    assert_eq!(tuiles[1], second.to_string_lossy());
    assert_eq!(std::fs::read(&premier).unwrap(), b"%PDF-1 premier");
    assert_eq!(std::fs::read(&second).unwrap(), b"%PDF-1 second");
}

/// **Une image livrée se scelle dans le document**, avant le geste qui la pose : rien ne
/// dépend plus de rien.
#[test]
fn test_une_image_livree_se_scelle_dans_le_document() {
    use crate::persist::disque::tests::{application, dossier, image_suivante};
    let d = dossier("depot-4-scellee");
    let mut app = application(&d);
    app.save_to(d.join("depot.glucose"));
    app.deposer(&[], vec![png_livre("photo.png")], &[], (0.0, 0.0), None);
    image_suivante(&mut app);
    let cle = app.store.project.boards[0]
        .images
        .last()
        .and_then(|i| i.src.clone())
        .expect("une image");
    assert!(app.disque.objets.est_scellee(&cle));
}

/// **P2, proposition 1 — un lot déposé sur une case du storyboard en remplit une par image**,
/// à la suite, dans le geste du dépôt : un seul `Ctrl+Z` le défait. De vrais PNG,
/// par le chemin de tout dépôt (`deposer`, au point du monde où la main a lâché).
#[test]
fn test_p2_1_un_lot_depose_sur_le_storyboard_remplit_ses_cases() {
    let bac = Bac::neuf("storyboard");
    let lot: Vec<PathBuf> = ["a.png", "b.png", "c.png"]
        .iter()
        .map(|n| bac.png(n))
        .collect();
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let grille = glucose_core::store::storyboard::Grille::default();
    app.store.poser_le_storyboard(&board, grille, (0.0, 0.0));
    app.store.journal.clear();
    let premiere = crate::epreuve::les_cases(&app.store, &board)[0].clone();
    let lacher = (premiere.x + 10.0, premiere.y + 10.0);
    app.deposer(&lot, Vec::new(), &[], lacher, None);
    let mut rangs: Vec<Option<usize>> = app
        .store
        .ids_des_images(&board)
        .iter()
        .map(|id| {
            let i = app.store.image(&board, id)?;
            crate::epreuve::les_cases(&app.store, &board)
                .iter()
                .position(|c| c.contient((i.x, i.y)))
        })
        .collect();
    rangs.sort();
    assert_eq!(rangs, vec![Some(0), Some(1), Some(2)], "une image par case");
    app.store.undo();
    assert!(
        app.store.ids_des_images(&board).is_empty(),
        "un seul Ctrl+Z"
    );
}
