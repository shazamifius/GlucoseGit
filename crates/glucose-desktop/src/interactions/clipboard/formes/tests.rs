//! COPIER-1 : ce que rassembler une sélection rend, sur une vraie application.

use super::*;
use crate::persist::disque::tests::{application, dossier};
use crate::plateforme::selection::ImagePosee;

/// Un PNG de quatre sur trois, de cette teinte : deux teintes, deux images différentes.
fn png(teinte: u8) -> Vec<u8> {
    let pixels = image::RgbaImage::from_pixel(4, 3, image::Rgba([teinte, 10, 200, 255]));
    let mut o = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(pixels)
        .write_to(&mut o, image::ImageFormat::Png)
        .expect("encodé");
    o.into_inner()
}

/// Pose ces fichiers, tous choisis, et rend le lot de la sélection.
fn lot_de(app: &mut crate::app::GlucoseApp, fichiers: &[std::path::PathBuf]) -> Project {
    let b = app.store.project.active_board_id.clone();
    let mut ids = Vec::new();
    for (k, f) in fichiers.iter().enumerate() {
        app.place_image_file(&b, f, (k as f64 * 300.0, 0.0))
            .expect("posée");
        ids.extend(app.store.selected_image_ids.clone());
    }
    app.store.set_selected_image_ids(ids);
    app.store.extraire_la_selection(&b).expect("un lot")
}

/// **Une image seule part aussi en image** : son PNG, ses pixels — et en fichier, sous son nom
/// d'origine, octet pour octet.
#[test]
fn test_une_image_seule_part_en_image_et_en_fichier() {
    let d = dossier("formes-une");
    let mut app = application(&d);
    let chemin = d.join("ma photo.png");
    std::fs::write(&chemin, png(30)).expect("écrit");
    let lot = lot_de(&mut app, std::slice::from_ref(&chemin));
    let formes = rassembler(&lot, &app.disque.objets, &[], (Some("note".into()), true));
    let image = formes.image.as_ref().expect("l'image seule");
    assert_eq!(image.png, png(30), "un PNG part tel quel");
    assert_eq!(formes.fichiers.len(), 1);
    assert_eq!(formes.fichiers[0].nom, "ma photo.png");
    assert_eq!(formes.fichiers[0].octets.as_slice(), png(30).as_slice());
    assert_eq!(formes.texte.as_deref(), Some("note"));
    let relu = glucose_core::persist::decode(&formes.lot).expect("le lot se relit");
    assert_eq!(relu.project.toutes_les_images().count(), 1);
}

/// **Plusieurs images partent en fichiers, et pas en image** : une image de plus ferait une pièce
/// jointe de trop. Une image posée deux fois n'est qu'un fichier. Et le glisser ne demande pas
/// l'image seule.
#[test]
fn test_plusieurs_images_partent_en_fichiers() {
    let d = dossier("formes-plusieurs");
    let mut app = application(&d);
    let a = d.join("a.png");
    let b = d.join("b.png");
    std::fs::write(&a, png(30)).expect("écrit");
    std::fs::write(&b, png(90)).expect("écrit");
    let lot = lot_de(&mut app, &[a.clone(), b, a]);
    let formes = rassembler(&lot, &app.disque.objets, &[], (None, true));
    assert!(formes.image.is_none(), "pas d'image seule");
    let noms: Vec<&str> = formes.fichiers.iter().map(|f| f.nom.as_str()).collect();
    assert_eq!(noms, ["a.png", "b.png"], "deux fichiers, dans l'ordre");
    let relu = glucose_core::persist::decode(&formes.lot).expect("le lot se relit");
    assert_eq!(relu.project.toutes_les_images().count(), 3, "trois nœuds");

    let seule = d.join("seule.png");
    std::fs::write(&seule, png(150)).expect("écrit");
    let lot = lot_de(&mut app, &[seule]);
    let glisser = rassembler(&lot, &app.disque.objets, &[], (None, false));
    assert!(glisser.image.is_none(), "le glisser ne la demande pas");
    assert_eq!(glisser.fichiers.len(), 1);
}

