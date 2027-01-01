//! **🐞 278 — ce qui attend un disque qui refuse survit à Glucose tué**, quand un autre disque accepte ; ou bien l'écran
//! dit que c'est en mémoire.

use super::*;
use crate::persist::scribe::abri::{chemin_des_textes, images_a_l_abri};
use crate::persist::scribe::chemin_de_saisie;

/// Le fichier de sa frappe, d'où l'abri tire ses noms.
fn frappe(d: &Path, chemin: &Path) -> PathBuf {
    chemin_de_saisie(&d.join("brouillons"), chemin)
}

fn chemin_de_l_abri(brouillons: &Path, chemin: &Path) -> PathBuf {
    chemin_des_textes(&chemin_de_saisie(brouillons, chemin))
}

/// Les octets de la première image du document, tels que l'écran les lirait.
fn ses_octets(app: &GlucoseApp) -> Option<Vec<u8>> {
    let mut images = app.store.project.toutes_les_images();
    let cle = images.find_map(|i| i.src.clone()).expect("une photo");
    app.disque.objets.lire(&cle)
}

/// Une copie du disque tel qu'il est, Glucose tué net : le document, et le dossier de Glucose.
fn tuer(d: &Path, chemin: &Path) -> (PathBuf, PathBuf) {
    let la = d.join("tue");
    let _ = std::fs::remove_dir_all(&la);
    std::fs::create_dir_all(la.join("brouillons")).unwrap();
    let copie = la.join(chemin.file_name().unwrap());
    std::fs::copy(chemin, &copie).unwrap();
    // Chacun retrouve son abri par son chemin : celui de la copie est le sien.
    let nom = |f: PathBuf| f.file_stem().unwrap().to_string_lossy().into_owned();
    let (ici, la_bas) = (nom(frappe(d, chemin)), nom(frappe(&la, &copie)));
    for f in std::fs::read_dir(d.join("brouillons")).unwrap().flatten() {
        let nom = f.file_name().to_string_lossy().into_owned();
        if nom.starts_with(&ici) {
            let neuf = nom.replacen(&ici, &la_bas, 1);
            std::fs::copy(f.path(), la.join("brouillons").join(neuf)).unwrap();
        }
    }
    (la, copie)
}

#[test]
fn abri_278_tue_pendant_l_attente_tout_revient() {
    let (mut app, d, chemin) = nomme("abri-278");
    let (photo, poids) = photo(&d, "photo.png", 8);
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    noter(&mut app, "suivant", "derrière");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(e(&app).a_l_abri(), "un autre disque l'a");
    // Un de plus, plus tard : l'abri s'allonge.
    noter(&mut app, "encore", "encore un");
    app.start_text_edit("encore".into(), "encore un".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" que je tape".into()),
        false,
    );
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let (la, copie) = tuer(&d, &chemin);
    std::fs::remove_file(&photo).unwrap();
    let relue = relu_apres_l_abri(&la, &copie, &["avant", "refuse", "suivant", "encore"]);
    let tape = relue.editing_session.as_ref().map(|s| s.buffer.clone());
    assert!(
        tape.is_some_and(|t| t.contains("que je tape")),
        "la frappe aussi"
    );
    let octets = ses_octets(&relue).map(|o| o.len());
    assert_eq!(octets, Some(poids), "la photo, aussitôt");
    let dit = relue
        .ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default();
    assert!(dit.contains("refusés sont revenus"), "{dit}");
    assert!(e(&relue).synchroniser().is_ok());
    assert!(
        images_a_l_abri(&frappe(&la, &copie)).is_empty(),
        "dans le document"
    );
    // La place revenue avant : rien ne reste à l'abri.
    e(&app).laisser_la_place(None);
    assert!(e(&app).synchroniser().is_ok());
    assert!(!chemin_de_l_abri(&d.join("brouillons"), &chemin).exists());
    assert!(images_a_l_abri(&frappe(&d, &chemin)).is_empty());
}

