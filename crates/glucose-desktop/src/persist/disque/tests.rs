//! **L'histoire, par la vraie application** : chaque épreuve passe par `GlucoseApp` et ses
//! gestes — importer, enregistrer, ouvrir, fermer —, jamais par un état posé à la main.

use crate::app::GlucoseApp;
use crate::dock::temps::TempsIntent;
use glucose_core::hash::{hex_of, sha256};
use glucose_core::persist::histoire;
use glucose_core::types::Annotation;
use std::path::{Path, PathBuf};

/// Un dossier à soi, vidé : les épreuves tournent en parallèle.
pub(crate) fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir()
        .join("glucose-tests-histoire")
        .join(nom);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier d'épreuve");
    d
}

/// Une application dont les brouillons naissent dans `d`, jamais chez l'utilisateur.
pub(crate) fn application(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.disque.brouillons = d.join("brouillons");
    app
}

/// Pose une carte **par la fabrique de l'application** : mesurée, comme un clic la pose.
pub(crate) fn noter(app: &mut GlucoseApp, id: &str, texte: &str) {
    let b = app.store.project.active_board_id.clone();
    let carte = crate::interactions::tools::text_card(
        &app.renderer.typography,
        &app.renderer.math,
        id,
        10.0,
        20.0,
        texte,
    );
    app.store.add_annotation(&b, carte);
}

/// Ce que l'image suivante ferait : écrire le document, puis attendre le disque.
pub(crate) fn image_suivante(app: &mut GlucoseApp) {
    app.consigner();
    if let Some(e) = &app.disque.ecriture {
        e.synchroniser().expect("le disque doit suivre");
    }
}

/// **De quoi alléger** : des instantanés entre des caméras qui bougent. Sans eux, un petit document se dit « déjà léger », et
/// une épreuve de l'allègement n'éprouve rien.
pub(crate) fn alourdir(app: &mut GlucoseApp) {
    for i in 0..12 {
        noter(
            app,
            &format!("lourd-{i}"),
            "une idée parmi d'autres, assez longue",
        );
        image_suivante(app);
        app.store.project.boards[0].viewport.x = f64::from(i) * 10.0;
        let e = app.disque.ecriture.as_mut().expect("un fichier");
        e.instantane(&app.store.project);
        image_suivante(app);
    }
}

/// Allège, attend le scribe, et dit s'il a vraiment allégé.
pub(crate) fn alleger_vraiment(app: &mut GlucoseApp) {
    app.alleger_le_fichier();
    let debut = std::time::Instant::now();
    while app.disque.allegement.is_some() {
        assert!(debut.elapsed().as_secs() < 30, "le scribe répond");
        app.consigner();
        app.suivre_l_allegement();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    image_suivante(app);
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(
        dit.as_ref().is_some_and(|m| m.contains("est allégé")),
        "{dit:?}"
    );
}

pub(crate) fn png(d: &Path, nom: &str, teinte: u8) -> PathBuf {
    let chemin = d.join(nom);
    let img = image::RgbaImage::from_pixel(8, 6, image::Rgba([teinte, 40, 200, 255]));
    img.save(&chemin).expect("png d'épreuve");
    chemin
}

/// **La clé de ce fichier déposé** (🐞 223) : celle que porte la dernière photo posée sous son nom.
pub(crate) fn cle_posee(app: &GlucoseApp, chemin: &Path) -> String {
    let nom = chemin.file_name().and_then(|n| n.to_str());
    let images = app.store.project.toutes_les_images();
    (images.filter_map(|i| i.src.as_deref()))
        .filter(|c| c.starts_with("fichier:") && app.disque.objets.noms().retenu(c) == nom)
        .last()
        .map(str::to_string)
        .expect("ce fichier est posé")
}

pub(crate) fn rouvrir(d: &Path, chemin: &Path) -> GlucoseApp {
    let mut autre = application(d);
    autre.open_from(chemin.to_path_buf());
    autre
}

/// **Un document nommé s'enregistre sans `Ctrl+S`** : ce qu'on y change est écrit à l'image
/// suivante, et une autre application le relit.
#[test]
fn test_un_document_nomme_s_enregistre_sans_ctrl_s() {
    let d = dossier("sans-ctrl-s");
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "idee", "écrite après l'enregistrement");
    image_suivante(&mut app);
    assert!(
        !app.is_dirty(),
        "un document nommé ne reste pas « modifié »"
    );
    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let autre = rouvrir(&d, &chemin);
    assert_eq!(autre.store.project, app.store.project);
}