/// Ce fichier déposé dans ce tableau, choisi, et le lot qui part.
fn lot_du_script(app: &mut crate::app::GlucoseApp, chemin: &Path, texte: &str) -> Project {
    let b = app.store.project.active_board_id.clone();
    let nom = chemin.file_name().and_then(|n| n.to_str()).expect("un nom");
    let mut carte = app
        .carte_lisible(chemin, nom, (0.0, 0.0))
        .expect("un script se lit");
    if let Annotation::Text { text, .. } = &mut carte {
        *text = text.replace("import maya", texte);
    }
    let note = Annotation::text("note", 900.0, 0.0, "une note");
    let ids = vec![carte.id().to_string(), note.id().to_string()];
    app.store.add_annotation(&b, carte);
    app.store.add_annotation(&b, note);
    app.store.set_selected_annotation_ids(ids);
    app.store.extraire_la_selection(&b).expect("un lot")
}

/// Ces fichiers tels que le glisser les écrit, relus : leur nom, leurs octets. Jamais à la place de l'original.
#[cfg(any(
    windows,
    all(unix, not(any(target_os = "macos", target_os = "android")))
))]
fn sur_le_disque(fichiers: &[Fichier], original: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    use crate::plateforme::copies::{dossier_des_copies, EnFichiers};
    let date = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as i64);
    let ecrits = EnFichiers::pour(date, crate::plateforme::selection::Pour::Glisser)
        .ecrits(fichiers)
        .expect("écrits");
    let sortis = (ecrits.iter())
        .map(|c| {
            assert_ne!(*c, original);
            let nom = c.file_name().expect("un nom").to_owned();
            (nom, std::fs::read(c).expect("lu"))
        })
        .collect();
    let _ = std::fs::remove_dir_all(dossier_des_copies().join(date.to_string()));
    sortis
}

/// Là où rien ne se glisse hors de la fenêtre (le Mac, Android) : ce qui partirait.
#[cfg(any(target_os = "macos", target_os = "android"))]
fn sur_le_disque(fichiers: &[Fichier], _: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    let partant = |f: &Fichier| (f.nom.clone().into(), f.octets.to_vec());
    fichiers.iter().map(partant).collect()
}

/// **Un script glissé dehors est son fichier** (CODE-1) : pas touché, il ressort au bit près, même relu d'un document ;
/// changé dans Glucose, c'est cette version qui sort. Celui du disque n'est jamais écrit. `Ctrl+C` d'un script reste du
/// texte : coller un script, c'est coller ses lignes.
#[test]
fn code_1_un_script_se_glisse_comme_son_fichier() {
    let d = dossier("formes-script");
    let mut app = application(&d);
    let chemin = d.join("joints.py");
    let original = "\u{feff}import maya\r\n\tx = '```'\r\n\r\n";
    std::fs::write(&chemin, original).expect("écrit");
    let partis = |lot: &Project, app: &crate::app::GlucoseApp| {
        let formes = rassembler(lot, &app.disque.objets, &[], (None, false));
        sur_le_disque(&formes.fichiers, &chemin)
    };

    let lot = lot_du_script(&mut app, &chemin, "import maya");
    let attendu = |o: &str| vec![("joints.py".into(), o.as_bytes().to_vec())];
    assert_eq!(partis(&lot, &app), attendu(original));
    let copie = rassembler(&lot, &app.disque.objets, &[], (None, true));
    assert!(copie.fichiers.is_empty());
    let relu = glucose_core::persist::decode(&copie.lot).expect("le lot se relit");
    assert_eq!(partis(&relu.project, &app), attendu(original));

    let texte = original.replace("import maya", "import maya.cmds");
    let lot = lot_du_script(&mut app, &chemin, "import maya.cmds");
    std::fs::write(&chemin, "changé depuis").expect("écrit");
    assert_eq!(partis(&lot, &app), attendu(&texte));
    assert_eq!(
        std::fs::read(&chemin).expect("lu"),
        "changé depuis".as_bytes()
    );
}

