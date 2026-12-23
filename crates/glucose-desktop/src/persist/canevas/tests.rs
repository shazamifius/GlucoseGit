//! L'import d'un canevas par la vraie application : ce qui s'ouvre, ce qui ne s'ouvre pas, et où tout
//! se pose.

use super::*;
use crate::persist::disque::tests::dossier;
use glucose_core::types::{Annotation, Board};
use std::fs;

/// Un coffre d'Obsidian, son canevas dans un sous-dossier, et un secret juste au-dehors.
fn coffre(nom: &str, noeuds: &str) -> (PathBuf, PathBuf) {
    let d = dossier(nom);
    let coffre = d.join("Mes notes");
    for sous in [".obsidian", "eau", "tableaux"] {
        fs::create_dir_all(coffre.join(sous)).expect("un dossier");
    }
    fs::write(d.join("secret.md"), "SECRET").expect("écrit");
    fs::write(coffre.join(".obsidian/cle.md"), "SECRET").expect("écrit");
    fs::write(coffre.join("eau/cycle.md"), "# Le cycle").expect("écrit");
    fs::write(coffre.join("eau/plan.zip"), [0u8; 9]).expect("écrit");
    image::RgbaImage::new(40, 20)
        .save(coffre.join("eau/mer.png"))
        .expect("une photo");
    let canevas = coffre.join("tableaux/Eau.canvas");
    fs::write(&canevas, format!("{{\"nodes\":[{noeuds}],\"edges\":[{{\"id\":\"e\",\"fromNode\":\"f0\",\"toNode\":\"f1\"}}]}}"))
        .expect("écrit");
    (coffre, canevas)
}

/// Un nœud par fichier nommé, `f0`, `f1`…
fn nommes(fichiers: &[&str]) -> String {
    let un = |(i, f): (usize, &&str)| {
        let f = f.replace('\\', "\\\\");
        format!(
            r#"{{"id":"f{i}","type":"file","file":"{f}","x":{},"y":0,"width":300,"height":200}}"#,
            i * 400
        )
    };
    let tous: Vec<String> = fichiers.iter().enumerate().map(un).collect();
    tous.join(",")
}

fn nomme(id: &str, chemin: &str) -> FichierNomme {
    let mut carte = Annotation::text(id, 0.0, 0.0, "");
    if let Annotation::Text { width, height, .. } = &mut carte {
        (*width, *height) = (Some(9.0), Some(9.0));
    }
    let chemin = chemin.to_string();
    FichierNomme {
        chemin,
        partie: None,
        carte,
    }
}

/// La boucle, jusqu'à ce que le fil ait rendu.
fn attendre(app: &mut GlucoseApp) {
    while app.disque.canevas_importe.en_vol.is_some() {
        app.suivre_le_canevas_importe();
        std::thread::yield_now();
    }
    app.suivre_le_canevas_importe();
}

fn question(app: &GlucoseApp) -> Option<&Question> {
    match &app.ui.question {
        Some((q, Suite::Canevas)) => Some(q),
        _ => None,
    }
}

/// Importe, répond, et rend le tableau neuf.
fn importer(app: &mut GlucoseApp, canevas: &Path, reponse: Reponse) -> Board {
    app.importer_un_canevas(canevas);
    attendre(app);
    assert!(question(app).is_some(), "le dossier se choisit d'abord");
    app.repondre_a_la_question(Some(reponse));
    attendre(app);
    let actif = app.store.project.active_board_id.clone();
    let b = app.store.project.boards.iter().find(|b| b.id == actif);
    b.expect("l'onglet neuf").clone()
}

fn textes(b: &Board) -> Vec<String> {
    b.annotations.iter().filter_map(|a| a.own_text()).collect()
}

