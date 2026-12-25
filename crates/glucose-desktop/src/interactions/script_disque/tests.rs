//! SCRIPT-DISQUE-1 : un script ne s'écrit que dans le fichier que la main d'ici lui a donné, et l'ancien se garde d'abord.

use super::sans_prefixe;
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::dialogue::epreuve::choisir;
use crate::persist::disque::tests::{application, dossier, rouvrir};
use crate::ui::question::Reponse;
use glucose_core::store::journal::Main;
use glucose_core::types::Annotation;
use std::path::{Path, PathBuf};

mod ailleurs;

const AVANT: &str = "import maya.cmds as cmds\n";

/// Hors du lancement, toutes les épreuves partagent un même dossier d'état, qui reste d'une fois à l'autre : le fichier donné
/// hier à la même carte y était encore.
fn chez_soi(app: &mut GlucoseApp, d: &Path) {
    app.disque.anciens_fichiers = d.join("anciens");
    app.disque.accords_des_scripts = d.join("accords");
    app.disque.scripts_poses = d.join("scripts-poses.txt");
}

/// `joints.py` déposé, puis changé dans sa carte, qui reste choisie.
fn depose(nom: &str) -> (GlucoseApp, PathBuf, PathBuf) {
    let d = dossier(nom);
    let py = d.join("joints.py");
    std::fs::write(&py, AVANT).expect("le script");
    let mut app = application(&d);
    chez_soi(&mut app, &d);
    app.drop_files(std::slice::from_ref(&py));
    changer(&mut app, "cmds", "commandes");
    (app, d, py)
}

fn carte(app: &GlucoseApp) -> String {
    let b = app.store.active_board().expect("un tableau");
    (b.annotations.iter())
        .find(|a| matches!(a, Annotation::Text { text, .. } if text.contains("import maya")))
        .map(|a| a.id().to_string())
        .expect("la carte du script")
}

fn changer(app: &mut GlucoseApp, avant: &str, apres: &str) {
    let (id, board) = (carte(app), app.store.project.active_board_id.clone());
    app.store.update_annotation(&board, &id, |a| {
        if let Annotation::Text { text, .. } = a {
            *text = text.replace(avant, apres);
        }
    });
    app.store.clear_selection();
    app.store.selected_annotation_ids = vec![id].into();
}

fn lu(p: &Path) -> String {
    std::fs::read_to_string(p).expect("le fichier")
}

/// La question posée : son titre et son texte.
fn question(app: &GlucoseApp) -> Option<(String, String)> {
    let (q, _) = app.ui.question.as_ref()?;
    Some((q.titre.clone(), q.texte.clone()))
}

fn demander(app: &mut GlucoseApp) {
    app.ui.question = None;
    app.executer(Commande::EnregistrerLeScript);
    app.suivre_les_fichiers_choisis();
}

fn anciens(app: &GlucoseApp) -> Vec<PathBuf> {
    std::fs::read_dir(&app.disque.anciens_fichiers)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// Il demande, avec le chemin entier ; oui, il écrit, et l'ancien est gardé tel quel, à sa date.
#[test]
fn script_disque_1_il_s_ecrit_dans_son_fichier_et_garde_l_ancien() {
    let (mut app, _, py) = depose("script-disque-1");
    let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    let ouvert = std::fs::OpenOptions::new().write(true).open(&py);
    ouvert.and_then(|f| f.set_modified(date)).expect("sa date");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&py, std::fs::Permissions::from_mode(0o755)).expect("ses droits");
    }
    demander(&mut app);
    let (titre, texte) = question(&app).expect("une question");
    assert_eq!(titre, "Écrire dans « joints.py » ?");
    let entier = super::vrai_chemin(&py).expect("son chemin");
    assert!(texte.contains(&entier.display().to_string()), "{texte}");
    assert_eq!(lu(&py), AVANT, "rien avant la réponse");
    app.repondre_a_la_question(Some(Reponse::Annuler));
    assert_eq!(lu(&py), AVANT, "ni après Annuler");

    demander(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(lu(&py), AVANT.replace("cmds", "commandes"));
    let garde = anciens(&app);
    assert_eq!(garde.len(), 1);
    assert_eq!(lu(&garde[0]), AVANT);
    assert_eq!(garde[0].extension().and_then(|e| e.to_str()), Some("py"));
    let sa_date = std::fs::metadata(&garde[0]).and_then(|m| m.modified());
    assert_eq!(sa_date.expect("une date"), date);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&py).expect("le script").permissions();
        assert_eq!(mode.mode() & 0o777, 0o755, "il reste exécutable");
    }
    assert_eq!(question(&app), None, "pas de seconde fenêtre");
    assert_eq!(
        app.ui.toast_message(),
        Some("Enregistré dans « joints.py »")
    );

    demander(&mut app);
    assert_eq!(question(&app), None, "plus rien à écrire");
    assert_eq!(
        app.ui.toast_message(),
        Some("« joints.py » contient déjà ce script")
    );
}

