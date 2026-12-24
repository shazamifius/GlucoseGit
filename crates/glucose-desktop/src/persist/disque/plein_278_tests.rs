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

/// **Une longue panne n'empile pas les instantanés** : chaque essai comptait les mêmes gestes, et en demandait un de plus.
#[test]
fn plein_278_une_longue_panne_n_empile_rien() {
    let (mut app, d, chemin) = nomme("plein-278-longue");
    e(&app).laisser_la_place(Some(usize::MAX));
    noter(&mut app, "long", &"un long texte ".repeat(400));
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let combien = e(&app).en_attente();
    for _ in 0..30 {
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
    }
    assert_eq!(e(&app).en_attente(), combien);
    e(&app).laisser_la_place(None);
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
    ecriture.partir_de(&lu, &affiche);
    ecriture.laisser_la_place(Some(3000));
    noter(&mut app, "petit", "petit");
    app.consigner();
    assert!(e(&app).synchroniser().is_err(), "le geste ne part pas seul");
    e(&app).laisser_la_place(None);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "long", "petit"], "tout y est");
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

/// 🐞 279 — **le brouillon ne naît pas, le travail reste** : « Enregistrer sous » vers un disque sain l'a tout entier, et le
/// brouillon qui naît enfin aussi. Avant, chaque geste était jeté, et l'on enregistrait un document vide.
#[test]
fn naissance_279_le_brouillon_ne_nait_pas_et_rien_ne_se_perd() {
    for ailleurs in [true, false] {
        let d = dossier(&format!("naissance-279-{ailleurs}"));
        let mut app = application(&d);
        // Un fichier à la place du dossier : aucun brouillon ne naît.
        std::fs::write(d.join("brouillons"), "").unwrap();
        for (id, texte) in [("un", "un"), ("deux", "deux")] {
            noter(&mut app, id, texte);
            app.consigner();
        }
        assert!(app.disque.ecriture.is_none() && app.is_dirty());
        app.suivre_le_canevas_partage();
        assert_eq!(
            app.ui.synchro,
            Some(Synchro::PasEcrit(2, false)),
            "l'écran le dit"
        );
        let chemin = match ailleurs {
            true => {
                app.save_to(d.join("sain.glucose"));
                assert!(!app.is_dirty());
                d.join("sain.glucose")
            }
            false => {
                std::fs::remove_file(d.join("brouillons")).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(1100));
                app.consigner();
                app.disque
                    .ecriture
                    .as_ref()
                    .expect("il naît")
                    .chemin
                    .clone()
            }
        };
        noter(&mut app, "trois", "trois");
        assert!(app.fermer_le_document());
        let relue = relu(&d, &chemin, &["un", "deux", "trois"], "tout y est");
        let histoire = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
        assert_eq!(
            histoire.gestes.len(),
            3,
            "chacun son geste, pour la Time Machine"
        );
        drop(relue);
    }
}

/// Et un autre document ouvert entre-temps ne les reçoit pas.
#[test]
fn naissance_279_ce_qui_attend_ne_passe_pas_dans_un_autre_document() {
    let (app, d, chemin) = nomme("naissance-279-autre");
    drop(app);
    let mut app = application(&d.join("ailleurs"));
    std::fs::create_dir_all(d.join("ailleurs")).unwrap();
    std::fs::write(d.join("ailleurs/brouillons"), "").unwrap();
    noter(&mut app, "perdu", "sans fichier");
    app.consigner();
    app.open_from(chemin.clone());
    app.consigner();
    assert_eq!(textes(&app), ["avant"]);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant"], "le sien, inchangé");
}

/// 🐞 280 — **ouvrir un autre document, ou fermer, ne lâche pas celui que le disque refuse** : la question vient, à chaque
/// fois. Avant, « Ouvrir » l'abandonnait sans un mot, et la croix laissait passer la seconde fois.
#[test]
fn quitter_280_le_disque_refuse_et_la_question_vient() {
    use crate::persist::close::{Apres, Ensuite};
    use crate::ui::question::{Reponse, Suite};
    let (mut app, d, chemin) = nomme("quitter-280");
    let autre = d.join("autre.glucose");
    std::fs::copy(&chemin, &autre).unwrap();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    let demande = |app: &GlucoseApp| {
        let (q, _) = app.ui.question.as_ref()?;
        q.titre
            .contains("Le disque refuse")
            .then(|| q.texte.clone())
    };
    for _ in 0..2 {
        app.ui.question = None;
        app.fermer_puis(Apres::Quitter);
        assert!(
            demande(&app).is_some_and(|t| t.contains("à l'abri")),
            "la croix"
        );
        assert!(!app.ui.fermer_la_fenetre);
    }
    app.ui.question = None;
    app.laisser_puis(Ensuite::Ouvrir(autre.clone()));
    assert!(demande(&app).is_some(), "ouvrir un autre");
    // « Réessayer », le disque toujours plein : on reste ici.
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    // La place revenue, « Réessayer » passe à la suite, et rien ne manque.
    app.ui.question = None;
    app.laisser_puis(Ensuite::Ouvrir(autre.clone()));
    assert!(matches!(app.ui.question, Some((_, Suite::Laisser(_)))));
    e(&app).laisser_la_place(None);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(app.project_path.as_deref(), Some(autre.as_path()));
    relu(&d, &chemin, &["avant", "refuse"], "tout y est");
}