/// Un script qui déclare un vieil encodage ressort dans cet encodage, au bit près (🐞 221).
#[test]
fn bug_221_un_script_ressort_dans_l_encodage_qu_il_declare() {
    let d = dossier("formes-latin");
    let mut app = application(&d);
    let chemin = d.join("joints.py");
    let original = b"# coding: latin-1\r\nx = '\xe9t\xe9'\r\n";
    std::fs::write(&chemin, original).expect("écrit");
    let lot = lot_du_script(&mut app, &chemin, "import maya");
    let formes = rassembler(&lot, &app.disque.objets, &[], (None, false));
    assert_eq!(formes.fichiers.len(), 1);
    assert_eq!(formes.fichiers[0].octets.as_slice(), original);
}

/// Un `.mel` ne déclare jamais rien : sa carte le retient, et il ressort au bit près. Une flèche ajoutée, que Windows-1252 n'a
/// pas, le fait partir en UTF-8 : le départ le dit.
#[test]
fn bug_221_un_script_sans_declaration_ressort_comme_il_est_entre() {
    let d = dossier("formes-mel");
    let mut app = application(&d);
    let chemin = d.join("joints.mel");
    let original = b"// import maya \xe9t\xe9 \x80\r\n";
    std::fs::write(&chemin, original).expect("écrit");
    let mut partis = |mot: &str| {
        let lot = lot_du_script(&mut app, &chemin, mot);
        let formes = rassembler(&lot, &app.disque.objets, &[], (None, false));
        (formes.fichiers[0].octets.to_vec(), ce_qui_change(&lot))
    };
    assert_eq!(partis("import maya"), (original.to_vec(), None));
    let (octets, dit) = partis("→");
    assert_eq!(octets, "// → été €\r\n".as_bytes());
    assert_eq!(
        dit.as_deref(),
        Some("« joints.mel » part en UTF-8 : un signe ajouté n'existe pas en windows-1252")
    );
}

/// **Le nom d'une image sans fichier d'origine** : « image », et l'extension que ses octets disent.
#[test]
fn test_une_image_sans_fichier_s_appelle_image() {
    assert_eq!(
        nom_en_fichier(&Default::default(), "lot:0123abcd", &png(1)),
        "image.png"
    );
    assert_eq!(
        nom_en_fichier(&Default::default(), "sha256:ff00", b"GIF89a....."),
        "image.gif"
    );
}

/// Des formes faites à la main : avec ou sans texte, avec ou sans image seule, et tant de
/// fichiers.
fn formes_de(texte: bool, image_seule: bool, fichiers: usize) -> Formes {
    Formes {
        absentes: Vec::new(),
        lot: Vec::new(),
        texte: texte.then(|| "note".to_string()),
        image: image_seule.then(|| ImagePosee {
            png: Vec::new(),
            largeur: 1,
            hauteur: 1,
            rgba: vec![0; 4],
        }),
        fichiers: (0..fichiers)
            .map(|k| Fichier {
                nom: format!("{k}.png"),
                octets: Arc::new(vec![1]),
            })
            .collect(),
        date: 0,
    }
}

/// **La règle des formes, une fois pour tous les systèmes** : le lot toujours, le texte s'il y en
/// a ; au presse-papiers, une image seule en image et **jamais aussi** en fichier (Discord en
/// ferait deux pièces jointes) ; sinon les fichiers dès une image — le glisser compris.
#[test]
fn test_les_formes_qui_partent_suivent_une_seule_regle() {
    use crate::plateforme::selection::Forme::{Fichiers, Image, Lot, Texte};
    use crate::plateforme::selection::Pour::{Glisser, PressePapiers};
    assert_eq!(
        formes_de(true, true, 1).offertes(PressePapiers),
        [Lot, Texte, Image]
    );
    assert_eq!(formes_de(false, true, 1).offertes(Glisser), [Lot, Fichiers]);
    assert_eq!(
        formes_de(false, false, 3).offertes(PressePapiers),
        [Lot, Fichiers]
    );
    assert_eq!(
        formes_de(true, false, 0).offertes(PressePapiers),
        [Lot, Texte]
    );
}

