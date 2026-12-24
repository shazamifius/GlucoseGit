//! INVARIANT PERSIST-3 — un fichier abîmé est détecté, jamais accepté en silence.
//!
//! Ces tests attaquent le conteneur `.glucose` v2 par tous les bouts : troncature, somme de
//! contrôle falsifiée, signature étrangère, numéro de version hors de portée, section absente.
//! Aucun ne doit paniquer ; chacun doit rendre un message qui dit à l'utilisateur quoi faire.

use glucose_core::persist::{self, container, manifest};
use glucose_core::types::{Annotation, AssetStore, Board, BoardImage, Project};

fn small_project() -> Project {
    let mut project = Project::new("conteneur");
    let mut board = Board::new("b", "B");
    board.images = vec![BoardImage::new("img-1", 1.0, 2.0, 3.0, 4.0)];
    project.boards = vec![board];
    project.active_board_id = "b".into();
    project
}

fn message_of(file: &[u8]) -> String {
    persist::decode(file)
        .expect_err("ce fichier ne doit pas être accepté")
        .to_string()
}

// ── Troncature ──────────────────────────────────────────────────────────────

#[test]
fn test_a_file_truncated_in_its_payload_is_rejected() {
    let file = persist::encode(&small_project(), &AssetStore::new(), 0);
    let cut = &file[..file.len() - 8];
    let msg = message_of(cut);
    assert!(msg.contains("tronqué"), "message inattendu : {msg}");
}

#[test]
fn test_a_file_truncated_inside_its_section_table_is_rejected() {
    let file = persist::encode(&small_project(), &AssetStore::new(), 0);
    let cut = &file[..container::HEADER_LEN + 10];
    let msg = message_of(cut);
    assert!(msg.contains("tronqué"), "message inattendu : {msg}");
}

#[test]
fn test_an_empty_file_is_rejected_without_panicking() {
    let msg = message_of(&[]);
    assert!(msg.contains("tronqué"), "message inattendu : {msg}");
}

#[test]
fn test_every_truncation_length_is_rejected_and_none_panics() {
    // Le cas réel de la coupure de courant : le fichier s'arrête à un offset quelconque.
    // Aucune longueur intermédiaire ne doit être acceptée, et aucune ne doit paniquer.
    let file = persist::encode(&small_project(), &AssetStore::new(), 0);
    for len in 0..file.len() {
        assert!(
            persist::decode(&file[..len]).is_err(),
            "un fichier de {len} octets sur {} a été accepté",
            file.len()
        );
    }
    assert!(
        persist::decode(&file).is_ok(),
        "le fichier complet doit passer"
    );
}

// ── Altération ──────────────────────────────────────────────────────────────

#[test]
fn test_a_flipped_bit_in_the_document_breaks_its_checksum() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    let last = file.len() - 1;
    file[last] ^= 0x01;
    let msg = message_of(&file);
    assert!(
        msg.contains("somme de contrôle"),
        "message inattendu : {msg}"
    );
}

#[test]
fn test_a_forged_checksum_in_the_table_is_detected() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    // Empreinte de la première entrée de table : octets 24..56 de l'entrée.
    file[container::HEADER_LEN + 24] ^= 0xff;
    let msg = message_of(&file);
    assert!(
        msg.contains("somme de contrôle"),
        "message inattendu : {msg}"
    );
}

#[test]
fn test_reserved_bytes_must_stay_zero() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    file[container::HEADER_LEN + 3] = 0x42;
    let msg = message_of(&file);
    assert!(msg.contains("réservés"), "message inattendu : {msg}");
}

#[test]
fn test_a_foreign_file_is_not_mistaken_for_a_project() {
    let msg = message_of(b"PK\x03\x04 ceci est une archive zip, pas un projet Glucose");
    assert!(msg.contains("signature"), "message inattendu : {msg}");
}

// ── Numéros de version ──────────────────────────────────────────────────────

#[test]
fn test_a_container_from_a_newer_glucose_says_to_update() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    file[8..10].copy_from_slice(&99u16.to_le_bytes());
    let msg = message_of(&file);
    assert!(msg.contains("v99"), "message inattendu : {msg}");
    assert!(
        msg.contains("mets Glucose à jour"),
        "message inattendu : {msg}"
    );
}

#[test]
fn test_a_v1_container_names_the_missing_importer() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    file[8..10].copy_from_slice(&1u16.to_le_bytes());
    let msg = message_of(&file);
    assert!(msg.contains("v1"), "message inattendu : {msg}");
    assert!(msg.contains("importeur"), "message inattendu : {msg}");
}

