//! DEFLATE, en lecture seule (RFC 1951) — pour les colonnes compressées d'Automerge.
//!
//! # Pourquoi l'écrire
//!
//! Le noyau n'a aucune dépendance, et c'est une règle qu'il tient depuis le début. Lire un
//! flux DEFLATE demande trois choses que la RFC spécifie entièrement : lire des bits du
//! poids faible au poids fort, décoder des codes de Huffman canoniques, et recopier ce qui a
//! déjà été produit. La bibliothèque `miniz_oxide`, que l'application tire déjà pour PNG,
//! sert d'**oracle** dans les épreuves : ce qu'elle compresse, ce module doit le rendre à
//! l'octet près, à chaque niveau de compression.
//!
//! La méthode de décodage est celle de `puff` (Mark Adler, l'un des auteurs de zlib) : un code
//! canonique se reconnaît bit à bit, longueur après longueur, sans table de 2¹⁵ entrées à
//! construire — la bonne taille pour des colonnes de quelques kilo-octets.
//!
//! # Ce qu'un flux forgé ne peut pas faire
//!
//! Lire hors de l'entrée, recopier avant le début de la sortie, ou boucler : chaque lecture
//! est bornée, chaque distance vérifiée. Il peut seulement se dilater — mille fois au plus, la
//! limite du format lui-même.

use super::illisible;
use crate::error::CoreError;

/// La plus longue longueur de code qu'autorise le format.
const BITS_MAX: usize = 15;

/// Les longueurs 257 à 285 : base, et nombre de bits en plus.
const LONGUEUR_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LONGUEUR_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// Les distances 0 à 29 : base, et nombre de bits en plus.
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// L'ordre dans lequel un bloc dynamique donne les longueurs du code des longueurs.
const ORDRE_DES_LONGUEURS: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Décompresse un flux DEFLATE brut (sans en-tête zlib).
pub fn inflate(entree: &[u8]) -> Result<Vec<u8>, CoreError> {
    let mut b = Bits {
        o: entree,
        pos: 0,
        acc: 0,
        n: 0,
    };
    let mut sortie = Vec::with_capacity(entree.len() * 4);
    loop {
        let dernier = b.lire(1)? == 1;
        match b.lire(2)? {
            0 => brut(&mut b, &mut sortie)?,
            1 => {
                let (lettres, distances) = codes_fixes()?;
                blocs(&mut b, &mut sortie, &lettres, &distances)?
            }
            2 => {
                let (lettres, distances) = codes_dynamiques(&mut b)?;
                blocs(&mut b, &mut sortie, &lettres, &distances)?
            }
            _ => return Err(illisible("bloc DEFLATE de type réservé")),
        }
        if dernier {
            return Ok(sortie);
        }
    }
}

/// Les bits d'un flux, du poids faible au poids fort.
struct Bits<'a> {
    o: &'a [u8],
    pos: usize,
    acc: u32,
    /// Bits en attente dans `acc` — toujours moins de 8 entre deux lectures.
    n: u32,
}

impl Bits<'_> {
    fn lire(&mut self, k: u32) -> Result<u32, CoreError> {
        while self.n < k {
            let octet = *self
                .o
                .get(self.pos)
                .ok_or_else(|| illisible("flux DEFLATE tronqué"))?;
            self.pos += 1;
            self.acc |= u32::from(octet) << self.n;
            self.n += 8;
        }
        let v = self.acc & ((1u32 << k) - 1);
        self.acc >>= k;
        self.n -= k;
        Ok(v)
    }

    /// Abandonne les bits qui restent de l'octet en cours.
    fn aligner(&mut self) {
        self.acc = 0;
        self.n = 0;
    }
}

/// Un code de Huffman canonique : combien de codes de chaque longueur, et les symboles rangés
/// par longueur puis par valeur.
struct Code {
    compte: [u16; BITS_MAX + 1],
    symboles: Vec<u16>,
}