/// Rouvert : l'abri des textes est vide, chaque photo se lit aussitôt, et le fichier est entier une fois tout écrit. Lu plus
/// tôt, il peut s'arrêter au milieu d'une photo que le scribe y remet.
fn relu_apres_l_abri(d: &Path, chemin: &Path, attendus: &[&str]) -> GlucoseApp {
    let app = rouvrir(d, chemin);
    assert_eq!(textes(&app), attendus);
    assert!(!chemin_de_l_abri(&d.join("brouillons"), chemin).exists());
    for photo in app.store.project.toutes_les_images() {
        let cle = photo.src.as_ref().expect("une photo");
        assert!(app.disque.objets.lire(cle).is_some(), "{cle}, aussitôt");
    }
    assert!(e(&app).synchroniser().is_ok());
    let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    assert_eq!((o.fin_ignoree, o.geste_en_echec), (0, None));
    app
}

/// Tué juste après que le disque a repris une partie de la file, avant que l'abri n'ait suivi : seul le reste revient.
#[test]
fn abri_278_une_partie_deja_reprise_n_est_pas_rendue_deux_fois() {
    let (mut app, d, chemin) = nomme("abri-278-partie");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "un", "un");
    noter(&mut app, "deux", "deux");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let gardee = chemin_de_l_abri(&d.join("brouillons"), &chemin);
    let vieil_abri = std::fs::read(&gardee).unwrap();
    // De la place pour le premier seulement.
    let un = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap())
        .unwrap()
        .gestes[0]
        .tranche;
    e(&app).laisser_la_place(Some(un.longueur as usize + 2 * histoire::ENTETE));
    assert!(e(&app).synchroniser().is_err());
    assert_eq!(e(&app).en_attente(), 1, "le premier est écrit");
    std::fs::write(&gardee, vieil_abri).unwrap();
    let (la, copie) = tuer(&d, &chemin);
    drop(relu_apres_l_abri(&la, &copie, &["avant", "un", "deux"]));
    let o = histoire::ouvrir(&mut std::fs::File::open(&copie).unwrap()).unwrap();
    assert_eq!(o.gestes.len(), 3, "chacun une fois");
}

/// Le document a continué sans lui — une autre copie remise à sa place : l'abri se range, il ne s'impose pas.
#[test]
fn abri_278_un_document_qui_a_continue_autrement_ne_le_recoit_pas() {
    let (mut app, d, chemin) = nomme("abri-278-autre");
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let (la, copie) = tuer(&d, &chemin);
    let abri = chemin_de_l_abri(&la.join("brouillons"), &copie);
    let octets = std::fs::read(&abri).unwrap();
    std::fs::remove_file(&abri).unwrap();
    let mut autre = rouvrir(&la, &copie);
    noter(&mut autre, "autrement", "autrement");
    assert!(autre.fermer_le_document());
    drop(autre);
    std::fs::write(&abri, octets).unwrap();
    let relue = relu_apres_l_abri(&la, &copie, &["avant", "autrement"]);
    let ranges = std::fs::read_dir(la.join("brouillons/recuperation"))
        .unwrap()
        .count();
    assert_eq!(ranges, 1, "gardé de côté");
    let toast = relue.ui.current_toast.as_ref();
    let dit = toast.map(|t| t.message.clone()).unwrap_or_default();
    assert!(dit.contains("a continué sans eux"), "{dit}");
}

/// **Aucun disque n'accepte** : l'écran dit que c'est en mémoire ; à l'abri, il le dit aussi.
#[test]
fn abri_278_l_ecran_dit_ou_attend_ce_qui_attend() {
    for ailleurs in [true, false] {
        let (mut app, d, _) = nomme(&format!("abri-278-ecran-{ailleurs}"));
        if !ailleurs {
            // Un fichier à la place du dossier : rien ne s'y écrit.
            let _ = std::fs::remove_dir_all(d.join("brouillons"));
            std::fs::write(d.join("brouillons"), "").unwrap();
        }
        e(&app).laisser_la_place(Some(0));
        noter(&mut app, "refuse", "refusé");
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
        app.suivre_le_canevas_partage();
        let temoin = app.ui.synchro.expect("le témoin");
        assert_eq!(temoin, Synchro::PasEcrit(1, ailleurs));
        let phrase = crate::ui::bande::phrase_du_temoin(temoin, "par le menu");
        assert_eq!(phrase.contains("à l'abri"), ailleurs, "{phrase}");
        assert!(
            phrase.contains("(par le menu)"),
            "sous un doigt, aucun accord"
        );
        assert_eq!(phrase.contains("Ne ferme pas"), !ailleurs, "{phrase}");
    }
}

