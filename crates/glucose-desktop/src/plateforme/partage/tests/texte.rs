//! Un texte partagé (PARTAGE-3, fiche 512) : une phrase, sa page, un très long, et la frappe en cours.

use super::*;
use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use glucose_core::types::Annotation;

fn route(texte: &str) -> Route {
    router(Partage {
        texte: Some(texte.into()),
        ..Partage::default()
    })
}

fn pose(texte: &str) -> String {
    match route(texte) {
        Route::Poser(m) => m.texte.expect("un texte"),
        Route::Adresse(..) | Route::Rapatrier(..) => {
            panic!("« {texte} » se pose sans rien chercher")
        }
    }
}

/// Les textes du tableau regardé.
fn textes(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.active_board().expect("ici");
    (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn donner(app: &mut GlucoseApp, texte: &str) {
    partager(
        app,
        Partage {
            texte: Some(texte.into()),
            ..Partage::default()
        },
    );
}

/// **Une phrase se pose telle quelle**, et un seul `Ctrl+Z` la retire.
#[test]
fn partage_3_une_phrase_se_pose_et_s_annule_d_un_geste() {
    let mut app = application();
    donner(&mut app, "  L'eau dort.\n\nEt le feu ?\n");
    assert_eq!(textes(&app), ["L'eau dort.\n\nEt le feu ?"]);
    assert_eq!(message(&app).as_deref(), Some("1 élément posé"));
    assert!(app.store.undo());
    assert!(textes(&app).is_empty());
    assert!(!app.store.undo(), "un seul geste");
}

/// **Un passage choisi dans une page** garde sa page, cliquable : le lien mène au passage, sans le
/// montrer une seconde fois. Rien ne part sur le réseau.
#[test]
fn partage_3_un_passage_garde_l_adresse_de_sa_page() {
    let page = "https://fr.wikipedia.org/wiki/Eau_(mol%C3%A9cule)";
    let posee = pose(&format!("\"L'eau dort\"\n {page}#:~:text=L%27eau%20dort"));
    let debut = format!("\"L'eau dort\"\n [{page}](");
    assert!(posee.starts_with(&debut), "{posee}");
    // Chrome les joint d'une espace : une seule ligne, l'adresse au bout, et toujours pas un titre.
    let ligne = pose(&format!("\"L'eau dort\" {page}#:~:text=L%27eau%20dort"));
    assert!(ligne.starts_with("\"L'eau dort\" ["), "{ligne}");
    let ou = posee.find("wikipedia").expect("le lien");
    let suivie = crate::interactions::links::url_at(&posee, ou).expect("il se clique");
    assert!(suivie.ends_with("#:~:text=L%27eau%20dort"), "{suivie}");
}

/// **Une note qui cite des adresses** se pose, elles se cliquent, et leur ponctuation reste.
#[test]
fn partage_3_les_adresses_d_une_note_se_cliquent() {
    assert_eq!(
        pose("Voir (https://a.fr/x), puis https://b.fr/y !"),
        "Voir ([https://a.fr/x](https://a.fr/x)), puis [https://b.fr/y](https://b.fr/y) !"
    );
    assert_eq!(
        pose("Deux lignes\nhttps://a.fr/x"),
        "Deux lignes\n[https://a.fr/x](https://a.fr/x)"
    );
}

/// **Un titre et sa page** : l'adresse se pose comme si on la collait, et le titre se garde (fiche 523) — son lien
/// dedans, et sans lui pour la légende.
#[test]
fn partage_3_un_titre_et_sa_page_gardent_le_titre() {
    let Route::Adresse(adresse, Some(mots), None) = route("Le pain, en vidéo : https://v.fr/7")
    else {
        panic!("une adresse, et ses mots");
    };
    assert_eq!(adresse, "https://v.fr/7");
    assert_eq!(
        mots.poses,
        "Le pain, en vidéo : [https://v.fr/7](https://v.fr/7)"
    );
    assert_eq!(mots.seuls, "Le pain, en vidéo :");
    let mut app = application();
    donner(&mut app, "Le pain, en vidéo : https://v.fr/7");
    assert_eq!(textes(&app), [mots.poses]);
    assert!(app.store.undo());
    assert!(!app.store.undo(), "un seul geste");
}

/// **La même, avec une photo qui ne se lit pas** : l'image de la page vient à sa place, le titre dessous, une seule fois.
#[test]
fn partage_3_un_titre_et_une_photo_illisible_gardent_le_titre() {
    let Route::Rapatrier(liens, repli) = router(Partage {
        texte: Some("Le pain, en vidéo : https://v.fr/7".into()),
        illisibles: 1,
        ..Partage::default()
    }) else {
        panic!("la page a une image");
    };
    assert_eq!(liens, ["https://v.fr/7"]);
    assert!(repli.liens.is_empty(), "une seule carte");
    let titre = "Le pain, en vidéo : [https://v.fr/7](https://v.fr/7)";
    assert_eq!(repli.texte.as_deref(), Some(titre));
    let mut app = application();
    let recu = en_memoire(Cursor::new(png()), 0, None).expect("l'image");
    app.poser_le_depot(
        None,
        &Moisson {
            recus: vec![recu],
            ..repli
        },
    );
    assert_eq!(textes(&app), [titre]);
    let b = app.store.active_board().expect("ici");
    let bas = b.images[0].y + b.images[0].height;
    let haut = b.annotations[0].rect().expect("sa boîte").top;
    assert!(haut > bas, "le titre couvre l'image : {haut} sous {bas}");
}

/// **Du texte, jamais un chemin ni un ordre** : collé, le chemin d'une image existante la pose ;
/// partagé, il reste ses lettres.
#[test]
fn partage_3_un_chemin_reste_du_texte() {
    let image = std::env::temp_dir().join(format!("partage-3-{}.png", std::process::id()));
    std::fs::write(&image, png()).expect("une image");
    let chemin = image.to_string_lossy().into_owned();
    let mut app = application();
    for texte in [&*chemin, "file:///etc/passwd", "javascript:alert(1)"] {
        donner(&mut app, texte);
        assert_eq!(textes(&app).last().map(String::as_str), Some(texte));
    }
    let _ = std::fs::remove_file(&image);
    assert!(app.store.active_board().expect("ici").images.is_empty());
}

/// **Un très long texte passe entier.**
#[test]
fn partage_3_un_tres_long_texte_passe_entier() {
    let long = "Une ligne d'un très long texte, écrite ailleurs.\n".repeat(9_000);
    let mut app = application();
    donner(&mut app, &long);
    assert_eq!(textes(&app), [long.trim()]);
}

/// **Au milieu d'une frappe** : le texte qu'on écrit ne bouge pas, ni son curseur ; ce qui arrive se
/// pose à côté, et se retire seul.
#[test]
fn partage_3_au_milieu_d_une_frappe_rien_ne_se_melange() {
    let mut app = application();
    donner(&mut app, "J'écris");
    let id = app.store.active_board().expect("ici").annotations[0]
        .id()
        .to_string();
    app.start_text_edit(id, "J'écris".into());
    app.apply_text_command(Command::Insert(" encore".into()), false);
    let session = |app: &GlucoseApp| {
        let s = app.editing_session.as_ref().expect("on écrit toujours");
        (s.ann_id.clone(), s.buffer.clone(), s.selection)
    };
    let avant = session(&app);
    donner(&mut app, "Une phrase lue ailleurs");
    assert!(session(&app) == avant, "la frappe a bougé");
    app.apply_text_command(Command::Insert(" et encore".into()), false);
    app.commit_editing();
    let ecrit = "J'écris encore et encore";
    assert_eq!(textes(&app), [ecrit, "Une phrase lue ailleurs"]);
    // Chaque pas rend des mots, dans l'ordre où ils sont venus : aucun ne change qu'une taille.
    for reste in [
        &["J'écris encore", "Une phrase lue ailleurs"][..],
        &["J'écris encore"],
        &["J'écris"],
    ] {
        assert!(app.store.undo());
        assert_eq!(textes(&app), reste);
    }
}

/// **Une phrase qui arrive pendant qu'on écrit plusieurs lignes** n'ajoute aucun pas qui ne changerait
/// qu'une taille (🐞 250), et rien du tout si rien n'est encore écrit.
#[test]
fn partage_250_aucun_pas_ne_change_qu_une_taille() {
    for tape in [true, false] {
        let mut app = application();
        donner(&mut app, "J'écris");
        let id = app.store.active_board().expect("ici").annotations[0]
            .id()
            .to_string();
        app.start_text_edit(id, "J'écris".into());
        if tape {
            app.apply_text_command(Command::Insert("\nune ligne\nune autre".into()), false);
        }
        let avant = app.store.undo_depth();
        donner(&mut app, "Une phrase lue ailleurs");
        assert_eq!(
            app.store.undo_depth(),
            avant + 1,
            "le partage, seul : {tape}"
        );
        app.apply_text_command(Command::Insert("\nla fin\net après".into()), false);
        app.commit_editing();
        loop {
            let mots = textes(&app);
            if !app.store.undo() {
                break;
            }
            assert_ne!(textes(&app), mots, "un pas qui ne rend aucun mot");
        }
    }
}

/// **Un fichier de texte partagé** se lit comme s'il était déposé ; il faisait une tuile « partage »,
/// qui ne menait à rien au téléphone.
#[test]
fn partage_3_un_fichier_de_texte_se_lit() {
    let mut partage = Partage::default();
    let octets = "Une phrase d'un fichier.".as_bytes().to_vec();
    partage.ajouter_dans(
        Some((Cursor::new(octets), 0, None)),
        Some("notes.txt"),
        None,
    );
    let mut app = application();
    partager(&mut app, partage);
    let posees = textes(&app);
    assert_eq!(posees.len(), 1);
    assert!(posees[0].contains("Une phrase d'un fichier."), "{posees:?}");
}

/// **Deux phrases partagées à la suite se voient toutes les deux** : l'une ne se pose pas sur l'autre.
#[test]
fn partage_3_deux_phrases_a_la_suite_se_voient_toutes_les_deux() {
    let mut app = application();
    donner(&mut app, "Une première phrase");
    donner(&mut app, "Une seconde, un peu plus longue");
    let b = app.store.active_board().expect("ici");
    let boites: Vec<_> = (b.annotations.iter()).filter_map(|a| a.rect()).collect();
    let [a, b] = boites[..] else {
        panic!("deux cartes : {boites:?}");
    };
    assert!(!a.overlaps(b), "{a:?} sous {b:?}");
}
