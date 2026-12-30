//! **🐞 453 à 455, et 512 — ce que Glucose ne disait pas de ses fichiers** : le document jeté pendant qu'on y écrit, la frappe que le
//! disque ne rend plus, le disque qui ne connaît pas les verrous.

use super::*;
use crate::persist::close::{Apres, Ensuite};
use crate::ui::question::Reponse;
use crate::ui::toast::Bouton;

fn message(app: &GlucoseApp) -> (String, Option<Bouton>) {
    let t = app.ui.current_toast.as_ref();
    t.map(|t| (t.message.clone(), t.bouton)).unwrap_or_default()
}

/// Un geste de plus, écrit, et l'image qui suit.
fn ecrire(app: &mut GlucoseApp, id: &str) {
    noter(app, id, id);
    app.consigner();
    assert!(e(app).synchroniser().is_ok(), "le fichier vit : il s'écrit");
    app.suivre_le_canevas_partage();
}

/// Celle d'une clé, sous Linux : un dossier caché à la racine du disque.
fn corbeille(d: &Path) -> PathBuf {
    let la = d.join(".Trash-1000/files");
    std::fs::create_dir_all(&la).unwrap();
    la.join("plein.glucose")
}

/// **Déplacé pendant qu'on y écrit, il est suivi sans un mot** : le titre change, la suite et la frappe s'écrivent là-bas, rien
/// ne renaît à l'ancienne place, et le lancement suivant le rouvre où il est.
#[cfg(target_os = "linux")]
#[test]
fn bug_455_deplace_il_est_suivi_sans_un_mot() {
    let (mut app, d, chemin) = nomme("deplace-455");
    let ailleurs = d.join("rangé");
    std::fs::create_dir_all(&ailleurs).unwrap();
    let la = ailleurs.join("carnet.glucose");
    std::fs::rename(&chemin, &la).unwrap();
    app.ui.current_toast = None;
    ecrire(&mut app, "apres");
    assert_eq!((app.ui.synchro, message(&app)), (None, <_>::default()));
    assert_eq!(app.document_label(), "carnet");
    assert_eq!(app.project_path.as_ref(), Some(&la));
    // Déplacé encore, puis enregistré avant tout autre geste : un jalon là-bas, jamais une copie ici.
    let encore = ailleurs.join("encore.glucose");
    std::fs::rename(&la, &encore).unwrap();
    app.save_project();
    assert_eq!(app.project_path.as_ref(), Some(&encore));
    assert!(!la.exists() && !chemin.exists(), "rien ne renaît");
    // Et une dernière fois, puis fermé aussitôt : c'est là qu'il se retient.
    std::fs::rename(&encore, &la).unwrap();
    assert!(app.fermer_le_document());
    drop(app);
    let mut app = application(&d);
    app.retrouver_le_travail(None);
    assert_eq!(app.project_path.as_ref(), Some(&la));
    drop(app);
    relu(&d, &la, &["avant", "apres"], "entier");
}

/// **Là où le nouveau chemin ne se lit pas**, on ne devine pas : le même message qu'à la corbeille.
#[test]
fn bug_455_deplace_sans_que_son_chemin_se_lise_il_se_dit() {
    let (mut app, d, chemin) = nomme("muet-455");
    std::fs::rename(&chemin, d.join(crate::plateforme::lieu::MUET)).unwrap();
    ecrire(&mut app, "apres");
    assert_eq!(app.ui.synchro, Some(Synchro::Parti));
    assert_eq!(message(&app).1, Some(Bouton::Remettre));
    assert_eq!(app.project_path.as_ref(), Some(&chemin));
}