/// **Rouvert, le disque refuse encore** : le document se montre sans s'écrire, et le dit ; ce qui attend reste à l'abri, et
/// revient quand il accepte. Continué sans lui, il n'aurait plus jamais pu le suivre.
#[cfg(unix)]
#[test]
fn abri_278_le_disque_refuse_encore_a_la_reouverture() {
    use std::os::unix::fs::PermissionsExt;
    let (mut app, d, chemin) = nomme("abri-278-encore");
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
    let (la, copie) = tuer(&d, &chemin);
    let droits = |m| std::fs::set_permissions(&copie, PermissionsExt::from_mode(m)).unwrap();
    droits(0o444);
    let relue = rouvrir(&la, &copie);
    assert_eq!(textes(&relue), ["avant"]);
    let toast = relue.ui.current_toast.as_ref();
    let dit = toast.map(|t| t.message.clone()).unwrap_or_default();
    assert!(dit.contains("à l'abri"), "{dit}");
    // Enregistré ailleurs, il emporte la photo que l'ancien fichier porte.
    let mut relue = relue;
    let ailleurs = la.join("ailleurs.glucose");
    relue.save_to(ailleurs.clone());
    assert!(relue.fermer_le_document());
    let copie_ailleurs = rouvrir(&la, &ailleurs);
    assert_eq!(
        ses_octets(&copie_ailleurs).as_ref(),
        Some(&octets),
        "sa photo"
    );
    drop((relue, copie_ailleurs));
    droits(0o644);
    relu_apres_l_abri(&la, &copie, &["avant", "refuse"]);
}

/// **Le système prend les octets et ne les pousse pas** (un dossier réseau plein) : ce geste attend, et il est à l'abri comme
/// les autres. Avant, l'abri s'effaçait, et l'écran le disait gardé.
#[test]
fn abri_278_une_poussee_ratee_s_abrite_aussi() {
    let (mut app, d, chemin) = nomme("abri-278-poussee");
    let sain = std::fs::read(&chemin).unwrap();
    e(&app).laisser_la_place(Some(usize::MAX));
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert_eq!((e(&app).en_attente(), e(&app).a_l_abri()), (1, true));
    let (la, copie) = tuer(&d, &chemin);
    // Ce que le système avait pris, perdu avec la clé.
    std::fs::write(&copie, sain).unwrap();
    relu_apres_l_abri(&la, &copie, &["avant", "refuse"]);
}

/// **Une photo trop grosse attend, et la frappe garde sa copie de secours** ; la Time Machine se lit ; tuée, la photo revient,
/// et le document s'écrit pendant qu'elle attend encore.
#[test]
fn abri_278_une_photo_qui_attend_ne_retient_qu_elle() {
    let (mut app, d, chemin) = nomme("abri-278-photo");
    let (photo, poids) = photo(&d, "grosse.png", 90);
    e(&app).laisser_la_place(Some(poids - 1));
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.start_text_edit("avant".into(), "écrit avant".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" et dix minutes de plus".into()),
        false,
    );
    app.consigner();
    assert!(e(&app).synchroniser().is_err(), "elle attend");
    assert_eq!((e(&app).en_attente(), e(&app).a_l_abri()), (1, true));
    assert!(frappe(&d, &chemin).exists(), "la frappe est gardée");
    let gestes = app.lire_l_histoire().map(|o| o.gestes.len());
    assert!(gestes.is_some_and(|n| n > 1), "l'histoire se lit sans elle");
    // Un texte de plus s'écrit, puis Glucose est tué ; la photo d'origine s'en va.
    app.commit_editing();
    noter(&mut app, "suivant", "suivant");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let (la, copie) = tuer(&d, &chemin);
    std::fs::remove_file(&photo).unwrap();
    let mut relue = relu_apres_l_abri(&la, &copie, &["avant", "suivant"]);
    assert_eq!(ses_octets(&relue).map(|o| o.len()), Some(poids), "montrée");
    noter(&mut relue, "ensuite", "il s'écrit");
    assert!(relue.fermer_le_document());
    assert!(images_a_l_abri(&frappe(&la, &copie)).is_empty());
    let relue = relu_apres_l_abri(&la, &copie, &["avant", "suivant", "ensuite"]);
    assert_eq!(ses_octets(&relue).map(|o| o.len()), Some(poids));
}

