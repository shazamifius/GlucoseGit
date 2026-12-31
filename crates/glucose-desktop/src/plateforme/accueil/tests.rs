//! 🐞 554 : dix partages d'affilée, Glucose tué à chaque étape, dix images à la fin, aucune en double.

use super::*;
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::persist::disque::tests::{application, image_suivante};
use crate::plateforme::moisson::{Depot, Recu};
use crate::plateforme::partage::{router, Route};

fn photo(teinte: u8) -> Partage {
    let mut p = tiny_skia::Pixmap::new(12, 9).expect("pixmap");
    p.fill(tiny_skia::Color::from_rgba8(teinte, 60, 200, 255));
    let recu = Recu::nouveau("photo.png", p.encode_png().expect("png"));
    Partage {
        recus: recu.into_iter().collect(),
        ..Partage::default()
    }
}

/// Combien d'entrées et de marques l'accueil garde.
fn gardees(d: &Path) -> usize {
    std::fs::read_dir(d.join(DOSSIER)).map_or(0, |l| l.flatten().count())
}

fn images(app: &GlucoseApp) -> usize {
    app.store.project.toutes_les_images().count()
}

/// L'intention reçue de Java : l'entrée s'écrit. Rend ce qui part vers la fenêtre.
fn arriver(mut partage: Partage) -> Option<Partage> {
    let numero = *(partage.numero).get_or_insert_with(rapatrier::numero_suivant);
    match avec(|a| a.garder(numero, &partage)) {
        Some(Garde::Ecrit) => Some(partage),
        Some(Garde::DejaLa) => None,
        autre => panic!("l'accueil écrit : {autre:?}"),
    }
}

fn livraison(partage: Partage) -> Depot {
    let numero = partage.numero;
    match router(partage) {
        Route::Poser(moisson) => Depot::Pose {
            numero,
            moisson: moisson.into(),
        },
        Route::Adresse(adresse, mots, ou) => Depot::Adresse {
            numero,
            adresse,
            mots,
            ou,
        },
        Route::Rapatrier(..) => panic!("aucune épreuve ne va sur le réseau"),
    }
}

/// **Glucose tué** : le lancement suivant ouvre le fichier tel qu'il est à cet instant, sous son nom.
fn tuer(mut app: GlucoseApp, d: &Path) -> GlucoseApp {
    let fichier = app.project_path.clone().expect("un document nommé");
    let tel_quel = std::fs::read(&fichier).expect("le fichier");
    // Il se ferme pour rendre son verrou ; ce que la fermeture écrit s'efface.
    app.fermer_le_document();
    drop(app);
    std::fs::write(&fichier, tel_quel).expect("le fichier, tel quel");
    a_l_essai(&d.join(DOSSIER));
    let mut app = application(d);
    app.open_from(fichier);
    for reste in app.ce_qui_restait() {
        app.recevoir_et_accuser(livraison(reste));
    }
    finir(&mut app);
    app
}

/// Le document s'écrit, et la boucle le voit.
fn finir(app: &mut GlucoseApp) {
    image_suivante(app);
    app.suivre_l_accueil();
}

#[test]
fn bug_554_dix_partages_tue_a_chaque_etape_dix_images_aucune_en_double() {
    let d = Dossier::nouveau("bug-554");
    a_l_essai(&d.join(DOSSIER));
    let mut app = application(&d);
    app.save_to(d.join("vie.glucose"));
    image_suivante(&mut app);
    let avant = images(&app);
    for tour in 0..10 {
        let partage = arriver(photo(20 * tour as u8)).expect("un partage neuf");
        let numero = partage.numero.expect("son numéro");
        match tour % 5 {
            // Lu, jamais arrivé à la fenêtre.
            0 => {}
            // Posé, et tué avant d'en rien écrire.
            1 => app.recevoir_le_depot(livraison(partage)),
            // Marqué, et tué avant que le document s'écrive.
            2 => {
                let entree = en_route(numero).expect("son entrée");
                app.recevoir_le_depot(livraison(partage));
                let nee = app
                    .store
                    .project
                    .toutes_les_images()
                    .last()
                    .map(|i| i.id.clone());
                marquer(&entree, &app.store.identite, &[nee.expect("posée")]).expect("sa marque");
            }
            // Écrit dans le document, et tué avant d'effacer l'entrée.
            3 => {
                app.recevoir_et_accuser(livraison(partage));
                image_suivante(&mut app);
            }
            _ => {
                app.recevoir_et_accuser(livraison(partage));
                finir(&mut app);
            }
        }
        app = tuer(app, &d);
        assert_eq!(images(&app), avant + tour + 1, "tour {tour}");
        assert_eq!(gardees(&d), 0, "tour {tour} : plus rien n'attend");
    }
}

