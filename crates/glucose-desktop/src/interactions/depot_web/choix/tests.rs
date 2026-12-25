//! Fiche 523 : une adresse collée ou partagée laisse choisir ce qu'elle pose. Par les vraies entrées — le collage, le
//! relevé de la boucle, le clic sur la barre — ; aucune n'atteint le réseau.

use super::*;
use crate::plateforme::moisson::{Depot, Recu};
use crate::plateforme::sources::Apercu;
use crate::ui::choix_de_page::placer;
use glucose_core::types::Annotation;

const ADRESSE: &str = "https://exemple.fr/voyage";
const ECRAN: (f32, f32) = (1200.0, 900.0);

fn image(cote: u32) -> Recu {
    let mut p = tiny_skia::Pixmap::new(cote * 2, cote).expect("pixmap");
    p.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    Recu::nouveau("vue.png", p.encode_png().expect("png")).expect("un reçu")
}

fn page(photos: usize, image_a_elle: bool) -> Moisson {
    Moisson {
        recus: image_a_elle.then(|| image(200)).into_iter().collect(),
        page: Some(Apercu {
            adresse: ADRESSE.into(),
            titre: Some("Un voyage".into()),
            description: Some("Trois jours.".into()),
            photos: (0..photos)
                .map(|i| format!("https://exemple.fr/{i}.jpg"))
                .collect(),
        }),
        ..Moisson::default()
    }
}

fn riche(_: &[String]) -> Result<Moisson, String> {
    Ok(page(3, true))
}
fn pauvre(_: &[String]) -> Result<Moisson, String> {
    Ok(page(1, true))
}
fn sans_image(_: &[String]) -> Result<Moisson, String> {
    Ok(page(0, false))
}
fn trois(photos: &[String]) -> Result<Moisson, String> {
    assert_eq!(
        photos.len(),
        3,
        "les adresses des photos, pas celle de la page"
    );
    Ok(Moisson {
        recus: vec![image(200), image(210), image(220)],
        ..Moisson::default()
    })
}
fn une_seule(_: &[String]) -> Result<Moisson, String> {
    Ok(Moisson {
        recus: vec![image(200)],
        ..Moisson::default()
    })
}

fn rien(_: &[String]) -> Result<Moisson, String> {
    Err("aucune réponse".into())
}

fn app(recherche: fn(&[String]) -> Result<Moisson, String>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app.lancement.reglages = std::path::PathBuf::new();
    app.depot.relances.recherche_de_page = recherche;
    app.depot.relances.recherche_de_photos = trois;
    app
}

fn attendre(app: &mut GlucoseApp) {
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !app.depot.en_chemin.is_empty() {
        assert!(std::time::Instant::now() < fin, "rien n'arrive");
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.relever_les_depots();
    }
}

fn coller(app: &mut GlucoseApp) {
    let board = app.store.project.active_board_id.clone();
    app.coller_un_texte(&board, (100.0, 200.0), ADRESSE);
}

