//! **🐞 279 et 280 — un brouillon qui ne naît pas, un document qu'on quitte pendant que son disque refuse** : rien ne se
//! perd, rien ne compte double, et la question vient (fiche 540).

use super::*;
use crate::persist::close::Ensuite;
use crate::ui::question::Reponse;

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
                let mut neuf = std::fs::File::open(d.join("sain.glucose")).unwrap();
                let gestes = histoire::ouvrir(&mut neuf).unwrap().gestes.len();
                assert_eq!(gestes, 2, "enregistré : tout y est, sans un geste de plus");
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
    use crate::persist::close::Apres;
    use crate::ui::question::Suite;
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

/// 🐞 298 — **« Réessayer », et le disque refuse encore : la question revient**, à la croix comme en ouvrant un autre.
#[test]
fn quitter_298_un_second_refus_repose_la_question() {
    use crate::persist::close::Apres;
    let (mut app, d, chemin) = nomme("quitter-298");
    let autre = d.join("autre.glucose");
    std::fs::copy(&chemin, &autre).unwrap();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    let titre = |app: &GlucoseApp| app.ui.question.as_ref().map(|(q, _)| q.titre.clone());
    for quitter in [true, false] {
        match quitter {
            true => app.fermer_puis(Apres::Quitter),
            false => app.laisser_puis(Ensuite::Ouvrir(autre.clone())),
        }
        for _ in 0..2 {
            assert_eq!(
                titre(&app).as_deref(),
                Some("Le disque refuse d'enregistrer")
            );
            app.repondre_a_la_question(Some(Reponse::Oui));
        }
        assert!(!app.ui.fermer_la_fenetre);
        app.repondre_a_la_question(Some(Reponse::Annuler));
        assert!(titre(&app).is_none(), "annuler ne la repose pas");
    }
    // La place revenue, la même réponse passe à la suite.
    app.laisser_puis(Ensuite::Ouvrir(autre.clone()));
    e(&app).laisser_la_place(None);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(app.project_path.as_deref(), Some(autre.as_path()));
    relu(&d, &chemin, &["avant", "refuse"], "rien ne manque");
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

/// **« Quitter quand même », puis l'autre document ne s'ouvre pas** : celui-ci reste, s'écrit toujours dans son fichier, et le
/// geste suivant n'y est qu'une fois. Avant, son écriture était déjà lâchée : un brouillon naissait de l'état d'après le
/// geste, le portait en double, et `Ctrl+S` le copiait par-dessus toute l'histoire.
#[test]
fn quitter_280_l_ouverture_rate_et_rien_ne_compte_double() {
    for sans_nom in [false, true] {
        let (mut app, d, chemin) = nomme(&format!("quitter-280-rate-{sans_nom}"));
        if sans_nom {
            app.adopter_un_document_vierge();
            noter(&mut app, "avant", "sans nom");
            app.consigner();
            e(&app).synchroniser().unwrap();
        }
        e(&app).laisser_la_place(Some(0));
        noter(&mut app, "refuse", "refusé");
        let illisible = d.join("illisible.glucose");
        std::fs::write(&illisible, "ce n'est pas un document").unwrap();
        app.laisser_puis(Ensuite::Ouvrir(illisible));
        assert!(app.ui.question.is_some(), "la question vient");
        app.repondre_a_la_question(Some(Reponse::Non));
        assert_eq!(textes(&app), ["avant", "refuse"], "il est toujours là");
        noter(&mut app, "ensuite", "ensuite");
        app.consigner();
        e(&app).laisser_la_place(None);
        app.save_to(chemin.clone()); // Ctrl+S
        assert!(!app.is_dirty());
        assert!(app.fermer_le_document());
        relu(
            &d,
            &chemin,
            &["avant", "refuse", "ensuite"],
            "une fois chacun",
        );
        let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
        assert_eq!(o.gestes.len(), 3, "et toute l'histoire");
        // La réponse ne valait que pour cette fois : quitté plus tard, il se garde.
        assert!(!app.disque.sans_le_garder);
    }
}

/// **Rouvert pendant que son disque refuse, il ne se relit pas** : il reste à l'écran, ce qu'on y change part ailleurs, et
/// rien n'écrit par-dessus son fichier. Windows tient lui-même le fichier ouvert sans partage : personne d'autre ne l'abîme,
/// et l'épreuve, qui joue cet autre acteur, ne peut pas s'y jouer (code 32).
#[cfg(not(windows))]
#[test]
fn quitter_280_rouvert_illisible_il_ne_recouvre_rien() {
    for croix in [false, true] {
        rouvert_illisible(croix);
    }
}

#[cfg(not(windows))]
fn rouvert_illisible(croix: bool) {
    let (mut app, d, chemin) = nomme(&format!("quitter-280-illisible-{croix}"));
    let (photo, _) = photo(&d, "photo.png", 8);
    let octets = std::fs::read(&photo).unwrap();
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    std::fs::remove_file(&photo).unwrap();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let sain = std::fs::read(&chemin).unwrap();
    std::fs::write(&chemin, "illisible, un instant").unwrap();
    app.open_from(chemin.clone());
    std::fs::write(&chemin, &sain).unwrap();
    // Ce qui attendait n'est pas dans le fichier : il ne se dit pas enregistré.
    assert!(app.is_dirty());
    app.suivre_le_canevas_partage();
    let dit = app.ui.synchro;
    assert_eq!(dit, Some(Synchro::PasEcrit(1, false)), "l'écran le dit");
    let seul = app.disque.sans_fichier.attente();
    assert!(seul.is_some(), "un brouillon naîtra sans attendre un geste");
    if croix {
        // Rangée à côté, notre version dit son nom (fiche 743) ; l'autre ne bouge pas.
        app.fermer_puis(crate::persist::close::Apres::Quitter);
        assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
        let la = app.project_path.take().expect("rangée");
        drop(app);
        assert!(la.ends_with("plein (ma version).glucose"), "{la:?}");
        drop(relu(&d, &la, &["avant", "refuse"], "la nôtre"));
        return assert_eq!(std::fs::read(&chemin).unwrap(), sain);
    }
    noter(&mut app, "ensuite", "ensuite");
    app.consigner();
    app.save_to(chemin.clone());
    #[cfg(unix)]
    {
        // Le même, par un autre chemin.
        let autre = d.join("autre-chemin");
        std::os::unix::fs::symlink(&d, &autre).unwrap();
        app.save_to(autre.join(chemin.file_name().unwrap()));
    }
    assert_eq!(
        std::fs::read(&chemin).unwrap(),
        sain,
        "rien ne l'a recouvert"
    );
    let ailleurs = d.join("ailleurs.glucose");
    app.save_to(ailleurs.clone());
    assert!(app.fermer_le_document());
    let nous = ["avant", "refuse", "ensuite"];
    let copie = relu(&d, &ailleurs, &nous, "une fois chacun");
    let cle = (copie.store.project.toutes_les_images()).find_map(|i| i.src.clone());
    let la = copie.disque.objets.lire(&cle.expect("une photo"));
    assert_eq!(la, Some(octets), "et sa photo, dans le neuf");
    drop(copie);
    let relue = rouvrir(&d, &chemin);
    assert_eq!(textes(&relue), ["avant", "refuse"], "l'abri lui revient");
}

/// 🐞 279 — **la place revient, personne ne touche à rien, le brouillon naît** ; Glucose tué net ensuite, il se rouvre. Avant,
/// rien ne réveillait la boucle : le travail attendait en mémoire le prochain geste.
#[test]
fn naissance_279_la_place_revenue_il_nait_au_repos() {
    let d = dossier("naissance-279-repos");
    let mut app = application(&d);
    std::fs::write(d.join("brouillons"), "").unwrap();
    noter(&mut app, "un", "un");
    app.consigner();
    assert!(app.disque.ecriture.is_none());
    let attente = app.prochain_reveil().expect("la boucle reviendra");
    assert!(attente <= 1001, "{attente} ms");
    std::fs::remove_file(d.join("brouillons")).unwrap();
    // Un tour de boucle à l'heure dite, sans image ni geste.
    std::thread::sleep(std::time::Duration::from_millis(attente));
    app.suivre_le_fichier();
    e(&app).synchroniser().unwrap();
    assert_eq!(
        app.disque.sans_fichier.attente(),
        None,
        "plus rien à réveiller"
    );
    // Tué net : une copie du dossier de Glucose, tel qu'il est.
    let la = d.join("tue");
    copier_le_dossier_de_glucose(&d, &la);
    let mut relance = application(&la);
    relance.retrouver_le_travail(None);
    assert_eq!(textes(&relance), ["un"]);
}

/// **Des gestes attendent un fichier, et l'on tape** : le brouillon qui naît les reçoit d'abord, la frappe derrière eux ; tué
/// net, il la rend. Avant, elle entrait la première, et se croyait périmée. Et le refus se dit une fois, pas à chaque image.
#[test]
fn naissance_279_la_frappe_suit_ses_gestes() {
    let d = dossier("naissance-279-frappe");
    let mut app = application(&d);
    std::fs::write(d.join("brouillons"), "").unwrap();
    noter(&mut app, "carte", "carte");
    app.start_text_edit("carte".into(), "carte".into());
    let taper = crate::interactions::text_edit::keys::Command::Insert(" et ma frappe".into());
    app.apply_text_command(taper, false);
    app.consigner();
    app.ui.current_toast = None;
    app.consigner();
    assert!(app.ui.current_toast.is_none(), "déjà dit");
    std::fs::remove_file(d.join("brouillons")).unwrap();
    app.consigner(); // Avant l'heure : rien ne naît, la frappe ne passe pas devant.
    assert!(app.disque.ecriture.is_none());
    std::thread::sleep(std::time::Duration::from_millis(1010));
    app.consigner();
    e(&app).synchroniser().unwrap();
    let la = d.join("tue");
    copier_le_dossier_de_glucose(&d, &la);
    let mut relance = application(&la);
    // Le fichier de la frappe se nomme d'après le brouillon, qui a changé de dossier : il se rend par son contenu.
    let brouillon = e(&app).chemin.file_name().unwrap().to_owned();
    let nom = |d: &Path| {
        crate::persist::scribe::chemin_de_saisie(
            &d.join("brouillons"),
            &d.join("brouillons").join(&brouillon),
        )
    };
    std::fs::rename(
        la.join("brouillons").join(nom(&d).file_name().unwrap()),
        nom(&la),
    )
    .unwrap();
    relance.retrouver_le_travail(None);
    let session = relance.editing_session.as_ref().expect("elle revient");
    assert_eq!(session.buffer, "carte et ma frappe");
}

/// Glucose tué net : une copie de son dossier, tel qu'il est.
fn copier_le_dossier_de_glucose(d: &Path, la: &Path) {
    std::fs::create_dir_all(la.join("brouillons")).unwrap();
    for f in std::fs::read_dir(d.join("brouillons")).unwrap().flatten() {
        std::fs::copy(f.path(), la.join("brouillons").join(f.file_name())).unwrap();
    }
}

/// **Un canevas partagé où l'on n'a rien écrit, et le disque refuse ce qui arrive des autres** : la croix demande ; « Quitter
/// quand même » ferme et garde son fichier, qui seul sait revenir dans la salle. Avant, elle ne fermait plus.
#[test]
fn quitter_280_un_canevas_partage_sans_nom_se_ferme() {
    use crate::persist::close::Apres;
    let d = dossier("quitter-280-salle");
    let mut app = application(&d);
    app.s_assurer_d_un_fichier().unwrap();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "venu", "venu d'un autre");
    app.consigner();
    app.saved_version = app.store.version;
    let brouillon = e(&app).chemin.clone();
    app.fermer_puis(Apres::Quitter);
    assert!(app.ui.question.is_some(), "la question vient");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(app.ui.question.is_some(), "réessayé, refusé encore");
    app.repondre_a_la_question(Some(Reponse::Non));
    assert!(app.ui.fermer_la_fenetre && brouillon.exists());
}