/// **Une image déposée entre dans le document** et n'a plus besoin de son fichier : c'est ce
/// qui met fin aux images perdues du dossier temporaire (fiche 33 § 5.1).
#[test]
fn test_une_image_deposee_est_scellee_et_survit_a_son_fichier() {
    let d = dossier("scellee");
    let chemin = d.join("photos.glucose");
    let source = png(&d, "depot.png", 90);
    let octets = std::fs::read(&source).unwrap();
    let mut app = application(&d);
    app.save_to(chemin.clone());
    app.importer_des_fichiers(std::slice::from_ref(&source));
    image_suivante(&mut app);
    let cle = cle_posee(&app, &source);
    assert!(
        app.disque.objets.est_scellee(&cle),
        "l'image est dans le document"
    );
    std::fs::remove_file(&source).unwrap();

    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let autre = rouvrir(&d, &chemin);
    assert_eq!(autre.store.project, app.store.project);
    assert_eq!(
        autre.disque.objets.lire(&cle).as_deref(),
        Some(&octets[..]),
        "les octets se relisent du document, le fichier d'origine n'existant plus"
    );
}

/// **« Enregistrer sous » emporte l'histoire** : la copie continue, l'original ne bouge plus.
#[test]
fn test_enregistrer_sous_emporte_l_histoire_et_laisse_l_original() {
    let d = dossier("enregistrer-sous");
    let (a, b) = (d.join("a.glucose"), d.join("b.glucose"));
    let mut app = application(&d);
    app.save_to(a.clone());
    noter(&mut app, "un", "dans les deux");
    image_suivante(&mut app);
    let etat_de_a = app.store.project.clone();
    app.save_to(b.clone());
    noter(&mut app, "deux", "dans b seulement");
    image_suivante(&mut app);

    assert_eq!(
        rouvrir(&d, &a).store.project,
        etat_de_a,
        "l'original ne bouge plus"
    );
    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let copie = rouvrir(&d, &b);
    assert_eq!(copie.store.project, app.store.project);
}

/// **Un document sans nom écrit dans un brouillon**, que le lancement suivant retrouve — mais
/// jamais celui qu'une autre fenêtre tient encore.
#[test]
fn test_un_brouillon_nait_au_premier_geste_et_se_retrouve() {
    let d = dossier("brouillon");
    let mut app = application(&d);
    noter(
        &mut app,
        "sans-nom",
        "du travail qu'un plantage ne doit pas perdre",
    );
    image_suivante(&mut app);
    let brouillons: Vec<_> = std::fs::read_dir(d.join("brouillons")).unwrap().collect();
    assert_eq!(brouillons.len(), 1, "le premier geste ouvre un brouillon");

    let mut voisine = application(&d);
    voisine.retrouver_le_travail(None);
    assert!(
        voisine.store.project != app.store.project,
        "un brouillon tenu par une autre fenêtre ne se vole pas"
    );

    let attendu = app.store.project.clone();
    drop(app);
    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    assert_eq!(relance.store.project, attendu);
    assert!(relance.is_dirty(), "du travail sans nom est « modifié »");
    assert!(relance.project_path.is_none());

    assert!(relance.close_with(crate::persist::close::CloseChoice::Discard));
    let restants = std::fs::read_dir(d.join("brouillons")).unwrap().count();
    assert_eq!(restants, 0, "« ne pas enregistrer » efface le brouillon");
}