#[test]
fn test_unknown_header_flags_are_refused_rather_than_ignored() {
    let mut file = persist::encode(&small_project(), &AssetStore::new(), 0);
    file[10..12].copy_from_slice(&0b10u16.to_le_bytes());
    let msg = message_of(&file);
    assert!(msg.contains("fanions"), "message inattendu : {msg}");
}

#[test]
fn test_a_newer_document_schema_says_to_update() {
    // Conteneur v2 parfaitement valide, mais dont le manifeste annonce un schéma futur.
    let project = small_project();
    let future = manifest::Manifest {
        document_version: persist::DOCUMENT_VERSION + 7,
        project_name: project.name.clone(),
        saved_at: 0,
        assets: Vec::new(),
    };
    let file = container::assemble(&[
        container::Section {
            kind: container::KIND_MANIFEST,
            payload: manifest::encode(&future),
        },
        container::Section {
            kind: container::KIND_DOCUMENT,
            payload: persist::encode_document(&project),
        },
    ]);

    let msg = message_of(&file);
    assert!(msg.contains("schéma"), "message inattendu : {msg}");
    assert!(
        msg.contains("mets Glucose à jour"),
        "message inattendu : {msg}"
    );
}

// ── Sections ────────────────────────────────────────────────────────────────

#[test]
fn test_a_file_without_its_document_section_is_rejected() {
    let file = container::assemble(&[container::Section {
        kind: container::KIND_MANIFEST,
        payload: manifest::encode(&manifest::Manifest {
            document_version: persist::DOCUMENT_VERSION,
            project_name: "orphelin".into(),
            saved_at: 0,
            assets: Vec::new(),
        }),
    }]);
    let msg = message_of(&file);
    assert!(msg.contains("document"), "message inattendu : {msg}");
    assert!(msg.contains("absent"), "message inattendu : {msg}");
}

#[test]
fn test_a_journal_section_is_skipped_not_refused() {
    // Le journal incrémental du § 8 n'est pas livré. Un fichier écrit par une build qui
    // l'embarque doit malgré tout s'ouvrir ici, sans la reprise qu'il portait.
    let project = small_project();
    let file = container::assemble(&[
        container::Section {
            kind: container::KIND_MANIFEST,
            payload: manifest::encode(&manifest::Manifest {
                document_version: persist::DOCUMENT_VERSION,
                project_name: project.name.clone(),
                saved_at: 0,
                assets: Vec::new(),
            }),
        },
        container::Section {
            kind: container::KIND_DOCUMENT,
            payload: persist::encode_document(&project),
        },
        container::Section {
            kind: container::KIND_JOURNAL,
            payload: b"des commandes que cette version ne sait pas rejouer".to_vec(),
        },
    ]);

    let reloaded =
        persist::decode(&file).expect("le journal doit être ignoré, pas refuser le fichier");
    assert_eq!(reloaded.project, project);
}

#[test]
fn test_an_asset_announced_but_absent_is_reported_by_name() {
    let project = small_project();
    let file = container::assemble(&[
        container::Section {
            kind: container::KIND_MANIFEST,
            payload: manifest::encode(&manifest::Manifest {
                document_version: persist::DOCUMENT_VERSION,
                project_name: project.name.clone(),
                saved_at: 0,
                assets: vec![manifest::AssetEntry {
                    key: "C:/photos/disparue.png".into(),
                    digest: [3u8; 32],
                    size: 12,
                }],
            }),
        },
        container::Section {
            kind: container::KIND_DOCUMENT,
            payload: persist::encode_document(&project),
        },
    ]);

    let msg = message_of(&file);
    assert!(msg.contains("disparue.png"), "message inattendu : {msg}");
}

// ── Actifs adressés par contenu ─────────────────────────────────────────────

#[test]
fn test_a_duplicated_asset_writes_a_single_blob() {
    let mut assets = AssetStore::new();
    let picture = vec![0xAAu8; 4096];
    assets.insert("C:/photos/a.png", picture.clone());
    assets.insert("C:/photos/copie-de-a.png", picture.clone());
    assets.insert("D:/sauvegarde/a.png", picture);
    assets.insert("C:/photos/b.png", vec![0xBBu8; 2048]);

    let file = persist::encode(&small_project(), &assets, 0);
    assert_eq!(
        persist::asset_section_count(&file).expect("le conteneur doit se lire"),
        2,
        "3 clés portant les mêmes octets doivent partager une seule section"
    );

    // Le fichier reste plus petit que la somme naïve des quatre contenus.
    assert!(
        file.len() < 4096 * 3 + 2048,
        "la déduplication n'a pas réduit la taille du fichier ({} octets)",
        file.len()
    );

    let reloaded = persist::decode(&file).expect("relecture");
    assert_eq!(reloaded.assets.len(), 4, "les 4 clés doivent revenir");
    assert_eq!(
        reloaded.assets.get("C:/photos/a.png"),
        reloaded.assets.get("D:/sauvegarde/a.png")
    );
    // 🐞 302 : et ne tiennent la mémoire qu'une fois.
    let tenue = |cle| reloaded.assets.partager(cle).expect("là");
    assert!(std::sync::Arc::ptr_eq(
        &tenue("C:/photos/a.png"),
        &tenue("D:/sauvegarde/a.png")
    ));
    assert_eq!(
        reloaded.assets.get("C:/photos/b.png").map(<[u8]>::len),
        Some(2048)
    );
}

