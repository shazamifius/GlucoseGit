use super::*;
use crate::commandes::Commande;

fn dossier(nom: &str) -> std::path::PathBuf {
    let ici = std::env::temp_dir().join(format!("glucose-presets-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    ici
}

/// **Glucose porte deux presets** : le sien, sans couche, et PureRef, dont chaque ligne se lit et
/// nomme une commande que Glucose connaît.
#[test]
fn glucose_porte_le_sien_et_pureref() {
    let ici = dossier("integres");
    let connus = connus(&ici.join("absent"));
    let noms: Vec<&str> = connus.iter().map(|p| p.nom.as_str()).collect();
    assert_eq!(noms, [GLUCOSE, "PureRef"]);
    assert_eq!(connus[0], Preset::de_glucose());
    let (couche, fautes) = glucose_core::raccourcis::Couche::lire("preset", &connus[1].raccourcis);
    assert!(fautes.is_empty(), "{fautes:?}");
    let ids: Vec<&str> = couche.commandes().collect();
    assert!(ids.len() >= 10, "{ids:?}");
    for id in ids {
        assert!(Commande::de_l_id(id).is_some(), "« {id} » inconnue");
    }
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Les siens viennent après, dans l'ordre de leur nom** ; un des siens qui porte le nom d'un
/// de Glucose le remplace. Une couche absente est vide.
#[test]
fn les_siens_apres_et_le_sien_remplace() {
    let ici = dossier("siens");
    for (nom, fichier, texte) in [
        ("Zed", "theme.txt", "bg_canvas #102030\n"),
        ("Atelier", "disposition.txt", "time-machine droite\n"),
        ("PureRef", "raccourcis.txt", "Ctrl+L tout-cadrer\n"),
    ] {
        std::fs::create_dir_all(ici.join(nom)).expect("son dossier");
        std::fs::write(ici.join(nom).join(fichier), texte).expect("sa couche");
    }
    std::fs::write(ici.join("pas-un-dossier.txt"), "").expect("un fichier");
    let connus = connus(&ici);
    let noms: Vec<&str> = connus.iter().map(|p| p.nom.as_str()).collect();
    assert_eq!(noms, [GLUCOSE, "Atelier", "PureRef", "Zed"]);
    assert_eq!(connus[1].disposition, "time-machine droite\n");
    assert_eq!(connus[1].raccourcis, "");
    assert_eq!(connus[2].raccourcis, "Ctrl+L tout-cadrer\n", "le sien");
    let _ = std::fs::remove_dir_all(&ici);
}

/// **PRESET-3 — enregistrer un preset** : son dossier et ses trois couches, relus tels quels ; un
/// nom qui ne nomme pas un dossier, ou déjà pris par un des siens, est refusé sans rien écrire.
#[test]
fn preset_3_enregistrer() {
    let ici = dossier("enregistrer");
    let neuf = Preset {
        nom: "Neuf".into(),
        raccourcis: "Ctrl+L        ouvrir\n".into(),
        theme: "bg_canvas #102030\n".into(),
        disposition: String::new(),
    };
    let chemin = neuf.enregistrer(&ici).expect("écrit");
    assert_eq!(chemin, ici.join("Neuf"));
    assert!(
        chemin.join(crate::dock::disposition::FICHIER).exists(),
        "même vide"
    );
    let relu = connus(&ici).into_iter().find(|p| p.nom == "Neuf");
    assert_eq!(relu.as_ref(), Some(&neuf));
    let encore = Preset {
        theme: "bg_canvas #ffffff\n".into(),
        ..neuf.clone()
    };
    assert!(encore.enregistrer(&ici).is_err(), "déjà pris");
    let relu = connus(&ici).into_iter().find(|p| p.nom == "Neuf");
    assert_eq!(relu, Some(neuf), "rien n'est récrit");
    for faux in ["", " Neuf", "a/b", "a\\b", "..", ".cache", "a:b", "fin."] {
        let p = Preset {
            nom: faux.into(),
            ..Preset::default()
        };
        assert!(p.enregistrer(&ici).is_err(), "« {faux} »");
    }
    let dossiers = std::fs::read_dir(&ici).expect("lu").count();
    assert_eq!(dossiers, 1, "aucun dossier de plus");
    let _ = std::fs::remove_dir_all(&ici);
}
