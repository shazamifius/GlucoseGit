//! **🐞 278 — le disque refuse, rien ne se perd** (fiche 530 § 8) : ce qu'il a refusé attend son tour et repart dès qu'il
//! accepte ; tant que cela attend, rien n'est « enregistré ». Le disque plein est joué ici par le scribe, au bout du fichier
//! ([`crate::persist::scribe`]) ; `outils/pilote/essai_disque_plein_278.sh` le joue sur un vrai.

use super::tests::{application, dossier, noter, rouvrir};
use crate::app::GlucoseApp;
use crate::persist::ecriture::Ecriture;
use crate::ui::Synchro;
use glucose_core::persist::histoire;
use glucose_core::store::journal::Main;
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

/// Une photo de bruit, qui ne se comprime pas ; et son poids.
fn photo(d: &Path, nom: &str, cote: u32) -> (PathBuf, usize) {
    let bruit = |x: u32, y: u32| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]);
    let chemin = d.join(nom);
    image::RgbImage::from_fn(cote, cote, bruit)
        .save(&chemin)
        .unwrap();
    let poids = std::fs::metadata(&chemin).unwrap().len() as usize;
    (chemin, poids)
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
    let (photo, poids) = photo(&d, "grosse.png", 90);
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
    let histoire = app.lire_l_histoire();
    assert!(
        histoire.is_none(),
        "l'histoire ne se dit pas entière sans lui"
    );
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(!gardee.exists(), "écrit, elle s'en va");
}

/// **Débranché** : le système prend les octets et ne les pousse pas. La poussée suivante réussirait sans eux.
#[test]
fn plein_278_une_poussee_ratee_se_redonne() {
    let (mut app, d, chemin) = nomme("plein-278-poussee");
    assert!(e(&app).synchroniser().is_ok());
    let sain = std::fs::metadata(&chemin).unwrap().len();
    e(&app).laisser_la_place(Some(usize::MAX));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(e(&app).synchroniser().is_err(), "encore, tant qu'il refuse");
    assert_eq!(
        std::fs::metadata(&chemin).unwrap().len(),
        sain,
        "rien n'y reste qui passerait pour écrit"
    );
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "refuse"], "redonné");
}

/// 🐞 288 — **un disque qui ne connaît pas la poussée forte n'en refuse pas pour autant** (un partage réseau, vu d'un Mac) : tout
/// s'écrit, rien n'attend, et le document se ferme. Repris au fichier à chaque fois, aucun geste n'y revenait plus.
#[test]
fn pousser_288_un_partage_qui_ne_connait_pas_la_poussee_garde_tout() {
    let (mut app, d, chemin) = nomme("pousser-288");
    e(&app).laisser_la_place(Some(usize::MAX - 1));
    for id in ["un", "deux"] {
        noter(&mut app, id, id);
        app.consigner();
        assert!(e(&app).synchroniser().is_ok());
    }
    assert_eq!(e(&app).en_attente(), 0);
    let ecrit = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert_eq!(
        ecrit.gestes.len(),
        3,
        "dans le fichier, pas seulement à l'abri"
    );
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "un", "deux"], "tout y est");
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

/// **L'ancien disque reste plein, le nouveau accepte** : ce qui attend part dans le nouveau, et l'ancien garde ce qu'il avait.
#[test]
fn plein_278_le_nouveau_disque_accepte_ce_que_l_ancien_refuse() {
    let (mut app, d, chemin) = nomme("plein-278-nouveau");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    // Tenu, le scribe reçoit d'un seul tour le déménagement, puis la place de l'autre disque.
    let relache = e(&app).retenir();
    let ailleurs = d.join("ailleurs.glucose");
    let fait = e(&app).demenager_plus_tard(ailleurs.clone());
    e(&app).laisser_la_place(None);
    drop(relache);
    assert!(fait.recv().unwrap().is_ok());
    assert!(e(&app).synchroniser().is_ok());
    drop(app);
    relu(&d, &ailleurs, &["avant", "refuse"], "le nouveau");
    relu(&d, &chemin, &["avant"], "l'ancien, sain");
}

/// **Un instantané refusé n'arrête pas les gestes** : il pèse tout le document, eux presque rien. Il se redemande.
#[test]
fn plein_278_un_instantane_refuse_laisse_passer_les_gestes() {
    let (mut app, d, chemin) = nomme("plein-278-instantane");
    noter(&mut app, "long", &"un long texte ".repeat(400));
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    e(&app).laisser_la_place(Some(3000));
    let projet = app.store.project.clone();
    app.disque.ecriture.as_mut().unwrap().instantane(&projet);
    noter(&mut app, "petit", "petit");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok(), "le geste est écrit");
    e(&app).laisser_la_place(None);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "long", "petit"], "tout y est");
}

