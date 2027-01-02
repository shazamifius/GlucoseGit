//! **🐞 281, le petit remède** — un autre programme remplace ou efface le fichier du document ouvert : on le voit, on le dit,
//! rien ne se dit plus « enregistré », et « Enregistrer sous » emporte notre version, jamais la leur (fiche 540).

use super::*;
use crate::persist::close::{Apres, Ensuite};
use crate::ui::question::Reponse;

/// **Une autre version, sans rien de commun**, prend la place de ce document.
fn un_autre_prend_sa_place(d: &Path, chemin: &Path) {
    let la = d.join("eux");
    std::fs::create_dir_all(&la).unwrap();
    let leur = la.join("autre.glucose");
    let mut autre = application(&la);
    noter(&mut autre, "leur", "venu d'ailleurs");
    autre.save_to(leur.clone());
    assert!(autre.fermer_le_document());
    std::fs::rename(&leur, chemin).unwrap();
}

/// **Le même document, continué sur un autre appareil**, se pose à sa place.
fn il_continue_ailleurs(d: &Path, chemin: &Path) {
    let la = d.join("la-bas");
    std::fs::create_dir_all(&la).unwrap();
    let copie = la.join("plein.glucose");
    std::fs::copy(chemin, &copie).unwrap();
    let mut autre = rouvrir(&la, &copie);
    noter(&mut autre, "leur", "écrit là-bas");
    assert!(autre.fermer_le_document());
    std::fs::rename(&copie, chemin).unwrap();
}

/// Remplacé, ou effacé : le témoin et `Ctrl+S` le disent, la croix demande, « Enregistrer sous » emporte la nôtre.
#[test]
fn remplace_281_il_ne_se_dit_plus_enregistre() {
    for efface in [false, true] {
        let (mut app, d, chemin) = nomme(&format!("petit-281-{efface}"));
        noter(&mut app, "avant-lui", "avant lui");
        app.consigner();
        assert!(e(&app).synchroniser().is_ok());
        match efface {
            true => std::fs::remove_file(&chemin).unwrap(),
            false => un_autre_prend_sa_place(&d, &chemin),
        }
        noter(&mut app, "apres", "après");
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
        let histoire = app.disque.ecriture.as_mut().unwrap().histoire();
        assert!(histoire.is_none(), "relue par son nom, celle d'un autre");
        app.suivre_le_canevas_partage();
        assert_eq!(app.ui.synchro, Some(Synchro::Remplace));
        app.ui.current_toast = None;
        app.save_to(chemin.clone());
        let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
        let dit = dit.unwrap_or_default();
        // Effacé, il reprend son nom ; remplacé, la leur ne se recouvre pas.
        assert_eq!(dit.contains("remplacé ou effacé"), !efface, "{dit}");
        assert!(chemin.exists());
        app.suivre_le_canevas_partage();
        if efface {
            assert_eq!(app.ui.synchro, None, "de nouveau enregistré");
            assert!(app.fermer_le_document());
            relu(&d, &chemin, &["avant", "avant-lui", "apres"], "entière");
            continue;
        }
        app.fermer_puis(Apres::Quitter);
        let (question, _) = app.ui.question.take().expect("la question vient");
        assert!(question.texte.contains("a remplacé"));
        let sous = d.join("sous.glucose");
        app.save_to(sous.clone());
        app.suivre_le_canevas_partage();
        assert_eq!(app.ui.synchro, None, "de nouveau enregistré");
        noter(&mut app, "ensuite", "ensuite");
        assert!(app.fermer_le_document());
        let nous = ["avant", "avant-lui", "apres", "ensuite"];
        relu(&d, &sous, &nous, "la nôtre");
        relu(&d, &chemin, &["leur"], "la leur, intacte");
    }
}

