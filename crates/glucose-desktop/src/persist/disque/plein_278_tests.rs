//! **🐞 278 — le disque refuse, rien ne se perd** (fiche 530 § 8) : ce qu'il a refusé attend son tour et repart dès qu'il
//! accepte ; tant que cela attend, rien n'est « enregistré ». Le disque plein est joué ici par le scribe, au bout du fichier
//! ([`crate::persist::scribe`]) ; `outils/pilote/essai_disque_plein_278.sh` le joue sur un vrai.

use super::tests::{application, dossier, noter, rouvrir};
use crate::app::GlucoseApp;
use crate::persist::ecriture::Ecriture;
use crate::ui::Synchro;
use glucose_core::persist::histoire;
use std::path::{Path, PathBuf};

fn e(app: &GlucoseApp) -> &Ecriture {
    app.disque.ecriture.as_ref().expect("il s'écrit")
}

/// Un document nommé, un texte écrit, le disque à jour.
fn nomme(nom: &str) -> (GlucoseApp, PathBuf, PathBuf) {
    let d = dossier(nom);
    let mut app = application(&d);
    let chemin = d.join("plein.glucose");
    noter(&mut app, "avant", "écrit avant");
    app.save_to(chemin.clone());
    assert!(!app.is_dirty());
    (app, d, chemin)
}

fn textes(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.active_board().expect("un tableau");
    let mut ids: Vec<String> = b.annotations.iter().map(|a| a.id().to_string()).collect();
    ids.retain(|i| i != "welcome-card");
    ids
}

/// Le fichier, relu : entier, sans rien d'abîmé ni d'ignoré, avec ces textes.
fn relu(d: &Path, chemin: &Path, attendus: &[&str], quoi: &str) -> GlucoseApp {
    let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    assert_eq!((o.fin_ignoree, o.geste_en_echec), (0, None), "{quoi}");
    assert!(o.abimees.is_empty(), "{quoi} : {:?}", o.abimees);
    let app = rouvrir(d, chemin);
    assert_eq!(textes(&app), attendus, "{quoi}");
    app
}

/// **Coupé n'importe où, le geste refusé s'écrit plus tard, à sa place, et les suivants derrière lui.** Avant, le suivant,
/// intact, passait pour abîmé, et tout ce qui le suivait ne se montrait plus.
#[test]
fn plein_278_un_geste_coupe_n_importe_ou_repart_a_sa_place() {
    for place in [0, 1, 16, 40] {
        let (mut app, d, chemin) = nomme(&format!("plein-278-{place}"));
        let sain = std::fs::metadata(&chemin).unwrap().len();
        e(&app).laisser_la_place(Some(place));
        noter(&mut app, "refuse", "refusé");
        noter(&mut app, "suivant", "derrière lui");
        app.consigner();
        for essai in 0..3 {
            assert!(
                e(&app).synchroniser().is_err(),
                "essai {essai} : pas encore"
            );
        }
        assert_eq!(
            std::fs::metadata(&chemin).unwrap().len(),
            sain,
            "rien à moitié"
        );
        assert_eq!(e(&app).en_attente(), 2);
        e(&app).laisser_la_place(None);
        assert!(
            e(&app).synchroniser().is_ok(),
            "la place revenue, tout part"
        );
        assert_eq!(e(&app).en_attente(), 0);
        noter(&mut app, "apres", "après");
        assert!(app.fermer_le_document());
        relu(
            &d,
            &chemin,
            &["avant", "refuse", "suivant", "apres"],
            "tout y est",
        );
    }
}