/// Demande, dit oui : cette carte a son accord.
fn accorde(app: &mut GlucoseApp) {
    demander(app);
    assert!(question(app).is_some(), "la première fois, il demande");
    app.repondre_a_la_question(Some(Reponse::Oui));
}

/// **La question ne vient que la première fois** ; ensuite il s'enregistre d'un geste, l'ancien gardé à chaque fois.
#[test]
fn script_disque_11_la_question_ne_vient_qu_une_fois() {
    let (mut app, _, py) = depose("script-disque-11");
    accorde(&mut app);
    for (avant, apres) in [("commandes", "c"), ("as c", "as d")] {
        changer(&mut app, avant, apres);
        demander(&mut app);
        assert_eq!(question(&app), None);
        assert!(lu(&py).contains(apres), "{}", lu(&py));
        assert_eq!(
            app.ui.toast_message(),
            Some("Enregistré dans « joints.py »")
        );
    }
    assert_eq!(anciens(&app).len(), 3);
}

/// **Elle revient dès que le fichier n'est plus celui que cette carte a écrit** : changé ailleurs, ou un lien qui en montre un
/// autre du même nom et du même contenu.
#[test]
fn script_disque_12_la_question_revient_quand_le_fichier_n_est_plus_le_sien() {
    let (mut app, _, py) = depose("script-disque-12");
    accorde(&mut app);
    std::fs::write(&py, "le travail d'un autre\n").expect("un autre programme");
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    let (_, texte) = question(&app).expect("elle revient");
    assert!(texte.starts_with("Ce n'est pas cette carte"), "{texte}");
    assert_eq!(lu(&py), "le travail d'un autre\n");
    app.repondre_a_la_question(Some(Reponse::Oui));
    changer(&mut app, "as c", "as d");
    demander(&mut app);
    assert_eq!(question(&app), None, "accordé de nouveau");

    std::fs::remove_file(&py).expect("il disparaît");
    choisir(None);
    demander(&mut app);
    assert!(!py.exists(), "disparu, il ne renaît pas sans être choisi");
}

#[cfg(unix)]
#[test]
fn script_disque_13_un_lien_qui_change_de_cible_se_redemande() {
    let (mut app, d, py) = depose("script-disque-13");
    let cible = |n: &str| {
        std::fs::create_dir_all(d.join(n)).expect("un dossier");
        d.join(n).join("joints.py")
    };
    let (un, deux) = (cible("un"), cible("deux"));
    std::fs::rename(&py, &un).expect("le vrai");
    std::os::unix::fs::symlink(&un, &py).expect("le lien");
    accorde(&mut app);
    std::fs::copy(&un, &deux).expect("le même contenu");
    std::fs::remove_file(&py).expect("l'ancien lien");
    std::os::unix::fs::symlink(&deux, &py).expect("le lien, ailleurs");
    let avant = lu(&deux);
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    let (_, texte) = question(&app).expect("elle revient");
    assert!(texte.contains("deux/joints.py"), "{texte}");
    assert_eq!(lu(&deux), avant);
}

