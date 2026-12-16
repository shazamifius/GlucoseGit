//! **Décoder du DEFLATE** (RFC 1951), sans dépendance : la moitié de la compression des gestes
//! que le noyau doit savoir faire, pour relire un fichier (fiche 331 § 6, fiche 339).
//!
//! Le noyau ne fait que relire : la compression se fait au bureau (`miniz_oxide`), le décodage
//! ici. La forme suit `puff.c` de Mark Adler (zlib, `contrib/puff`) — l'inflate de référence,
//! écrit pour être lu plutôt que pour aller vite : un code de Huffman canonique se décode bit à
//! bit, en comptant les codes de chaque longueur. Un geste pèse un kilo-octet : la vitesse d'un
//! décodeur à tables ne se verrait pas.
//!
//! **Sans préfixe** (le « dictionnaire » de zlib) : `miniz_oxide` ne sait pas en compresser avec
//! un (son issue 139, ouverte depuis 2023 ; fiche 340). Une copie ne remonte pas avant le début.
//!
//! **Tout flux malformé est refusé**, jamais une panique ni une boucle : un fichier abîmé, ou
//! écrit par un autre, se dit (« abîmé »). Une sortie plus grande que la limite donnée est refusée
//! dès qu'elle la dépasse — une bombe de compression ne remplit pas la mémoire. Ce qui reste après
//! le dernier bloc, au-delà des bits de bourrage de son dernier octet, est refusé aussi : un geste
//! ne se relit que d'une seule façon.

use crate::error::{CoreError, CoreResult};

/// La plus longue d'un code de Huffman de DEFLATE.
const MAXBITS: usize = 15;

/// Les longueurs des copies : la base de chacun des 29 symboles (257 à 285), et ses bits de plus.
const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// Les distances : la base de chacun des 30 symboles, et ses bits de plus.
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// L'ordre où un bloc dynamique donne les longueurs du code des longueurs.
const ORDRE: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn refus(pourquoi: &str) -> CoreError {
    CoreError::DeserializationError(format!("flux DEFLATE abîmé : {pourquoi}"))
}

/// Le refus d'une sortie plus grande que la limite : le flux peut être sain, c'est la limite
/// qui manque.
const TROP_GRAND: &str = "plus grand que permis";

/// Ce refus vient-il de la limite, et non d'un flux abîmé ? (🐞 159 : l'import de Tauri ne
/// prend pas un document trop grand pour une fin d'enregistrement interrompue.)
pub fn depasse_la_limite(e: &CoreError) -> bool {
    matches!(e, CoreError::DeserializationError(m) if m.ends_with(TROP_GRAND))
}

/// **Décode `entree`**, un flux DEFLATE brut. Rend ce qu'il produit, ou un refus si le flux est
/// malformé ou produit plus de `limite` octets.
pub fn inflate(entree: &[u8], limite: usize) -> CoreResult<Vec<u8>> {
    let mut d = Decodeur {
        bits: Bits::new(entree),
        sortie: Vec::new(),
        limite,
    };
    loop {
        let dernier = d.bits.lire(1)? == 1;
        match d.bits.lire(2)? {
            0 => d.stocke()?,
            1 => d.fixe()?,
            2 => d.dynamique()?,
            _ => return Err(refus("un bloc de type 3")),
        }
        if dernier {
            break;
        }
    }
    if d.bits.pos != entree.len() {
        return Err(refus("des octets après le dernier bloc"));
    }
    Ok(d.sortie)
}

/// Les bits du flux, du poids faible au poids fort de chaque octet.
struct Bits<'a> {
    entree: &'a [u8],
    /// Le prochain octet à lire.
    pos: usize,
    /// Les bits lus et pas encore pris.
    tampon: u32,
    nombre: u32,
}

impl<'a> Bits<'a> {
    fn new(entree: &'a [u8]) -> Self {
        Self {
            entree,
            pos: 0,
            tampon: 0,
            nombre: 0,
        }
    }

    /// `n` bits (16 au plus), le premier lu au poids faible.
    fn lire(&mut self, n: u32) -> CoreResult<u32> {
        while self.nombre < n {
            let octet = *self
                .entree
                .get(self.pos)
                .ok_or_else(|| refus("le flux s'arrête au milieu"))?;
            self.pos += 1;
            self.tampon |= u32::from(octet) << self.nombre;
            self.nombre += 8;
        }
        let v = self.tampon & ((1u32 << n) - 1);
        self.tampon >>= n;
        self.nombre -= n;
        Ok(v)
    }

