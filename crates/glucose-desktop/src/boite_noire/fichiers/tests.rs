//! Les fichiers du journal technique, lisibles (fiche 58) — dans des dossiers d'épreuve, jamais
//! celui de l'utilisateur.

use super::*;
use crate::epreuve::Dossier;
use std::collections::{BTreeMap, BTreeSet};

/// **Un nom se lit** : une date, une heure, le processus, et `.txt` — et il se relit.
#[test]
fn test_un_nom_de_session_se_lit_et_se_relit() {
    let nom = nom_de_session(1_791_477_194_257, 16_656);
    assert!(nom.ends_with(" (16656).txt"), "{nom}");
    assert!(nom.starts_with("2026-10-0"), "{nom}");
    assert!(nom.contains("m14"), "les secondes : {nom}");
    assert_eq!(processus_de(&nom), Some(16_656));
    for autre in [
        LISEZ_MOI,
        "carte.txt",
        "session-00000001791477194257-16656.jsonl",
        "notes (3).txt",
    ] {
        assert!(!est_une_session(autre), "{autre}");
    }
}

/// **La date universelle est exacte**, bissextiles comprises — confrontée à celle de Python.
#[test]
fn test_la_date_universelle_est_exacte() {
    let jour = |ms: u64| date_universelle(ms / 86_400_000);
    assert_eq!(jour(0), (1970, 1, 1));
    assert_eq!(jour(1_791_477_194_257), (2026, 10, 8));
    assert_eq!(jour(951_782_400_000), (2000, 2, 29));
    assert_eq!(jour(4_102_444_800_000), (2100, 1, 1));
}

/// **L'ancien dossier se range dans le nouveau, sans rien perdre** : son nom devient lisible,
/// ses octets ne changent pas, et sa clé — d'où le serveur tire l'identifiant — reste l'ancien
/// nom : une session déjà partie ne repart jamais. Le lisez-moi est posé.
#[test]
fn test_l_ancien_dossier_se_range_sans_rien_perdre() {
    let d = Dossier::nouveau("migrer");
    let ancien = d.join("boite-noire");
    std::fs::create_dir_all(&ancien).unwrap();
    let ancien_nom = "session-00000001791477194257-16656.jsonl";
    let texte =
        "{\"type\":\"debut\",\"epoque_ms\":1791477194257}\n{\"type\":\"fin\",\"instant_ms\":9}\n";
    std::fs::write(ancien.join(ancien_nom), texte).unwrap();
    std::fs::write(ancien.join("autre.txt"), "à garder").unwrap();

    let journal = preparer(&d).expect("préparé");
    assert_eq!(journal, d.join(DOSSIER));
    assert!(!ancien.exists(), "l'ancien dossier est parti");
    let lisible = journal.join(nom_de_session(1_791_477_194_257, 16_656));
    assert_eq!(
        std::fs::read_to_string(&lisible).unwrap(),
        texte,
        "les octets"
    );
    assert_eq!(
        std::fs::read_to_string(journal.join("autre.txt")).unwrap(),
        "à garder"
    );
    let nom = lisible.file_name().unwrap().to_string_lossy().into_owned();
    let debut = debut_du_fichier(&lisible).expect("son début");
    assert_eq!(cle(debut, processus_de(&nom).unwrap()), ancien_nom);
    assert_eq!(
        std::fs::read_to_string(journal.join(LISEZ_MOI)).unwrap(),
        TEXTE_DU_LISEZ_MOI
    );
}

/// **Quand les deux dossiers existent**, l'ancien se vide dans le nouveau, et rien ne s'écrase :
/// un nom déjà pris laisse l'ancien fichier où il est, et l'ancien dossier avec.
#[test]
fn test_les_deux_dossiers_se_rejoignent_sans_rien_ecraser() {
    let d = Dossier::nouveau("rejoindre");
    let (ancien, journal) = (d.join("boite-noire"), d.join(DOSSIER));
    std::fs::create_dir_all(&ancien).unwrap();
    std::fs::create_dir_all(&journal).unwrap();
    std::fs::write(ancien.join("a.txt"), "ancien a").unwrap();
    std::fs::write(ancien.join("b.txt"), "ancien b").unwrap();
    std::fs::write(journal.join("b.txt"), "nouveau b").unwrap();
    preparer(&d).expect("préparé");
    assert_eq!(
        std::fs::read_to_string(journal.join("a.txt")).unwrap(),
        "ancien a"
    );
    assert_eq!(
        std::fs::read_to_string(journal.join("b.txt")).unwrap(),
        "nouveau b"
    );
    assert_eq!(
        std::fs::read_to_string(ancien.join("b.txt")).unwrap(),
        "ancien b"
    );
}