/// **Le coffre s'importe en un geste** : la note, la photo à sa place, la tuile, la flèche ; un `Ctrl+Z`
/// rend le document d'avant.
#[test]
fn canevas_503_un_coffre_entre_dans_un_onglet_neuf() {
    let (racine, canevas) = coffre(
        "canevas-coffre",
        &nommes(&[
            "eau/cycle.md",
            "eau/mer.png",
            "eau/plan.zip",
            "eau/cycle.md",
        ]),
    );
    let mut app = GlucoseApp::new();
    let avant = app.store.project.clone();
    app.importer_un_canevas(&canevas);
    attendre(&mut app);
    let q = question(&app).expect("la question");
    assert!(
        q.texte.contains(&racine.display().to_string()),
        "{}",
        q.texte
    );
    assert!(q.choix[0].0.contains("« Mes notes »"));
    let b = importer(&mut app, &canevas, LIRE);
    assert_eq!(b.name, "Eau");
    assert_eq!(textes(&b), ["# Le cycle", "plan.zip", "# Le cycle"]);
    let miroirs = b.annotations.iter().filter(
        |a| matches!(a, Annotation::Text { mirror_of: Some(m), .. } if b.annotation(m).is_some()),
    );
    assert_eq!(
        miroirs.count(),
        1,
        "le même fichier deux fois : un nœud et son miroir"
    );
    let photo = &b.images[0];
    assert_eq!((photo.rect().left, photo.original_width), (400.0, 40.0));
    let cle = photo.src.as_deref().expect("sa clé");
    assert!(app.disque.objets.source(cle).is_some());
    let Some(Annotation::Arrow { target_id, .. }) = b.annotations.last() else {
        panic!("la flèche, dessus")
    };
    assert_eq!(target_id.as_deref(), Some(photo.id.as_str()));
    app.store.undo();
    assert_eq!(app.store.project.boards, avant.boards, "un seul geste");
}

/// **Rien ne s'ouvre hors du dossier choisi** : ni en montant, ni par un chemin absolu, ni par un lien,
/// ni dans un dossier caché. Le nœud reste, avec le nom qu'il porte, et le compte se dit.
#[test]
fn canevas_503_rien_ne_s_ouvre_hors_du_dossier_choisi() {
    let (racine, _) = coffre("canevas-dehors", "");
    let dehors = racine.parent().expect("au-dessus").join("secret.md");
    let noms = vec![
        "../secret.md".to_string(),
        "eau/../../secret.md".to_string(),
        dehors.display().to_string(),
        ".obsidian/cle.md".to_string(),
        String::new(),
    ];
    #[cfg(unix)]
    let noms = {
        std::os::unix::fs::symlink(&dehors, racine.join("lien.md")).expect("un lien");
        [noms, vec!["lien.md".to_string()]].concat()
    };
    for nom in &noms {
        assert_eq!(resoudre(&racine, nom), Err(DEHORS), "{nom}");
    }
    assert_eq!(resoudre(&racine, "eau"), Err(INTROUVABLE), "un dossier");
    assert_eq!(resoudre(&racine, "rien.md"), Err(INTROUVABLE));
    assert_eq!(
        resoudre(&racine, "./eau/cycle.md"),
        Ok(racine.join("./eau/cycle.md"))
    );

    let noms: Vec<&str> = noms.iter().map(String::as_str).collect();
    let canevas = racine.join("tableaux/Eau.canvas");
    fs::write(&canevas, format!("{{\"nodes\":[{}]}}", nommes(&noms))).expect("écrit");
    let mut app = GlucoseApp::new();
    let b = importer(&mut app, &canevas, LIRE);
    assert_eq!(b.annotations.len(), noms.len(), "chaque nœud reste");
    assert!(!format!("{b:?}").contains("SECRET"));
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains(&format!("{} × {DEHORS}", noms.len())), "{dit}");
}

/// Sans les lire, ou en annulant : rien ne s'ouvre ; annulé, le document n'a pas bougé.
#[test]
fn canevas_503_refuser_n_ouvre_rien() {
    let (_, canevas) = coffre("canevas-refus", &nommes(&["eau/cycle.md", "eau/mer.png"]));
    let mut app = GlucoseApp::new();
    let b = importer(&mut app, &canevas, SANS_LES_LIRE);
    assert_eq!(textes(&b), ["eau/cycle.md", "eau/mer.png"]);
    assert!(b.images.is_empty());
    let avant = app.store.project.boards.clone();
    app.importer_un_canevas(&canevas);
    attendre(&mut app);
    app.repondre_a_la_question(Some(Reponse::Annuler));
    attendre(&mut app);
    assert_eq!(app.store.project.boards, avant);
}