    /// Jette les bits qui restent de l'octet entamé : un bloc stocké commence à l'octet suivant.
    fn aligner(&mut self) {
        self.tampon = 0;
        self.nombre = 0;
    }
}

/// **Un code de Huffman canonique** : combien de codes de chaque longueur, puis les symboles
/// rangés par longueur, puis par valeur — de quoi décoder sans table (`puff.c`).
struct Huffman {
    compte: [u16; MAXBITS + 1],
    symboles: Vec<u16>,
}

/// Ce que la construction d'un code dit de lui.
#[derive(PartialEq)]
enum Plein {
    /// Chaque suite de bits mène à un symbole.
    Complet,
    /// Des suites ne mènent à rien : permis seulement pour un code d'un seul symbole.
    Incomplet,
}

impl Huffman {
    /// Le code dont chaque symbole a cette longueur (0 : absent). Refusé s'il demande plus de
    /// codes qu'il n'en existe.
    fn construire(longueurs: &[u8]) -> CoreResult<(Self, Plein)> {
        let mut compte = [0u16; MAXBITS + 1];
        for &l in longueurs {
            compte[usize::from(l)] += 1;
        }
        let mut reste: i32 = 1;
        for &c in &compte[1..] {
            reste = reste * 2 - i32::from(c);
            if reste < 0 {
                return Err(refus("un code de Huffman trop plein"));
            }
        }
        let mut place = [0u16; MAXBITS + 1];
        for l in 1..MAXBITS {
            place[l + 1] = place[l] + compte[l];
        }
        let mut symboles = vec![0u16; longueurs.len()];
        for (symbole, &l) in longueurs.iter().enumerate() {
            if l != 0 {
                symboles[usize::from(place[usize::from(l)])] = symbole as u16;
                place[usize::from(l)] += 1;
            }
        }
        let plein = if reste == 0 {
            Plein::Complet
        } else {
            Plein::Incomplet
        };
        Ok((Self { compte, symboles }, plein))
    }

    /// **Aucun code de plus d'un bit** : un code incomplet n'est permis qu'ainsi (`puff.c`) — un
    /// seul symbole, ou aucun (un bloc sans copie n'a aucune distance, essai sur sa copie, fiche
    /// 340).
    fn d_un_bit_au_plus(&self) -> bool {
        self.compte[2..].iter().all(|&c| c == 0)
    }

    /// Le prochain symbole du flux : son code se lit bit à bit, le premier au poids fort.
    fn decoder(&self, bits: &mut Bits) -> CoreResult<usize> {
        let (mut code, mut premier, mut index) = (0i32, 0i32, 0i32);
        for &compte in &self.compte[1..] {
            code |= bits.lire(1)? as i32;
            let compte = i32::from(compte);
            if code - compte < premier {
                return Ok(usize::from(
                    self.symboles[(index + code - premier) as usize],
                ));
            }
            index += compte;
            premier = (premier + compte) << 1;
            code <<= 1;
        }
        Err(refus("un code qui ne mène à aucun symbole"))
    }
}

/// Le décodage en cours : les bits, et ce qui est déjà produit.
struct Decodeur<'a> {
    bits: Bits<'a>,
    sortie: Vec<u8>,
    /// La longueur que la sortie ne dépasse pas.
    limite: usize,
}