/// Une ligne de chaque sorte que le journal sait écrire.
fn une_ligne_de_chaque_sorte() -> Vec<String> {
    use crate::boite_noire::enregistrement::{ligne_de_panique, ligne_de_plantage, Enregistrement};
    let tous = [
        Enregistrement::Debut {
            epoque_ms: 1,
            version: "2.0.2",
            systeme: "windows",
            architecture: "x86_64",
            demarrage_appareil_ms: Some(0),
        },
        Enregistrement::Precedente {
            instant_ms: 0,
            fin: "propre",
            appareil_redemarre: false,
            duree_ms: 1,
            batterie_pct: Some(1),
            en_charge: Some(true),
        },
        Enregistrement::Episode {
            instant_ms: 0,
            duree_ms: 1,
            geste: "zoomer",
            images: 1,
            median_us: 1,
            p99_us: 1,
            pire_us: 1,
            travail_us: (1, 1),
            retard_main_us: Some((1, 1)),
            frappe: Some(crate::boite_noire::enregistrement::Frappe {
                frappes: 1,
                median_us: 1,
                p99_us: 1,
                pire_us: 1,
                caracteres_max: 1,
            }),
        },
        Enregistrement::Machine {
            instant_ms: 0,
            batterie_pct: Some(1),
            en_charge: Some(false),
        },
        Enregistrement::Pire {
            instant_ms: 0,
            duree_us: 1,
            geste: "zoomer",
        },
        Enregistrement::Pave {
            instant_ms: 0,
            quoi: "contact",
            valeur: 0,
        },
        Enregistrement::Carte {
            instant_ms: 0,
            carte: crate::boite_noire::enregistrement::Carte {
                moteur: "gl",
                genre: "integree",
                fabricant: 1,
                modele: 0,
                plafond: 4096,
                presentation: Some("mailbox"),
                pilote: None,
            },
        },
        Enregistrement::Poste(crate::boite_noire::enregistrement::Poste {
            instant_ms: 0,
            geste: "zoomer",
            nom: "textures",
            median_us: 1,
            p99_us: 1,
        }),
        Enregistrement::ArrierePlan { instant_ms: 0 },
        Enregistrement::PremierPlan { instant_ms: 0 },
        Enregistrement::Memoire {
            instant_ms: 0,
            occupation: crate::boite_noire::enregistrement::Occupation {
                processus_mo: Some(1),
                carte_mo: Some(1),
                ..Default::default()
            },
        },
        Enregistrement::AlerteMemoire {
            instant_ms: 0,
            arriere_plan: true,
        },
        Enregistrement::Sortie {
            instant_ms: 0,
            fermeture: crate::boite_noire::sortie::Fermeture {
                raison: "memoire_basse",
                statut: None,
                importance: 100,
                pss_mo: 1,
                rss_mo: 1,
            },
        },
        Enregistrement::Reprise {
            instant_ms: 0,
            reprise: crate::boite_noire::enregistrement::Reprise {
                rouvert: "rien",
                brouillons: 0,
                tenus: 0,
                brouillons_mo: 0,
                images: 0,
                mo: 0,
                libre_mo: None,
                total_mo: None,
            },
        },
        Enregistrement::MiseAJour {
            instant_ms: 0,
            maj: crate::boite_noire::enregistrement::mise_a_jour::MiseAJour::etape(
                crate::boite_noire::enregistrement::mise_a_jour::Etape::AJour,
            ),
        },
        Enregistrement::Charge {
            instant_ms: 0,
            charge: crate::boite_noire::enregistrement::Charge {
                parts: crate::plateforme::charge::Parts {
                    machine_pct: Some(18),
                    processus_pct: None,
                    fil_pct: Some(97),
                },
                coeurs: 12,
                noeuds: 8000,
                visibles: 7421,
            },
        },
        Enregistrement::Travail {
            instant_ms: 0,
            quoi: crate::boite_noire::enregistrement::travail::Travail::SalleAttendue,
        },
        Enregistrement::Fin { instant_ms: 0 },
    ];
    let plantage = crate::boite_noire::plantage::Plantage {
        gel: false,
        module: Some("m.dll".into()),
        version_du_module: Some("1.0".into()),
        code: Some(1),
        decalage: Some(1),
    };
    let mut lignes: Vec<String> = tous.iter().map(Enregistrement::ligne).collect();
    lignes.push(ligne_de_panique(0, "src/ui.rs", 1, true));
    lignes.push(ligne_de_plantage(0, &plantage));
    lignes.push(crate::telemetrie::envoi::ligne_coupee(1, 1));
    lignes
}