/// « Quitter quand même » quitte ; rouvert, ce que le disque avait refusé revient.
#[test]
fn quitter_280_quitter_quand_meme_le_rend_a_la_reouverture() {
    use crate::persist::close::Ensuite;
    use crate::ui::question::Reponse;
    let (mut app, d, chemin) = nomme("quitter-280-quand-meme");
    let autre = d.join("autre.glucose");
    std::fs::copy(&chemin, &autre).unwrap();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.laisser_puis(Ensuite::Ouvrir(autre.clone()));
    app.repondre_a_la_question(Some(Reponse::Non));
    assert_eq!(app.project_path.as_deref(), Some(autre.as_path()));
    app.open_from(chemin.clone());
    assert_eq!(textes(&app), ["avant", "refuse"]);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "refuse"], "et dans le fichier");
}

/// Rouvert pendant que son disque refuse, puis accepte : il s'écrit, et rien ne manque. Avant, il se croyait ouvert ailleurs.
#[test]
fn quitter_280_le_meme_document_rouvert_s_ecrit() {
    let (mut app, d, chemin) = nomme("quitter-280-meme");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    app.open_from(chemin.clone());
    assert_eq!(textes(&app), ["avant", "refuse"]);
    noter(&mut app, "ensuite", "ensuite");
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "refuse", "ensuite"], "tout y est");
}

/// 🐞 281 — **remplacé par un autre programme, on garde les deux versions** : la leur garde le nom, la nôtre continue à côté.
/// Avant, tout ce qu'on y écrivait ensuite partait dans un fichier sans nom.
#[cfg(unix)]
#[test]
fn remplace_281_les_deux_versions_restent() {
    let (mut app, d, chemin) = nomme("remplace-281");
    let (mut autre, _, leur) = nomme("remplace-281-leur");
    noter(&mut autre, "leur", "venu d'ailleurs");
    assert!(autre.fermer_le_document());
    noter(&mut app, "juste-avant", "juste avant");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    std::fs::rename(&leur, &chemin).unwrap();
    noter(&mut app, "apres", "après");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    app.suivre_le_remplacement();
    let notre = d.join("plein (version de cet appareil).glucose");
    assert_eq!(app.project_path.as_deref(), Some(notre.as_path()));
    let dit = app
        .ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default();
    assert!(
        dit.contains("remplacé") && dit.contains("version de cet appareil"),
        "{dit}"
    );
    noter(&mut app, "encore", "encore");
    assert!(app.fermer_le_document());
    relu(
        &d,
        &notre,
        &["avant", "juste-avant", "apres", "encore"],
        "la nôtre",
    );
    relu(&d, &chemin, &["avant", "leur"], "la leur, intacte");
}

/// Effacé sous nos pieds, il retrouve son nom ; déplacé, il vit où il est, et rien ne se double.
#[cfg(unix)]
#[test]
fn remplace_281_efface_il_revient_deplace_il_continue() {
    for deplace in [false, true] {
        let (mut app, d, chemin) = nomme(&format!("remplace-281-{deplace}"));
        let la_bas = d.join("rangé.glucose");
        match deplace {
            true => std::fs::rename(&chemin, &la_bas).unwrap(),
            false => std::fs::remove_file(&chemin).unwrap(),
        }
        noter(&mut app, "apres", "après");
        app.consigner();
        assert!(e(&app).synchroniser().is_ok());
        app.suivre_le_remplacement();
        assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
        assert!(app.fermer_le_document());
        assert_eq!(chemin.exists(), !deplace);
        relu(
            &d,
            if deplace { &la_bas } else { &chemin },
            &["avant", "apres"],
            "entier",
        );
    }
}

/// Enregistrer sous, alléger : c'est Glucose qui remplace, personne d'autre.
#[test]
fn remplace_281_ce_que_glucose_remplace_lui_meme_ne_se_double_pas() {
    let (mut app, d, chemin) = nomme("remplace-281-soi");
    let sous = d.join("sous.glucose");
    std::fs::write(&sous, "pris").unwrap();
    app.save_to(sous.clone());
    let fait = app
        .disque
        .ecriture
        .as_mut()
        .unwrap()
        .alleger()
        .recv()
        .unwrap();
    assert!(fait.is_ok(), "{:?}", fait.err());
    noter(&mut app, "apres", "après");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    assert_eq!(e(&app).prendre_le_remplacement(), None);
    assert!(app.fermer_le_document());
    let ici = std::fs::read_dir(&d).unwrap().flatten();
    let documents = ici.filter(|f| f.path().extension().is_some_and(|e| e == "glucose"));
    assert_eq!(documents.count(), 2, "{} et lui", chemin.display());
}

/// **La même version, posée de nouveau** (une clé rebranchée, une copie identique) : on continue dedans, rien ne se double.
#[cfg(unix)]
#[test]
fn remplace_281_la_meme_version_se_continue() {
    let (mut app, d, chemin) = nomme("remplace-281-meme");
    let copie = d.join("copie.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    std::fs::rename(&copie, &chemin).unwrap();
    // Un tour sans rien écrire : c'est là qu'il se reconnaît.
    assert!(e(&app).synchroniser().is_ok());
    noter(&mut app, "apres", "après");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    assert_eq!(e(&app).prendre_le_remplacement(), None);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "apres"], "dedans");
}

/// Effacé exprès, puis fermé sans y toucher : il ne revient pas.
#[cfg(unix)]
#[test]
fn remplace_281_efface_expres_il_reste_efface() {
    let (mut app, _, chemin) = nomme("remplace-281-expres");
    std::fs::remove_file(&chemin).unwrap();
    assert!(app.fermer_le_document());
    assert!(!chemin.exists());
}

#[path = "abri_278_tests.rs"]
mod abri_278_tests;