/// **Ouvrir, ou « Importer un document… »** mène ici : le document ouvert reste, sans question à son sujet.
/// Un canevas sans fichier entre tout de suite ; un fichier abîmé se dit, et ne change rien.
#[test]
fn canevas_503_ouvrir_ne_remplace_pas_le_document() {
    let (racine, _) = coffre("canevas-ouvrir", "");
    let canevas = racine.join("Seul.canvas");
    let texte = r#"{"id":"t","type":"text","text":"bonjour","x":0,"y":0,"width":300,"height":80}"#;
    fs::write(&canevas, format!("{{\"nodes\":[{texte}]}}")).expect("écrit");
    let mut app = GlucoseApp::new();
    let onglets = app.store.project.boards.len();
    // Du travail sans nom : l'ouverture d'un document demanderait ce qu'il devient.
    let tableau = app.store.project.active_board_id.clone();
    (app.store).add_annotation(&tableau, Annotation::text("t", 0.0, 0.0, "à garder"));
    assert!(app.is_dirty());
    app.laisser_puis(crate::persist::close::Ensuite::Ouvrir(canevas.clone()));
    attendre(&mut app);
    assert!(app.ui.question.is_none());
    assert_eq!(app.store.project.boards.len(), onglets + 1);
    app.ajouter_un_document(&canevas);
    attendre(&mut app);
    assert_eq!(app.store.project.boards.len(), onglets + 2);

    // Lâché sur la barre d'onglets, il entre ; sur le tableau, il se pose comme n'importe quel fichier.
    let moisson = crate::plateforme::moisson::Moisson {
        chemins: vec![canevas.clone()],
        ..Default::default()
    };
    let y_onglets = f64::from(app.ui.topbar_height() + app.ui.tabs_height() / 2.0);
    for (ou, de_plus) in [((300.0, y_onglets), 3), ((600.0, 500.0), 3)] {
        app.poser_une_moisson(&moisson, Some(ou), None);
        attendre(&mut app);
        assert_eq!(app.store.project.boards.len(), onglets + de_plus, "{ou:?}");
    }

    fs::write(&canevas, "{\"nodes\":[").expect("abîmé");
    app.ajouter_un_document(&canevas);
    attendre(&mut app);
    assert_eq!(app.store.project.boards.len(), onglets + 3);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("n'a pas pu s'importer"), "{dit}");
}

/// **La copie de secours de Glucose se relit** : ses chemins partent de sa racine, un dossier au-dessus
/// de la carte, qu'aucun `.obsidian` ne marque.
#[test]
fn canevas_503_la_racine_se_reconnait_a_ses_fichiers() {
    let d = dossier("canevas-racine");
    fs::create_dir_all(d.join("Cours")).expect("un dossier");
    fs::write(d.join("Cours/eau.md"), "H₂O").expect("écrit");
    let nomme = |chemin: &str| nomme("f", chemin);
    let carte = d.join("Cours/Cours.canvas");
    let fichiers = [nomme("Cours/parti.md"), nomme("Cours/eau.md")];
    assert_eq!(dossier_propose(&carte, &fichiers), d);
    assert_eq!(dossier_propose(&carte, &fichiers[..1]), d.join("Cours"));
}