/// **La question et ses réponses**, à la croix comme en ouvrant un autre document : « Enregistrer sous » emporte notre version
/// et part, ou reste si l'on renonce au choix ; « Annuler » ne touche à rien ; « Quitter sans garder » part. La leur reste.
#[test]
fn remplace_281_la_question_et_ses_reponses() {
    let oui = [Some(true), Some(false)];
    let tout = [Reponse::Annuler, Reponse::Non].map(|r| (r, None));
    let tout = oui
        .map(|choisi| (Reponse::Oui, choisi))
        .into_iter()
        .chain(tout);
    for (cas, (reponse, choisi)) in tout.enumerate() {
        for croix in [true, false] {
            let (mut app, d, chemin) = nomme(&format!("petit-281-{cas}-{croix}"));
            un_autre_prend_sa_place(&d, &chemin);
            noter(&mut app, "apres", "après");
            match croix {
                true => app.fermer_puis(Apres::Quitter),
                false => app.laisser_puis(Ensuite::Vierge),
            }
            assert!(app.ui.question.is_some() && !app.ui.fermer_la_fenetre);
            let sous = d.join("sous.glucose");
            if let Some(choisi) = choisi {
                crate::dialogue::epreuve::choisir(choisi.then(|| vec![sous.clone()]));
            }
            app.repondre_a_la_question(Some(reponse));
            app.suivre_les_fichiers_choisis();
            let parti = match croix {
                true => app.ui.fermer_la_fenetre,
                false => textes(&app).is_empty(),
            };
            let part = reponse == Reponse::Non || choisi == Some(true);
            assert_eq!(parti, part, "{reponse:?} {choisi:?}");
            if !parti {
                assert_eq!(textes(&app), ["avant", "apres"], "rien n'a bougé");
            }
            drop(app);
            assert_eq!(sous.exists(), choisi == Some(true));
            if sous.exists() {
                relu(&d, &sous, &["avant", "apres"], "la nôtre");
            }
            relu(&d, &chemin, &["leur"], "la leur, intacte");
        }
    }
}

/// Au téléphone, aucun sélecteur ne s'ouvre : notre version se range parmi les documents, et l'on part.
#[test]
fn remplace_281_au_telephone_elle_se_range() {
    let (mut app, d, chemin) = nomme("petit-281-telephone");
    app.ui.documents_ranges = true;
    app.disque.documents = d.join("documents");
    un_autre_prend_sa_place(&d, &chemin);
    noter(&mut app, "apres", "après");
    app.laisser_puis(Ensuite::Vierge);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(textes(&app).is_empty(), "parti");
    drop(app);
    let mut ranges = std::fs::read_dir(d.join("documents")).unwrap().flatten();
    let range = ranges.next().expect("rangée").path();
    relu(&d, &range, &["avant", "apres"], "la nôtre");
    relu(&d, &chemin, &["leur"], "la leur, intacte");
}

/// `Ctrl+S` sur un fichier effacé, sans geste neuf : il ne ment pas, le fichier est de nouveau là, entier (🐞 455).
#[test]
fn remplace_281_ctrl_s_sur_un_fichier_efface_ne_ment_pas() {
    let (mut app, d, chemin) = nomme("petit-281-ctrl-s");
    assert!(app.fermer_le_document());
    app.open_from(chemin.clone());
    std::fs::remove_file(&chemin).unwrap();
    app.save_to(chemin.clone());
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(dit.unwrap_or_default().contains("enregistré"));
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant"], "entier");
}

/// **Remplacé par un autre programme pendant qu'on le regardait, puis `Ctrl+S`** : rien d'ici ne s'y est écrit, mais ce nom porte le
/// document d'un autre, et « enregistré » serait faux.
#[test]
fn remplace_281_ctrl_s_sur_un_fichier_remplace_ne_ment_pas() {
    let (mut app, d, chemin) = nomme("petit-281-ctrl-s-remplace");
    assert!(app.fermer_le_document());
    app.open_from(chemin.clone());
    un_autre_prend_sa_place(&d, &chemin);
    app.ui.current_toast = None;
    app.save_to(chemin.clone());
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    let dit = dit.unwrap_or_default();
    assert!(dit.contains("remplacé ou effacé"), "{dit}");
    assert!(!app.fermer_le_document() || app.disque.ecriture.is_none());
    drop(app);
    relu(&d, &chemin, &["leur"], "la leur, intacte");
}

/// **Regarder n'alarme personne** : ouvert ici, continué sur un autre appareil, il se ferme sans un mot et sans copie.
#[test]
fn remplace_281_regarder_ne_dit_rien() {
    let (mut app, d, chemin) = nomme("petit-281-regarder");
    assert!(app.fermer_le_document());
    app.open_from(chemin.clone());
    il_continue_ailleurs(&d, &chemin);
    app.garder_la_vue();
    app.fermer_puis(Apres::Quitter);
    assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
    relu(&d, &chemin, &["avant", "leur"], "la leur, intacte");
}