/// **Un lien aussi**, avec les mots qui l'annoncent : il se pose au lancement suivant, une fois.
#[test]
fn bug_554_un_lien_que_glucose_n_a_pas_pose_revient() {
    let d = Dossier::nouveau("bug-554-lien");
    a_l_essai(&d.join(DOSSIER));
    let mut app = application(&d);
    app.save_to(d.join("vie.glucose"));
    image_suivante(&mut app);
    let texte = "Une idée\tà garder\n\\n pas une ligne";
    arriver(Partage {
        texte: Some(texte.to_string()),
        ..Partage::default()
    });
    let app = tuer(app, &d);
    let dits = app
        .store
        .active_board()
        .expect("un tableau")
        .annotations
        .iter();
    let le_sien = |a: &&glucose_core::types::Annotation| matches!(a, glucose_core::types::Annotation::Text { text, .. } if text.contains("à garder"));
    assert_eq!(dits.filter(le_sien).count(), 1);
}

/// **Android rejoue l'intention** d'un partage interrompu : la même chose ne se pose pas deux fois. Partagée de nouveau exprès, si.
#[test]
fn bug_554_une_intention_rejouee_ne_double_pas() {
    let d = Dossier::nouveau("bug-554-rejouee");
    let dossier = d.join(DOSSIER);
    a_l_essai(&dossier);
    arriver(photo(1)).expect("la première fois");
    arriver(photo(1)).expect("la même, partagée deux fois exprès");
    for (d_abord, reprises) in [(true, 2), (false, 2)] {
        // L'intention arrive avant que le document s'ouvre, ou après.
        a_l_essai(&dossier);
        if d_abord {
            assert!(arriver(photo(1)).is_none(), "l'entrée l'emporte");
        }
        assert_eq!(reprendre(|_, _| None).len(), reprises);
        if !d_abord {
            assert!(arriver(photo(1)).is_none(), "déjà reprise");
        }
    }
    // Deux entrées, deux rejeux : la troisième fois, c'est exprès.
    a_l_essai(&dossier);
    assert!(arriver(photo(1)).is_none() && arriver(photo(1)).is_none());
    assert!(arriver(photo(1)).is_some(), "partagée de nouveau");
}

/// Ce qui appartient à un autre document l'attend ; ce qui ne se lit plus ne fait rien tomber.
#[test]
fn bug_554_l_entree_d_un_autre_document_l_attend() {
    let d = Dossier::nouveau("bug-554-autre");
    let dossier = d.join(DOSSIER);
    a_l_essai(&dossier);
    let numero = arriver(photo(1)).and_then(|p| p.numero).expect("un numéro");
    let entree = en_route(numero).expect("son entrée");
    marquer(&entree, "un autre", &["img-1".to_string()]).expect("sa marque");
    std::fs::write(dossier.join("0-abime.partage"), "image\tbeaucoup\t").expect("abîmée");
    a_l_essai(&dossier);
    assert_eq!(reprendre(|_, _| None).len(), 0);
    assert!(entree.exists());
    assert_eq!(reprendre(|qui, _| Some(qui != "un autre")).len(), 1);
}

/// Un partage écrit se relit tel quel, ses deux images dans l'ordre.
#[test]
fn bug_554_un_partage_se_relit_tel_quel() {
    let d = Dossier::nouveau("bug-554-relu");
    let partage = Partage {
        recus: [photo(1).recus, photo(200).recus].concat(),
        chemins: vec![PathBuf::from("/tmp/un nom\tà part.pdf")],
        illisibles: 1,
        manques: vec!["nuage.jpg".into()],
        texte: Some("deux\nlignes \\ et\r un lien".into()),
        ..Partage::default()
    };
    let chemin = d.join("a.partage");
    ecrire(&chemin, &partage).expect("écrit");
    assert_eq!(lire(&chemin), Some(partage));
}