/// **Un domaine que le canevas nomme ne rejoint celui d'ici qu'après un « oui »** (fiche 504).
#[test]
fn canevas_504_un_domaine_du_meme_nom_se_demande() {
    let (racine, _) = coffre("canevas-domaine", "");
    let canevas = racine.join("Domaines.canvas");
    let n = |id: &str, nom: &str| {
        format!(
            r#"{{"id":"{id}","type":"text","text":"t","x":0,"y":0,"width":300,"height":80,"glucose":{{"domaines":[{{"nom":"{nom}","poids":0.5}}]}}}}"#
        )
    };
    let catalogue = r##""glucose":{"domaines":[{"nom":"Eau","couleur":"#00f"},{"nom":"Feu","couleur":"#f00"}]}"##;
    let texte = format!(
        "{{\"nodes\":[{},{}],{catalogue}}}",
        n("a", "Eau"),
        n("b", "Feu")
    );
    fs::write(&canevas, texte).expect("écrit");
    let mut app = GlucoseApp::new();
    let ici = (app.store).creer_un_domaine("eau", ("#123".into(), "E".into()), 5);
    let ici = ici.expect("un domaine");
    let avant = app.store.project.clone();
    app.importer_un_canevas(&canevas);
    attendre(&mut app);
    app.suivre_les_imports();
    let Some((q, Suite::Sujets)) = &app.ui.question else {
        panic!("la question des sujets");
    };
    assert!(q.texte.contains("• Eau") && !q.texte.contains("Feu"));
    assert_eq!(app.store.project, avant, "rien avant la réponse");
    app.repondre_a_la_question(Some(Reponse::Oui));
    let noms: Vec<&str> = (app.store.project.domains.iter())
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(noms, ["eau", "Feu"]);
    let actif = &app.store.project.active_board_id;
    let b = app
        .store
        .project
        .boards
        .iter()
        .find(|b| b.id == *actif)
        .expect("l'onglet");
    let portes: Vec<&str> = (b.annotations.iter())
        .flat_map(|a| a.domains().iter().map(|d| d.domain_id.as_str()))
        .collect();
    assert_eq!(portes.len(), 2);
    assert_eq!(portes[0], ici);
}

/// **Un renvoi à une section ne prend que cette section** (fiche 507). La même section deux fois : un miroir.
/// Introuvable, la note vient en entier et cela se dit ; sans rien ouvrir, la tuile garde le renvoi.
#[test]
fn canevas_507_un_renvoi_ne_prend_que_sa_section() {
    let (racine, canevas) = coffre("canevas-section", "");
    let note = "# Un\nun\n\n# Deux\ndeux";
    fs::write(racine.join("bord.md"), note).expect("écrit");
    let ecrire = |renvois: &[(&str, &str)]| {
        let un = |(i, (f, sous)): (usize, &(&str, &str))| {
            format!(
                r#"{{"id":"f{i}","type":"file","file":"{f}","subpath":"{sous}","x":{},"y":0,"width":300,"height":200}}"#,
                i * 400
            )
        };
        let tous: Vec<String> = renvois.iter().enumerate().map(un).collect();
        fs::write(&canevas, format!("{{\"nodes\":[{}]}}", tous.join(","))).expect("écrit");
    };
    // Le rang du texte dont chacun est le miroir : l'import donne d'autres noms aux nœuds.
    let miroirs = |b: &Board| -> Vec<Option<usize>> {
        let rang = |m: &String| b.annotations.iter().position(|a| a.id() == m);
        let un = |a: &Annotation| match a {
            Annotation::Text { mirror_of, .. } => mirror_of.as_ref().and_then(rang),
            _ => None,
        };
        b.annotations.iter().map(un).collect()
    };
    let mut app = GlucoseApp::new();
    ecrire(&[("bord.md", "#Un"), ("bord.md", "#Deux"), ("bord.md", "#Un")]);
    let b = importer(&mut app, &canevas, LIRE);
    assert_eq!(textes(&b), ["# Un\nun", "# Deux\ndeux", "# Un\nun"]);
    assert_eq!(miroirs(&b), [None, None, Some(0)]);
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(!dit.contains('×'), "rien de perdu : {dit}");

    let renvois = [
        ("bord.md", "#Parti"),
        ("bord.md", ""),
        ("eau/mer.png", "#a"),
    ];
    ecrire(&renvois);
    let mut app = GlucoseApp::new();
    let b = importer(&mut app, &canevas, LIRE);
    assert_eq!((textes(&b), b.images.len()), (vec![note.to_string(); 2], 1));
    assert_eq!(miroirs(&b), [None, Some(0)]);
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(dit.contains(&format!("2 × {PARTIE_INTROUVABLE}")), "{dit}");

    let mut app = GlucoseApp::new();
    let b = importer(&mut app, &canevas, SANS_LES_LIRE);
    assert_eq!(textes(&b), ["bord.md#Parti", "bord.md", "eau/mer.png#a"]);
}