/// **Une vidéo gardée à côté emporte son affiche dans un autre document** (fiche 198 § 5) : le lot
/// porte l'affiche, jamais le fichier, qui reste à côté, nommé par son chemin ; collée ailleurs,
/// l'affiche reçoit une clé d'ici et ses octets. Les autres applications reçoivent le fichier.
#[test]
fn affiche_198_une_video_a_cote_emporte_son_affiche_dans_un_autre_document() {
    use crate::persist::objets::Source;
    let d = dossier("formes-affiche");
    let mut app = application(&d);
    let chemin = d.join("v.mp4");
    std::fs::write(&chemin, b"pas vraiment une video").expect("écrit");
    let chemin = chemin.to_string_lossy().into_owned();
    let affiche = "affiche:1:v";
    (app.disque.objets).poser(affiche, Source::Memoire(Arc::new(png(40))));
    let b = app.store.project.active_board_id.clone();
    let mut video = glucose_core::types::BoardImage::new("v", 0.0, 0.0, 16.0, 9.0);
    (video.src, video.affiche) = (Some(chemin.clone()), Some(affiche.into()));
    (video.is_video, video.video.a_cote) = (true, true);
    app.disque.objets.laisser_dehors(&chemin);
    app.store.add_image(&b, video);
    app.store.set_selected_image_ids(vec!["v".into()]);
    let lot = app.store.extraire_la_selection(&b).expect("un lot");
    let formes = rassembler(&lot, &app.disque.objets, &[], (None, false));
    let relu = glucose_core::persist::decode(&formes.lot).expect("le lot se relit");
    assert!(relu.assets.get(affiche).is_some(), "l'affiche voyage");
    assert!(
        relu.assets.get(&chemin).is_none(),
        "le fichier reste à côté"
    );
    assert_eq!(
        formes.fichiers.len(),
        1,
        "les autres applications le reçoivent"
    );

    let mut ailleurs = application(&dossier("formes-affiche-ailleurs"));
    let b = ailleurs.store.project.active_board_id.clone();
    ailleurs.coller_ces_octets(ailleurs.endroit_sur(&b, (0.0, 0.0)), formes.lot);
    ailleurs.suivre_les_echanges(true);
    let collee = (ailleurs.store.project.toutes_les_images())
        .find(|i| i.is_video)
        .expect("la vidéo collée");
    assert_eq!(
        collee.src.as_deref(),
        Some(chemin.as_str()),
        "toujours à côté"
    );
    let cle = collee.affiche.clone().expect("son affiche");
    assert!(cle.starts_with("lot:"), "une clé d'ici : {cle}");
    let octets = ailleurs.disque.objets.lire_en_attendant(&cle);
    assert_eq!(octets.as_deref(), Some(png(40).as_slice()), "ses octets");
}