/// **Jeté pendant qu'on y écrit** : dit une fois, le témoin reste, et le bouton comme `Ctrl+S` le remettent à sa place, entier.
/// La corbeille se vide ensuite sans rien emporter.
#[test]
fn bug_455_jete_il_se_dit_et_se_remet() {
    for par_le_bouton in [true, false] {
        let (mut app, d, chemin) = nomme(&format!("corbeille-455-{par_le_bouton}"));
        let corbeille = corbeille(&d);
        std::fs::rename(&chemin, &corbeille).unwrap();
        app.suivre_le_canevas_partage();
        app.ui.current_toast = None;
        ecrire(&mut app, "apres");
        assert_eq!(app.ui.synchro, Some(Synchro::Parti));
        let (dit, bouton) = message(&app);
        assert!(dit.contains("« plein » n'est plus à sa place"), "{dit}");
        assert_eq!(bouton, Some(Bouton::Remettre));
        let toast = app.ui.current_toast.take();
        ecrire(&mut app, "encore");
        assert_eq!(message(&app), <_>::default(), "une fois");
        app.ui.current_toast = toast;
        match par_le_bouton {
            true => {
                crate::interactions::ordre::tests::appuyer_sur_revenir(&mut app, (1440.0, 900.0))
            }
            false => app.save_project(),
        }
        app.suivre_le_canevas_partage();
        assert_eq!(app.ui.synchro, None, "revenu à sa place");
        assert!(
            message(&app).0.contains("enregistré"),
            "{:?}",
            message(&app)
        );
        std::fs::remove_file(&corbeille).unwrap();
        ecrire(&mut app, "ensuite");
        assert_eq!(app.ui.synchro, None);
        assert!(app.fermer_le_document());
        let tout = ["avant", "apres", "encore", "ensuite"];
        relu(&d, &chemin, &tout, "entier");
    }
}

/// Remis à sa place à la main, ou enregistré ailleurs : plus rien à remettre, le message part. Un autre fichier né à cette
/// place entre-temps n'est jamais recouvert par le bouton.
#[test]
fn bug_455_le_message_part_avec_sa_raison() {
    let (mut app, d, chemin) = nomme("corbeille-455-revient");
    let corbeille = corbeille(&d);
    std::fs::rename(&chemin, &corbeille).unwrap();
    ecrire(&mut app, "apres");
    assert_eq!(message(&app).1, Some(Bouton::Remettre));
    std::fs::rename(&corbeille, &chemin).unwrap();
    ecrire(&mut app, "encore");
    assert_eq!((app.ui.synchro, message(&app).1), (None, None));
    std::fs::rename(&chemin, &corbeille).unwrap();
    ecrire(&mut app, "parti");
    assert_eq!(message(&app).1, Some(Bouton::Remettre));
    std::fs::write(&chemin, "un autre").unwrap();
    app.executer(crate::commandes::Commande::Enregistrer);
    assert_eq!(std::fs::read(&chemin).unwrap(), b"un autre");
}

/// La croix, ou un autre document : ce qui quitte celui-ci.
fn quitter(app: &mut GlucoseApp, croix: bool, autre: &Path) {
    match croix {
        true => app.fermer_puis(Apres::Quitter),
        false => app.laisser_puis(Ensuite::Ouvrir(autre.to_path_buf())),
    }
}

/// La réponse, et le nom choisi s'il s'en demande un. Rend si l'on est parti.
fn repondre(app: &mut GlucoseApp, reponse: Reponse, autre: &Path) -> bool {
    app.repondre_a_la_question(Some(reponse));
    app.suivre_les_fichiers_choisis();
    app.ui.fermer_la_fenetre || app.project_path.as_deref() == Some(autre)
}

/// Le premier bouton de la question du document parti, si c'est elle qui attend.
fn demande(app: &GlucoseApp) -> Option<String> {
    let (q, _) = app.ui.question.as_ref()?;
    let elle = q.titre.contains("n'est plus à sa place") && q.texte.contains("corbeille");
    elle.then(|| q.choix[0].0.clone())
}