/// **Un document portable de Glucose Tauri** s'importe : ses images s'affichent depuis son
/// dossier `objects/`, puis entrent dans le fichier de Glucose Rust — qui n'a plus besoin de
/// ce dossier.
#[test]
fn test_un_document_tauri_portable_s_importe_et_ses_images_se_scellent() {
    let d = dossier("tauri");
    let portable = d.join("Projet-portable");
    std::fs::create_dir_all(portable.join("objects")).unwrap();
    let pixels = std::fs::read(png(&d, "source.png", 200)).unwrap();
    let nom = format!("{}.png", &hex_of(&sha256(&pixels))[..16]);
    std::fs::write(portable.join("objects").join(&nom), &pixels).unwrap();
    let doc = format!(
        r#"{{"version":"1.0.0","name":"Venu de Tauri","activeBoardId":"b","boards":[{{
            "id":"b","name":"B","viewport":{{"x":0,"y":0,"scale":1}},"annotations":[
              {{"type":"text","id":"t","x":1,"y":2,"text":"bonjour"}}],
            "images":[{{"id":"i","x":5,"y":5,"width":80,"height":60,"rotation":0,"locked":false,
              "tags":[],"originalWidth":8,"originalHeight":6,
              "asset":{{"mode":"link","href":"asset:{nom}"}}}}]}}]}}"#
    );
    let tauri = portable.join("project.glucose");
    std::fs::write(&tauri, doc).unwrap();

    let mut app = application(&d);
    app.open_from(tauri.clone());
    assert_eq!(app.store.project.name, "Venu de Tauri");
    assert!(
        app.project_path.is_none(),
        "un import n'a pas encore de nom"
    );
    assert!(app.is_dirty());
    let cle = app.store.project.boards[0].images[0]
        .src
        .clone()
        .expect("une clé");
    assert_eq!(app.disque.objets.lire(&cle).as_deref(), Some(&pixels[..]));

    let rust = d.join("rust.glucose");
    app.save_to(rust.clone());
    image_suivante(&mut app);
    std::fs::remove_dir_all(portable.join("objects")).unwrap();
    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let autre = rouvrir(&d, &rust);
    assert_eq!(autre.store.project, app.store.project);
    assert_eq!(autre.disque.objets.lire(&cle).as_deref(), Some(&pixels[..]));
    assert_eq!(
        std::fs::read(&tauri).unwrap().first(),
        Some(&b'{'),
        "le fichier de Tauri n'est jamais réécrit"
    );
}

/// **Un fichier v2 d'hier** s'ouvre, reçoit l'histoire à sa suite, et passe en version 3.
#[test]
fn test_un_fichier_v2_s_ouvre_recoit_l_histoire_et_passe_en_v3() {
    let d = dossier("v2");
    let chemin = d.join("ancien.glucose");
    let mut projet = glucose_core::types::Project::new("d'hier");
    projet.boards[0]
        .annotations
        .push(Annotation::text("a", 0.0, 0.0, "écrit en v2"));
    let mut octets = glucose_core::persist::encode(&projet, &Default::default(), 0);
    octets[8..10].copy_from_slice(&2u16.to_le_bytes());
    std::fs::write(&chemin, &octets).unwrap();

    let mut app = application(&d);
    app.open_from(chemin.clone());
    // Un texte au schéma le plus ancien : un texte libre monterait l'en-tête en v4 (🐞 97).
    let b = app.store.project.active_board_id.clone();
    let mut apres = crate::interactions::tools::text_card(
        &app.renderer.typography,
        &app.renderer.math,
        "b",
        10.0,
        20.0,
        "écrit après",
    );
    if let Annotation::Text { libre, .. } = &mut apres {
        *libre = false;
    }
    app.store.add_annotation(&b, apres);
    image_suivante(&mut app);
    let relu = std::fs::read(&chemin).unwrap();
    assert_eq!(relu[8..12], [3, 0, 0, 0], "relevé en v3, sans schéma dit");
    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    assert_eq!(rouvrir(&d, &chemin).store.project, app.store.project);
}