impl Code {
    fn depuis(longueurs: &[u8]) -> Result<Self, CoreError> {
        let mut compte = [0u16; BITS_MAX + 1];
        for &l in longueurs {
            compte[usize::from(l)] += 1;
        }
        compte[0] = 0;
        // Un code « sur-souscrit » — plus de codes qu'il n'y a de place — n'est pas un code.
        let mut libres: i32 = 1;
        for &c in &compte[1..] {
            libres = (libres << 1) - i32::from(c);
            if libres < 0 {
                return Err(illisible("code de Huffman impossible"));
            }
        }
        let mut debut = [0usize; BITS_MAX + 2];
        for l in 1..=BITS_MAX {
            debut[l + 1] = debut[l] + usize::from(compte[l]);
        }
        let mut symboles = vec![0u16; debut[BITS_MAX + 1]];
        for (symbole, &l) in longueurs.iter().enumerate() {
            if l != 0 {
                symboles[debut[usize::from(l)]] = symbole as u16;
                debut[usize::from(l)] += 1;
            }
        }
        Ok(Self { compte, symboles })
    }

    /// Le symbole suivant, reconnu bit à bit.
    fn decoder(&self, b: &mut Bits<'_>) -> Result<u16, CoreError> {
        let (mut code, mut premier, mut index) = (0i32, 0i32, 0i32);
        for l in 1..=BITS_MAX {
            code |= b.lire(1)? as i32;
            let compte = i32::from(self.compte[l]);
            if code - compte < premier {
                return Ok(self.symboles[(index + code - premier) as usize]);
            }
            index += compte;
            premier = (premier + compte) << 1;
            code <<= 1;
        }
        Err(illisible("code de Huffman inconnu"))
    }
}

/// Un bloc stocké tel quel : longueur, son complément, puis les octets.
fn brut(b: &mut Bits<'_>, sortie: &mut Vec<u8>) -> Result<(), CoreError> {
    b.aligner();
    let tete =
        b.o.get(b.pos..b.pos + 4)
            .ok_or_else(|| illisible("bloc DEFLATE brut tronqué"))?;
    let longueur = u16::from_le_bytes([tete[0], tete[1]]);
    if u16::from_le_bytes([tete[2], tete[3]]) != !longueur {
        return Err(illisible("bloc DEFLATE brut incohérent"));
    }
    b.pos += 4;
    let octets =
        b.o.get(b.pos..b.pos + usize::from(longueur))
            .ok_or_else(|| illisible("bloc DEFLATE brut tronqué"))?;
    sortie.extend_from_slice(octets);
    b.pos += usize::from(longueur);
    Ok(())
}

/// Les codes fixes de la RFC (§ 3.2.6).
fn codes_fixes() -> Result<(Code, Code), CoreError> {
    let mut lettres = [8u8; 288];
    lettres[144..256].fill(9);
    lettres[256..280].fill(7);
    Ok((Code::depuis(&lettres)?, Code::depuis(&[5u8; 30])?))
}

/// Les codes qu'un bloc dynamique décrit lui-même (§ 3.2.7).
fn codes_dynamiques(b: &mut Bits<'_>) -> Result<(Code, Code), CoreError> {
    let nb_lettres = b.lire(5)? as usize + 257;
    let nb_distances = b.lire(5)? as usize + 1;
    let nb_longueurs = b.lire(4)? as usize + 4;
    if nb_lettres > 286 || nb_distances > 30 {
        return Err(illisible("bloc DEFLATE dynamique démesuré"));
    }
    let mut l = [0u8; 19];
    for &position in &ORDRE_DES_LONGUEURS[..nb_longueurs] {
        l[position] = b.lire(3)? as u8;
    }
    let code_des_longueurs = Code::depuis(&l)?;
    let total = nb_lettres + nb_distances;
    let mut longueurs: Vec<u8> = Vec::with_capacity(total);
    while longueurs.len() < total {
        let (valeur, fois) = match code_des_longueurs.decoder(b)? {
            s @ 0..=15 => (s as u8, 1),
            16 => {
                let precedente = *longueurs
                    .last()
                    .ok_or_else(|| illisible("répétition sans longueur précédente"))?;
                (precedente, 3 + b.lire(2)? as usize)
            }
            17 => (0, 3 + b.lire(3)? as usize),
            _ => (0, 11 + b.lire(7)? as usize),
        };
        if longueurs.len() + fois > total {
            return Err(illisible("longueurs de code en trop"));
        }
        longueurs.extend(std::iter::repeat_n(valeur, fois));
    }
    if longueurs[256] == 0 {
        return Err(illisible("bloc DEFLATE sans code de fin"));
    }
    Ok((
        Code::depuis(&longueurs[..nb_lettres])?,
        Code::depuis(&longueurs[nb_lettres..])?,
    ))
}