#[test]
fn test_assets_round_trip_byte_for_byte() {
    let mut assets = AssetStore::new();
    assets.insert("vide", Vec::new());
    assets.insert("octets", (0u8..=255).collect::<Vec<u8>>());
    assets.insert("clé accentuée é.png", vec![1, 2, 3]);

    let file = persist::encode(&small_project(), &assets, 42);
    let reloaded = persist::decode(&file).expect("relecture");
    assert_eq!(reloaded.assets, assets);
}

#[test]
fn test_an_asset_whose_bytes_were_swapped_is_detected() {
    let mut assets = AssetStore::new();
    assets.insert("photo", vec![7u8; 64]);
    let mut file = persist::encode(&small_project(), &assets, 0);
    let last = file.len() - 1;
    file[last] ^= 0xff;
    let msg = message_of(&file);
    assert!(
        msg.contains("somme de contrôle"),
        "message inattendu : {msg}"
    );
}

#[test]
fn test_every_flipped_bit_is_rejected_and_none_panics() {
    // Le cas réel d'un disque ou d'un transfert qui abîme un seul bit, n'importe où : le fichier
    // n'est jamais accepté en silence, et la lecture ne panique jamais.
    let file = persist::encode(&small_project(), &AssetStore::new(), 0);
    let mut acceptes = Vec::new();
    for octet in 0..file.len() {
        for bit in 0..8 {
            let mut abime = file.clone();
            abime[octet] ^= 1 << bit;
            if persist::decode(&abime).is_ok() {
                acceptes.push((octet, bit));
            }
        }
    }
    // Seule exception, voulue : le bit 0 de l'octet 8 fait passer la version 3 à 2, et une base
    // v2 se lit telle quelle (CONTAINER_VERSION : c'est une base v3 à l'histoire vide).
    acceptes.retain(|&position| position != (8, 0));
    assert!(
        acceptes.is_empty(),
        "{} bits retournés acceptés sur {} octets, dont {:?}",
        acceptes.len(),
        file.len(),
        &acceptes[..acceptes.len().min(12)]
    );
}

#[test]
fn test_every_flipped_bit_of_a_rich_project_never_panics_and_never_gives_an_invented_one() {
    // Le même disque abîmé, sur un projet qui porte une annotation de chaque sorte : le décodeur
    // de chacune est atteint. Aucun bit retourné ne fait paniquer ; ce qui est accepté est
    // exactement le projet d'origine (seule la version 3 lue comme 2 le laisse passer).
    let mut project = small_project();
    let b = &mut project.boards[0];
    b.annotations = vec![
        Annotation::text("t", 1.0, 2.0, "un **texte** é"),
        Annotation::sticky("s", 3.0, 4.0, "note"),
        Annotation::arrow("f", 0.0, 0.0, 50.0, 60.0),
        Annotation::membrane("m", 5.0, 6.0, 300.0, 200.0),
    ];
    let file = persist::encode(&project, &AssetStore::new(), 0);
    let attendu = persist::decode(&file).expect("intact").project;
    let mut inventes = Vec::new();
    for octet in 0..file.len() {
        for bit in 0..8 {
            let mut abime = file.clone();
            abime[octet] ^= 1 << bit;
            if let Ok(f) = persist::decode(&abime) {
                if f.project != attendu {
                    inventes.push((octet, bit));
                }
            }
        }
    }
    assert!(
        inventes.is_empty(),
        "{} projets inventés sur {} octets, dont {:?}",
        inventes.len(),
        file.len(),
        &inventes[..inventes.len().min(12)]
    );
}