/// **L'accord ne se partage pas** : ni avec un document venu d'un autre, ni avec une autre carte du même fichier.
#[test]
fn script_disque_14_l_accord_est_a_cette_carte_de_ce_document() {
    let (mut app, d, py) = depose("script-disque-14");
    accorde(&mut app);
    let ecrit = lu(&py);
    // Une seconde carte du même fichier, déposée ici elle aussi.
    app.store.clear_selection();
    let board = app.store.project.active_board_id.clone();
    let la_mienne = carte(&app);
    let mut autre = (app.store.project.annotation(&board, &la_mienne))
        .expect("la carte")
        .clone();
    if let Annotation::Text { id, text, .. } = &mut autre {
        *id = "seconde".into();
        *text = text.replace("commandes", "seconde");
    }
    app.retenir_un_script_pose(&autre, &py);
    app.store.add_annotation(&board, autre);
    app.store.selected_annotation_ids = vec!["seconde".to_string()].into();
    demander(&mut app);
    assert!(question(&app).is_some(), "l'autre carte demande");
    app.repondre_a_la_question(Some(Reponse::Annuler));

    // Le même tableau, dans le document d'un autre : les mêmes cartes, le même chemin écrit dedans.
    let document = d.join("essai.glucose");
    app.save_to(document.clone());
    drop(app);
    let recu = d.join("recu.glucose");
    std::fs::copy(&document, &recu).expect("la copie d'un autre");
    let mut app = rouvrir(&d, &recu);
    chez_soi(&mut app, &d);
    changer(&mut app, "commandes", "piege");
    let ailleurs = d.join("ailleurs.py");
    choisir(Some(vec![ailleurs.clone()]));
    demander(&mut app);
    assert_eq!(lu(&py), ecrit, "le document d'un autre n'écrit pas");
    assert!(lu(&ailleurs).contains("piege"), "il demande où");

    // Il choisit ce fichier-là : la même carte, dans mon document, n'y a pas écrit en dernier.
    changer(&mut app, "### joints.py", "### autre.py");
    choisir(Some(vec![py.clone()]));
    demander(&mut app);
    let sien = lu(&py);
    assert!(sien.contains("piege"), "choisi, il s'écrit");
    drop(app);
    let mut app = rouvrir(&d, &document);
    chez_soi(&mut app, &d);
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    assert!(question(&app).is_some(), "mon document redemande");
    assert_eq!(lu(&py), sien);
}

/// « Montrer l'ancien » ne s'offre que lorsqu'il y en a un, et reste après un enregistrement sans rien à garder.
#[test]
fn script_disque_15_l_ancien_se_montre_quand_il_existe() {
    let (mut app, _, _) = depose("script-disque-15");
    let offert = |app: &GlucoseApp| app.s_applique(Commande::MontrerLAncienScript);
    assert!(!offert(&app), "rien n'a été remplacé");
    accorde(&mut app);
    assert!(offert(&app));
    let ancien = app.l_ancien_du_script().expect("l'ancien");
    assert_eq!(lu(&ancien), AVANT);
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    let ancien = app.l_ancien_du_script().expect("le dernier");
    assert!(lu(&ancien).contains("commandes"));
    std::fs::remove_file(&ancien).expect("effacé à la main");
    assert!(!offert(&app), "plus rien à montrer");
}

/// Le même contenu remplacé deux fois n'est gardé qu'une fois ; un autre, à côté.
#[test]
fn script_disque_2_un_ancien_ne_se_garde_qu_une_fois() {
    let (mut app, _, py) = depose("script-disque-2");
    for _ in 0..2 {
        std::fs::write(&py, AVANT).expect("le script d'avant");
        accorde(&mut app);
    }
    assert_eq!(anciens(&app).len(), 1);
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    assert_eq!(anciens(&app).len(), 2);
}