/// Un canevas démesuré se refuse à sa taille, sans se lire ; le même fichier nommé sans fin ne remplit
/// pas la mémoire.
#[test]
fn canevas_503_la_demesure_se_refuse() {
    let (racine, _) = coffre("canevas-demesure", "");
    let gros = racine.join("Gros.canvas");
    let f = fs::File::create(&gros).expect("un fichier");
    f.set_len(OCTETS_MAX + 1)
        .expect("troué : il ne pèse rien au disque");
    assert!(lire(&gros).expect_err("refusé").contains("Mo"));

    fs::write(racine.join("long.md"), "a".repeat(100_000)).expect("écrit");
    let n = TEXTE_MAX / 100_000 + 5;
    let fichiers = (0..n).map(|i| nomme(&format!("f{i}"), "long.md"));
    let mut c = Canevas {
        tableau: Board::new("main", "x"),
        fichiers: fichiers.collect(),
        dedans: Vec::new(),
        textes_entiers: false,
        domaines: Vec::new(),
        omis: Default::default(),
    };
    let nes = lire_les_fichiers(&mut c, Some(&racine));
    assert_eq!(nes.len(), n, "chaque nœud reste");
    assert!(c.omis[TROP_DE_TEXTE] >= 4);
}

/// **De vrais coffres d'Obsidian** (fiche 504) : `GLUCOSE_COFFRES` nomme un dossier où l'on en a mis, chacun
/// dans le sien. Chaque canevas s'importe par le vrai chemin ; ce qui entre, et ce qui se dit, s'imprime.
///
///   GLUCOSE_COFFRES=<dossier> cargo test -p glucose-desktop --lib -- --ignored --nocapture vrais_coffres
#[test]
#[ignore = "lit des coffres qu'on lui donne"]
fn canevas_504_vrais_coffres() {
    let racine = PathBuf::from(std::env::var("GLUCOSE_COFFRES").expect("GLUCOSE_COFFRES"));
    let (mut a_voir, mut canevas) = (vec![racine.clone()], Vec::new());
    while let Some(d) = a_voir.pop() {
        for e in fs::read_dir(d).expect("lisible").flatten() {
            let chemin = e.path();
            if chemin.is_dir() {
                a_voir.push(chemin);
            } else if est_un_canevas(&chemin) {
                canevas.push(chemin);
            }
        }
    }
    canevas.sort();
    for chemin in canevas {
        let mut app = GlucoseApp::new();
        let debut = std::time::Instant::now();
        app.importer_un_canevas(&chemin);
        attendre(&mut app);
        let dossier = question(&app).map(|q| q.texte.clone());
        if dossier.is_some() {
            app.repondre_a_la_question(Some(LIRE));
            attendre(&mut app);
        }
        let duree = debut.elapsed().as_millis();
        println!(
            "== {}",
            chemin.strip_prefix(&racine).expect("dedans").display()
        );
        println!(
            "   {duree} ms · {}",
            app.ui.toast_message().unwrap_or("RIEN DIT")
        );
        if let Some(d) = dossier.as_deref().and_then(|t| t.lines().nth(2)) {
            println!(
                "   lus dans {}",
                d.trim_start_matches(&*racine.to_string_lossy())
            );
        }
        let b = app.store.active_board().expect("un tableau");
        let compte = |f: fn(&Annotation) -> bool| b.annotations.iter().filter(|a| f(a)).count();
        println!(
            "   {} textes, {} post-it, {} membranes, {} flèches, {} photos",
            compte(|a| matches!(a, Annotation::Text { .. })),
            compte(|a| matches!(a, Annotation::Sticky { .. })),
            compte(|a| matches!(a, Annotation::Membrane { .. })),
            compte(|a| matches!(a, Annotation::Arrow { .. })),
            b.images.len()
        );
        for a in &b.annotations {
            if let Annotation::Sticky {
                text, source_file, ..
            } = a
            {
                println!("   tuile « {text} » → {}", source_file.is_some());
            }
        }
    }
}