/// **Cent photos trop grosses ne remplissent pas le disque cent fois** : la première refusée répond pour les plus grosses.
#[test]
fn plein_278_les_photos_refusees_ne_s_essaient_pas_toutes() {
    use crate::persist::scribe::essais_au_bout;
    let (mut app, d, _) = nomme("plein-278-cent");
    let photos: Vec<PathBuf> = (0..20)
        .map(|i| photo(&d, &format!("p{i}.png"), 40 + i).0)
        .collect();
    e(&app).laisser_la_place(Some(500));
    app.importer_des_fichiers(&photos);
    app.consigner();
    let _ = e(&app).synchroniser();
    let avant = essais_au_bout(&app.disque.ecriture.as_ref().unwrap().chemin);
    let _ = e(&app).synchroniser();
    let faits = essais_au_bout(&app.disque.ecriture.as_ref().unwrap().chemin) - avant;
    assert!(e(&app).en_attente() >= 20, "elles attendent toutes");
    assert!(faits <= 3, "{faits} écritures pour un essai");
}

/// **Un dossier réseau plein prend tout, et refuse au moment de pousser** : la photo fait rater la poussée, le texte n'en
/// souffre pas. Le fichier reste sain, et la photo se lit toujours de son fichier à elle, jamais d'une tranche disparue.
#[test]
fn plein_278_une_poussee_ratee_a_cause_d_une_photo_laisse_passer_le_texte() {
    use crate::persist::scribe::essais_au_bout;
    let (mut app, d, chemin) = nomme("plein-278-reseau");
    let (photo, poids) = photo(&d, "grosse.png", 90);
    e(&app).pousser_au_plus(Some(poids as u64 - 1));
    app.importer_des_fichiers(&[photo]);
    noter(&mut app, "texte", "posé après elle");
    app.consigner();
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while e(&app).en_attente() != 1 {
        assert!(std::time::Instant::now() < fin, "le texte passe");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(e(&app).synchroniser().is_err(), "elle attend");
    let avant = essais_au_bout(&chemin);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let faits = essais_au_bout(&chemin) - avant;
    assert!(faits <= 4, "{faits} écritures en une seconde et demie");
    let mut images = app.store.project.toutes_les_images();
    let cle = images.find_map(|i| i.src.clone()).expect("une photo");
    drop(images);
    assert!(!app.disque.objets.est_scellee(&cle), "elle n'y est pas");
    assert_eq!(app.disque.objets.lire(&cle).map(|o| o.len()), Some(poids));
    let copie = d.join("tue.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    relu(&d, &copie, &["avant", "texte"], "sain, sans queue");
    e(&app).pousser_au_plus(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.disque.objets.est_scellee(&cle));
    assert_eq!(app.disque.objets.lire(&cle).map(|o| o.len()), Some(poids));
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "texte"], "la place revenue");
}

/// **Les textes d'abord** : au même tour, une photo qui fait rater la poussée ne les emporte pas — à la fermeture, il n'y a
/// pas d'autre tour.
#[test]
fn plein_278_les_textes_se_poussent_avant_les_photos() {
    let (mut app, d, _) = nomme("plein-278-avant");
    let (photo, poids) = photo(&d, "grosse.png", 90);
    e(&app).laisser_la_place(Some(0));
    app.importer_des_fichiers(&[photo]);
    noter(&mut app, "texte", "posé après elle");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    // Tenu, puis lâché : les trois ordres font un seul tour.
    let tenu = e(&app).retenir();
    e(&app).pousser_au_plus(Some(poids as u64 - 1));
    e(&app).laisser_la_place(None);
    let attente = e(&app).synchroniser_plus_tard();
    drop(tenu);
    assert!(attente.recv().expect("une réponse").is_err(), "elle attend");
    assert_eq!(e(&app).en_attente(), 1, "elle seule");
    e(&app).pousser_au_plus(None);
}

