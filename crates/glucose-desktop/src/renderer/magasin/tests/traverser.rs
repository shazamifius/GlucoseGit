//! **Traverser mille photos puis s'arrêter** (🐞 394) : seul ce que l'écran montre se décode.

use super::super::*;

/// Une image du rendu qui montre ces photos-là. Aucun ouvrier : ce qui attend reste à regarder.
fn montrer(magasin: &mut Magasin, photos: std::ops::Range<usize>) {
    magasin.ouvrir();
    for i in photos {
        assert!(!magasin.reclamer(&photo(i), 100.0));
    }
    magasin.fermer();
}

fn photo(i: usize) -> String {
    format!("/nulle-part/photo-{i}.jpg")
}

fn sans_ouvriers() -> Magasin {
    let mut magasin = Magasin::nouveau();
    magasin.atelier = Atelier::sans_ouvriers();
    magasin
}

#[test]
fn test_394_ce_qu_on_a_seulement_survole_ne_se_decode_plus() {
    let mut magasin = sans_ouvriers();
    for debut in 0..1_000 {
        montrer(&mut magasin, debut..debut + 9);
    }
    assert_eq!(magasin.en_travail(), 9, "l'écran n'attend que ses photos");
    assert!((999..1_008).all(|i| magasin.atelier.en_cours(&photo(i))));
    // On revient en arrière : ce qui avait été oublié se redemande.
    montrer(&mut magasin, 500..509);
    assert_eq!(magasin.en_travail(), 9);
    assert!((500..509).all(|i| magasin.atelier.en_cours(&photo(i))));
}

#[test]
fn test_394_l_ordre_des_photos_qui_restent_a_l_ecran_ne_bouge_pas() {
    let mut magasin = sans_ouvriers();
    montrer(&mut magasin, 0..6);
    montrer(&mut magasin, 3..9);
    let attendues: Vec<String> = (3..9).map(photo).collect();
    assert_eq!(magasin.atelier.a_decoder(), attendues);
}

/// Une image reconduite reprend ce que la précédente a réclamé : elle n'oublie rien.
#[test]
fn test_394_une_image_reconduite_garde_ce_qui_attend() {
    let mut magasin = sans_ouvriers();
    montrer(&mut magasin, 0..9);
    for _ in 0..3 {
        magasin.ouvrir();
        magasin.reconduire();
        magasin.fermer();
    }
    assert_eq!(magasin.en_travail(), 9);
}

/// « Ranger par la couleur » lit des photos hors de l'écran : il les redemande à chaque image, et
/// elles se décodent.
#[test]
fn test_394_une_couleur_demandee_hors_de_l_ecran_se_decode_quand_meme() {
    let mut magasin = sans_ouvriers();
    for _ in 0..3 {
        assert!(matches!(magasin.moyenne(&photo(77)), Moyenne::EnChemin));
        montrer(&mut magasin, 0..2);
    }
    assert!(magasin.atelier.en_cours(&photo(77)));
    montrer(&mut magasin, 0..2);
    assert!(
        !magasin.atelier.en_cours(&photo(77)),
        "plus personne n'en veut"
    );
}