/// (photos, textes, membranes) du tableau.
fn compte(app: &GlucoseApp) -> (usize, Vec<String>, usize) {
    let b = app.store.active_board().expect("un tableau");
    let textes = (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    let membranes = (b.annotations.iter())
        .filter(|a| matches!(a, Annotation::Membrane { .. }))
        .count();
    (b.images.len(), textes, membranes)
}

/// Les mots de la barre, celui qui est posé entre crochets.
fn barre(app: &GlucoseApp) -> Vec<String> {
    let b = placer(&app.store, &app.ui, &app.renderer.typography, ECRAN);
    b.map_or_else(Vec::new, |b| {
        (b.boutons.iter())
            .map(|(_, c, pose)| match pose {
                true => format!("[{}]", c.mot()),
                false => c.mot().to_string(),
            })
            .collect()
    })
}

/// Touche ce bouton, au milieu, par le vrai chemin du clic.
fn toucher(app: &mut GlucoseApp, choix: Choix) {
    let b = placer(&app.store, &app.ui, &app.renderer.typography, ECRAN).expect("la barre");
    let (r, ..) = (b.boutons.iter())
        .find(|(_, c, _)| *c == choix)
        .expect("ce bouton");
    let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x),
        f64::from(y),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// Pose ce nœud à côté, et rechoisit la page.
fn poser_a_cote(app: &mut GlucoseApp, noeud: Annotation) {
    let choisis = app.store.selected_annotation_ids.clone();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(&board, noeud);
    app.store.clear_selection();
    app.store.selected_annotation_ids = choisis;
}

#[test]
fn choix_523_la_page_se_pose_et_la_barre_offre_le_reste() {
    let mut app = app(riche);
    coller(&mut app);
    assert_eq!(barre(&app), ["Aperçu", "[Lien]"], "avant de l'avoir lue");
    attendre(&mut app);
    let (photos, textes, _) = compte(&app);
    assert_eq!(photos, 1);
    assert!(textes[0].starts_with("**Un voyage**"), "{textes:?}");
    assert_eq!(
        barre(&app),
        ["[Aperçu]", "Photo", "Toutes les photos", "Lien"]
    );
    app.store.clear_selection();
    assert!(barre(&app).is_empty(), "rien de choisi, rien à l'écran");
    let photo = app.store.active_board().expect("").images[0].id.clone();
    app.store.select_image(photo, false);
    assert_eq!(barre(&app).len(), 4, "un seul de ses nœuds la ramène");
}

/// **Un choix impossible ne se montre pas.**
#[test]
fn choix_523_un_choix_impossible_ne_se_montre_pas() {
    let mut une = app(pauvre);
    coller(&mut une);
    attendre(&mut une);
    assert_eq!(barre(&une), ["[Aperçu]", "Photo", "Lien"]);
    let mut aucune = app(sans_image);
    coller(&mut aucune);
    attendre(&mut aucune);
    assert_eq!(barre(&aucune), ["[Aperçu]", "Lien"]);
}

/// **Chaque choix prend la place du précédent, et un seul `Ctrl+Z` retire le tout.**
#[test]
fn choix_523_on_change_apres_coup_et_un_seul_ctrl_z_retire_tout() {
    let mut app = app(riche);
    let avant = app.store.undo_depth();
    coller(&mut app);
    attendre(&mut app);
    toucher(&mut app, Choix::Photo);
    assert_eq!(compte(&app), (1, vec![], 0), "la photo seule");
    let i = app.store.active_board().expect("").images[0].clone();
    assert_eq!((i.width, i.height), (400.0, 200.0), "à sa taille");
    assert_eq!(i.source_url.as_deref(), Some(ADRESSE));
    toucher(&mut app, Choix::Toutes);
    attendre(&mut app);
    assert_eq!(compte(&app), (3, vec![], 1), "toutes, dans une membrane");
    toucher(&mut app, Choix::Lien);
    assert_eq!(
        compte(&app),
        (0, vec![format!("[{ADRESSE}]({ADRESSE})")], 0)
    );
    toucher(&mut app, Choix::Toutes);
    assert!(
        app.depot.en_chemin.is_empty(),
        "déjà venues : rien ne se redemande"
    );
    assert_eq!(compte(&app), (3, vec![], 1));
    toucher(&mut app, Choix::Page);
    let (photos, textes, membranes) = compte(&app);
    assert_eq!((photos, textes.len(), membranes), (1, 1, 0));
    assert_eq!(app.store.undo_depth(), avant + 1, "un seul geste");
    assert!(app.store.undo());
    assert_eq!(compte(&app), (0, vec![], 0), "tout est parti");
    assert!(app.store.redo());
    assert_eq!(compte(&app).0, 1, "et tout revient");
}

/// Un autre geste s'est intercalé : `Ctrl+Z` rend le choix d'avant, et la barre le dit.
#[test]
fn choix_523_apres_un_autre_geste_ctrl_z_rend_le_choix_d_avant() {
    let mut app = app(riche);
    coller(&mut app);
    attendre(&mut app);
    poser_a_cote(&mut app, Annotation::text("autre", 2000.0, 0.0, "autre"));
    toucher(&mut app, Choix::Photo);
    assert_eq!(barre(&app)[1], "[Photo]");
    assert!(app.store.undo());
    let photo = app.store.active_board().expect("").images[0].id.clone();
    app.store.select_image(photo, false);
    assert_eq!(barre(&app)[0], "[Aperçu]", "lu dans le document");
}

/// **Ses flèches restent** : au nœud qui reste, ou au premier qui vient.
#[test]
fn choix_523_changer_de_choix_ne_perd_aucune_fleche() {
    let mut app = app(riche);
    coller(&mut app);
    attendre(&mut app);
    let board = app.store.project.active_board_id.clone();
    let legende = app.ui.pages[0].texte.clone();
    poser_a_cote(&mut app, Annotation::text("note", 2000.0, 0.0, "note"));
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut fleche
    {
        (*source_id, *target_id) = (Some("note".into()), Some(legende));
    }
    poser_a_cote(&mut app, fleche);
    for choix in [Choix::Photo, Choix::Toutes, Choix::Lien, Choix::Page] {
        toucher(&mut app, choix);
        attendre(&mut app);
        let Some(Annotation::Arrow {
            target_id: Some(vers),
            ..
        }) = app.store.project.annotation(&board, "f")
        else {
            panic!("la flèche est partie avec {choix:?}");
        };
        assert!(app.store.id_exists(vers), "elle tient un nœud : {choix:?}");
        // Toutes les photos : elle tient leur membrane, pas la première d'entre elles.
        let membrane = matches!(
            app.store.project.annotation(&board, vers),
            Some(Annotation::Membrane { .. })
        );
        assert_eq!(membrane, choix == Choix::Toutes, "{choix:?}");
    }
}

/// **Ses mots ne se remplacent pas** : la légende récrite, ou la page effacée, retire la barre ; et ce qui arrive trop
/// tard ne revient pas.
#[test]
fn choix_523_ce_qu_il_a_ecrit_ou_efface_ne_se_remplace_pas() {
    let mut app = app(riche);
    coller(&mut app);
    attendre(&mut app);
    let (board, texte) = (app.ui.pages[0].board.clone(), app.ui.pages[0].texte.clone());
    app.store.ecrire_le_texte(&board, &texte, "mes mots");
    app.store.select_annotation(texte.clone(), false);
    assert!(barre(&app).is_empty());
    // Une page, ou une adresse qui se révèle être celle d'une image : l'une et l'autre ont leur chemin.
    // Une recherche qui échoue n'a plus de lien dont dire qu'il reste.
    for recherche in [riche, une_seule, rien] {
        let mut app = self::app(recherche);
        coller(&mut app);
        let texte = app.ui.pages[0].texte.clone();
        app.store.remove_annotations(&board, &[&texte]);
        attendre(&mut app);
        assert_eq!(compte(&app), (0, vec![], 0));
        let dit = app.ui.toast_message().unwrap_or_default();
        assert!(!dit.contains("reste"), "{dit}");
    }
}

/// **Le dernier choix se retient**, d'une adresse à l'autre et d'un lancement à l'autre. « Lien » ne contacte plus
/// personne.
#[test]
fn choix_523_le_dernier_choix_se_retient() {
    let d = std::env::temp_dir().join(format!("glucose-choix-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(retenu(&d), Choix::Page);
    let mut un = app(riche);
    un.lancement.reglages = d.clone();
    coller(&mut un);
    attendre(&mut un);
    toucher(&mut un, Choix::Photo);
    let mut deux = app(riche);
    deux.lancement.reglages = d.clone();
    coller(&mut deux);
    attendre(&mut deux);
    assert_eq!(compte(&deux), (1, vec![], 0), "la photo d'emblée");
    toucher(&mut deux, Choix::Toutes);
    attendre(&mut deux);
    let mut trois = app(riche);
    trois.lancement.reglages = d.clone();
    coller(&mut trois);
    attendre(&mut trois);
    assert_eq!(compte(&trois), (3, vec![], 1), "toutes d'emblée");
    assert_eq!(trois.store.undo_depth(), 1);
    // Une page qui n'en a qu'une : l'aperçu.
    let mut quatre = app(pauvre);
    quatre.lancement.reglages = d.clone();
    coller(&mut quatre);
    attendre(&mut quatre);
    assert_eq!(barre(&quatre)[0], "[Aperçu]");
    toucher(&mut quatre, Choix::Lien);
    let mut cinq = app(riche);
    cinq.lancement.reglages = d.clone();
    coller(&mut cinq);
    assert!(cinq.depot.en_chemin.is_empty(), "aucun site contacté");
    toucher(&mut cinq, Choix::Page);
    attendre(&mut cinq);
    assert_eq!(compte(&cinq).0, 1);
    std::fs::write(d.join(FICHIER), "n'importe quoi").expect("écrire");
    assert_eq!(retenu(&d), Choix::Page);
    let _ = std::fs::remove_dir_all(d);
}

/// Des pictogrammes, une seule vraie photo : on le dit, et le bouton s'en va.
#[test]
fn choix_523_pas_d_autre_photo_se_dit_et_retire_le_bouton() {
    let mut app = app(riche);
    app.depot.relances.recherche_de_photos = une_seule;
    coller(&mut app);
    attendre(&mut app);
    toucher(&mut app, Choix::Toutes);
    attendre(&mut app);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("pas d'autre photo"), "{dit}");
    assert_eq!(barre(&app), ["[Aperçu]", "Photo", "Lien"]);
}

/// **Partagée depuis le téléphone, la même loi** : la page, la barre, et les mots qui l'annonçaient gardés.
#[test]
fn choix_523_une_adresse_partagee_suit_la_meme_loi() {
    use crate::plateforme::partage::{router, Partage, Route};
    let partager = |texte: &str| {
        let texte = Some(texte.to_string());
        let route = router(Partage {
            texte,
            ..Partage::default()
        });
        let Route::Adresse(adresse, mots, ou) = route else {
            panic!("une adresse : {route:?}");
        };
        let mut app = app(riche);
        app.recevoir_le_depot(Depot::Adresse {
            numero: None,
            adresse,
            mots,
            ou,
        });
        attendre(&mut app);
        app
    };
    let nue = partager(ADRESSE);
    assert_eq!(
        barre(&nue),
        ["[Aperçu]", "Photo", "Toutes les photos", "Lien"]
    );
    // La page se centre dans l'écran, au lieu d'y commencer.
    let page = boite_de(
        &nue.store,
        &nue.ui.pages[0].board,
        &[nue.ui.pages[0].photo.clone()],
    );
    let milieu = nue.drop_origin(None).0;
    assert!((page.expect("la page").center().x - milieu).abs() < 1.0);
    let meme_titre = partager(&format!("Un voyage {ADRESSE}"));
    assert_eq!(
        compte(&nue).1,
        compte(&meme_titre).1,
        "le titre ne se dit pas deux fois"
    );
    let morceau = partager(&format!("voyage {ADRESSE}"));
    assert_eq!(compte(&nue).1, compte(&morceau).1, "ni un morceau de lui");
    // Ses mots contiennent le titre de la page : ils restent, entiers (🐞 275).
    let plus = partager(&format!("Un voyage à offrir à Léa {ADRESSE}"));
    let legende = compte(&plus).1.remove(0);
    assert!(legende.contains("Un voyage à offrir à Léa"), "{legende}");
    let mut mots = partager(&format!("À faire avec Léa {ADRESSE}"));
    let legende = compte(&mots).1.remove(0);
    assert!(
        legende.contains("À faire avec Léa") && legende.contains("Trois jours."),
        "{legende}"
    );
    toucher(&mut mots, Choix::Photo);
    let (photos, textes, _) = compte(&mots);
    assert_eq!(photos, 1);
    assert!(
        textes[0].starts_with("À faire avec Léa ["),
        "ses mots restent : {textes:?}"
    );
    toucher(&mut mots, Choix::Page);
    assert_eq!(compte(&mots).1, [legende]);
}

/// **Une adresse arrive pendant qu'il écrit** : son texte, son curseur et son choix restent les siens.
#[test]
fn choix_523_une_adresse_partagee_ne_derange_pas_la_frappe() {
    let mut app = app(riche);
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("mien", 0.0, 0.0, "J'écris"));
    app.start_text_edit("mien".into(), "J'écris".into());
    let choisis = app.store.selected_annotation_ids.clone();
    app.recevoir_le_depot(Depot::Adresse {
        numero: None,
        adresse: ADRESSE.into(),
        mots: None,
        ou: None,
    });
    attendre(&mut app);
    assert_eq!(compte(&app).0, 1, "la page est venue");
    let ecrit = app.editing_session.as_ref().map(|s| s.ann_id.clone());
    assert_eq!(ecrit.as_deref(), Some("mien"));
    assert_eq!(app.store.selected_annotation_ids, choisis);
}

/// Deux adresses à la suite : chacune sa place et son choix.
#[test]
fn choix_523_deux_adresses_ne_se_melangent_pas() {
    let mut app = app(riche);
    for _ in 0..2 {
        app.recevoir_le_depot(Depot::Adresse {
            numero: None,
            adresse: ADRESSE.into(),
            mots: None,
            ou: None,
        });
        attendre(&mut app);
    }
    let b = app.store.active_board().expect("");
    assert_eq!(b.images.len(), 2);
    assert!(!b.images[0].rect().overlaps(b.images[1].rect()));
    toucher(&mut app, Choix::Photo);
    let (photos, textes, _) = compte(&app);
    assert_eq!(
        (photos, textes.len()),
        (2, 1),
        "la première garde sa légende"
    );
    assert!(app.store.undo());
    assert_eq!(compte(&app).0, 1, "la seconde seule s'en va");
}

/// Le clavier du téléphone sorti, elle s'efface comme les autres barres (🐞 267) ; rentré, elle revient.
#[test]
fn choix_530_la_barre_s_efface_sous_le_clavier() {
    let mut app = app(riche);
    coller(&mut app);
    attendre(&mut app);
    let avant = barre(&app);
    assert!(!avant.is_empty());
    app.ui.marges.clavier = 300.0;
    assert!(barre(&app).is_empty());
    app.ui.marges.clavier = 0.0;
    assert_eq!(barre(&app), avant);
}

/// La barre reste dans l'écran et au-dessus des barres du bas, où que soit la page ; hors de vue, elle n'est pas là.
#[test]
fn choix_523_la_barre_reste_a_l_ecran() {
    let mut app = app(riche);
    coller(&mut app);
    attendre(&mut app);
    let board = app.store.project.active_board_id.clone();
    for (tx, ty) in [
        (0.0, 0.0),
        (-350.0, 0.0),
        (1050.0, 0.0),
        (0.0, 600.0),
        (0.0, -500.0),
    ] {
        let vue = glucose_core::types::Viewport {
            x: tx,
            y: ty,
            scale: 1.0,
        };
        app.store.set_viewport(&board, vue);
        for ecran in [ECRAN, (390.0, 800.0)] {
            let Some(b) = placer(&app.store, &app.ui, &app.renderer.typography, ecran) else {
                continue;
            };
            let (x, y, w, h) = b.rect;
            assert!(
                x >= 0.0 && x + w <= ecran.0,
                "{tx} {ty} {ecran:?} : {:?}",
                b.rect
            );
            assert!(
                y >= app.ui.header_height() && y + h <= ecran.1,
                "{:?}",
                b.rect
            );
        }
    }
    let loin = glucose_core::types::Viewport {
        x: 5000.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, loin);
    assert!(barre(&app).is_empty());
}

/// Colle l'adresse, et se met à écrire dans son lien avant que la page n'arrive : `ecrit` à la place de ce qu'il dit.
fn ecrire_dans_le_lien(app: &mut GlucoseApp, choix: Choix, ecrit: Option<&str>) -> String {
    coller(app);
    app.ui.pages[0].voulu = Some(choix);
    let texte = app.ui.pages[0].texte.clone();
    app.start_text_edit(texte.clone(), compte(app).1.remove(0));
    if let (Some(s), Some(ecrit)) = (&mut app.editing_session, ecrit) {
        s.buffer = ecrit.into();
    }
    attendre(app);
    texte
}

/// **Il écrit dans le lien pendant que sa page arrive** (🐞 276) : ses mots restent, et la suite de sa frappe a où aller —
/// pour une page comme pour une adresse qui se révèle être celle d'une image.
#[test]
fn choix_276_ecrire_dans_le_lien_pendant_que_sa_page_arrive() {
    for recherche in [riche, une_seule] {
        for choix in [Choix::Photo, Choix::Page, Choix::Toutes] {
            for ecrit in [Some("mes mots"), Some("")] {
                let mut app = app(recherche);
                let texte = ecrire_dans_le_lien(&mut app, choix, ecrit);
                let quoi = format!("{choix:?}, {ecrit:?}");
                assert_eq!(compte(&app).0, 0, "{quoi} : rien ne prend sa place");
                if ecrit == Some("mes mots") {
                    assert_eq!(compte(&app).1, ["mes mots"], "{quoi} : déjà au document");
                }
                let board = app.store.project.active_board_id.clone();
                assert!(app.store.project.annotation(&board, &texte).is_some());
                let session = app.editing_session.as_ref().expect("il écrit encore");
                assert_eq!(
                    (&session.ann_id, session.buffer.as_str()),
                    (&texte, ecrit.unwrap())
                );
                app.commit_editing();
                let attendu: Vec<String> = (ecrit.into_iter())
                    .filter(|e| !e.is_empty())
                    .map(String::from)
                    .collect();
                assert_eq!(compte(&app), (0, attendu, 0), "{quoi}");
            }
        }
    }
}

/// **Il n'a fait qu'ouvrir le lien** : la page attend à portée de la barre, et s'y pose quand il la choisit.
#[test]
fn choix_276_un_lien_seulement_ouvert_garde_sa_barre() {
    let mut app = app(riche);
    let texte = ecrire_dans_le_lien(&mut app, Choix::Photo, None);
    assert_eq!(compte(&app).0, 0, "rien sous ses doigts");
    app.commit_editing();
    app.store.clear_selection();
    app.store.select_annotation(texte, false);
    assert_eq!(
        barre(&app),
        ["Aperçu", "Photo", "Toutes les photos", "[Lien]"]
    );
    toucher(&mut app, Choix::Photo);
    assert_eq!(compte(&app), (1, vec![], 0));
}

/// **Choisir pendant qu'on écrit dans le lien finit la frappe** (🐞 276) : ce qu'il choisit se pose tout de suite.
#[test]
fn choix_276_choisir_finit_la_frappe() {
    let mut app = app(riche);
    ecrire_dans_le_lien(&mut app, Choix::Photo, None);
    assert!(app.editing_session.is_some(), "aveugle : rien d'ouvert");
    toucher(&mut app, Choix::Photo);
    assert!(app.editing_session.is_none());
    assert_eq!(compte(&app), (1, vec![], 0));
}