/// **Une photo de l'abri ne se lit pas, un instant, et le disque refuse l'endroit où l'on regardait** : fermé, le document la
/// garde à l'abri. Elle n'est nulle part ailleurs.
#[test]
fn abri_278_une_photo_illisible_un_instant_reste_a_l_abri() {
    let (mut app, d, chemin) = nomme("abri-278-instant");
    let (photo, poids) = photo(&d, "grosse.png", 90);
    e(&app).laisser_la_place(Some(poids - 1));
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    std::fs::remove_file(&photo).unwrap();
    let (la, copie) = tuer(&d, &chemin);
    let abri = std::fs::read_dir(la.join("brouillons")).unwrap().flatten();
    let abri = (abri.map(|f| f.path())).find(|f| f.extension().is_some_and(|e| e == "image"));
    let abri = abri.expect("sa photo");
    let saine = std::fs::read(&abri).unwrap();
    let mut illisible = saine.clone();
    *illisible.last_mut().unwrap() ^= 1;
    std::fs::write(&abri, illisible).unwrap();
    let mut relue = rouvrir(&la, &copie);
    assert!(e(&relue).synchroniser().is_ok(), "la prémisse : lui, il va");
    e(&relue).laisser_la_place(Some(0));
    assert!(relue.fermer_le_document());
    drop(relue);
    assert!(abri.exists(), "gardée");
    std::fs::write(&abri, saine).unwrap();
    let relue = relu_apres_l_abri(&la, &copie, &["avant"]);
    assert_eq!(ses_octets(&relue).map(|o| o.len()), Some(poids));
}

/// **L'abri garde son nom quand le document disparaît sous nos pieds** (une clé retirée) : il se retrouve quand elle revient.
#[cfg(unix)]
#[test]
fn abri_278_la_cle_retiree_ne_change_pas_son_nom() {
    let (app, d, vrai) = nomme("abri-278-lien");
    drop(app);
    let lien = d.join("lien.glucose");
    std::os::unix::fs::symlink(&vrai, &lien).unwrap();
    let mut app = rouvrir(&d, &lien);
    e(&app).laisser_la_place(Some(0));
    let ailleurs = d.join("retire");
    std::fs::rename(&vrai, &ailleurs).unwrap();
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    std::fs::rename(&ailleurs, &vrai).unwrap();
    assert!(chemin_de_l_abri(&d.join("brouillons"), &vrai).exists());
}

/// **Enregistré ailleurs pendant qu'une photo attend**, son abri la suit : son fichier d'origine effacé, elle arrive entière.
#[test]
fn abri_278_la_photo_suit_le_document_qui_change_de_nom() {
    let (mut app, d, chemin) = nomme("abri-278-suit");
    let (photo, poids) = photo(&d, "grosse.png", 90);
    e(&app).laisser_la_place(Some(poids - 1));
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    std::fs::remove_file(&photo).unwrap();
    let ailleurs = d.join("ailleurs.glucose");
    app.save_to(ailleurs.clone());
    assert!(
        images_a_l_abri(&frappe(&d, &chemin)).is_empty(),
        "l'ancien n'a plus rien"
    );
    assert_eq!(images_a_l_abri(&frappe(&d, &ailleurs)).len(), 1);
    e(&app).laisser_la_place(None);
    assert!(app.fermer_le_document());
    assert!(images_a_l_abri(&frappe(&d, &ailleurs)).is_empty());
    let relue = relu_apres_l_abri(&d, &ailleurs, &["avant"]);
    assert_eq!(ses_octets(&relue).map(|o| o.len()), Some(poids));
}