/// **Une fin déchirée** — un plantage au milieu d'une écriture — laisse tout le reste, et se
/// dit à l'ouverture.
#[test]
fn test_une_fin_dechiree_par_un_plantage_laisse_tout_le_reste() {
    let d = dossier("plantage");
    let chemin = d.join("dechire.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "gardee", "avant le plantage");
    image_suivante(&mut app);
    let attendu = app.store.project.clone();
    drop(app);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&chemin)
        .unwrap();
    // Quatre kilo-octets de débris : plus que ce que la prochaine entrée recouvrira. Sans
    // troncature, ils resteraient derrière elle, et chaque ouverture dirait « interrompu ».
    let debris: Vec<u8> = (0..4096u32).map(|i| (i * 37 % 251) as u8).collect();
    std::io::Write::write_all(&mut f, &debris).unwrap();
    drop(f);

    let mut autre = rouvrir(&d, &chemin);
    assert_eq!(autre.store.project, attendu);
    let toast = autre.ui.current_toast.as_ref().expect("l'ouverture parle");
    assert!(toast.message.contains("interrompu"), "{}", toast.message);
    noter(&mut autre, "apres", "écrit par-dessus la fin déchirée");
    image_suivante(&mut autre);
    let ecrit = autre.store.project.clone();
    drop(autre);
    let troisieme = rouvrir(&d, &chemin);
    assert_eq!(troisieme.store.project, ecrit);
    let toast = troisieme
        .ui
        .current_toast
        .as_ref()
        .expect("l'ouverture parle");
    assert!(
        !toast.message.contains("interrompu"),
        "les débris ont été retirés en écrivant : {}",
        toast.message
    );
}

// ── La Time Machine (HISTOIRE-3) ────────────────────────────────────────────

/// Ce que l'écran montre : le passé regardé, sinon le présent (🐞 31).
fn ids(app: &GlucoseApp) -> Vec<String> {
    app.vu().project.boards[0]
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect()
}