/// Les symboles d'un bloc compressé : des lettres, des recopies, puis la fin.
fn blocs(
    b: &mut Bits<'_>,
    sortie: &mut Vec<u8>,
    lettres: &Code,
    distances: &Code,
) -> Result<(), CoreError> {
    loop {
        let symbole = lettres.decoder(b)?;
        match symbole {
            0..=255 => sortie.push(symbole as u8),
            256 => return Ok(()),
            _ => {
                let s = usize::from(symbole - 257);
                if s >= LONGUEUR_BASE.len() {
                    return Err(illisible("longueur de recopie inconnue"));
                }
                let longueur =
                    usize::from(LONGUEUR_BASE[s]) + b.lire(u32::from(LONGUEUR_EXTRA[s]))? as usize;
                let d = usize::from(distances.decoder(b)?);
                if d >= DISTANCE_BASE.len() {
                    return Err(illisible("distance de recopie inconnue"));
                }
                let distance =
                    usize::from(DISTANCE_BASE[d]) + b.lire(u32::from(DISTANCE_EXTRA[d]))? as usize;
                if distance > sortie.len() {
                    return Err(illisible("recopie avant le début du flux"));
                }
                // Octet par octet : une recopie peut chevaucher ce qu'elle produit (« aaaa »
                // s'écrit « a », puis « recopie 3 depuis 1 en arrière »).
                let depart = sortie.len() - distance;
                for k in 0..longueur {
                    let octet = sortie[depart + k];
                    sortie.push(octet);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_un_bloc_brut_se_rend_tel_quel() {
        // BFINAL=1, BTYPE=00, puis LEN=5, NLEN=!5, puis « salut ».
        let flux = [0x01, 0x05, 0x00, 0xfa, 0xff, b's', b'a', b'l', b'u', b't'];
        assert_eq!(inflate(&flux).unwrap(), b"salut");
    }

    #[test]
    fn test_un_code_fixe_et_une_recopie_chevauchante() {
        // zlib, niveau 9, de « aaaaaaaaaa », sans en-tête : une lettre puis une recopie de 9
        // à distance 1 — la recopie chevauche ce qu'elle produit.
        let flux = [0x4b, 0x4c, 0x84, 0x01, 0x00];
        assert_eq!(inflate(&flux).unwrap(), b"aaaaaaaaaa");
    }

    #[test]
    fn test_un_flux_tronque_ou_forge_est_refuse_sans_paniquer() {
        assert!(inflate(&[]).is_err());
        assert!(inflate(&[0x07]).is_err(), "type de bloc réservé");
        assert!(
            inflate(&[0x01, 0x05, 0x00, 0x00, 0x00]).is_err(),
            "NLEN faux"
        );
        assert!(inflate(&[0x4b, 0x4c, 0x84]).is_err(), "coupé au milieu");
    }
}

/// **Des flux que zlib a produits** (blocs à codes dynamiques, plusieurs blocs, un bloc brut
/// multiple) : ce que le décodeur rend doit être ce qu'on a compressé, à l'octet près (le singe,
/// fiche 230 § 4). Les vecteurs viennent de zlib, sans en-tête (`wbits = -15`).
#[cfg(test)]
mod flux_de_zlib {
    use super::{inflate, Code};
    use crate::error::CoreError;

    const ALEA9: &str = "edd4c7a1a5200040d19650cc191515c33380d27f27ff96318b69e12c8ec8fadf1d646affbdb2d4b78fcaf1742269161fa6cdfc7a99ab5f1817ea106152cd779cd5f325e3bc5f5d560eab4db2561fbe54d3f1e54dbf5ca11acd15b44a6f361be7dda6fdb8fc82725ecfa0d0f3e6a2663ddea85ed6dba7eab022edb6cb85c5683f590cb7f571bd7e41521bf785d97004513eec3e889be98ad2763ac3a854c6a6756f9eb868c6fdab3bbdbf65ade633ea86e5944d37ae6f3a4cdb9ba861be4431995be4e37458599bd3c96adeaf2fe9cec727ed71da209f9e37ccf5f57c516b5e11b78b7d83a2df852cfbed1369ad4f9937fa172445b73c79a5963bcdeb6113553b6ebea8bae9966d3fdf61dd0ebb4b7a7db8b8ebcde973bd5d3e1b96fd09abed67c3d26ce71b43fdc5503f026a17407dbf503b0ff5e3a0de3cd4eb0bf5f8837a3ca06e67a8bb19eaaa87ba19a02e5ba81b0575d5401d2ba8a316ea2f83fa4ba1be03a89f00ea9f83fa7aa13e6ea82f0bf5ef827ab6504f37d4dd0a7567a02e07a8ab01eaac81ba68a14e4ba88b1aeaac803aa8a11625d44f04f523a13e5ea87f2fd4eb05f57e436d0ea8f713ea75877a38a1ee0fa8ab09ea4a439db650672dd451017552422d53a8931cea2881facda17629d43f01f5cf436d6ea8d71bea69877a39a0d606ea65837a5aa06e37a81b0375d6439d29a865097554422d12a8c3146a2fa10e63a84508f51d437d49a85707f56aa1d607d4d30175bf403d1aa895867a9ca1ee47a8cb19ea42431d35504735d43e855aa450bb10ea4f426d3dd45f00b5fba03e02a8770ff574413d9d502b03756fa06e46a83b0d75ada0ee06a89b0eea74803a51508b026a91436d25d44e427d7d503f1eead342fdbc505f0fd4e6857ab150f73bd4fd0675ada16e34d4450775a5a0ce6ba8ab16eaa2825ab6508735d42e81dac5509f1eeacb43bd3f50ff2cd4db29fe5ff24f5df207";
    const ALEA1: &str = "edd4c9a1a4200040c1945454dc15dcb7160525ff4cfe0b630e93421d2ac8f4ef0e3375fc5e518eb78fcbe17241da2c3e92cdfc7a91ab5f9414ea0ca2b49aef24ab6723925c6f2e2bfbcda6593b9ebe54d3f9e58d5e4ca486d584ad1a779b0df361a51e965f58cedb1516e3bcbbb8d9ce37ae97edf6529d3690dd6e5c540cf613457f5b9fd4db17a6f5eabe28ebcf30cefbc38749339958b6d315c5a55aadacf5fa2445331c5fdd8dc75bd66abee2ae5f2ed174c3f6ca7edadf54f5b3098a69bd837c984e2beaf572a29a0ff3a5ddf5f8b43d2f1be6d3f346f9689e2f6ed73748dac5be61a18f40947aff02598f97c89bf117a645b73c79a5965be675bf07553becbea8bae916ad9eefa86efbc3a57a3c5dd2e9f5f2f9b81b9ff5cbf144d5feb351b9eed79b40fd25503f01d42e84fa7ea1761eeac741bd7ba8b717eae107f57042ddce507733d49586bae9a12e5ba81b0575d5409d28a8e316ea2f83fa9350df21d44f08f5cf416d5ea8cf1b6a63a1fe19a8670bf57443dd6d50772bd4650f75d5439d3550172dd4b284baa8a1ce0aa8c31aeaa084fa89a17e04d4e70bf5ef857a33501f37d4eb09f57141bd1d50f717d4fa84ba9aa0ae46a8650b75d6421d1750a725d442429de650c729d46f0eb59350ff02a87f1eeaf5867abba19e0ea89713ea71857ad9a19e16a8db1dea66853ad350670a6a51421d97500729d49184da0ba8a304ea2082fa4ea03602eacd41bd59a8c713eae9845a2f500f2bd46a847a98a1d603d4e50c7531421d3750c735d45e421d48a85d04f527a0b61eea2f84da7d509f21d487877a32504f17d46a855aaf503703d4dd0875ada0ee7aa89b0e6ad9439d2aa88302ea2087da0aa89d80da7c503f1eeacb42fdbc509b07eaf5857ab150eb036abd435d8f503723d4450775a5a0ce6ba8ab16eaa2825ab4504735d42e85da25505f1e6ae3a13e1ea87f16eafd82faff25ffd0257f";
    const TEXTE6: &str = "859941b2e5260c00aff28e60c936d895d34caafe6e268bfc59e4f859ab5b355ac3f3834620351c9f9f3f3ebfbe7efdfdef8f7fbe3ec7e7ebf7e7fbebfbf3fbebbfdf5fdf7f7da234079bb3345f6c3e4bf3cbe6ab7e7cb1fd2eed79b37d95f653bfdf7574faffa7b42f0dff2ded8f661f471d80da2bbdd41f04f86d75a80477aa4365e8f6caf0f41c2ac4e52f548aaf56212ac6d3182ac7ad20cbca313486ac206ffd455690af42212bc84b4b9115e4eb50af242f8fa1927cfd1795e46d0e95e4a3f60a726929ce0a32154f6705f9e82fce0af2f696ae20536b7556908f76dd59412e913eb1af3dcd0a32fc058054389c20a90e57257909d455499ee2705592e12f54921e022252017755908f385d15e4f6015c416e7fa182dc1ec33b74b88fe12fee180679e730cdfb1c40ddd79f49dff7b054f71a16fbde43b8dccf1070f73b84ec3a86a05f316c9b95c3c65be7b075d7356cfe5549faf85895a40fa05549fa085b20e96982a4aa820ad2c7f0ae207d906fa46d05dc46448af4ae209d8e7605e984b62b48a7c48d43526bb5b1b7cda18274627f2a4997064f25e9e2e2a9245d9e3c48376aaf205d203d48db8aa7a7827491f65490a68064e33920d9b8ce44b2d1be7bb1b5150d6fe5e852f9ad1c5d6bbfc8366a0747b5578c82f0568a0ab6f7197efffef9ffe338fe3c8138624010c744318e73588838ae612de3b8877088630d1115c71093713c4354c7f10e1b23a0378d7c5070dc61dadf01c369fc038ad3080825a711315442f6dc988ecb80e7f8c40d888e0fed80e9f8dc0fa88e5347e4947d02b2e30416b01de7c080ee288b0674c77938724ae541e169fea522754111741e2f1ca5c75bf29c2aa380f6b8b80a788febb380f8b8c40b988fabc438a74233e03eae5503f2e37237603f1e06ecc725775c53d51ef01f17fe0103b23b0414c8fa1174a0a6c72441410b6a46fa4eb3850735c42042867e4f461930a166eda1424dfc40869a18840d35717c4f821ef0a1663f41889a3d09236af63594a8391bd674df11942213a315f99c8316356725bdc81da6cba3801835a73ecca8c91c70a326fb408e9a0cb6a7bbb8801e3599147ed46463085293d161484d55b0c7ab4d3852773b0a49323158923f014b6aeaac67bc27a6277959604aa601536aaa4ea85253b93ed3957bc0969a0a1abad454e1f0a5a69287307918eff07211142677a83c1d7f30a6e60b6b1ac39e66f18c202698096ff28224c4c98b9a10270746429c1c5c790cf199f0268778c29bbc4d12dee4ad9614277798367cc29b7c6824bcc9074f529c8c834f437e4d88e9104d8853f3ae02716a1e56204ecdcb0ac4a9795a89293125c4a9795ce11b9179409cfcbc026f729ace9c527dd29b9a7fc1cd5d33158893178ee2e42dc9b722438738b9044b8893cbb88438b9144c8893cbc93ca79234214e2e6b13e2e4d238214ecd3010a58ec1732af213de64514888936523214e1696a438353d26714a8a5333d235ce764fc4204e867e4d2a9af0a666ede14d4dfc409c9a18843835717c4f7a9f10a7663f419c9a3d09716af635c4a9391beee9ca24294e264671f239c7c724cf96e2e40ed32554c29b9a531fded4bdca234a0d1de2d464b0355dec251f953c0e8853938d214e4d4687383555c19e2e4b13e2d454271427138338359fc08d49d363ba7e4e7a939705e2641af0a6a6ea84373595eb335de827c4a9a9a0f9c6e4558138b9924f8853338ce18524a94dee50793afe604dcd17ce690cc33353d29a0ce21d61c29b9a058138358bfa4e8f76ff03";
    const TEXTE9: &str = "85994d921d210c83aff28e80cd7fe53493aab79bc922338b1c3f6b4baad61a1a6861b03edc5e9f1fafaff7d7efbf1f7fdeaff67affbcbedfdfaf9ff7bf9ff7f7af5794e6c0e62ccd039b7b69bed83ceae00bdb6769cf89edabb477fa7ed7d5d1fca7b42f5afe2ded87fe3e5a5d00b557f5922608d06f5387aae04eea5035e4f6aa61e77fa8222e1ea1aa786917a2cad85986aae3a620cbaa63d01ab20a39698aac425e0a85ac420eda8aac425e0ef5aae4e03554252f4f51959cac4355f2507b1572d156f42a64523cf52ae4a1297a1572f291ae4226ed55af421e3a75bd0ab948e90ee79a7fb30a193c020849e1d04149ea30aa9283841a55c94e3a8caa64f00855495e02442405dca8421ed2695421375fc055c8cd23542137afe19a0eb39929669845ce34bf39bb116a8e67a5e7345b3597d9ecb94db8cc63026e5e13b2ab99a05f618ecd4a73f0563747770d73f8d734d7c75ae6025adb5c61eb984b70dde75b7437730def3017f94e930a7637c9640f938ef634096d2f9312f73649751f9396f73589fd34630d4e187371d2d893d39ffdcd19c6209d692cd659c6a49dfdecf2ce3136f15ce7339b31aa378cd3bd69acf2edc66bdff1ecd5ef7cb6fa773d93c2ddcfa0718ff9fe3ecf1fad3dff40b4301244732a46eb6623a20db397d1a6098768cb828789c968c7a147bb8e3d006f047c20e0700777be030847f007208e0010841c0162cbdc7511eeba0ce09c2966b9e6d20e209d2188304cea8874d9270076ae9865981c18803b873b2c9387235d2a0f041e31cb358622907978e3107af84876e78c02b087cd5500f78418631a8b17403e4bf4704633807dbad0e31abb1b403fbc0ca01fb6dc319c6b0fe01f36fe0104b4c518d3e0472003891edbce72ec4aaffb5be020a11880108b3e1d51069090d87b4021113f004322068186441c4f07e8013c24ce13009138934044e25c031289bb61b9f78e402862c5908af89e032c127725721177708f470160246e7d20239139808d44f6013812196cbbb7b8003c129914f8486463002491d18190842bd8f669131849bd8e5ee77080927808a024e1b38e7d27464ee26d01526235809484eb045412cef5b827f7005a120e1a7049b870e025e1e401987819d7542e0281893b0c5339016212232cb786edfee258219c9809dcc41b92004ebca909e0c48191004e1c5cd94c7c2670538a4996392609dcc4472d119cb8833bf009dcb4443923ccc593084e2c079686b89a10c39655a6abab003889c20a8093a8ac003889d24ab8c494004ea2b8823522d603c089cb2bc04d9ca6335daa4fe42631cb329623119c78e3109cf848a6b34f09e0c4162c019c428c91c60a2680d3123d9c254d0027b6b509e014628cfdecae13b8890d7a7667f213b8894121019cb618230db0248293e831ec2cd3ae74d9bfdd4e310027167d38144de026b1f7c04d227e009c440c023889389e0eef13c0499c2700277126019cc4b906701277c3744f2689e0c48a2138f13d87c524fe5b0427eee01ea112b849dcfac04daa2abf5df6017012196cb987bdc4a212af03c0496463002791d1019c842bd8eeb134019c843b417062c5009cc410c7f9aced9e9f13b989b705c089d5006e12ae13b84938d7e31ef413c0493868ac31f1ae00388518e33cc3401e532149c426ee10cf4893404d6284eed660ca4c89d4c4425c2b267093d8100027b1a9d715edfe03";
    const MORCEAUX: &str = "84d43b6e03310c45d1ad68092352d407598d03a8b353645c64f901d23d5d20ac9f2c52871c5fe5f928affdfafc7e7ced7295fd2ef7becb7bffbcf7fd51aac4f58c4de276c62ef13ae3a697f7330fc92dcebc4beef8fdd0ee507f4aded1fe927ce2f5f5d20690ab9ea1403dfc060ea8e0301c5043e66ae87c832276dea08a0b53a8cae86450c781253375ace8c1143250c2147261154c211b46610ab9b8ea2ad9d8834a2e9650c9a0834a4ee40ad9310a5748c33eb9424e9470850c7ed20a6998952be4c457e70ad921edc777cd672a64e50d0724d6c10f491c682ad900d554d2e1d054b2f20695640bc74662e19a424e3835851cfc0356c8c11b1472b087951c882b29113569322c7966780215ed7fe9886454d19361c748d62566b270b19295ed57b2f4fd0ff2170000ffff8495316ec5300c43afe22388b6634be8697e016f4d8726438fffa73fd004a2d98c653d52cab9ceefbfd7ef2aed28eb2ed7bacabdfeef757d9551cbcfab9c1fc180081a093c44d04950ab080e121c5d04834bb8082697982270ee42db0c2eb19f4fe3379a08408290262683ec4d040c3284f464905d4b30c81822609087be814142bc9a0c722a0706d9a48433c9102b9c490e798333c926a09c49ea050c72aa804176c99333c82a563883540accd1b507e638a44230c72e7317ccb1491a82395671229823f40606a94fd838ca39631408c114256ce1c9f7f15c1f66cf0dc09020806514612d3102d6132f61471207d84812054b3209f324d5b0480603b064b6003c4f2790cd37d09215016cc95457c0447551014c54771d90ad4b8091eac60518a92e6dd46dd2d596bafd7cde000000ffff84d53b8ec3300c04d0abe80896f99390d32480ba24c5dac51e7fb71d0d0196010626f54431bdadbb5deb6af7fabdd7f568fd3cdbfbd93eebf3fa797e5753e18440622a2714127670c2203138e01070e34440e2ff2725061649aa4c6c948f2207563939d1b1cae404927ae704920a9f5690b427dfd8489d139b6992405365314153493cd0b4f337144db90d45d2c933a8483a184c9134f85a144923f9069246d287978928ab8cb2d3599dd68e4acc7a816e67756f26d5dd9b56f36356cda07935c716d55bb051bd279bd59bf4a37ad7deabdde0689aec1747d36447399a267bce37533ead6fa61c40d264633b92265bdf9134f9e7886d4a193d9054b94a20e9e4f10824b5a48f6d99f2c5c5f6f2d9239054922a683af95a024d3de9034d85c50698fe010000ffff84d43b6e04310c03d0abf8081635fe21a7d900ee765364b6c8f113a4a329403de1919fe82928fb5dee7d97f7fe79effba3d8b4f27c94d77e7d7e3fbe7619410294b886269c12b8347151c235d028f03795243a257af091c1832e4d4c1ea36b62f1559a2456a584e9198b49758c75886a80411563b167d540cb4ee8d90c23bbc54c21324cd49a2c04d592a5a2222906aa27e5424dfa89da928aa3f6e499a08ee4a9a13269106051d79b188b763dc38e7aea568c455d398c45871410c6a216ccc1a42df80a932e6d871d4f5ed7624cba023136bd740eb0e9d2af804d9b7a804da70698b4eb5ac0a4d086e1f88b065f61d2165c8549a18b03934e7d9260d2aee87e3c7cbdad33a905671ca45a0f3f4c83049b5e2ae66ceaeae16c6ac1196c1a8c71b4543be84c3affc17e010000ffff84d33b6e43310c44d1ad6809d19f4456e300eaec1479afc8f2e3f66a18a81f50e42175ad2bddebf75ed7672aed233d1fe9b55e5f3f8fef95a6a775a70b89cc44d74461a26aa21e13edf84a3f763a90b0a0c644c2833e0c89a10147209b243a496bd104495b5083a443fbe824b52041d29c3541d2aa609da423a84152d3b5749296c083a6efc6f7c4a0a9a9d8a069999ad84c75dab1996a80a4ef4d4b82a41e8c42d2a63738b62b55f441d216bc4252d7f39824eddac72469d6c5cdede7abc724690d5ea1a9eb5a264d47d0074dab8a4d9a0625483a8304499b5e9891b4e85a8ca4aa6114359dc4283a824728daf44bdaf6f1f53a8ca245b76214cd410d92066d6ca21270822a86d353efcfcba9423df5d00e53783f41f811d3e769216eff2df50f0000ffff4aad28492db65630b2b454c84954c84dcd4d2a4acc4b55303351482d51284e2d56284985a800000000ffff0300";
    const BRUT: &str = "012c01d3fe3038424e513138414c4e55333b455157343b444f5430363e485732373e4755573339414e32353a414d3032363c475135383d4750333539424a54383b434a5336383f454d573b41464d56393e4248503241444950313f41454b533844474c53374244484e313b474a4f313a45474b54343e4a4d55343d484a515737414d533037404b5054323a445356333a43515357353d4a5631363d4954563238434d313439434c5731353e465034373f464f32343b414953373d424952353a3e444c563d40454c553b3d41474f344043484f333e40444a553743464b553641434750303a464951303944464d53333d494f54333c474c505636404f5257363f4d4f533139465255323945505256343f495530353f485355313a424c30333b424b5630373d454f33393e454e31363a404852";

    fn octets(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("de l'hexadécimal"))
            .collect()
    }

    fn alea(n: usize) -> Vec<u8> {
        (0..n)
            .map(|i| ((i * 7 + (i / 5) * 3 + (i * i) % 11) % 40 + 48) as u8)
            .collect()
    }

    fn texte() -> Vec<u8> {
        (0..300)
            .flat_map(|i| {
                format!("{} la membrane {} et ses textes; ", i, (i * i) % 97).into_bytes()
            })
            .collect()
    }

    #[test]
    fn test_les_blocs_dynamiques_de_zlib_se_rendent_a_l_octet_pres() {
        assert_eq!(inflate(&octets(ALEA9)).expect("alea9"), alea(1500));
        assert_eq!(inflate(&octets(ALEA1)).expect("alea1"), alea(1500));
        assert_eq!(inflate(&octets(TEXTE6)).expect("texte6"), texte());
        assert_eq!(inflate(&octets(TEXTE9)).expect("texte9"), texte());
    }

    #[test]
    fn test_plusieurs_blocs_et_un_bloc_brut_se_suivent() {
        assert_eq!(inflate(&octets(MORCEAUX)).expect("morceaux"), texte());
        assert_eq!(inflate(&octets(BRUT)).expect("brut"), alea(300));
    }

    #[test]
    fn test_un_flux_dynamique_abime_est_refuse_sans_paniquer() {
        let bon = octets(TEXTE9);
        for fin in [1, 2, 10, bon.len() / 2, bon.len() - 1] {
            assert!(inflate(&bon[..fin]).is_err(), "coupé à {fin}");
        }
        // Chaque octet touché : jamais de panique ; ce qui se lit à l'identique n'est pas une erreur.
        for i in 0..bon.len().min(200) {
            let mut abime = bon.clone();
            abime[i] ^= 0xff;
            if let Ok(sortie) = inflate(&abime) {
                assert_ne!(sortie, texte(), "l'octet {i} touché change la sortie");
            }
        }
    }

    /// Un en-tête de bloc dynamique forgé : BFINAL, BTYPE = 2, puis HLIT, HDIST, HCLEN.
    fn entete(hlit: u32, hdist: u32, hclen: u32) -> Vec<u8> {
        let champs = [(1u32, 1u32), (2, 2), (hlit, 5), (hdist, 5), (hclen, 4)];
        let (mut octets, mut acc, mut n) = (Vec::new(), 0u64, 0u32);
        for (v, largeur) in champs {
            acc |= u64::from(v) << n;
            n += largeur;
        }
        while n > 0 {
            octets.push((acc & 0xff) as u8);
            acc >>= 8;
            n = n.saturating_sub(8);
        }
        octets.extend_from_slice(&[0u8; 8]);
        octets
    }

    fn dit(e: &CoreError) -> String {
        format!("{e:?}")
    }

    #[test]
    fn test_un_bloc_dynamique_demesure_est_refuse_a_la_borne() {
        // 286 lettres et 30 distances sont permises : l'échec vient plus loin, pas de la taille.
        let permis = inflate(&entete(29, 29, 0)).expect_err("des longueurs absentes");
        assert!(!dit(&permis).contains("démesuré"), "{}", dit(&permis));
        for (hlit, hdist) in [(30, 0), (29, 30), (31, 31)] {
            let e = inflate(&entete(hlit, hdist, 0)).expect_err("démesuré");
            assert!(dit(&e).contains("démesuré"), "{hlit} {hdist} : {}", dit(&e));
        }
    }

    #[test]
    fn test_un_code_sur_souscrit_n_est_pas_un_code() {
        assert!(Code::depuis(&[1, 1, 1]).is_err(), "trois codes d'un bit");
        assert!(Code::depuis(&[1, 1]).is_ok());
        assert!(Code::depuis(&[1]).is_ok(), "un code incomplet se lit");
        assert!(Code::depuis(&[2, 2, 2, 2, 2]).is_err());
    }

    #[test]
    fn test_les_symboles_se_rangent_par_longueur_puis_par_valeur() {
        let c = Code::depuis(&[2, 1, 3, 3]).expect("un code");
        assert_eq!(c.symboles, [1, 0, 2, 3]);
        assert_eq!(&c.compte[..4], [0, 1, 1, 2]);
        let d = Code::depuis(&[3, 3, 0, 2, 1, 0]).expect("un code");
        assert_eq!(d.symboles, [4, 3, 0, 1]);
    }
}
