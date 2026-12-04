use super::*;
use std::cell::RefCell;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn source(adresse: &str) -> Source {
    lire_l_adresse(adresse).expect("adresse")
}

/// Un GitHub de papier : les fichiers qu'il porte ; il note ce qu'on lui demande.
fn depot<'a>(
    fichiers: &'a [(&'a str, &'a str)],
    demandes: &'a RefCell<Vec<String>>,
) -> impl Fn(&str, usize) -> Result<Vec<u8>, String> + 'a {
    move |url: &str, _| {
        demandes.borrow_mut().push(url.to_string());
        if url.starts_with("https://api.github.com/") {
            return Ok(format!("{{\"sha\":\"{SHA}\",\"files\":[]}}").into_bytes());
        }
        (fichiers.iter())
            .find(|(nom, _)| url.ends_with(nom))
            .map(|(_, texte)| texte.as_bytes().to_vec())
            .ok_or_else(|| "le serveur repond 404".to_string())
    }
}

#[test]
fn plugin_1_seule_une_adresse_de_github_se_lit() {
    let s = source("https://github.com/moi/themes/tree/main/nuit/bleue/");
    assert_eq!(
        (s.compte.as_str(), s.depot.as_str(), s.dossier.as_str()),
        ("moi", "themes", "nuit/bleue")
    );
    assert_eq!(s.reference.as_deref(), Some("main"));
    assert_eq!(source("https://github.com/moi/themes.git").depot, "themes");
    for faux in [
        "http://github.com/moi/themes",
        "https://github.com.ailleurs.net/moi/themes",
        "https://github.com/moi",
        "https://github.com/moi/themes/tree/main/../..",
        "https://github.com/moi/themes?x=1",
        "https://github.com/moi@ailleurs/themes",
        "https://github.com/moi/themes/blob/main/theme.txt",
    ] {
        assert!(lire_l_adresse(faux).is_err(), "{faux}");
    }
}

#[test]
fn plugin_2_les_trois_fichiers_se_lisent_a_l_empreinte_du_commit() {
    let demandes = RefCell::new(Vec::new());
    let fichiers = [("raccourcis.txt", "Ctrl+L  ouvrir\n")];
    let paquet = chercher(
        source("https://github.com/moi/themes/tree/v1/nuit"),
        &depot(&fichiers, &demandes),
    )
    .expect("plugin");
    assert_eq!(paquet.preset.nom, "nuit");
    assert_eq!(paquet.empreinte, SHA);
    let demandes = demandes.borrow();
    assert_eq!(demandes.len(), 4);
    assert!(demandes[0].ends_with("/commits/v1"));
    for d in &demandes[1..] {
        let debut = format!("https://raw.githubusercontent.com/moi/themes/{SHA}/nuit/");
        assert!(d.starts_with(&debut), "{d}");
    }
}

#[test]
fn plugin_3_la_moindre_faute_refuse_tout() {
    for fichiers in [
        vec![],
        vec![("raccourcis.txt", "Ctrl+L  lancer-un-programme\n")],
        vec![("raccourcis.txt", "n'importe quoi\n")],
        vec![("theme.txt", "bg_inconnu #000000\n")],
        vec![("disposition.txt", "tiroir-inconnu gauche\n")],
    ] {
        let demandes = RefCell::new(Vec::new());
        let rendu = chercher(
            source("https://github.com/moi/themes"),
            &depot(&fichiers, &demandes),
        );
        assert!(rendu.is_err(), "{fichiers:?}");
    }
}

#[test]
fn plugin_4_un_theme_illisible_est_refuse() {
    let preset = |theme: &str| Preset {
        nom: "n".into(),
        theme: theme.into(),
        ..Preset::default()
    };
    assert!(juger(&preset("text_primary #121212\n")).is_err());
    assert!(juger(&preset("text_primary #eeeeee\n")).is_ok());
}

#[test]
fn plugin_7_un_plugin_ne_prend_pas_le_nom_d_un_preset_de_glucose() {
    for nom in ["Glucose", "pureref"] {
        let preset = Preset {
            nom: nom.into(),
            theme: "bg_panel #101018\n".into(),
            ..Preset::default()
        };
        assert!(juger(&preset).is_err(), "{nom}");
    }
}

#[test]
fn plugin_8_l_exemple_du_depot_s_installe() {
    let preset = Preset {
        nom: "nuit-bleue".into(),
        theme: include_str!("../../../../plugins/nuit-bleue/theme.txt").into(),
        ..Preset::default()
    };
    juger(&preset).expect("l'exemple");
}

#[test]
fn plugin_5_le_resume_dit_la_commande_que_lance_chaque_raccourci() {
    let paquet = Paquet {
        preset: Preset {
            nom: "n".into(),
            raccourcis: "# mes accords\nCtrl+L  ouvrir\n".into(),
            theme: "# bleu\nbg_panel #101018\n".into(),
            disposition: String::new(),
        },
        source: source("https://github.com/moi/themes"),
        empreinte: SHA.into(),
    };
    let resume = paquet.resume();
    let nom = Commande::de_l_id("ouvrir").expect("commande").nom();
    assert!(resume.contains(&format!("Ctrl+L : {nom}")), "{resume}");
    assert!(resume.contains("Couleurs changées : 1. Tiroirs déplacés : 0."));
    assert!(resume.contains("moi/themes, au commit 0123456789ab"));
}