/// Trois gestes écrits, la machine ouverte, et les états de chacun.
pub(crate) fn trois_gestes(nom: &str) -> (GlucoseApp, PathBuf, Vec<Vec<String>>) {
    let d = dossier(nom);
    let chemin = d.join("temps.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    let mut etats = vec![ids(&app)];
    for i in 0..3 {
        noter(&mut app, &format!("n{i}"), &format!("note {i}"));
        image_suivante(&mut app);
        etats.push(ids(&app));
    }
    app.basculer_la_machine();
    (app, chemin, etats)
}

/// **Regarder le passé n'écrit rien**, même ce qu'on y fait ; revenir rend le présent tel
/// qu'on l'a laissé.
#[test]
fn test_l_apercu_montre_le_passe_et_n_ecrit_rien() {
    let (mut app, chemin, etats) = trois_gestes("apercu");
    assert_eq!(app.dock_manager.temps.gestes.len(), 3);
    let present = app.store.project.clone();
    let taille = std::fs::metadata(&chemin).unwrap().len();

    app.agir_dans_le_temps(TempsIntent::Voir(1));
    assert_eq!(ids(&app), etats[1], "l'état après un geste");
    assert_eq!(app.dock_manager.temps.regarde, Some(1));
    // La main n'y change rien (🐞 31) : le geste le dit, et rien ne s'écrit.
    assert!(app.executer(crate::commandes::Commande::ToutChoisir));
    assert!(app.executer(crate::commandes::Commande::Supprimer));
    image_suivante(&mut app);
    assert_eq!(
        std::fs::metadata(&chemin).unwrap().len(),
        taille,
        "rien n'est écrit"
    );

    app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert_eq!(app.store.project, present, "le présent revient tel quel");
    assert!(app.dock_manager.temps.regarde.is_none());
    assert!(app.store.undo(), "et son journal avec lui");
}

/// **Restaurer est un geste** : il s'écrit, et `Ctrl+Z` le défait.
#[test]
fn test_restaurer_un_etat_passe_est_un_geste_annulable() {
    let (mut app, chemin, etats) = trois_gestes("restaurer");
    let present = app.store.project.clone();
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    app.agir_dans_le_temps(TempsIntent::Restaurer);
    assert_eq!(ids(&app), etats[1]);
    assert!(
        app.dock_manager.temps.regarde.is_none(),
        "restaurer revient au présent"
    );
    image_suivante(&mut app);
    assert_eq!(
        app.dock_manager.temps.gestes.len(),
        4,
        "la restauration est un geste de plus"
    );
    // La fenêtre continue : on relit le fichier sans l'écrire, comme la Time Machine.
    let relu = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert_eq!(relu.projet, app.store.project);
    assert!(app.store.undo());
    assert_eq!(
        app.store.project, present,
        "défaire la restauration rend le présent"
    );
}

/// **Un jalon se nomme au clavier**, et se relit dans le fichier.
#[test]
fn test_un_jalon_se_nomme_et_se_relit() {
    use winit::keyboard::{Key, NamedKey};
    let (mut app, chemin, _) = trois_gestes("jalon");
    app.agir_dans_le_temps(TempsIntent::CommencerAuPied);
    for c in "Avant la refonte".chars() {
        assert!(app.frapper_dans_un_champ(&Key::Character(c.to_string().into()), None));
    }
    assert!(app.frapper_dans_un_champ(&Key::Named(NamedKey::Enter), None));
    assert!(app.dock_manager.temps.nom.is_none());
    // Deux jalons : le Ctrl+S du début (enregistré), et celui qu'on vient de nommer.
    let jalons = &app.dock_manager.temps.jalons;
    assert_eq!(jalons.len(), 2);
    assert!(!jalons[0].nomme, "le premier vient de Ctrl+S");
    let nomme = &jalons[1];
    assert_eq!(
        (nomme.libelle.as_str(), nomme.apres, nomme.nomme),
        ("Avant la refonte", 3, true)
    );
    // Et il porte sa date à l'horloge de l'utilisateur, celle de l'instant écrit dans le
    // fichier (registre de Tauri, 12).
    #[cfg(windows)]
    assert_eq!(
        nomme.date,
        crate::plateforme::heure::heure_locale(nomme.instant),
        "le jalon relu porte sa date locale"
    );
    #[cfg(windows)]
    assert!(nomme.date.is_some(), "Windows donne l'heure locale");

    let f = std::fs::File::open(&chemin).unwrap();
    let o = histoire::ouvrir(&mut std::io::BufReader::new(f)).unwrap();
    assert!(o
        .jalons
        .iter()
        .any(|(_, j)| j.libelle == "Avant la refonte"));
}

/// `←` et `→` parcourent le passé geste par geste ; `Échap` revient au présent.
#[test]
fn test_les_fleches_parcourent_le_passe() {
    use winit::keyboard::{Key, NamedKey};
    let (mut app, _, etats) = trois_gestes("fleches");
    assert!(
        !app.touche_du_temps(&Key::Named(NamedKey::ArrowLeft)),
        "au présent, les flèches déplacent la sélection"
    );
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert!(app.touche_du_temps(&Key::Named(NamedKey::ArrowLeft)));
    assert_eq!(ids(&app), etats[1]);
    assert!(app.touche_du_temps(&Key::Named(NamedKey::ArrowRight)));
    assert!(app.touche_du_temps(&Key::Named(NamedKey::ArrowRight)));
    assert!(
        app.dock_manager.temps.regarde.is_none(),
        "au bout, le présent"
    );
    app.agir_dans_le_temps(TempsIntent::Voir(0));
    assert!(app.touche_du_temps(&Key::Named(NamedKey::Escape)));
    assert_eq!(ids(&app), etats[3]);
}

/// **Ouvrir un document pendant un aperçu du passé revient d'abord au présent** : l'aperçu
/// suspend l'écriture, et le document ouvert ensuite doit s'écrire, lui. La Time Machine
/// montre alors son histoire à lui.
#[test]
fn test_ouvrir_pendant_un_apercu_revient_au_present() {
    let (mut app, chemin, _) = trois_gestes("apercu-puis-ouvrir");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let d = chemin.parent().unwrap().to_path_buf();
    let autre = d.join("autre.glucose");
    let mut voisine = application(&d);
    voisine.save_to(autre.clone());
    drop(voisine);

    app.open_from(autre.clone());
    assert!(app.disque.voyage.is_none(), "l'aperçu est fini");
    assert!(app.dock_manager.temps.regarde.is_none());
    assert!(
        app.dock_manager.temps.gestes.is_empty(),
        "la réglette est celle du document ouvert"
    );
    noter(&mut app, "neuve", "écrite dans le document ouvert");
    image_suivante(&mut app);
    assert_eq!(app.dock_manager.temps.gestes.len(), 1);
    let attendu = app.store.project.clone();
    drop(app);
    assert_eq!(rouvrir(&d, &autre).store.project, attendu);
    assert_eq!(
        histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap())
            .unwrap()
            .gestes
            .len(),
        3,
        "le premier document n'a rien reçu de l'aperçu"
    );
}

