//! RESERVE-1 : ce qu'une autre version a écrit dans un nœud revient tel quel, et ne coûte rien à qui n'en porte pas.

use super::*;
use crate::persist::{decode, encode, histoire, SCHEMA_ECRIT_AU_MOINS};
use crate::store::journal::{Edit, Slot, Transaction};
use crate::types::{Annotation, AssetStore, BoardImage, Project};

fn champ(nom: &str, garde: u8, valeur: &[u8]) -> Inconnu {
    Inconnu {
        nom: nom.into(),
        garde,
        valeur: valeur.to_vec(),
    }
}

fn reserve() -> Reserve {
    Reserve::de(vec![
        champ("traduction", 1, "Hello".as_bytes()),
        champ("exemple.org/vu", 0, &[0, 255, 7]),
        champ("d'après-demain", 200, &[]),
    ])
}

/// Une image et les quatre sortes, sans réserve.
fn document() -> Project {
    let mut p = Project::new("réserve");
    let b = &mut p.boards[0];
    b.images.push(BoardImage::new("i", 0.0, 0.0, 10.0, 10.0));
    b.annotations = vec![
        Annotation::text("t", 0.0, 0.0, "Bonjour"),
        Annotation::sticky("s", 0.0, 0.0, "Un post-it"),
        Annotation::arrow("f", 0.0, 0.0, 5.0, 5.0),
        Annotation::membrane("m", 0.0, 0.0, 50.0, 50.0),
    ];
    p
}

/// **Lui seul fait monter au schéma 17** : un document sans réserve s'écrit encore pour la beta.6. Et chaque sorte de nœud rend
/// la sienne, du document comme d'un instantané.
#[test]
fn reserve_1_chaque_sorte_de_noeud_rend_la_sienne() {
    let relu = |p: &Project| decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(
        relu(&document()).manifest.document_version,
        SCHEMA_ECRIT_AU_MOINS
    );
    for k in 0..5 {
        let mut p = document();
        match k {
            0 => p.boards[0].images[0].reserve = reserve(),
            _ => *p.boards[0].annotations[k - 1].reserve_mut() = reserve(),
        }
        let lu = relu(&p);
        assert_eq!(lu.manifest.document_version, RESERVE_DEPUIS, "nœud {k}");
        assert_eq!(lu.project, p, "nœud {k}");
        let octets = histoire::contenu_instantane(&p);
        assert_eq!(histoire::lire_instantane(&octets).expect("relu"), p);
    }
}

/// Un geste la porte aussi, avant comme après, l'après écrit en différence compris.
#[test]
fn reserve_1_un_geste_la_porte() {
    let avant = document().boards[0].annotations[0].clone();
    let mut apres = avant.clone();
    *apres.reserve_mut() = reserve();
    let g = histoire::geste::Geste {
        instant: 1,
        auteur: 2,
        transaction: Transaction {
            edits: vec![Edit::Annotation {
                board: "main".into(),
                slot: Slot::changed(0, apres, avant),
            }],
        },
    };
    let octets = histoire::contenu_geste(&g);
    assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), RESERVE_DEPUIS);
    assert_eq!(histoire::lire_geste(&octets).expect("relu"), g);
}

/// **Les octets, tels que `FORMAT.md` les dit** : qui écrit un lecteur d'après la page doit lire ceux-ci.
#[test]
fn reserve_1_les_octets_sont_ceux_de_la_page() {
    let mut w = Writer::new();
    write_reserve(
        &mut w,
        &Reserve::de(vec![champ("b", 1, &[9, 8]), champ("a", 0, &[])]),
    );
    let octets = w.into_bytes();
    // La longueur ; deux champs ; « a », tient seul, rien ; « b », tient au contenu, deux octets.
    assert_eq!(
        octets,
        [11, 2, 1, b'a', 0, 0, 1, b'b', 1, 2, 9, 8][..],
        "la forme est gelée"
    );
    let mut r = Reader::new(&octets);
    assert_eq!(
        read_reserve(&mut r, RESERVE_DEPUIS)
            .expect("lue")
            .champs()
            .len(),
        2
    );
    r.finish().expect("tout est lu");
    // Avant le 17, pas un octet n'est à elle.
    let mut r = Reader::new(&octets);
    assert!(read_reserve(&mut r, RESERVE_DEPUIS - 1)
        .expect("rien")
        .est_vide());
    assert_eq!(r.position(), 0);
    // Vide, un seul octet nul.
    let mut w = Writer::new();
    write_reserve(&mut w, &Reserve::default());
    assert_eq!(w.into_bytes(), [0]);
}

/// Une réserve abîmée est une erreur, jamais une réserve à moitié lue.
#[test]
fn reserve_1_une_reserve_abimee_est_refusee() {
    for (quoi, octets) in [
        (
            "des noms en désordre",
            &[9, 2, 1, b'b', 0, 0, 1, b'a', 0, 0][..],
        ),
        (
            "deux fois le même nom",
            &[9, 2, 1, b'a', 0, 0, 1, b'a', 0, 0][..],
        ),
        ("un octet de trop", &[6, 1, 1, b'a', 0, 0, 0][..]),
        ("plus longue que le fichier", &[9, 1, 1, b'a', 0, 0][..]),
        ("un champ coupé", &[4, 1, 1, b'a', 0][..]),
    ] {
        let mut r = Reader::new(octets);
        assert!(read_reserve(&mut r, RESERVE_DEPUIS).is_err(), "{quoi}");
    }
}