/// **Un changement ne s'écrit pas, quoi qu'on fasse** (🐞 286) : la question ne parle pas du disque, et ne promet de réessayer
/// que ce qui est à l'abri.
#[test]
fn quitter_286_la_question_dit_ce_qui_se_perdrait() {
    use crate::persist::close::Apres;
    use crate::persist::scribe::chute::Lieu;
    for a_l_abri in [false, true] {
        let (mut app, _d, _) = nomme(&format!("quitter-286-{a_l_abri}"));
        e(&app).faire_tomber(Lieu::Avant, usize::MAX);
        if !a_l_abri {
            e(&app).faire_tomber(Lieu::Abri, usize::MAX);
        }
        noter(&mut app, "tombe", "ne s'écrit pas");
        app.fermer_puis(Apres::Quitter);
        let (question, _) = app.ui.question.take().expect("la question vient");
        let dit = &question.texte;
        assert!(dit.contains("n'arrive pas à écrire"), "{dit}");
        assert_eq!(dit.contains("sera perdu"), !a_l_abri, "{dit}");
        assert_eq!(dit.contains("réessaiera"), a_l_abri, "{dit}");
        assert!(!app.ui.fermer_la_fenetre);
    }
}

/// Un disque plein qui n'a refusé que l'endroit où l'on regardait ne retient pas la fermeture.
#[test]
fn quitter_280_une_vue_refusee_ne_retient_pas() {
    let (mut app, d, chemin) = nomme("quitter-280-vue");
    e(&app).laisser_la_place(Some(0));
    assert!(app.fermer_le_document());
    let abris = std::fs::read_dir(d.join("brouillons")).unwrap().flatten();
    let abris = abris.filter(|f| f.path().extension().is_some_and(|e| e == "attente"));
    assert_eq!(
        abris.count(),
        0,
        "et ne passe pas pour du travail qui attend"
    );
    relu(&d, &chemin, &["avant"], "rien ne manque");
}

/// **Un brouillon libéré ne s'ouvre pas par-dessus un travail qu'aucun fichier n'a pris**, ni la base d'une salle.
#[cfg(unix)]
#[test]
fn naissance_279_rien_ne_s_ouvre_par_dessus() {
    let d = dossier("naissance-279-libere");
    let mut autre = application(&d);
    noter(&mut autre, "ancien", "ancien");
    autre.consigner();
    e(&autre).synchroniser().unwrap();
    let mut app = application(&d);
    app.retrouver_le_travail(None);
    assert!(textes(&app).is_empty(), "un autre le tient");
    app.disque.brouillons = d.join("refuse/brouillons");
    std::fs::write(d.join("refuse"), "").unwrap();
    noter(&mut app, "note", "note");
    app.consigner();
    assert!(app.disque.ecriture.is_none());
    drop(autre);
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.suivre_les_brouillons_liberes();
    assert_eq!(textes(&app), ["note"]);
}