/// Effacé, la question le dit, et ce qui se perd est le document entier ; « Enregistrer sous », au nom qu'elle propose, le garde.
#[test]
fn remplace_281_efface_la_question_le_dit() {
    let (mut app, d, chemin) = nomme("petit-281-efface");
    std::fs::remove_file(&chemin).unwrap();
    noter(&mut app, "apres", "après");
    app.fermer_puis(Apres::Quitter);
    let (question, _) = app.ui.question.as_ref().expect("la question vient");
    assert!(question.texte.contains("a effacé"), "{}", question.texte);
    crate::dialogue::epreuve::choisir(Some(vec![chemin.clone()]));
    app.repondre_a_la_question(Some(Reponse::Oui));
    app.suivre_les_fichiers_choisis();
    assert!(app.ui.fermer_la_fenetre);
    drop(app);
    relu(&d, &chemin, &["avant", "apres"], "entière");
}

/// Réservé à soi, un document le reste enregistré sous un autre nom.
#[test]
fn remplace_281_enregistrer_sous_garde_les_droits() {
    use std::os::unix::fs::PermissionsExt;
    let (mut app, d, chemin) = nomme("petit-281-droits");
    std::fs::set_permissions(&chemin, PermissionsExt::from_mode(0o600)).unwrap();
    let sous = d.join("sous.glucose");
    app.save_to(sous.clone());
    let droits = std::fs::metadata(&sous).unwrap().permissions().mode();
    assert_eq!(droits & 0o777, 0o600);
}

/// Déplacé pendant qu'on y écrit, il vit toujours : on y continue, comme avant.
#[test]
fn remplace_281_deplace_il_continue() {
    let (mut app, d, chemin) = nomme("petit-281-deplace");
    let la_bas = d.join("rangé.glucose");
    std::fs::rename(&chemin, &la_bas).unwrap();
    noter(&mut app, "apres", "après");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.fermer_le_document());
    relu(&d, &la_bas, &["avant", "apres"], "là où il est");
}

/// **O** : enregistrer sous, renommer, alléger lisaient le fichier par son nom : c'était le leur.
#[test]
fn remplace_281_enregistrer_sous_emporte_la_notre() {
    let (mut app, d, chemin) = nomme("remplace-281-sous");
    un_autre_prend_sa_place(&d, &chemin);
    let sous = d.join("sous.glucose");
    app.save_to(sous.clone());
    noter(&mut app, "ensuite", "ensuite");
    assert!(app.fermer_le_document());
    relu(&d, &sous, &["avant", "ensuite"], "la nôtre");
    relu(&d, &chemin, &["leur"], "la leur, intacte");
}

#[test]
fn remplace_281_renommer_n_efface_pas_la_leur() {
    let (mut app, d, chemin) = nomme("remplace-281-renommer");
    un_autre_prend_sa_place(&d, &chemin);
    app.renommer_le_document(&chemin, "neuf");
    assert!(app.fermer_le_document());
    relu(&d, &d.join("neuf.glucose"), &["avant"], "la nôtre");
    relu(&d, &chemin, &["leur"], "la leur, intacte");
}

#[test]
fn remplace_281_alleger_ne_touche_pas_a_la_leur() {
    let (mut app, d, chemin) = nomme("remplace-281-alleger");
    un_autre_prend_sa_place(&d, &chemin);
    let leur = std::fs::read(&chemin).unwrap();
    let fait = app.disque.ecriture.as_mut().unwrap().alleger();
    assert!(fait.recv().unwrap().is_err(), "il renonce");
    assert_eq!(std::fs::read(&chemin).unwrap(), leur);
}

/// Enregistrer sous, alléger : c'est Glucose qui remplace, personne d'autre.
#[test]
fn remplace_281_ce_que_glucose_remplace_lui_meme_ne_l_alarme_pas() {
    let (mut app, d, _) = nomme("remplace-281-soi");
    let sous = d.join("sous.glucose");
    std::fs::write(&sous, "pris").unwrap();
    app.save_to(sous.clone());
    let fait = app.disque.ecriture.as_mut().unwrap().alleger();
    assert!(fait.recv().unwrap().is_ok());
    noter(&mut app, "apres", "après");
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    assert!(!e(&app).son_nom_est_pris());
    assert!(app.fermer_le_document());
}