/// **Un document qu'une autre fenêtre écrit ne s'ouvre pas ici** : deux fenêtres au même
/// titre, dont une qui n'écrit rien, c'était à ne plus savoir laquelle fermer. Celle-ci garde
/// son document, sa réglette, et dit pourquoi.
#[test]
fn test_un_document_ecrit_ailleurs_ne_s_ouvre_pas_ici() {
    let (mut app, chemin, _) = trois_gestes("ecrit-ailleurs");
    let d = chemin.parent().unwrap().to_path_buf();
    let tenu = d.join("tenu.glucose");
    let mut voisine = application(&d);
    voisine.save_to(tenu.clone());
    let avant = app.store.project.clone();
    app.open_from(tenu);
    assert_eq!(app.store.project, avant, "elle garde son document");
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    assert_eq!(app.dock_manager.temps.gestes.len(), 3, "et sa réglette");
    let toast = app.ui.current_toast.as_ref().expect("elle le dit");
    assert!(toast.message.contains("autre fenêtre"), "{}", toast.message);
    drop(voisine);
}

/// **Ouvrir un document tenu ailleurs frappe à la porte de la fenêtre qui le tient** (🐞 56,
/// fiche 289) : celle-là le voit et le dit, au lieu de laisser croire qu'il ne s'est rien passé.
#[test]
fn test_ouvrir_un_document_tenu_ailleurs_previent_la_fenetre_qui_le_tient() {
    let (mut app, chemin, _) = trois_gestes("frappe-a-la-porte");
    let d = chemin.parent().unwrap().to_path_buf();
    let tenu = d.join("tenu-frappe.glucose");
    let mut voisine = application(&d);
    voisine.save_to(tenu.clone());
    voisine.ui.current_toast = None;
    voisine.suivre_l_attention();
    assert!(voisine.ui.current_toast.is_none(), "personne n'a frappé");
    app.open_from(tenu);
    let debut = std::time::Instant::now();
    while voisine.ui.current_toast.is_none() && debut.elapsed() < std::time::Duration::from_secs(10)
    {
        voisine.suivre_l_attention();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let toast = voisine
        .ui
        .current_toast
        .as_ref()
        .expect("la fenêtre qui tient le document le dit");
    assert!(toast.message.contains("autre fenêtre"), "{}", toast.message);
    drop(voisine);
}

/// Rouvrir **le document de sa propre fenêtre** n'est pas l'ouvrir ailleurs : c'est son propre
/// scribe qui tient le fichier, et il cède la place.
#[test]
fn test_rouvrir_son_propre_document_reste_permis() {
    let (mut app, chemin, _) = trois_gestes("propre-document");
    app.open_from(chemin.clone());
    let toast = app.ui.current_toast.as_ref().expect("l'ouverture parle");
    assert!(
        toast.message.contains("ouvert —") && !toast.message.contains("autre fenêtre"),
        "rouvert, pas refusé : {}",
        toast.message
    );
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    assert!(app.disque.ecriture.is_some(), "il s'écrit toujours ici");
}

/// **`Ctrl+S` répété sans rien de nouveau ne pose pas de jalon de plus** : sa Time Machine en
/// montrait quatre au même geste. Un geste, puis `Ctrl+S`, en pose bien un.
#[test]
fn test_ctrl_s_sans_rien_de_nouveau_ne_double_pas_le_jalon() {
    let d = dossier("jalon-double");
    let chemin = d.join("sobre.glucose");
    let mut app = application(&d);
    noter(&mut app, "c1", "une idée");
    app.save_to(chemin.clone());
    app.save_to(chemin.clone());
    app.save_to(chemin.clone());
    let jalons = |chemin: &Path| {
        histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap())
            .unwrap()
            .jalons
            .len()
    };
    assert_eq!(jalons(&chemin), 1, "trois Ctrl+S, un seul jalon");
    noter(&mut app, "c2", "une autre");
    image_suivante(&mut app);
    app.save_to(chemin.clone());
    assert_eq!(
        jalons(&chemin),
        2,
        "un geste, puis Ctrl+S : un jalon de plus"
    );
    assert!(app.fermer_le_document());
    let mut relu = rouvrir(&d, &chemin);
    relu.save_to(chemin.clone());
    assert_eq!(
        jalons(&chemin),
        2,
        "même après réouverture, rien de nouveau"
    );
}