/// **Jeté, un document n'a plus rien à l'abri** : le suivant du même nom recevait ses photos, sans qu'on les voie.
#[test]
fn abri_278_un_document_supprime_ne_legue_pas_ses_photos() {
    for cas in ["supprime", "remplace", "deplace"] {
        let (mut app, d, chemin) = nomme(&format!("abri-278-legue-{cas}"));
        let (photo, _) = photo(&d, "photo.png", 8);
        e(&app).laisser_la_place(Some(0));
        app.importer_des_fichiers(&[photo]);
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
        assert_eq!(images_a_l_abri(&frappe(&d, &chemin)).len(), 1);
        drop(app);
        let mut app = application(&d);
        if cas != "supprime" {
            noter(&mut app, "autre", "un autre document");
            // Il a déjà son fichier : c'est lui qui prend ce nom.
            if cas == "deplace" {
                app.save_to(d.join("autre.glucose"));
            }
            app.save_to(chemin.clone());
        } else {
            // Ce qui attend serait perdu : il ne se jette qu'une fois rouvert, et tout écrit (fiche 732).
            app.jeter_le_document(&chemin);
            assert!(chemin.exists());
            app.open_from(chemin.clone());
            app.consigner();
            assert!(e(&app).synchroniser().is_ok());
            app.jeter_le_document(&chemin);
            assert!(!chemin.exists());
        }
        assert!(images_a_l_abri(&frappe(&d, &chemin)).is_empty(), "{cas}");
        assert!(!chemin_de_l_abri(&d.join("brouillons"), &chemin).exists());
    }
}

/// **Le dossier de Glucose refuse la frappe pendant qu'on enregistre ailleurs** : le document a déménagé, et le dit.
#[test]
fn abri_278_enregistrer_ailleurs_quand_la_frappe_ne_se_garde_pas() {
    let (mut app, d, chemin) = nomme("abri-278-frappe-refusee");
    app.start_text_edit("avant".into(), "écrit avant".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" et la suite".into()),
        false,
    );
    app.consigner();
    assert!(e(&app).synchroniser().is_ok());
    std::fs::rename(d.join("brouillons"), d.join("parti")).unwrap();
    std::fs::write(d.join("brouillons"), "").unwrap();
    let ailleurs = d.join("ailleurs.glucose");
    let fait = e(&app)
        .demenager_plus_tard(ailleurs.clone())
        .recv()
        .unwrap();
    assert!(fait.is_ok(), "{fait:?}");
    assert!(e(&app).synchroniser().is_err(), "la frappe attend");
    assert_eq!((e(&app).en_attente(), e(&app).a_l_abri()), (1, false));
    assert!(chemin.exists() && ailleurs.exists());
}

/// 🐞 289 — **`Ctrl+S` pendant la frappe, le dossier de Glucose plein** : le document est écrit, et il le dit. Quitter, qui
/// perdrait la frappe, pose encore sa question.
#[test]
fn abri_289_enregistrer_ne_depend_pas_de_la_frappe() {
    let (mut app, d, chemin) = nomme("abri-289");
    std::fs::rename(d.join("brouillons"), d.join("parti")).unwrap();
    std::fs::write(d.join("brouillons"), "").unwrap();
    app.start_text_edit("avant".into(), "écrit avant".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" et la suite".into()),
        false,
    );
    noter(&mut app, "autre", "écrit");
    app.consigner();
    assert!(e(&app).synchroniser().is_err(), "la frappe attend");
    app.ui.current_toast = None;
    app.save_project();
    let dit = &app.ui.current_toast.as_ref().expect("dit").message;
    assert!(dit.contains(" enregistré — "), "{dit}");
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert!(o.projet.boards[0]
        .annotations
        .iter()
        .any(|a| a.id() == "autre"));
    // Un geste que son propre disque refuse, lui, reste un échec.
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "refuse", "refusé");
    app.save_project();
    let dit = &app.ui.current_toast.as_ref().expect("dit").message;
    assert!(!dit.contains(" enregistré — "), "{dit}");
}