/// Personne n'écrit plus rien : le scribe réessaie de lui-même.
#[test]
fn plein_278_il_repart_seul() {
    let (mut app, d, chemin) = nomme("plein-278-seul");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    e(&app).laisser_la_place(None);
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while e(&app).en_attente() > 0 {
        assert!(std::time::Instant::now() < fin, "il réessaie");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Tué net : rien ne se ferme.
    let copie = d.join("tue.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    relu(
        &d,
        &copie,
        &["avant", "refuse"],
        "sur le disque sans un geste de plus",
    );
}

/// **Une photo plus grosse que la place n'abîme rien et n'arrête personne** : le texte posé après elle est sur le disque
/// pendant qu'elle attend. Avant, son en-tête annonçait des octets jamais écrits, et les gestes suivants s'y perdaient.
#[test]
fn plein_278_une_photo_trop_grosse_attend_seule() {
    let (mut app, d, chemin) = nomme("plein-278-photo");
    let photo = d.join("grosse.png");
    let bruit = |x: u32, y: u32| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]);
    image::RgbImage::from_fn(90, 90, bruit)
        .save(&photo)
        .unwrap();
    let poids = std::fs::metadata(&photo).unwrap().len() as usize;
    // Les gestes tiennent, ses octets non.
    e(&app).laisser_la_place(Some(poids - 1));
    app.importer_des_fichiers(&[photo]);
    noter(&mut app, "texte", "posé après elle");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert_eq!(e(&app).en_attente(), 1, "elle seule");
    let copie = d.join("tue.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    relu(
        &d,
        &copie,
        &["avant", "texte"],
        "tué pendant qu'elle attend",
    );
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.fermer_le_document());
    let relue = relu(&d, &chemin, &["avant", "texte"], "la place revenue");
    let cle = relue
        .store
        .project
        .toutes_les_images()
        .find_map(|i| i.src.clone());
    let octets = relue.disque.objets.lire(&cle.expect("une photo"));
    assert_eq!(octets.map(|o| o.len()), Some(poids), "ses octets y sont");
}

/// **Le texte validé que le disque refuse garde sa copie de secours** : elle ne s'efface qu'une fois le geste écrit.
#[test]
fn plein_278_la_frappe_garde_sa_copie_tant_que_le_texte_n_est_pas_ecrit() {
    let (mut app, d, chemin) = nomme("plein-278-frappe");
    app.start_text_edit("avant".into(), "écrit avant".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" et dix minutes de plus".into()),
        false,
    );
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    let gardee = crate::persist::scribe::chemin_de_saisie(&d.join("brouillons"), &chemin);
    assert!(gardee.exists(), "elle se garde à côté");
    e(&app).laisser_la_place(Some(0));
    app.commit_editing();
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(gardee.exists(), "le geste n'est pas écrit : elle reste");
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(!gardee.exists(), "écrit, elle s'en va");
}

/// **Débranché** : le système prend les octets et ne les pousse pas. La poussée suivante réussirait sans eux.
#[test]
fn plein_278_une_poussee_ratee_se_redonne() {
    let (mut app, d, chemin) = nomme("plein-278-poussee");
    e(&app).laisser_la_place(Some(usize::MAX));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(e(&app).synchroniser().is_err(), "encore, tant qu'il refuse");
    // Ce que le système avait pris, perdu avec la clé.
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    let debut = o.gestes.last().unwrap().tranche.offset;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&chemin)
        .unwrap();
    f.set_len(debut - histoire::ENTETE as u64).unwrap();
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "refuse"], "redonné");
}

/// **« Enregistrer ailleurs » emporte ce qui attend** : c'est ce que l'écran propose. Avant, la copie avait le même trou,
/// et le deuxième essai disait « enregistré ».
#[test]
fn plein_278_enregistrer_ailleurs_emporte_ce_qui_attend() {
    for toujours in [false, true] {
        let (mut app, d, chemin) = nomme(&format!("plein-278-ailleurs-{toujours}"));
        e(&app).laisser_la_place(Some(0));
        noter(&mut app, "refuse", "refusé");
        app.consigner();
        assert!(!app.fermer_le_document(), "la croix ne ferme pas");
        assert!(!app.fermer_le_document(), "ni la seconde fois");
        let ailleurs = d.join("ailleurs.glucose");
        if !toujours {
            e(&app).laisser_la_place(None);
            // L'ancien ne se rattrape pas avant : la même file y va d'un coup.
        }
        app.save_to(ailleurs.clone());
        if toujours {
            assert!(!app.is_dirty() || e(&app).en_attente() > 0);
            assert!(e(&app).synchroniser().is_err(), "il refuse là aussi : dit");
            continue;
        }
        assert_eq!(app.project_path.as_deref(), Some(ailleurs.as_path()));
        assert!(app.fermer_le_document());
        relu(&d, &ailleurs, &["avant", "refuse"], "ailleurs");
        relu(&d, &chemin, &["avant", "refuse"], "l'ancien, sain aussi");
    }
}

/// **L'écran le dit tant que cela dure**, puis se tait.
#[test]
fn plein_278_le_temoin_le_dit_tant_que_cela_dure() {
    let (mut app, ..) = nomme("plein-278-temoin");
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.synchro, None);
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.synchro, Some(Synchro::PasEcrit(1, true)));
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.synchro, None);
}

#[path = "abri_278_tests.rs"]
mod abri_278_tests;
