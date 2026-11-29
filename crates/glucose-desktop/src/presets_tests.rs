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