/// Chaque sorte de ligne que le serveur accepte, et ses champs (`outils/telemetrie/src/valider.js`, `TYPES`) : il refuse tout
/// le reste, donc c'est ce qui part, exactement.
fn champs_du_serveur() -> BTreeMap<String, BTreeSet<String>> {
    let serveur = include_str!("../../../../../outils/telemetrie/src/valider.js");
    let debut = serveur
        .find("export const TYPES = {")
        .expect("la loi des types");
    let fin = debut + serveur[debut..].find("\n};").expect("sa fin");
    // Sans ses commentaires, la table n'est faite que de « sorte: { champ: "nature", … }, ».
    let table: String = serveur[debut..fin]
        .lines()
        .skip(1)
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect();
    table
        .split('}')
        .filter_map(|sorte| sorte.split_once(": {"))
        .map(|(nom, champs)| {
            let champs = (champs.split(',').filter_map(|c| c.split_once(':')))
                .map(|(champ, _)| champ.trim().to_string());
            let nom = nom.trim_start_matches([',', ' ']);
            (nom.to_string(), champs.collect())
        })
        .collect()
}

/// Les champs que cette section du lisez-moi explique : ses rangées, au même retrait, sous son trait.
fn champs_de_la_section(section: &str) -> BTreeSet<String> {
    let rangees = section
        .lines()
        .skip_while(|l| !l.starts_with("  ---"))
        .skip(1);
    rangees
        .take_while(|l| l.starts_with("  "))
        .filter_map(|l| l[2..].split(' ').next())
        .filter(|champ| !champ.is_empty())
        .map(str::to_string)
        .collect()
}

/// **Le lisez-moi dit tout ce qui part, et rien d'autre** : chaque sorte de ligne que le serveur accepte a sa section, et chacun
/// de ses champs sa rangée. La liste vient du serveur : écrite à la main ici, elle avait oublié les deux lignes de BOITE-ANDROID
/// (fiche 66), puis, son épisode n'ayant pas de frappe, les cinq champs de la frappe (🐞 442).
#[test]
fn test_le_lisez_moi_dit_chaque_champ_de_chaque_ligne() {
    use glucose_core::persist::tauri::json;
    let sections: Vec<&str> = TEXTE_DU_LISEZ_MOI.split("\ntype « ").skip(1).collect();
    let serveur = champs_du_serveur();
    for (sorte, champs) in &serveur {
        let section = sections
            .iter()
            .find(|s| s.starts_with(&format!("{sorte} »")))
            .unwrap_or_else(|| panic!("le lisez-moi n'a pas de section « {sorte} »"));
        assert_eq!(&champs_de_la_section(section), champs, "« {sorte} »");
    }
    assert_eq!(sections.len(), serveur.len(), "et pas une section de plus");
    let mut sortes = BTreeSet::new();
    for ligne in une_ligne_de_chaque_sorte() {
        let v = json::lire(ligne.trim()).expect("du JSON");
        let sorte = v.texte("type").expect("un type").to_string();
        let glucose_core::persist::tauri::Valeur::Carte(champs) = &v else {
            panic!("une ligne est un objet");
        };
        for champ in champs.keys().filter(|c| *c != "type") {
            assert!(
                serveur.get(&sorte).is_some_and(|s| s.contains(champ)),
                "« {sorte} » : le serveur refuserait le champ {champ}"
            );
        }
        sortes.insert(sorte);
    }
    let attendues: BTreeSet<String> = serveur.into_keys().collect();
    assert_eq!(sortes, attendues, "les sortes que le serveur accepte");
}

/// **Les répétitions de la bascule plantent leur témoin dans le dossier de Glucose** : le
/// renommage l'avait laissé dans l'ancien, que la migration rangeait — la CI l'a vu tomber.
#[test]
fn test_les_repetitions_plantent_dans_le_dossier_du_journal() {
    let windows = include_str!("../../../../../outils/installeur/commun.ps1");
    let linux = include_str!("../../../../../outils/paquets/une_forme.sh");
    for (nom, script) in [("commun.ps1", windows), ("une_forme.sh", linux)] {
        assert!(
            script.contains(DOSSIER),
            "{nom} ne plante rien dans {DOSSIER}"
        );
        assert!(
            !script.contains(ANCIEN_DOSSIER),
            "{nom} plante encore dans l'ancien dossier"
        );
    }
}

/// **Les répétitions plantent l'aperçu témoin dans le dossier de la version courante** : une
/// version qui change retire le dossier d'avant au lancement (c'est un cache) — et le témoin de
/// `apercus/v2`, oublié quand les aperçus sont passés en version 3 (MOYENNE-1), a fait tomber
/// la répétition de la bascule sur GitHub (fiche 63). Ici, l'épreuve tombe d'abord.
#[test]
fn test_les_repetitions_plantent_l_apercu_dans_la_version_courante() {
    let version = crate::renderer::apercu::VERSION;
    let windows = include_str!("../../../../../outils/installeur/commun.ps1");
    let linux = include_str!("../../../../../outils/paquets/une_forme.sh");
    for (nom, script, chemin) in [
        ("commun.ps1", windows, format!("\\apercus\\v{version}\\")),
        ("une_forme.sh", linux, format!("/apercus/v{version}/")),
    ] {
        assert!(
            script.contains(&chemin),
            "{nom} ne plante pas son aperçu témoin dans {chemin}"
        );
    }
}
