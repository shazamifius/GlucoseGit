//! **Enjamber une entrée abîmée** (le chef, 11/12 7 h 58 ; fiche 328) : un octet changé à
//! n'importe quelle place du premier geste — son contenu, sa somme, sa nature, sa longueur —,
//! suivi d'un instantané, et le fichier s'ouvre dans le même état que sa copie intacte.

use super::super::{contenu_geste, contenu_instantane, nature, Chaine, Geste, ENTETE};
use super::{etat_au_geste, ouvrir, Ouvert};
use crate::store::Store;
use crate::types::{AssetStore, BoardImage};
use std::io::Cursor;

/// Un document : trois gestes, un instantané s'il le faut, un geste encore ; et les bornes de
/// la première entrée (son en-tête compris).
struct Doc {
    octets: Vec<u8>,
    premier: (usize, usize),
}

fn histoire(instantane: bool) -> Doc {
    let mut store = Store::new("abime");
    let b = store.project.active_board_id.clone();
    let mut octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let mut chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    let mut premier = None;
    for (k, x) in [0.0, 300.0, 600.0, 900.0].into_iter().enumerate() {
        if k == 3 && instantane {
            let i = chaine.encadrer(nature::INSTANTANE, &contenu_instantane(&store.project));
            octets.extend_from_slice(&i);
        }
        let mut image = BoardImage::new(format!("i{k}"), x, 10.0, 200.0, 150.0);
        image.src = Some(format!("objet:i{k}"));
        store.add_image(&b, image);
        for transaction in store.journal.prendre_les_ecrits() {
            let g = Geste {
                instant: 1_700_000_000_000 + k as i64,
                auteur: 0,
                transaction,
            };
            let debut = octets.len();
            octets.extend_from_slice(&chaine.encadrer(nature::GESTE, &contenu_geste(&g)));
            premier.get_or_insert((debut, octets.len()));
        }
    }
    Doc {
        octets,
        premier: premier.expect("un premier geste"),
    }
}

fn lu(octets: &[u8]) -> Ouvert {
    ouvrir(&mut Cursor::new(octets)).expect("le fichier s'ouvre")
}

/// **L'épreuve qui prouve tout** : chaque octet du premier geste, abîmé tour à tour ; suivi
/// d'un instantané, le fichier s'ouvre dans le même état final que sa copie intacte, chaque
/// geste à sa place. Seul un octet du contenu laisse une entrée abîmée — le premier geste ;
/// ailleurs (nature, réservés, longueur, somme), l'entrée revient entière.
#[test]
fn chaque_octet_du_premier_geste_abime_revient_au_meme_etat() {
    let doc = histoire(true);
    let intact = lu(&doc.octets);
    assert_eq!(intact.gestes.len(), 4);
    let (debut, fin) = doc.premier;
    for i in debut..fin {
        let mut abime = doc.octets.clone();
        abime[i] ^= 0x5A;
        let o = lu(&abime);
        let place = i - debut;
        assert_eq!(
            o.projet, intact.projet,
            "octet {place} : le même état final"
        );
        assert_eq!(o.gestes.len(), 4, "octet {place} : chaque geste à sa place");
        assert_eq!(o.fin_ignoree, 0, "octet {place} : rien mis de côté");
        assert_eq!(
            o.geste_en_echec, None,
            "octet {place} : l'instantané repart"
        );
        let attendu: &[Option<usize>] = if place >= ENTETE { &[Some(0)] } else { &[] };
        let abimees: Vec<_> = o.abimees.iter().map(|a| a.geste).collect();
        assert_eq!(abimees, attendu, "octet {place}");
    }
}

/// Sans instantané après lui, le rejeu s'arrête au geste abîmé : l'état d'avant lui, et les
/// gestes qui le suivent restent lus — dans le fichier et la réglette —, jamais rejoués à moitié.
/// La Time Machine ne passe pas par lui.
#[test]
fn sans_instantane_le_rejeu_s_arrete_au_geste_abime() {
    let doc = histoire(false);
    let mut abime = doc.octets.clone();
    abime[doc.premier.0 + ENTETE + 3] ^= 0x5A;
    let o = lu(&abime);
    assert_eq!(o.geste_en_echec, Some(0));
    assert_eq!(o.gestes.len(), 4, "tout ce qui suit est lu");
    assert_eq!(o.fin_ignoree, 0);
    let mut r = Cursor::new(&abime);
    let base = etat_au_geste(&mut r, &o, 0).expect("avant lui, le passé s'ouvre");
    assert_eq!(o.projet, base, "l'état d'avant l'abîmé");
    assert!(
        etat_au_geste(&mut r, &o, 2).is_err(),
        "après lui, inaccessible"
    );
}

/// **Le repli** : deux octets abîmés dans la longueur, rien n'est cherché plus loin — la suite
/// reste mise de côté, comme une fin déchirée ; et une fin déchirée reste une fin déchirée.
#[test]
fn deux_octets_de_la_longueur_ou_une_fin_dechiree_mettent_la_suite_de_cote() {
    let doc = histoire(true);
    let mut abime = doc.octets.clone();
    abime[doc.premier.0 + 4] ^= 0x5A;
    abime[doc.premier.0 + 5] ^= 0x5A;
    let o = lu(&abime);
    assert!(o.gestes.is_empty() && o.abimees.is_empty());
    assert_eq!(o.fin_ignoree, (abime.len() - doc.premier.0) as u64);

    let mut dechire = doc.octets.clone();
    dechire.truncate(dechire.len() - 5);
    let o = lu(&dechire);
    assert_eq!(
        o.gestes.len(),
        3,
        "le dernier geste, déchiré, n'est pas cru"
    );
    assert!(o.abimees.is_empty() && o.fin_ignoree > 0);
}