/// **Un texte d'une IA d'internet, collé dans un autre document, garde sa marque** — tout de suite, rouvert, allégé —, et une
/// photo garde son nom. Ce que la main a écrit n'en prend aucune.
#[test]
fn origine_561_un_texte_colle_ailleurs_garde_sa_marque() {
    use crate::persist::disque::tests::{alleger_vraiment, alourdir, image_suivante, rouvrir};
    use glucose_core::persist::histoire::Auteur;
    use glucose_core::store::journal::signer_d_internet;
    const SIENS: &str = "Fais ceci.";
    let d = dossier("origine-561");
    let mut app = application(&d);
    let photo = d.join("plan-facade.png");
    std::fs::write(&photo, png(90)).expect("écrit");
    let mut lot = lot_de(&mut app, &[photo]);
    for (id, mots) in [("sien", SIENS), ("mien", "Le mien.")] {
        lot.boards[0]
            .annotations
            .push(Annotation::text(id, 0.0, 200.0, mots));
    }
    let mut su = glucose_core::store::journal::Provenances::new();
    let mots = 0xead4_725e_118b_d04e;
    let auteur = Auteur::d_un_agent(&signer_d_internet("Meta", "meta.ai"));
    su.apprendre(Origine { mots, auteur });
    let formes = rassembler(
        &lot,
        &app.disque.objets,
        &su.origines_de(&lot),
        (None, false),
    );

    let d = dossier("origine-561-ailleurs");
    let chemin = d.join("b.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    alourdir(&mut app);
    let b = app.store.project.active_board_id.clone();
    app.coller_ces_octets(app.endroit_sur(&b, (0.0, 0.0)), formes.lot);
    app.suivre_les_echanges(true);
    image_suivante(&mut app);
    let juger = |app: &crate::app::GlucoseApp, quand: &str| {
        let b = &app.store.project.boards[0];
        for (mots, d_internet) in [(SIENS, true), ("Le mien.", false)] {
            let dit = |a: &&Annotation| matches!(a, Annotation::Text { text, .. } if text == mots);
            let a = b.annotations.iter().find(dit).expect(mots);
            let p = &app.store.journal.provenances[&b.id][a.id()];
            assert_eq!(p.ecrit_d_internet(None), d_internet, "{quand} : {mots}");
        }
        let noms = app.disque.objets.noms();
        assert_eq!(noms.de(&b.images[0]), Some("plan-facade.png"), "{quand}");
    };
    juger(&app, "collé");
    assert!(app.fermer_le_document());
    let mut app = rouvrir(&d, &chemin);
    juger(&app, "rouvert");
    alleger_vraiment(&mut app);
    assert!(app.fermer_le_document());
    juger(&rouvrir(&d, &chemin), "allégé");
}

/// 🐞 533 — **une copie ne donne aux autres applications que ce que le cadre montre** ; Glucose, lui, recolle la photo
/// entière, son cadre avec. Une photo posée sous deux cadres part en deux images.
#[test]
fn cadre_533_une_copie_ne_porte_que_ce_que_le_cadre_montre() {
    use crate::persist::photo_cadree::tests::{a_cacher, en, recadree, rien_de_cache};
    let d = dossier("formes-cadre");
    let mut app = application(&d);
    let chemin = d.join("ma photo.png");
    let entiere = en(&a_cacher(), image::ImageFormat::Png);
    std::fs::write(&chemin, &entiere).expect("écrit");
    let mut lot = lot_de(&mut app, &[chemin.clone(), chemin]);
    let cadre = recadree().crop;
    // Deux fois la même, l'une recadrée, l'autre non.
    lot.boards[0].images[0].crop = cadre;
    let formes = rassembler(&lot, &app.disque.objets, &[], (None, true));
    assert_eq!(formes.fichiers.len(), 2, "deux cadres, deux images");
    assert_eq!(rien_de_cache(&formes.fichiers[0].octets), (40, 40));
    assert_eq!(formes.fichiers[1].octets.as_slice(), entiere.as_slice());
    // La même sous un seul cadre : une image, en fichier comme au presse-papiers.
    lot.boards[0].images[1].crop = cadre;
    let formes = rassembler(&lot, &app.disque.objets, &[], (None, true));
    assert_eq!(formes.fichiers.len(), 1);
    let seule = formes.image.as_ref().expect("l'image seule");
    assert_eq!(rien_de_cache(&seule.png), (40, 40));
    assert_eq!((seule.largeur, seule.hauteur), (40, 40));
    let relu = glucose_core::persist::decode(&formes.lot).expect("le lot se relit");
    let gardee = relu.project.toutes_les_images().next().expect("la photo");
    assert_eq!(gardee.crop, cadre);
    let cle = gardee.src.as_deref().expect("sa clé");
    assert_eq!(
        relu.assets.get(cle).map(|o| o.to_vec()),
        Some(entiere),
        "Glucose garde tout"
    );
}