#[test]
fn plugin_6_l_installation_dit_son_origine_et_n_ecrase_rien() {
    let dossier = std::env::temp_dir().join(format!("glucose-plugin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    let mut paquet = Paquet {
        preset: Preset {
            nom: "nuit".into(),
            theme: "bg_panel #101018\n".into(),
            ..Preset::default()
        },
        source: source("https://github.com/moi/themes"),
        empreinte: SHA.into(),
    };
    paquet.installer(&dossier).expect("installe");
    let origine = std::fs::read_to_string(dossier.join("nuit").join(ORIGINE)).expect("origine");
    assert!(origine.contains(SHA) && origine.contains("github.com/moi/themes"));
    paquet.preset.theme = "bg_panel #000000\n".into();
    assert!(paquet.installer(&dossier).is_err());
    let theme = std::fs::read_to_string(dossier.join("nuit").join(crate::theme::FICHIER));
    assert_eq!(theme.expect("theme"), "bg_panel #101018\n");
    let _ = std::fs::remove_dir_all(&dossier);
}

#[test]
fn plugin_7_la_liste_retire_et_remplace_sans_toucher_aux_presets_a_la_main() {
    let dossier = std::env::temp_dir().join(format!("glucose-plugin-liste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    let mut paquet = Paquet {
        preset: Preset {
            nom: "nuit".into(),
            theme: "bg_panel #101018\n".into(),
            ..Preset::default()
        },
        source: source("https://github.com/moi/themes/tree/v1/nuit"),
        empreinte: SHA.into(),
    };
    paquet.installer(&dossier).expect("installe");
    // Un preset écrit à la main n'est pas un plugin : ni listé, ni retirable.
    let main = Preset {
        nom: "mien".into(),
        ..Preset::default()
    };
    main.enregistrer(&dossier).expect("le sien");
    let liste = installes(&dossier);
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].nom, "nuit");
    assert_eq!(liste[0].source.reference.as_deref(), Some("v1"));
    assert_eq!(liste[0].source.dossier, "nuit");
    assert_eq!(liste[0].empreinte, SHA);
    assert!(retirer(&dossier, "mien").is_err());
    assert!(dossier.join("mien").exists());
    // Remplacer : la nouvelle version prend la place, l'ancienne ne reste nulle part.
    paquet.preset.theme = "bg_panel #000000\n".into();
    paquet.remplacer(&dossier).expect("remplace");
    let theme = std::fs::read_to_string(dossier.join("nuit").join(crate::theme::FICHIER));
    assert_eq!(theme.expect("theme"), "bg_panel #000000\n");
    assert!(!dossier.join(".ancien-nuit").exists());
    assert_eq!(crate::presets::connus(&dossier).len(), 4);
    retirer(&dossier, "nuit").expect("retire");
    assert!(installes(&dossier).is_empty() && !dossier.join("nuit").exists());
    assert!(paquet.remplacer(&dossier).is_err());
    let _ = std::fs::remove_dir_all(&dossier);
}

#[test]
fn plugin_9_une_origine_ecrite_a_la_main_ne_choisit_pas_l_adresse() {
    let bon = format!("https://github.com/moi/themes\ndossier nuit\nreference v1\ncommit {SHA}\n");
    assert!(Installe::lire("nuit", &bon).is_some());
    for mal in [
        bon.replace("reference v1", "reference ../../orgs/x"),
        bon.replace("reference v1", "reference a/b"),
        bon.replace("dossier nuit", "dossier ../nuit"),
        bon.replace(SHA, "pas-une-empreinte"),
        bon.replace(
            "https://github.com/moi/themes",
            "https://exemple.org/moi/themes",
        ),
    ] {
        assert!(Installe::lire("nuit", &mal).is_none(), "{mal}");
    }
}

/// **Le plus dur** : des adresses et des origines de n'importe quelle forme (octets de contrôle,
/// Unicode, `..`, très longues) ne font jamais paniquer, et ce qui est accepté ne contient que des
/// morceaux sûrs — jamais un `..`, une barre inverse ou un caractère de contrôle.
#[test]
fn plugin_10_des_entrees_hostiles_ne_font_jamais_paniquer() {
    let alphabet: Vec<&str> = vec![
        "https://github.com/",
        "a",
        "Z",
        "9",
        "-",
        "_",
        ".",
        "..",
        "/",
        "\\",
        "tree",
        "?",
        "#",
        "%2e",
        "é",
        "\u{0}",
        "\n",
        " ",
        "é\u{301}",
        "\u{202e}",
        "commit ",
        "dossier ",
        "reference ",
    ];
    let mut graine: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut suivant = move || {
        graine = graine
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (graine >> 33) as usize
    };
    let mut acceptees = 0;
    for _ in 0..20_000 {
        let n = 1 + suivant() % 4;
        let debut = if suivant() % 2 == 0 {
            "https://github.com/"
        } else {
            ""
        };
        let corps: Vec<String> = (0..n)
            .map(|_| alphabet[suivant() % alphabet.len()].to_string())
            .collect();
        let texte = format!("{debut}{}", corps.join("/"));
        if let Ok(s) = lire_l_adresse(&texte) {
            acceptees += 1;
            let tout = format!(
                "{}/{}/{}/{}",
                s.compte,
                s.depot,
                s.reference.clone().unwrap_or_default(),
                s.dossier
            );
            assert!(
                !tout.contains("..") && !tout.contains('\\') && !tout.chars().any(char::is_control),
                "{texte:?}"
            );
        }
        if let Some(i) = Installe::lire("x", &texte) {
            let d = &i.source.dossier;
            assert!(!d.contains("..") && !d.contains('\\'), "{texte:?}");
        }
    }
    assert!(
        acceptees > 100,
        "le test n'atteint pas ce qu'il garde : {acceptees}"
    );
}