#[test]
fn test_every_flipped_bit_of_a_raw_document_never_panics_in_its_decoders() {
    // Un autre appareil (ou un fichier qui garde sa somme de contrôle) peut apporter un document
    // bien emballé aux octets quelconques : sans la somme de contrôle pour l'arrêter, ce sont les
    // décodeurs eux-mêmes qui doivent tenir. Chaque bit, un à un : jamais de panique ; ce qui
    // se lit se réécrit et se relit pareil.
    let mut project = small_project();
    let b = &mut project.boards[0];
    b.annotations = vec![
        Annotation::text("t", 1.0, 2.0, "un **texte** é"),
        Annotation::sticky("s", 3.0, 4.0, "note"),
        Annotation::arrow("f", 0.0, 0.0, 50.0, 60.0),
        Annotation::membrane("m", 5.0, 6.0, 300.0, 200.0),
    ];
    let octets = persist::encode_document(&project);
    let mut lus = 0usize;
    for octet in 0..octets.len() {
        for bit in 0..8 {
            let mut abime = octets.clone();
            abime[octet] ^= 1 << bit;
            if let Ok(p) = persist::decode_document(&abime) {
                lus += 1;
                let relu = persist::decode_document(&persist::encode_document(&p));
                assert!(
                    relu.as_ref().is_ok_and(|r| *r == p),
                    "le bit {bit} de l'octet {octet} se lit mais ne se relit pas pareil"
                );
            }
        }
    }
    // Chaque octet remplacé par une valeur de bord (zéro, tout à un, le plus grand signé, le
    // premier bit d'un varint) : les longueurs et les genres sont atteints d'un coup.
    for octet in 0..octets.len() {
        for valeur in [0x00u8, 0xFF, 0x7F, 0x80] {
            let mut abime = octets.clone();
            abime[octet] = valeur;
            let _ = persist::decode_document(&abime);
        }
    }
    for n in 0..octets.len() {
        assert!(
            persist::decode_document(&octets[..n]).is_err(),
            "un document coupé à {n} octets sur {} a été accepté",
            octets.len()
        );
    }
    assert!(
        lus > 50,
        "seulement {lus} documents abîmés relus : tourne à vide"
    );
}

// ── Le conteneur nu (assemble / parse / require) ────────────────────────────

#[test]
fn test_a_header_alone_is_a_valid_empty_container() {
    let file = container::assemble(&[]);
    assert_eq!(file.len(), container::HEADER_LEN);
    assert!(container::parse(&file).expect("en-tête seul").is_empty());
}

#[test]
fn test_a_table_ending_exactly_at_the_end_of_the_file_is_accepted() {
    let section = container::Section {
        kind: container::KIND_ASSET,
        payload: Vec::new(),
    };
    let file = container::assemble(&[section]);
    assert_eq!(file.len(), container::HEADER_LEN + container::ENTRY_LEN);
    assert_eq!(container::parse(&file).expect("table pile").len(), 1);
}

const NATURES: [(u8, &str); 4] = [
    (container::KIND_MANIFEST, "le manifeste"),
    (container::KIND_DOCUMENT, "le document"),
    (container::KIND_ASSET, "un actif"),
    (container::KIND_JOURNAL, "le journal"),
];

#[test]
fn test_a_bad_checksum_names_the_kind_of_the_damaged_section() {
    for (kind, name) in NATURES {
        let mut file = container::assemble(&[container::Section {
            kind,
            payload: vec![7; 4],
        }]);
        let last = file.len() - 1;
        file[last] ^= 1;
        let msg = container::parse(&file)
            .expect_err("somme fausse")
            .to_string();
        assert!(msg.contains(name), "{name} absent de : {msg}");
    }
}

#[test]
fn test_require_picks_the_asked_kind_and_names_the_missing_one() {
    for (kind, name) in NATURES {
        let others: Vec<_> = NATURES
            .iter()
            .filter(|(k, _)| *k != kind)
            .map(|(k, _)| container::Section {
                kind: *k,
                payload: vec![*k],
            })
            .collect();
        let file = container::assemble(&others);
        let sections = container::parse(&file).expect("intègre");
        let msg = container::require(&sections, kind)
            .expect_err("absente")
            .to_string();
        assert!(msg.contains(name), "{name} absent de : {msg}");
        for (other, _) in NATURES.iter().filter(|(k, _)| *k != kind) {
            let found = container::require(&sections, *other).expect("présente");
            assert_eq!(found.kind, *other);
            assert_eq!(found.payload, [*other]);
        }
    }
}

/// 🐞 302 — **deux sections ne se posent pas sur les mêmes octets** : mille entrées de table feraient relire mille fois la
/// même image.
#[test]
fn sections_302_deux_sections_ne_se_recouvrent_pas() {
    let section = |octets: &[u8]| container::Section {
        kind: container::KIND_ASSET,
        payload: octets.to_vec(),
    };
    let mut file = container::assemble(&[section(&[7; 64]), section(&[7; 64])]);
    assert_eq!(container::parse(&file).expect("côte à côte").len(), 2);
    let entree = |i: usize| container::HEADER_LEN + i * container::ENTRY_LEN;
    let premiere = file[entree(0)..entree(1)].to_vec();
    file[entree(1)..entree(2)].copy_from_slice(&premiere);
    let refus = container::parse(&file).expect_err("la même deux fois");
    assert!(refus.to_string().contains("ce qui le précède"), "{refus}");
}