/// **Une longue panne n'empile pas les instantanés** : chaque essai comptait les mêmes gestes, et en demandait un de plus.
#[test]
fn plein_278_une_longue_panne_n_empile_rien() {
    let (mut app, d, chemin) = nomme("plein-278-longue");
    let histoire = || histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    // Un tiers de ce qui demande un instantané : compté une fois, il n'en demande pas ; à chaque essai, si.
    let o = histoire();
    let reste = o.taille_de_l_instantane - o.octets_depuis_l_instantane;
    e(&app).laisser_la_place(Some(usize::MAX));
    noter(&mut app, "long", &"m".repeat(reste as usize / 3));
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let combien = e(&app).en_attente();
    for _ in 0..30 {
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
    }
    assert_eq!(e(&app).en_attente(), combien);
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    assert_eq!(histoire().instantanes.len(), o.instantanes.len());
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "long"], "tout y est");
}

/// L'état ajusté à l'ouverture (🐞 239), lui, ne s'abandonne pas : les gestes qui le suivent partent de lui.
#[test]
fn plein_278_l_etat_ajuste_attend_avec_ses_gestes() {
    let (mut app, d, chemin) = nomme("plein-278-ajuste");
    let lu = app.store.project.clone();
    noter(&mut app, "long", &"un long texte ".repeat(400));
    app.consigner();
    let affiche = app.store.project.clone();
    let ecriture = app.disque.ecriture.as_mut().unwrap();
    ecriture.partir_de(lu != affiche, &affiche);
    ecriture.laisser_la_place(Some(3000));
    noter(&mut app, "petit", "petit");
    app.consigner();
    assert!(e(&app).synchroniser().is_err(), "le geste ne part pas seul");
    e(&app).laisser_la_place(None);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "long", "petit"], "tout y est");
}

/// 🐞 290 — **la Time Machine ouverte pendant que le disque refuse le dit**, et se remplit d'elle-même quand il accepte.
#[test]
fn plein_290_la_time_machine_dit_qu_elle_attend() {
    let (mut app, ..) = nomme("plein-290");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    app.suivre_le_canevas_partage();
    // Le refus du disque a son message à lui ; ici, celui de la Time Machine seul.
    let elle_attend = |app: &GlucoseApp| {
        let dit = app.ui.current_toast.as_ref();
        dit.is_some_and(|t| t.message.contains("La Time Machine attend"))
    };
    assert!(app.lire_l_histoire().is_none());
    assert!(!elle_attend(&app), "fermée, elle ne dit rien");
    app.basculer_la_machine();
    assert!(elle_attend(&app));
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    app.suivre_le_canevas_partage();
    assert!(
        !app.dock_manager.temps.gestes.is_empty(),
        "elle est revenue"
    );
}

/// **🐞 478 : la Time Machine ne garde rien du document d'avant** : ni ses gestes, ni leurs auteurs, ni ses écrits — un document
/// neuf n'en a pas, et une histoire que le disque retient ne se lit pas. « Retirer » y visait le mauvais fichier.
#[test]
fn bug_478_les_ecrits_d_un_document_ne_passent_pas_au_suivant() {
    let avec_un_ecrit = |nom: &str| {
        let (mut app, ..) = nomme(nom);
        let ecriture = app.disque.ecriture.as_mut().expect("il s'écrit");
        let note = (Some(0), "à moi seul");
        ecriture.noter(&Main::Humain, note, 1).expect("écrit");
        app.basculer_la_machine();
        let t = &app.dock_manager.temps;
        assert_eq!((t.ecrits.len(), t.auteurs.is_empty()), (1, false));
        app
    };
    let vide = |app: &GlucoseApp, quoi: &str| {
        let t = &app.dock_manager.temps;
        let reste = (t.gestes.len(), t.auteurs.len(), t.ecrits.len());
        assert_eq!(reste, (0, 0, 0), "{quoi}");
    };
    let mut app = avec_un_ecrit("temps-478-neuf");
    app.adopter_un_document_vierge();
    vide(&app, "un document neuf, la Time Machine restée ouverte");

    let mut app = avec_un_ecrit("temps-478-retenue");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(app.lire_l_histoire().is_none());
    vide(&app, "une histoire que le disque retient");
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
#[path = "chute_286_tests.rs"]
mod chute_286_tests;
#[cfg(unix)]
#[path = "corbeille_455_tests.rs"]
mod corbeille_455_tests;
#[path = "quitter_280_tests.rs"]
mod quitter_280_tests;
#[cfg(test)]
#[path = "quitter_743_tests.rs"]
mod quitter_743_tests;
#[cfg(unix)]
#[path = "remplace_281_tests.rs"]
mod remplace_281_tests;
