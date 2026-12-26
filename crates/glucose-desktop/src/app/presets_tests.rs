use super::*;
use crate::dock::{Cote, TabId};

fn dossier(nom: &str) -> std::path::PathBuf {
    let ici = std::env::temp_dir().join(format!("glucose-preset-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    ici
}

/// Les accords qui lancent cette commande, dits.
fn accords(app: &GlucoseApp, id: &str) -> Vec<String> {
    app.ui
        .clavier
        .accords_de(id)
        .iter()
        .map(glucose_core::raccourcis::Accord::dire)
        .collect()
}

/// Comme Glucose le dit ici : `Cmd` sur un Mac.
fn accord(touche: &str) -> String {
    format!("{}+{touche}", glucose_core::raccourcis::COMMANDE)
}

/// Un preset à lui, « Mien » : ses tiroirs et ses couleurs.
fn le_mien(ici: &std::path::Path) {
    let mien = ici.join(presets::DOSSIER).join("Mien");
    std::fs::create_dir_all(&mien).expect("son dossier");
    std::fs::write(mien.join("disposition.txt"), "time-machine droite\n").expect("ses tiroirs");
    let couleurs = "bg_canvas #102030\nbg_header #203040\nbg_panel #304050\ncard_body #ff8000\n";
    std::fs::write(mien.join("theme.txt"), couleurs).expect("ses couleurs");
}

/// **Le preset nommé se pose au lancement** : les accords de PureRef, sous les siens.
#[test]
fn preset_2_le_preset_nomme_se_pose_au_lancement() {
    let ici = dossier("lancement");
    std::fs::write(ici.join(presets::FICHIER), "PureRef\n").expect("preset.txt");
    std::fs::write(ici.join("raccourcis.txt"), "Ctrl+K tout-cadrer\n").expect("les siens");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(app.disque.preset_choisi.nom, "PureRef");
    assert!(accords(&app, "ouvrir").contains(&accord("L")));
    assert!(
        accords(&app, "tout-cadrer").contains(&accord("K")),
        "les siens restent au-dessus"
    );
    assert!(!accords(&app, "nouveau-document").contains(&accord("K")));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Un nom qu'aucun preset ne porte se dit**, et Glucose reprend le sien.
#[test]
fn preset_2_un_preset_disparu_se_dit() {
    let ici = dossier("disparu");
    std::fs::write(ici.join(presets::FICHIER), "Fantome\n").expect("preset.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(app.disque.preset_choisi, Preset::de_glucose());
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("« Fantome »") && dit.contains("n'existe plus"),
        "{dit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **« Preset… » puis un bouton** : retenu dans `preset.txt`, ses tiroirs, ses accords et ses
/// couleurs aussitôt.
#[test]
fn preset_2_choisir_un_preset() {
    let ici = dossier("choisir");
    le_mien(&ici);
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.executer(crate::commandes::Commande::ChoisirUnPreset);
    let Some((question, Suite::Preset(noms))) = app.ui.question.clone() else {
        panic!("la question du preset");
    };
    assert_eq!(noms, [presets::GLUCOSE, "PureRef", "Mien"]);
    assert_eq!(question.focus, 0, "Glucose, le choisi");
    let fond = app.renderer.theme.bg_canvas;
    app.choisir_le_preset(&noms, Reponse::Choix(2));
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Droite,
        "aussitôt"
    );
    assert_ne!(app.renderer.theme.bg_canvas, fond, "ses couleurs aussitôt");
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("« Mien »"), "{dit}");
    app.ui.question = None;
    app.demander_le_preset();
    assert_eq!(
        app.ui.question.as_ref().map(|q| q.0.focus),
        Some(2),
        "Mien en évidence"
    );
    app.ui.question = None;
    let retenu = std::fs::read_to_string(ici.join(presets::FICHIER)).expect("retenu");
    assert_eq!(retenu.trim(), "Mien");
    let mut suivant = GlucoseApp::new();
    suivant.habiter(&ici);
    assert_ne!(
        suivant.renderer.theme.bg_canvas, fond,
        "ses couleurs, relancé"
    );
    app.choisir_le_preset(&noms, Reponse::Choix(1));
    assert!(accords(&app, "ouvrir").contains(&accord("L")));
    assert_eq!(app.dock_manager.cote(TabId::Temps), Cote::Gauche);
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Ses tiroirs se posent sur ceux du preset** : « Remettre » rend ceux du preset, et son
/// fichier ne dit que ce qui diffère d'eux.
#[test]
fn preset_2_remettre_rend_les_tiroirs_du_preset() {
    let ici = dossier("remettre");
    le_mien(&ici);
    std::fs::write(ici.join(presets::FICHIER), "Mien\n").expect("preset.txt");
    std::fs::write(ici.join("disposition.txt"), "time-machine gauche\n").expect("les siens");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Gauche,
        "le sien dessus"
    );
    app.executer(crate::commandes::Commande::RemettreLesTiroirs);
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Droite,
        "celui du preset"
    );
    let ecrit = std::fs::read_to_string(ici.join("disposition.txt")).expect("écrit");
    assert!(
        ecrit.lines().all(|l| l.is_empty() || l.starts_with('#')),
        "{ecrit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Une faute dans un de ses presets se dit**, avec sa couche et sa ligne.
#[test]
fn preset_2_une_faute_du_preset_se_dit() {
    let ici = dossier("faute");
    let mien = ici.join(presets::DOSSIER).join("Mien");
    std::fs::create_dir_all(&mien).expect("son dossier");
    std::fs::write(mien.join("disposition.txt"), "chronos droite\n").expect("faux");
    std::fs::write(ici.join(presets::FICHIER), "Mien\n").expect("preset.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("Le preset « Mien » : disposition.txt, ligne 1") && dit.contains("chronos"),
        "{dit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// Une carte de texte posée et la Time Machine ouverte : le canevas, la bande et un tiroir —
/// chacun avec son cache.
fn poser_la_scene(app: &mut GlucoseApp) {
    let board = app.store.active_board_id().to_string();
    let carte = glucose_core::types::Annotation::text("carte", 0.0, 0.0, "une carte");
    app.store.add_annotation(&board, carte);
    app.dock_manager.toggle_tab(TabId::Temps);
}

/// Une image de l'application, sans message.
fn image(app: &mut GlucoseApp) -> Vec<u8> {
    app.ui.current_toast = None;
    app.une_image_sans_fenetre((900, 600));
    app.pixmap.as_ref().expect("une image").data().to_vec()
}

/// **Ses couleurs aussitôt, comme au lancement** : l'image après le choix est, pixel pour pixel,
/// celle d'un Glucose lancé avec ce preset — aucun cache ne garde l'ancien thème.
#[test]
fn preset_2_les_couleurs_aussitot_comme_au_lancement() {
    let ici = dossier("aussitot");
    le_mien(&ici);
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    poser_la_scene(&mut app);
    let avant = image(&mut app);
    let noms = presets::connus(&app.disque.presets)
        .into_iter()
        .map(|p| p.nom)
        .collect::<Vec<_>>();
    let rang = noms.iter().position(|n| n == "Mien").expect("le sien");
    app.choisir_le_preset(&noms, Reponse::Choix(rang));
    let apres = image(&mut app);
    let mut lance = GlucoseApp::new();
    lance.habiter(&ici);
    poser_la_scene(&mut lance);
    let attendu = image(&mut lance);
    assert_ne!(apres, avant, "les couleurs ont changé");
    let ecarts: Vec<usize> = (0..apres.len() / 4)
        .filter(|i| apres[i * 4..i * 4 + 4] != attendu[i * 4..i * 4 + 4])
        .collect();
    let ou = |i: usize| (i % 900, i / 900);
    assert!(
        ecarts.is_empty(),
        "l'image est celle d'un lancement avec ce preset : {} pixels diffèrent, de {:?} à {:?}",
        ecarts.len(),
        ecarts.first().map(|&i| ou(i)),
        ecarts.last().map(|&i| ou(i))
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Un preset de couleurs seules** : ses tiroirs ne bougent pas, pour qu'un panneau qui se
/// refait ne se refasse que par ses couleurs.
fn le_teint(ici: &std::path::Path) {
    let teint = ici.join(presets::DOSSIER).join("Teint");
    std::fs::create_dir_all(&teint).expect("son dossier");
    let couleurs = "bg_canvas #203000\nbg_header #ff00ff\nbg_panel #00a000\nbtn_bg #8000ff\n\
                    text_primary #ffff00\ntext_secondary #00ffff\ntext_muted #ff8000\n\
                    minimap_bg #0000ff\nminimap_element #ffff00\ncard_body #ffff00\n";
    std::fs::write(teint.join("theme.txt"), couleurs).expect("ses couleurs");
}

/// Dans un dossier (le fil d'Ariane), une carte de texte, la Time Machine ouverte, le rail
/// déplié : chaque morceau de la chrome que la carte graphique reçoit, chacun avec son cache.
fn poser_toute_la_chrome(app: &mut GlucoseApp) {
    let board = app.store.active_board_id().to_string();
    let dossier = glucose_core::types::CanvasFolder::new("d", "Dossier", String::new());
    let carte = glucose_core::types::Annotation::text("carte", 0.0, 0.0, "une carte");
    app.store
        .create_folder_with_content(&board, dossier, vec![carte]);
    app.store.try_enter_folder("d").expect("on entre");
    app.dock_manager.toggle_tab(TabId::Temps);
    app.ui.rail.actif = true;
    app.ui.rail.ouvert = true;
    app.ui.current_toast = None;
}

/// **Ses couleurs aussitôt, sur la carte graphique aussi** : chaque texture qu'elle recevrait
/// après le choix — la bande, le fil d'Ariane, la minimap, le rail, le tiroir, la carte de
/// texte — a les pixels de celle d'un Glucose lancé avec ce preset. Chacune vient d'un cache
/// que l'image d'avant le choix a rempli : un cache oublié garderait l'ancien thème.
#[test]
fn preset_2_les_couleurs_aussitot_sur_la_carte_graphique() {
    const TAILLE: (u32, u32) = (360, 760);
    let ici = dossier("carte");
    le_teint(&ici);
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    poser_toute_la_chrome(&mut app);
    let avant = app.une_image_par_la_carte(TAILLE);
    let noms = presets::connus(&app.disque.presets)
        .into_iter()
        .map(|p| p.nom)
        .collect::<Vec<_>>();
    let rang = noms.iter().position(|n| n == "Teint").expect("le sien");
    app.choisir_le_preset(&noms, Reponse::Choix(rang));
    app.ui.current_toast = None;
    let apres = app.une_image_par_la_carte(TAILLE);
    let mut lance = GlucoseApp::new();
    lance.habiter(&ici);
    poser_toute_la_chrome(&mut lance);
    let attendu = lance.une_image_par_la_carte(TAILLE);
    let noms_de =
        |i: &[(String, String, Vec<u8>)]| i.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    assert_eq!(noms_de(&apres), noms_de(&attendu), "les mêmes textures");
    for morceau in ["ariane", "minimap", "rail", "panneau:Temps", "carte:carte"] {
        assert!(
            noms_de(&apres).iter().any(|n| n.contains(morceau)),
            "{morceau} dans {:?}",
            noms_de(&apres)
        );
    }
    let restees: Vec<&str> = apres
        .iter()
        .zip(&avant)
        .filter(|(a, b)| a.2 == b.2)
        .map(|(a, _)| a.0.as_str())
        .collect();
    let autres: Vec<&str> = apres
        .iter()
        .zip(&attendu)
        .filter(|(a, b)| a.2 != b.2)
        .map(|(a, _)| a.0.as_str())
        .collect();
    assert!(autres.is_empty(), "l'ancien thème reste dans {autres:?}");
    // La carte ne refait une texture que si sa clé change : des pixels neufs sous une clé déjà
    // donnée, elle garderait l'ancienne (un cache vidé faisait repartir le compte qui la nomme).
    let memes_cles: Vec<&str> = apres
        .iter()
        .zip(&avant)
        .filter(|(a, b)| !a.1.is_empty() && a.1 == b.1 && a.2 != b.2)
        .map(|(a, _)| a.0.as_str())
        .collect();
    assert!(memes_cles.is_empty(), "la carte garderait {memes_cles:?}");
    // THEME-2 : la carte de texte change de clé — la carte graphique la refait d'elle-même.
    let cle = |i: &[(String, String, Vec<u8>)]| {
        let carte = i.iter().find(|t| t.0.contains("carte:carte"));
        carte.map(|t| t.1.clone()).expect("la carte")
    };
    assert_ne!(cle(&avant), cle(&apres), "le thème est dans sa clé");
    assert_eq!(
        cle(&apres),
        cle(&attendu),
        "la clé d'un lancement avec ce preset"
    );
    assert!(restees.len() < apres.len(), "rien n'a changé : {restees:?}");
    let _ = std::fs::remove_dir_all(&ici);
}

/// **PRESET-3 — le preset enregistré porte l'interface d'aujourd'hui** : choisi, sans aucune de
/// ses couches à lui, il redonne les mêmes couleurs, les mêmes tiroirs et le même clavier que le
/// preset d'avant et ses couches par-dessus.
#[test]
fn preset_3_enregistre_il_redonne_l_interface() {
    let ici = dossier("enregistre");
    let base = ici.join(presets::DOSSIER).join("Base");
    std::fs::create_dir_all(&base).expect("son dossier");
    let ecrire =
        |chemin: std::path::PathBuf, texte: &str| std::fs::write(chemin, texte).expect("écrit");
    ecrire(
        base.join("raccourcis.txt"),
        "Ctrl+L ouvrir\nCtrl+K tout-cadrer\n",
    );
    ecrire(base.join("theme.txt"), "bg_canvas #102030\n");
    ecrire(
        base.join("disposition.txt"),
        "time-machine droite\nplugins gauche\n",
    );
    let siennes = ["raccourcis.txt", "theme.txt", "disposition.txt"];
    ecrire(ici.join(presets::FICHIER), "Base\n");
    ecrire(ici.join(siennes[0]), "Ctrl+K -\nCtrl+J ouvrir\n");
    ecrire(
        ici.join(siennes[1]),
        "bg_header #ff00ff\nbg_canvas #203040\n",
    );
    ecrire(ici.join(siennes[2]), "plugins droite\ntimer gauche\n");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.enregistrer_le_preset(Reponse::Oui, Some(" Neuf ".into()));
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("« Neuf » enregistré"), "{dit}");
    let retenu = std::fs::read_to_string(ici.join(presets::FICHIER)).expect("retenu");
    assert_eq!(retenu.trim(), "Neuf");
    assert_eq!(
        app.disque.preset_choisi.nom, "Neuf",
        "choisi dans la session"
    );
    for fichier in siennes {
        std::fs::remove_file(ici.join(fichier)).expect("ses couches s'en vont");
    }
    let mut neuf = GlucoseApp::new();
    neuf.habiter(&ici);
    assert_eq!(neuf.disque.preset_choisi.nom, "Neuf");
    assert_eq!(
        format!("{:?}", neuf.renderer.theme),
        format!("{:?}", app.renderer.theme),
        "les mêmes couleurs"
    );
    assert_eq!(
        neuf.dock_manager.disposition(),
        app.dock_manager.disposition()
    );
    for commande in crate::commandes::Commande::toutes() {
        let id = commande.id();
        assert_eq!(accords(&neuf, &id), accords(&app, &id), "{id}");
    }
    assert_eq!(accords(&neuf, "ouvrir"), ["J", "L", "O"].map(accord));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **« Preset… » mène à l'enregistrer**, et la question demande un nom.
#[test]
fn preset_3_la_question_demande_un_nom() {
    let ici = dossier("question");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.demander_le_preset();
    let noms = presets::connus(&app.disque.presets)
        .into_iter()
        .map(|p| p.nom)
        .collect::<Vec<_>>();
    app.ui.question = None;
    app.choisir_le_preset(&noms, Reponse::Choix(noms.len()));
    let question = app.ui.question.as_ref().map(|q| &q.0);
    assert_eq!(
        question.map(|q| q.titre.as_str()),
        Some("Enregistrer comme preset")
    );
    assert!(
        question.is_some_and(|q| q.champ.is_some()),
        "un nom à écrire"
    );
    app.ui.question = None;
    app.enregistrer_le_preset(Reponse::Oui, Some("a/b".into()));
    let question = app.ui.question.as_ref().map(|q| &q.0);
    assert!(
        question.is_some_and(|q| q.texte.contains("ne peut pas nommer")),
        "la question se repose, avec la raison : {question:?}"
    );
    let champ = question
        .and_then(|q| q.champ.as_ref())
        .map(|c| c.texte.as_str());
    assert_eq!(champ, Some("a/b"), "le nom tapé, à corriger");
    assert!(!ici.join(presets::FICHIER).exists(), "rien de choisi");
    let _ = std::fs::remove_dir_all(&ici);
}