/// **Fermer le redit** (🐞 512), à la croix comme en ouvrant un autre : « Annuler » reste, « Remettre » le remet entier et
/// part, « Quitter quand même » part et le laisse entier où il est — fermé comme un autre, sa dernière vue comprise.
#[test]
fn bug_512_jete_fermer_le_redit() {
    for (croix, garder) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut app, d, chemin) = nomme(&format!("fermer-512-{croix}-{garder}"));
        let autre = d.join("autre.glucose");
        std::fs::copy(&chemin, &autre).unwrap();
        ecrire(&mut app, "apres");
        // Jeté après le dernier geste : c'est en fermant qu'on l'apprend.
        let jete = corbeille(&d);
        std::fs::rename(&chemin, &jete).unwrap();
        quitter(&mut app, croix, &autre);
        assert_eq!(demande(&app).as_deref(), Some("Remettre à sa place"));
        assert!(!repondre(&mut app, Reponse::Annuler, &autre), "on reste");
        assert!(app.ui.question.is_none());
        quitter(&mut app, croix, &autre);
        assert!(demande(&app).is_some(), "à chaque fois");
        let avant = std::fs::metadata(&jete).unwrap().len();
        let reponse = if garder { Reponse::Oui } else { Reponse::Non };
        assert!(repondre(&mut app, reponse, &autre), "parti");
        assert!(app.ui.question.is_none(), "une seule question");
        drop(app);
        assert_eq!(chemin.exists(), garder);
        let la = match garder {
            true => {
                std::fs::remove_file(&jete).unwrap();
                chemin
            }
            false => {
                let apres = std::fs::metadata(&jete).unwrap().len();
                assert!(apres > avant, "sa vue confirme le dernier geste");
                jete
            }
        };
        relu(&d, &la, &["avant", "apres"], "entier");
    }
}

/// **Jeté avec son dossier**, il n'a plus de place : la question propose un autre nom. Renoncer au choix, ou un endroit qui
/// refuse, ne ferme rien.
#[test]
fn bug_512_jete_avec_son_dossier_il_se_garde_ailleurs() {
    for croix in [true, false] {
        let (mut app, d, chemin) = nomme(&format!("dossier-512-{croix}"));
        let autre = d.join("autre.glucose");
        std::fs::copy(&chemin, &autre).unwrap();
        let notes = d.join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        app.save_to(notes.join("plein.glucose"));
        ecrire(&mut app, "apres");
        std::fs::rename(&notes, corbeille(&d).with_file_name("notes")).unwrap();
        let sous = d.join("sous.glucose");
        for choisi in [None, Some(notes.join("la.glucose")), Some(sous.clone())] {
            app.ui.question = None;
            quitter(&mut app, croix, &autre);
            assert_eq!(demande(&app).as_deref(), Some("Enregistrer sous…"));
            let part = choisi.as_ref() == Some(&sous);
            crate::dialogue::epreuve::choisir(choisi.map(|c| vec![c]));
            assert_eq!(repondre(&mut app, Reponse::Oui, &autre), part);
        }
        drop(app);
        relu(&d, &sous, &["avant", "apres"], "entier");
    }
}

/// **La place qui refuse de le reprendre** : la question revient, et la fenêtre reste.
#[cfg(unix)]
#[test]
fn bug_512_sa_place_le_refuse_et_rien_ne_se_ferme() {
    use std::os::unix::fs::PermissionsExt;
    let droits = |d: &Path, m| std::fs::set_permissions(d, PermissionsExt::from_mode(m)).unwrap();
    for croix in [true, false] {
        let (mut app, d, chemin) = nomme(&format!("refus-512-{croix}"));
        let autre = d.join("autre.glucose");
        std::fs::copy(&chemin, &autre).unwrap();
        let notes = d.join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        app.save_to(notes.join("plein.glucose"));
        std::fs::rename(notes.join("plein.glucose"), corbeille(&d)).unwrap();
        droits(&notes, 0o500);
        quitter(&mut app, croix, &autre);
        let parti = repondre(&mut app, Reponse::Oui, &autre);
        droits(&notes, 0o700);
        assert!(!parti, "rien ne l'a remis");
        assert_eq!(demande(&app).as_deref(), Some("Remettre à sa place"));
        assert!(repondre(&mut app, Reponse::Oui, &autre), "elle l'accepte");
        drop(app);
        relu(&d, &notes.join("plein.glucose"), &["avant"], "entier");
    }
}