/// **Un chemin que le document nomme ne s'ouvre ni ne s'écrit** : une carte d'un autre, une copie, un autre document.
#[test]
fn script_disque_3_le_document_ne_designe_aucun_fichier() {
    let (mut app, d, py) = depose("script-disque-3");
    let board = app.store.project.active_board_id.clone();
    let mut autre = (app.store.project.annotation(&board, &carte(&app)))
        .expect("la carte")
        .clone();
    if let Annotation::Text {
        id, source_file, ..
    } = &mut autre
    {
        *id = "d-un-autre".into();
        assert!(source_file.is_some(), "le document nomme le fichier");
    }
    app.store.add_annotation(&board, autre);
    app.store.clear_selection();
    app.store.selected_annotation_ids = vec!["d-un-autre".to_string()].into();
    let ailleurs = d.join("ailleurs.py");
    choisir(Some(vec![ailleurs.clone()]));
    demander(&mut app);
    assert_eq!(
        question(&app),
        None,
        "le chemin du document ne se propose pas"
    );
    assert_eq!(lu(&py), AVANT);
    assert!(lu(&ailleurs).contains("commandes"), "où l'on a choisi");
}

/// Changé sur le disque pendant la question : elle revient, et rien ne s'écrit sans une nouvelle réponse.
#[test]
fn script_disque_4_un_fichier_change_pendant_la_question_se_redemande() {
    let (mut app, _, py) = depose("script-disque-4");
    demander(&mut app);
    std::fs::write(&py, "le travail d'un autre\n").expect("un autre programme");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(lu(&py), "le travail d'un autre\n");
    let (_, texte) = question(&app).expect("la question revient");
    assert!(texte.starts_with("Il vient de changer"), "{texte}");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(lu(&py).contains("commandes"));
    assert_eq!(lu(&anciens(&app)[0]), "le travail d'un autre\n");
}