/// **La réglette se glisse** : appuyer dessus montre le passé sous le curseur, et tant que le
/// bouton est tenu, le passé suit la main — vers le présent comme vers le début. Relâchée, la
/// réglette ne suit plus.
#[test]
fn test_la_reglette_tenue_suit_le_curseur() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let (mut app, _, etats) = trois_gestes("reglette-glissee");
    let (w, h) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(w, h);
    let r =
        crate::dock::reglette_a_l_ecran(&app.dock_manager, &app.store, ecran).expect("le panneau");
    let y = f64::from(r.y + r.h / 2.0);
    let au_point = |k: f32| f64::from(r.x + r.w * k / 3.0);

    app.handle_cursor_moved(PhysicalPosition::new(au_point(1.0), y));
    app.handle_mouse_down(MouseButton::Left, w, h);
    assert_eq!(app.dock_manager.temps.regarde, Some(1));
    assert_eq!(ids(&app), etats[1]);
    app.handle_cursor_moved(PhysicalPosition::new(au_point(2.0), y + 40.0));
    assert_eq!(
        app.dock_manager.temps.regarde,
        Some(2),
        "le passé suit la main"
    );
    assert_eq!(ids(&app), etats[2]);
    app.handle_cursor_moved(PhysicalPosition::new(au_point(3.0) + 200.0, y));
    assert_eq!(app.dock_manager.temps.regarde, None, "au bout, le présent");
    assert_eq!(ids(&app), etats[3]);
    app.handle_cursor_moved(PhysicalPosition::new(au_point(0.0) - 50.0, y));
    assert_eq!(app.dock_manager.temps.regarde, Some(0), "et jusqu'au début");
    app.handle_mouse_up(MouseButton::Left);
    app.handle_cursor_moved(PhysicalPosition::new(au_point(2.0), y));
    assert_eq!(
        app.dock_manager.temps.regarde,
        Some(0),
        "relâchée, elle ne suit plus"
    );
}

/// **Les pistes du 🐞 56 : aucune porte ne mène à deux fenêtres sur un même document.** Une
/// autre fenêtre (`a`) écrit `tenu.glucose` ; `b` essaie de le prendre par chacune des portes.
/// Le fichier n'est jamais touché, et `b` dit pourquoi.
fn deux_fenetres(nom: &str) -> (GlucoseApp, GlucoseApp, PathBuf) {
    let d = dossier(nom);
    let tenu = d.join("tenu.glucose");
    let mut a = application(&d.join("a"));
    noter(&mut a, "n0", "écrit par a");
    a.save_to(tenu.clone());
    assert!(a.disque.ecriture.is_some(), "a tient le document");
    let b = application(&d.join("b"));
    (a, b, tenu)
}