impl Decodeur<'_> {
    fn grandir(&self, n: usize) -> CoreResult<()> {
        if self.sortie.len().saturating_add(n) > self.limite {
            return Err(refus(TROP_GRAND));
        }
        Ok(())
    }

    /// Un bloc stocké : sa longueur, son complément, puis ses octets tels quels.
    fn stocke(&mut self) -> CoreResult<()> {
        self.bits.aligner();
        let longueur = self.bits.lire(16)? as usize;
        let complement = self.bits.lire(16)? as usize;
        if longueur != !complement & 0xffff {
            return Err(refus("un bloc stocké dont la longueur ne se vérifie pas"));
        }
        let b = &mut self.bits;
        let octets = b
            .entree
            .get(b.pos..b.pos + longueur)
            .ok_or_else(|| refus("un bloc stocké coupé"))?;
        b.pos += longueur;
        self.grandir(longueur)?;
        self.sortie.extend_from_slice(octets);
        Ok(())
    }

    /// Un bloc au code fixe (RFC 1951 § 3.2.6).
    fn fixe(&mut self) -> CoreResult<()> {
        let mut longueurs = [0u8; 288];
        longueurs[..144].fill(8);
        longueurs[144..256].fill(9);
        longueurs[256..280].fill(7);
        longueurs[280..].fill(8);
        let (lettres, _) = Huffman::construire(&longueurs)?;
        let (distances, _) = Huffman::construire(&[5u8; 30])?;
        self.codes(&lettres, &distances)
    }

    /// Un bloc au code dynamique : ses deux codes, décrits au moyen d'un troisième.
    fn dynamique(&mut self) -> CoreResult<()> {
        let nlettres = self.bits.lire(5)? as usize + 257;
        let ndistances = self.bits.lire(5)? as usize + 1;
        let ncode = self.bits.lire(4)? as usize + 4;
        if nlettres > 286 || ndistances > 30 {
            return Err(refus("trop de longueurs"));
        }
        let mut longueurs = [0u8; 19];
        for &i in &ORDRE[..ncode] {
            longueurs[i] = self.bits.lire(3)? as u8;
        }
        let (code, plein) = Huffman::construire(&longueurs)?;
        if plein != Plein::Complet {
            return Err(refus("un code des longueurs incomplet"));
        }
        let longueurs = self.longueurs(&code, nlettres + ndistances)?;
        if longueurs[256] == 0 {
            return Err(refus("aucun code pour la fin du bloc"));
        }
        let (lettres, plein) = Huffman::construire(&longueurs[..nlettres])?;
        if plein != Plein::Complet && !lettres.d_un_bit_au_plus() {
            return Err(refus("un code des lettres incomplet"));
        }
        let (distances, plein) = Huffman::construire(&longueurs[nlettres..])?;
        if plein != Plein::Complet && !distances.d_un_bit_au_plus() {
            return Err(refus("un code des distances incomplet"));
        }
        self.codes(&lettres, &distances)
    }

    /// Les `n` longueurs des deux codes d'un bloc dynamique : 0 à 15 telles quelles, 16 répète la
    /// précédente, 17 et 18 des zéros.
    fn longueurs(&mut self, code: &Huffman, n: usize) -> CoreResult<Vec<u8>> {
        let mut longueurs = Vec::with_capacity(n);
        while longueurs.len() < n {
            let symbole = code.decoder(&mut self.bits)?;
            let (valeur, fois) = match symbole {
                0..=15 => (symbole as u8, 1),
                16 => {
                    let avant = *longueurs
                        .last()
                        .ok_or_else(|| refus("une répétition sans rien avant"))?;
                    (avant, 3 + self.bits.lire(2)? as usize)
                }
                17 => (0, 3 + self.bits.lire(3)? as usize),
                _ => (0, 11 + self.bits.lire(7)? as usize),
            };
            if longueurs.len() + fois > n {
                return Err(refus("des longueurs en trop"));
            }
            longueurs.extend(std::iter::repeat_n(valeur, fois));
        }
        Ok(longueurs)
    }

    /// Les lettres et les copies d'un bloc, jusqu'à sa fin (le symbole 256).
    fn codes(&mut self, lettres: &Huffman, distances: &Huffman) -> CoreResult<()> {
        loop {
            let symbole = lettres.decoder(&mut self.bits)?;
            if symbole < 256 {
                self.grandir(1)?;
                self.sortie.push(symbole as u8);
                continue;
            }
            if symbole == 256 {
                return Ok(());
            }
            let s = symbole - 257;
            if s >= LBASE.len() {
                return Err(refus("une longueur hors du code"));
            }
            let longueur = usize::from(LBASE[s]) + self.bits.lire(u32::from(LEXT[s]))? as usize;
            let s = distances.decoder(&mut self.bits)?;
            if s >= DBASE.len() {
                return Err(refus("une distance hors du code"));
            }
            let distance = usize::from(DBASE[s]) + self.bits.lire(u32::from(DEXT[s]))? as usize;
            if distance > self.sortie.len() {
                return Err(refus("une copie d'avant le début"));
            }
            self.grandir(longueur)?;
            let depart = self.sortie.len() - distance;
            for i in 0..longueur {
                let octet = self.sortie[depart + i];
                self.sortie.push(octet);
            }
        }
    }
}

#[cfg(test)]
#[path = "inflate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "inflate_zlib_tests.rs"]
mod flux_de_zlib;
