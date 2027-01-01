//! **MEMOIRE-5 — derrière une autre application, ce que l'écran ne montrait pas se rend pour de bon** (fiche 720).

use super::super::*;
use super::etages::{arrivee, grande_photo, montree_a, natif, une_image};

/// La photo à cent pixels, son original offert au système : ce qu'un téléphone tient en quittant Glucose.
fn montree_en_petit(nom: &str) -> (Magasin, String, Vec<u8>) {
    let src = grande_photo(nom);
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    une_image(&mut magasin, montree_a(600.0, &src));
    let original = natif(&magasin, &src);
    // Lire l'original l'a voulu : une image de plus l'oublie, puis il s'offre.
    for _ in 0..3 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Offert);
    (magasin, src, original)
}

/// **Rien d'offert ne reste, et ce que l'écran montrait n'a pas bougé** : tenu avant, tenu après, sans rien redemander.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_5_ce_que_l_ecran_ne_montrait_pas_se_rend() {
    let (mut magasin, src, _) = montree_en_petit("derriere-rend.png");
    let tenus = magasin.octets_en(Etat::Tenu);
    let offerts = magasin.octets_en(Etat::Offert);
    assert!(offerts > 0 && tenus > 0, "{offerts} offerts, {tenus} tenus");

    magasin.rendre_ce_que_l_ecran_ne_montre_pas();
    magasin.attendre_le_chantier();

    assert_eq!(
        magasin.octets_en(Etat::Offert),
        0,
        "tout l'offert est rendu"
    );
    assert_eq!(magasin.octets_en(Etat::Perdu), offerts, "et rien d'autre");
    assert_eq!(magasin.octets_en(Etat::Tenu), tenus, "le montré reste");
    let voulu = magasin.cache[&src].pyramide.rang_pour(100.0);
    assert_eq!(magasin.cache[&src].pyramide.etat(voulu), Etat::Tenu);
}

/// **Au retour, l'original redemandé revient, le même au pixel près** — et en attendant, un plus petit se montre.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_5_au_retour_l_original_se_redecode() {
    let (mut magasin, src, original) = montree_en_petit("derriere-retour.png");
    magasin.rendre_ce_que_l_ecran_ne_montre_pas();

    magasin.ouvrir();
    magasin.recolter();
    magasin.reclamer(&src, 512.0);
    let attente = magasin.cache[&src].pyramide.meilleur_pour(600.0);
    assert!(
        attente.is_some_and(|(f, _)| f > 1),
        "un plus petit en attendant"
    );
    magasin.fermer();
    for _ in 0..1000 {
        magasin.attendre_le_chantier();
        une_image(&mut magasin, montree_a(600.0, &src));
        if magasin.cache[&src].pyramide.etat(0) == Etat::Tenu {
            break;
        }
    }
    assert!(natif(&magasin, &src) == original, "le même original");
}

/// **Un niveau rendu que l'écran ne demande pas ne se réexamine pas à chaque image** (PHOTO-1) : le téléphone de qui a quitté
/// Glucose une fois paierait sinon cet examen pour chaque photo montrée, jusqu'à la fermeture.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_5_un_niveau_rendu_ne_se_reexamine_pas() {
    let (mut magasin, src, _) = montree_en_petit("derriere-reglee.png");
    magasin.rendre_ce_que_l_ecran_ne_montre_pas();
    let numero = magasin.cache.numero(&src);
    magasin.remettre_a_revoir(numero); // un niveau rentré d'un ouvrier, par exemple
    for _ in 0..3 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    assert_eq!(
        magasin.cache[&src].pyramide.etat(0),
        Etat::Perdu,
        "personne ne le veut"
    );
    assert!(
        magasin.cache[&src].reglee.is_some(),
        "rien à faire : réglée"
    );
}