fn refus_dit(b: &GlucoseApp) -> bool {
    b.ui.current_toast
        .as_ref()
        .is_some_and(|t| t.message.contains("autre fenêtre"))
}

#[test]
fn test_un_travail_neuf_enregistre_sous_le_nom_d_un_document_tenu_est_refuse() {
    let (_a, mut b, tenu) = deux_fenetres("p56-neuf-sous-le-nom");
    let avant = std::fs::read(&tenu).unwrap();
    noter(&mut b, "n1", "écrit par b");
    b.save_to(tenu.clone());
    assert!(
        refus_dit(&b),
        "{:?}",
        b.ui.current_toast.as_ref().map(|t| &t.message)
    );
    assert_ne!(
        b.project_path.as_deref(),
        Some(tenu.as_path()),
        "b ne le tient pas"
    );
    assert_eq!(
        std::fs::read(&tenu).unwrap(),
        avant,
        "le fichier n'a pas bougé"
    );
}

#[test]
fn test_un_document_enregistre_sous_le_nom_d_un_document_tenu_est_refuse() {
    let (_a, mut b, tenu) = deux_fenetres("p56-autre-sous-le-nom");
    let d = tenu.parent().unwrap().to_path_buf();
    b.save_to(d.join("sien.glucose"));
    noter(&mut b, "n1", "écrit par b");
    let avant = std::fs::read(&tenu).unwrap();
    b.save_to(tenu.clone());
    assert!(
        refus_dit(&b),
        "{:?}",
        b.ui.current_toast.as_ref().map(|t| &t.message)
    );
    assert_eq!(
        b.project_path.as_deref(),
        Some(d.join("sien.glucose").as_path())
    );
    assert_eq!(
        std::fs::read(&tenu).unwrap(),
        avant,
        "le fichier n'a pas bougé"
    );
}

#[test]
fn test_le_meme_fichier_par_un_autre_chemin_est_refuse() {
    let (_a, mut b, tenu) = deux_fenetres("p56-autre-chemin");
    let d = tenu.parent().unwrap();
    std::fs::create_dir_all(d.join("x")).unwrap();
    let detour = d.join("x").join("..").join("tenu.glucose");
    b.open_from(detour);
    assert!(
        refus_dit(&b),
        "par ./x/../ : {:?}",
        b.ui.current_toast.as_ref().map(|t| &t.message)
    );
    #[cfg(unix)]
    {
        let lien = d.join("lien.glucose");
        std::os::unix::fs::symlink(&tenu, &lien).unwrap();
        b.open_from(lien);
        assert!(refus_dit(&b), "par un lien symbolique");
        assert!(b.disque.ecriture.is_none() || b.project_path.is_none());
    }
}

/// **🐞 56 : le verrou survit aux enregistrements.** A enregistre plusieurs fois
/// (Ctrl+S, l'écriture de chaque image) : B ne peut toujours pas prendre le document. Après un
/// « Enregistrer sous » de A, l'ancien fichier est rendu et le nouveau est pris.
#[test]
fn test_le_verrou_survit_aux_enregistrements_et_suit_l_enregistrer_sous() {
    let (mut a, mut b, tenu) = deux_fenetres("p56-survit");
    let d = tenu.parent().unwrap().to_path_buf();
    for i in 1..=3 {
        noter(&mut a, &format!("m{i}"), "encore");
        image_suivante(&mut a);
        a.save_to(tenu.clone());
    }
    b.open_from(tenu.clone());
    assert!(
        refus_dit(&b),
        "après trois enregistrements : {:?}",
        b.ui.current_toast.as_ref().map(|t| &t.message)
    );
    assert!(b.project_path.is_none(), "B ne le tient pas");
    let ailleurs = d.join("ailleurs.glucose");
    a.save_to(ailleurs.clone());
    let mut c = application(&d.join("c"));
    c.open_from(ailleurs);
    assert!(refus_dit(&c), "le nouveau fichier est pris");
    b.open_from(tenu.clone());
    assert_eq!(
        b.project_path.as_deref(),
        Some(tenu.as_path()),
        "l'ancien est rendu"
    );
}
