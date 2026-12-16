//! **🐞 156 : une bombe de décompression ne fait pas tomber l'import** (fiche 391). Les flux se
//! forgent à la main (le noyau n'a aucune dépendance) : des blocs stockés pour le budget, et un
//! bloc à codes fixes fait de copies de 258 octets pour la vraie bombe — 13 bits en rendent 258.

use super::operations::{spec, Colonnes, BIT_DEFLATE};
use super::{ecrire_uleb, lire, Budget, DILATATION_MAX, MAGIE, MORCEAU_DELTA};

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
    let mut b = Budget::de(1000);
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
    assert!(Colonnes::decouper(&table, &colonne, Some(&mut Budget::de(20))).is_ok());
    let e = Colonnes::decouper(&table, &colonne, Some(&mut Budget::de(19)))
        .err()
        .expect("au-delà du budget");
    assert!(e.to_string().contains("plus grand que permis"), "{e}");
}

/// **La vraie bombe** : trois mégaoctets qui en demandent plus de 512 Mio, en tête d'un fichier.
/// La lecture s'arrête au budget et le dit — elle ne remplit pas la mémoire, et ce n'est pas la
/// somme de contrôle (vérifiée après) qui l'arrête.
#[test]
fn test_bug_156_une_bombe_de_decompression_s_arrete_au_budget() {
    let e = lire(&delta_bombe()).expect_err("refusé");
    assert!(e.to_string().contains("plus grand que permis"), "{e}");
}

/// Un delta compressé dont le flux est [`bombe`] : moins de 4 Mo qui en demandent plus que
/// [`DILATATION_MAX`].
fn delta_bombe() -> Vec<u8> {
    let flux = bombe(DILATATION_MAX + 1);
    assert!(flux.len() < 4 << 20, "{} octets", flux.len());
    let mut fichier = MAGIE.to_vec();
    fichier.extend_from_slice(&[0, 0, 0, 0, 2]); // une somme, un delta compressé
    ecrire_uleb(&mut fichier, flux.len() as u64);
    fichier.extend_from_slice(&flux);
    fichier
}

/// **Un delta sain** dont la colonne `action` est `action` : sans dépendance, un auteur, sans
/// message ni autre auteur.
fn delta(action: &[u8]) -> Vec<u8> {
    let mut contenu = vec![0, 1, 7, 1, 1, 0, 0, 0, 1];
    ecrire_uleb(&mut contenu, spec::ACTION);
    ecrire_uleb(&mut contenu, action.len() as u64);
    contenu.extend_from_slice(action);
    let mut couvert = vec![MORCEAU_DELTA];
    ecrire_uleb(&mut couvert, contenu.len() as u64);
    couvert.extend_from_slice(&contenu);
    let mut m = MAGIE.to_vec();
    m.extend_from_slice(&crate::hash::sha256(&couvert)[..4]);
    m.extend_from_slice(&couvert);
    m
}

/// Une colonne RLE de six octets : un milliard de fois l'action 1.
const MILLIARD: [u8; 6] = [0x80, 0x94, 0xeb, 0xdc, 0x03, 0x01];

/// **🐞 159 : la bombe RLE** (fiche 391 § 5). Sans compression, une colonne de quelques octets
/// annonce un milliard d'opérations : le budget les compte avant que la mémoire ne se réserve, et
/// refuse.
#[test]
fn test_bug_159_un_milliard_d_operations_annoncees_est_refuse_avant_de_reserver() {
    let e = lire(&delta(&MILLIARD)).expect_err("refusé");
    assert!(e.to_string().contains("importation peut tenir"), "{e}");
}

/// **Un document trop grand n'est pas un enregistrement interrompu** : après un morceau sain, le
/// refus du budget fait échouer la lecture, au lieu d'en garder le début en silence.
#[test]
fn test_bug_159_un_depassement_apres_un_morceau_sain_fait_echouer() {
    let sain = delta(&[]);
    assert_eq!(lire(&sain).expect("sain").fin_ignoree, 0);
    let e = lire(&[sain, delta(&MILLIARD)].concat()).expect_err("refusé, pas taillé");
    assert!(e.to_string().contains("importation peut tenir"), "{e}");
}

/// **Une bombe de décompression après un morceau sain** fait de même échouer la lecture.
#[test]
fn test_bug_159_une_bombe_compressee_apres_un_morceau_sain_fait_echouer() {
    let e = lire(&[delta(&[]), delta_bombe()].concat()).expect_err("refusé, pas taillé");
    assert!(e.to_string().contains("plus grand que permis"), "{e}");
}