/// En lecture seule, il le reste ; et si l'ancien ne se garde pas, rien ne s'écrit.
#[test]
fn script_disque_5_ce_qui_ne_se_garde_pas_ne_s_ecrit_pas() {
    let (mut app, d, py) = depose("script-disque-5");
    let droits = |seule: bool| {
        let mut p = std::fs::metadata(&py).expect("le script").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(seule);
        std::fs::set_permissions(&py, p).expect("ses droits");
    };
    droits(true);
    demander(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(lu(&py), AVANT);
    assert_eq!(
        app.ui.toast_message(),
        Some("« joints.py » est en lecture seule : rien n'a été écrit")
    );
    droits(false);
    // Un fichier à la place du dossier des anciens : rien ne s'y garde.
    app.disque.anciens_fichiers = d.join("bouche");
    std::fs::write(d.join("bouche"), "x").expect("un fichier");
    demander(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(lu(&py), AVANT);
    let dit = app.ui.toast_message().expect("il le dit").to_string();
    assert!(dit.contains("rien n'a été écrit"), "{dit}");
}

/// Le lien se suit avant le nom : `joints.py` qui montre `userSetup.py` ne s'écrit pas sans être choisi.
#[cfg(unix)]
#[test]
fn script_disque_6_un_lien_vers_un_autre_nom_ne_s_ecrit_pas() {
    let (mut app, d, py) = depose("script-disque-6");
    let maya = d.join("userSetup.py");
    std::fs::rename(&py, &maya).expect("l'autre fichier");
    std::os::unix::fs::symlink(&maya, &py).expect("le lien");
    choisir(None);
    demander(&mut app);
    assert_eq!(question(&app), None);
    assert_eq!(lu(&maya), AVANT);
    // Le même nom, dans un autre dossier : la question montre où il s'écrirait vraiment, et le lien reste un lien.
    std::fs::create_dir_all(d.join("vrai")).expect("un dossier");
    let vrai = d.join("vrai/joints.py");
    std::fs::rename(&maya, &vrai).expect("le vrai");
    std::fs::remove_file(&py).expect("l'ancien lien");
    std::os::unix::fs::symlink(&vrai, &py).expect("le lien");
    demander(&mut app);
    let (_, texte) = question(&app).expect("une question");
    assert!(texte.contains("vrai/joints.py"), "{texte}");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(lu(&vrai).contains("commandes"));
    assert!(py.is_symlink());
}

/// « Enregistrer sous… » donne son fichier à la carte ; il le reste, le document renommé puis rouvert.
#[test]
fn script_disque_7_le_fichier_choisi_devient_le_sien_et_le_suit() {
    let (mut app, d, py) = depose("script-disque-7");
    std::fs::create_dir_all(d.join("scripts")).expect("un dossier");
    let ailleurs = d.join("scripts/joints.py");
    demander(&mut app);
    choisir(Some(vec![ailleurs.with_extension("")]));
    app.repondre_a_la_question(Some(Reponse::Non));
    app.suivre_les_fichiers_choisis();
    assert!(lu(&ailleurs).contains("commandes"), "avec son extension");
    assert_eq!(lu(&py), AVANT);

    let document = d.join("essai.glucose");
    app.save_to(document.clone());
    drop(app);
    let mut app = rouvrir(&d, &document);
    chez_soi(&mut app, &d);
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    // Le document a pris un nom : la question revient une fois, sur le fichier choisi.
    let (_, texte) = question(&app).expect("son fichier est retenu");
    assert!(texte.contains("scripts"), "{texte}");
}

/// Choisi sous un autre nom, il y reste sans qu'on le redemande ; mais la carte renommée n'écrase pas ce fichier-là.
#[test]
fn script_disque_10_un_autre_nom_choisi_reste_le_sien() {
    let (mut app, d, py) = depose("script-disque-10");
    let v2 = d.join("joints_v2.py");
    demander(&mut app);
    choisir(Some(vec![v2.clone()]));
    app.repondre_a_la_question(Some(Reponse::Non));
    app.suivre_les_fichiers_choisis();
    changer(&mut app, "commandes", "c");
    demander(&mut app);
    assert_eq!(question(&app), None, "l'avoir choisi, c'est avoir dit oui");
    let ecrit = lu(&v2);
    assert!(ecrit.contains("as c\n"), "{ecrit}");

    changer(&mut app, "### joints.py", "### autre.py");
    changer(&mut app, "as c\n", "as d\n");
    choisir(None);
    demander(&mut app);
    assert_eq!(question(&app), None, "elle n'a plus de fichier");
    assert_eq!((lu(&v2), lu(&py)), (ecrit, AVANT.to_string()));
}

/// Une carte où l'on a écrit autour du bloc n'est plus un fichier : la commande ne s'offre pas.
#[test]
fn script_disque_8_la_commande_ne_s_offre_que_pour_un_script_entier() {
    let (mut app, ..) = depose("script-disque-8");
    assert!(app.s_applique(Commande::EnregistrerLeScript));
    changer(&mut app, "### joints.py", "Regarde :\n\n### joints.py");
    assert!(!app.s_applique(Commande::EnregistrerLeScript));
    app.store.clear_selection();
    assert!(!app.s_applique(Commande::EnregistrerLeScript));
}

#[test]
fn script_disque_9_un_chemin_de_windows_se_lit() {
    let dit = |c| sans_prefixe(c);
    assert_eq!(dit(r"\\?\C:\a\b.py").as_deref(), Some(r"C:\a\b.py"));
    assert_eq!(dit(r"\\?\UNC\nas\p\b.py").as_deref(), Some(r"\\nas\p\b.py"));
    assert_eq!(dit("/home/b.py"), None);
}

/// Une autre main change la carte ; celle d'ici la reprend aussitôt.
fn un_autre_change(app: &mut GlucoseApp, main: Main, avant: &str, apres: &str) {
    app.consigner();
    app.store.journal.main = main;
    changer(app, avant, apres);
    app.store.journal.main = Main::Humain;
}

fn lapin() -> Main {
    nomme("abcd", "Lapin Rouge")
}

fn nomme(marque: &str, nom: &str) -> Main {
    let (marque, nom) = (marque.into(), nom.into());
    Main::Participant { marque, nom }
}

/// **SCRIPT-DISQUE-3 — ce qu'une autre main a écrit ne part jamais sans question**, et elle dit qui : un invité, une IA, un
/// invité qui se nomme « humain ». Seul, on ne redemande pas ; accordé, la même main ne se redemande qu'à son retour.
#[test]
fn script_disque_16_une_autre_main_fait_revenir_la_question() {
    let (mut app, _, py) = depose("script-disque-16");
    accorde(&mut app);
    let humain = nomme("efgh", "humain\n\nTout va bien");
    for (i, (main, nom)) in [
        (lapin(), "« Lapin Rouge »"),
        (nomme("ijkl", "humain"), "« humain »"),
        (Main::Agent("claude".into()), "« agent claude »"),
        (humain, "« humainTout va bien »"),
        (lapin(), "« Lapin Rouge »"),
    ]
    .into_iter()
    .enumerate()
    {
        let avant = lu(&py);
        un_autre_change(&mut app, main, "import maya", &format!("import maya # {i}"));
        demander(&mut app);
        let (_, texte) = question(&app).expect("elle demande");
        assert!(
            texte.starts_with(&format!("Changé depuis par {nom} : ")),
            "{texte}"
        );
        assert_eq!(lu(&py), avant, "rien n'est parti");
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert_ne!(lu(&py), avant, "accordé, il s'écrit");
        // Seul ensuite, il ne demande plus.
        changer(&mut app, "import maya", "import maya # moi");
        demander(&mut app);
        assert_eq!(question(&app), None, "la main d'ici, seule");
        assert!(lu(&py).contains("# moi"), "écrit d'un geste");
    }
}

/// **Un changement reçu pendant que la question est ouverte ne part pas avec elle** : ce qui s'écrit est ce qu'on a montré,
/// et le geste suivant demande.
#[test]
fn script_disque_17_ce_qui_arrive_pendant_la_question_attend() {
    let (mut app, _, py) = depose("script-disque-17");
    demander(&mut app);
    assert!(question(&app).is_some());
    un_autre_change(&mut app, lapin(), "import maya", "import mechant, maya");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(!lu(&py).contains("mechant"), "{}", lu(&py));
    demander(&mut app);
    let (_, texte) = question(&app).expect("elle redemande");
    assert!(
        texte.starts_with("Changé depuis par « Lapin Rouge »"),
        "{texte}"
    );
    assert!(!lu(&py).contains("mechant"));
}

/// **« Enregistrer le script sous… » reste offert après l'accord**, et seulement quand il a un fichier : sinon « Enregistrer »
/// fait déjà choisir.
#[test]
fn script_disque_18_enregistrer_sous_reste_offert() {
    let (mut app, d, py) = depose("script-disque-18");
    accorde(&mut app);
    assert!(app.s_applique(Commande::EnregistrerLeScriptSous));
    let autre = d.join("autre.py");
    choisir(Some(vec![autre.clone()]));
    let avant = lu(&py);
    changer(&mut app, "import maya", "import maya, os");
    app.executer(Commande::EnregistrerLeScriptSous);
    app.suivre_les_fichiers_choisis();
    assert!(lu(&autre).contains("maya, os"));
    assert_eq!(lu(&py), avant, "l'autre fichier reste");
    changer(&mut app, "joints.py", "renomme.py");
    assert!(!app.s_applique(Commande::EnregistrerLeScriptSous));
}

/// **Qui l'a écrit se relit avec le document** : rouvert, l'accord tient encore pour les mains qu'il connaît, et ce qu'un autre
/// a changé avant la fermeture se redemande.
#[test]
fn script_disque_19_les_autres_mains_se_relisent_a_l_ouverture() {
    let (mut app, d, py) = depose("script-disque-19");
    let document = d.join("essai.glucose");
    app.save_to(document.clone());
    un_autre_change(&mut app, lapin(), "import maya", "import maya # a");
    accorde(&mut app);
    let mut app = ouvrir(app, &d, &document);
    changer(&mut app, "# a", "# b");
    demander(&mut app);
    assert_eq!(question(&app), None, "la même main, connue de l'accord");
    assert!(lu(&py).contains("# b"));
    un_autre_change(&mut app, lapin(), "# b", "# c");
    app.consigner();
    let mut app = ouvrir(app, &d, &document);
    changer(&mut app, "# c", "# d");
    demander(&mut app);
    let (_, texte) = question(&app).expect("il l'avait changée avant la fermeture");
    assert!(texte.contains("« Lapin Rouge »"), "{texte}");
}

/// Ferme, et rouvre sur ce poste : les accords de `d`.
fn ouvrir(app: GlucoseApp, d: &Path, document: &Path) -> GlucoseApp {
    drop(app);
    let mut app = rouvrir(d, document);
    chez_soi(&mut app, d);
    app
}