/// **Au lancement** : le document qui a quelque chose à l'abri se rouvre, et il revient ; introuvable, il se dit.
#[test]
fn abri_278_au_lancement_rien_n_attend_en_silence() {
    for (absent, telephone) in [(false, false), (true, false), (true, true)] {
        let (mut app, d, chemin) = nomme(&format!("abri-278-lancement-{absent}-{telephone}"));
        e(&app).laisser_la_place(Some(0));
        noter(&mut app, "refuse", "refusé");
        app.consigner();
        assert!(e(&app).synchroniser().is_err());
        drop(app);
        let _ = std::fs::remove_file(d.join("brouillons/dernier-document.txt"));
        if absent {
            std::fs::rename(&chemin, d.join("ailleurs.glucose")).unwrap();
        }
        let mut app = application(&d);
        app.ui.documents_ranges = telephone;
        app.retrouver_le_travail(None);
        let toast = app.ui.current_toast.as_ref();
        let dit = toast.map(|t| t.message.clone()).unwrap_or_default();
        if telephone {
            // 🐞 332 : son chemin n'y mène personne.
            assert!(dit.contains("plus dans tes documents"), "{dit}");
            assert!(!dit.contains(&d.display().to_string()), "{dit}");
        } else if absent {
            assert!(
                dit.contains("introuvable") && dit.contains("plein"),
                "{dit}"
            );
        } else {
            assert_eq!(textes(&app), ["avant", "refuse"], "{dit}");
        }
    }
}

/// Un brouillon jeté ne laisse rien derrière lui, même ce que le disque refusait.
#[test]
fn abri_278_un_brouillon_jete_ne_laisse_pas_d_abri() {
    let d = dossier("abri-278-jete");
    let mut app = application(&d);
    let (photo, _) = photo(&d, "photo.png", 8);
    noter(&mut app, "un", "un");
    app.consigner();
    e(&app).laisser_la_place(Some(0));
    noter(&mut app, "deux", "deux");
    app.importer_des_fichiers(&[photo]);
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    app.disque.ecriture.take().unwrap().abandonner();
    let restent = std::fs::read_dir(d.join("brouillons")).unwrap().flatten();
    let noms: Vec<_> = restent.map(|f| f.file_name()).collect();
    assert!(noms.is_empty(), "{noms:?}");
}

/// **L'état ajusté à l'ouverture reste, à l'abri, ce que rien n'abandonne** : relu comme un instantané ordinaire, un disque
/// encore trop juste le laissait tomber, et les gestes qui partent de lui se rejouaient d'un autre.
#[test]
fn abri_278_l_etat_ajuste_y_garde_son_rang() {
    use crate::persist::scribe::{abri::lire_les_textes, Ordre};
    let (mut app, d, chemin) = nomme("abri-278-ajuste");
    let lu = app.store.project.clone();
    noter(&mut app, "long", "long");
    app.consigner();
    let affiche = app.store.project.clone();
    let ecriture = app.disque.ecriture.as_mut().unwrap();
    ecriture.partir_de(lu != affiche, &affiche);
    ecriture.laisser_la_place(Some(0));
    noter(&mut app, "petit", "petit");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    let abri = std::fs::read(chemin_de_l_abri(&d.join("brouillons"), &chemin)).unwrap();
    let textes = lire_les_textes(&abri).expect("il se relit");
    assert!(matches!(textes.ordres[0], Ordre::Ajuste(_)));
    let (la, copie) = tuer(&d, &chemin);
    relu_apres_l_abri(&la, &copie, &["avant", "long", "petit"]);
}