/// **Une frappe que le disque ne rend plus** n'est pas une frappe absente (🐞 454) : de côté, et dite, à l'ouverture comme au
/// lancement. Un dossier à son nom : le lire échoue, comme un secteur mort.
#[test]
fn bug_454_une_frappe_que_le_disque_ne_rend_plus_se_garde_et_se_dit() {
    for au_lancement in [true, false] {
        let (app, d, chemin) = nomme(&format!("frappe-454-{au_lancement}"));
        drop(app);
        let brouillons = d.join("brouillons");
        let frappe = crate::persist::scribe::chemin_de_saisie(&brouillons, &chemin);
        std::fs::create_dir_all(frappe.join("mes mots")).unwrap();
        let mut app = application(&d);
        match au_lancement {
            true => app.retrouver_le_travail(None),
            false => app.open_from(chemin.clone()),
        }
        let dit = message(&app).0.to_lowercase();
        assert!(
            dit.contains("un texte que tu tapais ne se relit plus"),
            "{dit}"
        );
        assert!(app.ui.current_toast.as_ref().is_some_and(|t| t.alerte));
        assert!(!frappe.exists());
        let ranges = std::fs::read_dir(brouillons.join("recuperation")).unwrap();
        let range = ranges.flatten().next().expect("de côté").path();
        assert!(range.join("mes mots").exists(), "telle qu'elle était");
        assert!(
            dit.contains(&range.display().to_string().to_lowercase()),
            "{dit}"
        );
        app.open_from(chemin.clone());
        assert!(!message(&app).0.contains("ne se relit plus"), "une fois");
    }
}

/// Ce que le disque avait refusé, et qu'on ne relit pas : le document se montre sans s'écrire, et rien n'est effacé.
#[test]
fn bug_454_des_changements_a_l_abri_qui_ne_se_lisent_pas_retiennent_le_document() {
    let (app, d, chemin) = nomme("abri-454");
    drop(app);
    let frappe = crate::persist::scribe::chemin_de_saisie(&d.join("brouillons"), &chemin);
    let abri = crate::persist::scribe::abri::chemin_des_textes(&frappe);
    std::fs::create_dir_all(&abri).unwrap();
    let app = rouvrir(&d, &chemin);
    assert_eq!(app.disque.intouchable.as_ref(), Some(&chemin));
    assert!(
        message(&app).0.contains("ne se relit pas"),
        "{:?}",
        message(&app)
    );
    assert!(abri.exists());
}

/// **Un disque sans verrou le dit** (🐞 453), à l'ouverture et au premier enregistrement ; un disque ordinaire se tait.
#[test]
fn bug_453_un_disque_sans_verrou_le_dit() {
    let averti = |app: &GlucoseApp| message(app).0.contains("prévenir un autre ordinateur");
    let (app, d, chemin) = nomme("verrou-453-dit");
    assert!(!averti(&app));
    drop(app);
    assert!(!averti(&rouvrir(&d, &chemin)));
    crate::persist::verrou::SOURD.set(true);
    let premiere = rouvrir(&d, &chemin);
    assert!(averti(&premiere), "{:?}", message(&premiere));
    let seconde = rouvrir(&d, &chemin);
    assert!(seconde.disque.ecriture.is_none(), "une seule y écrit");
    let mut neuf = application(&d);
    neuf.save_to(d.join("neuf.glucose"));
    assert!(averti(&neuf), "{:?}", message(&neuf));
    crate::persist::verrou::SOURD.set(false);
}
