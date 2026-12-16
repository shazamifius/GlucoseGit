//! **🐞 156 : une bombe de décompression ne fait pas tomber l'import** (fiche 391). Les flux se
//! forgent à la main (le noyau n'a aucune dépendance) : des blocs stockés pour le budget, et un
//! bloc à codes fixes fait de copies de 258 octets pour la vraie bombe — 13 bits en rendent 258.

use super::operations::{spec, Colonnes, BIT_DEFLATE};
use super::{lire, Budget, DILATATION_MAX, MAGIE};

/// Un flux DEFLATE d'un seul bloc stocké : `n` fois l'octet 7.
fn stocke(n: u16) -> Vec<u8> {
    let mut f = vec![0x01, n as u8, (n >> 8) as u8, !n as u8, !(n >> 8) as u8];
    f.extend(std::iter::repeat_n(7u8, usize::from(n)));
    f
}

/// Les bits d'un flux, du poids faible au poids fort ; un code de Huffman s'écrit, lui, de son
/// bit de poids fort à son bit de poids faible (RFC 1951 § 3.1.1).
#[derive(Default)]
struct Ecrivain {
    octets: Vec<u8>,
    n: usize,
}

impl Ecrivain {
    fn bit(&mut self, b: u32) {
        if self.n.is_multiple_of(8) {
            self.octets.push(0);
        }
        *self.octets.last_mut().expect("un octet") |= ((b & 1) as u8) << (self.n % 8);
        self.n += 1;
    }

    fn valeur(&mut self, v: u32, largeur: u32) {
        (0..largeur).for_each(|i| self.bit(v >> i));
    }

    fn code(&mut self, c: u32, largeur: u32) {
        (0..largeur).rev().for_each(|i| self.bit(c >> i));
    }
}

/// **Une bombe** : un bloc à codes fixes, l'octet 0, puis assez de copies de 258 octets à la
/// distance 1 pour dépasser `sortie` octets.
fn bombe(sortie: usize) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.valeur(1, 1); // le dernier bloc
    e.valeur(1, 2); // codes fixes
    e.code(0x30, 8); // la lettre 0
    for _ in 0..sortie / 258 + 1 {
        e.code(0xc5, 8); // la longueur 258 (symbole 285)
        e.code(0, 5); // la distance 1
    }
    e.code(0, 7); // la fin du bloc
    e.octets
}

/// **Le budget se partage entre toutes les décompressions d'une lecture** : beaucoup de petites
/// bombes n'en font pas une grande.
#[test]
fn test_bug_156_le_budget_se_partage_entre_les_decompressions() {
    let mut b = Budget(1000);
    assert_eq!(
        b.decompresser(&stocke(600)).expect("sous le budget").len(),
        600
    );
    assert!(
        b.decompresser(&stocke(600)).is_err(),
        "le reste ne suffit plus"
    );
    assert_eq!(
        b.decompresser(&stocke(400)).expect("le reste exact").len(),
        400
    );
}

/// **Une colonne compressée d'un document se décompresse dans le budget** de la lecture.
#[test]
fn test_bug_156_une_colonne_au_dela_du_budget_est_refusee() {
    let colonne = stocke(20);
    let table = [(spec::ACTION | BIT_DEFLATE, colonne.len() as u64)];
    assert!(Colonnes::decouper(&table, &colonne, Some(&mut Budget(20))).is_ok());
    let e = Colonnes::decouper(&table, &colonne, Some(&mut Budget(19)))
        .err()
        .expect("au-delà du budget");
    assert!(e.to_string().contains("plus grand que permis"), "{e}");
}

/// **La vraie bombe** : trois mégaoctets qui en demandent plus de 512 Mio, en tête d'un fichier.
/// La lecture s'arrête au budget et le dit — elle ne remplit pas la mémoire, et ce n'est pas la
/// somme de contrôle (vérifiée après) qui l'arrête.
#[test]
fn test_bug_156_une_bombe_de_decompression_s_arrete_au_budget() {
    let flux = bombe(DILATATION_MAX + 1);
    assert!(flux.len() < 4 << 20, "{} octets", flux.len());
    let mut fichier = MAGIE.to_vec();
    fichier.extend_from_slice(&[0, 0, 0, 0, 2]); // une somme, un delta compressé
    let mut n = flux.len() as u64;
    loop {
        let octet = (n & 0x7f) as u8;
        n >>= 7;
        fichier.push(if n == 0 { octet } else { octet | 0x80 });
        if n == 0 {
            break;
        }
    }
    fichier.extend_from_slice(&flux);
    let e = lire(&fichier).expect_err("refusé");
    assert!(e.to_string().contains("plus grand que permis"), "{e}");
}
