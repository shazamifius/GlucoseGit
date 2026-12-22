//! **La ressource de version d'un programme de Windows** (`VS_VERSIONINFO`), et le fichier `.res` qui la porte à
//! l'éditeur de liens. Le format est celui de Microsoft (« VERSIONINFO resource », « Resource file formats ») : des
//! blocs emboîtés, chacun commençant par sa taille et calé sur quatre octets.

/// Français, en Unicode : la langue des textes d'ici.
const LANGUE: u16 = 0x040C;
const UNICODE: u16 = 1200;

fn mots(texte: &str) -> Vec<u8> {
    texte
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn caler(octets: &mut Vec<u8>) {
    octets.resize(octets.len().next_multiple_of(4), 0);
}

/// Un bloc : sa taille, celle de sa valeur, son genre, son nom, sa valeur, puis les blocs qu'il contient. La taille
/// d'une valeur de texte se compte en signes, celle des autres en octets.
fn bloc(nom: &str, texte: bool, valeur: &[u8], enfants: &[Vec<u8>]) -> Vec<u8> {
    let court = |n: usize| u16::try_from(n).expect("un bloc de version tient en 64 Ko");
    let taille_de_la_valeur = court(valeur.len() / if texte { 2 } else { 1 });
    let mut b = vec![0; 2];
    b.extend(taille_de_la_valeur.to_le_bytes());
    b.extend(u16::from(texte).to_le_bytes());
    b.extend(mots(nom));
    caler(&mut b);
    b.extend(valeur);
    for enfant in enfants {
        caler(&mut b);
        b.extend(enfant);
    }
    let taille = court(b.len());
    b[..2].copy_from_slice(&taille.to_le_bytes());
    b
}

/// Les quatre nombres que Windows veut : ceux de la version, puis zéro — comme l'installeur.
fn quatre_nombres(version: &str) -> [u16; 4] {
    let noyau = version.split(['-', '+']).next().unwrap_or_default();
    let mut n = noyau.split('.').map(|n| n.parse().unwrap_or(0));
    [(); 4].map(|()| n.next().unwrap_or(0))
}

/// **La ressource** : la version en nombres, puis ses textes.
pub fn ressource(version: &str) -> Vec<u8> {
    let [a, b, c, d] = quatre_nombres(version).map(u32::from);
    let (haut, bas) = ((a << 16) | b, (c << 16) | d);
    // Signature, format 1.0, version du fichier, version du produit, masque et drapeaux, Windows NT, application.
    let fixe: Vec<u8> = [
        0xFEEF_04BD,
        0x1_0000,
        haut,
        bas,
        haut,
        bas,
        0x3F,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let textes = [
        ("CompanyName", "Glucose"),
        ("FileDescription", "Glucose"),
        ("FileVersion", version),
        ("InternalName", "glucose"),
        ("LegalCopyright", "Glucose, licence MIT"),
        ("OriginalFilename", "glucose.exe"),
        ("ProductName", "Glucose"),
        ("ProductVersion", version),
    ]
    .map(|(nom, dit)| bloc(nom, true, &mots(dit), &[]));
    let table = bloc(&format!("{LANGUE:04X}{UNICODE:04X}"), true, &[], &textes);
    let traduction = [LANGUE, UNICODE].map(u16::to_le_bytes).concat();
    let enfants = [
        bloc("StringFileInfo", true, &[], &[table]),
        bloc(
            "VarFileInfo",
            true,
            &[],
            &[bloc("Translation", false, &traduction, &[])],
        ),
    ];
    bloc("VS_VERSION_INFO", false, &fixe, &enfants)
}

/// **Le fichier `.res`** : une entrée vide, qui dit le format, puis la ressource de version.
#[allow(dead_code)]
pub fn fichier_res(version: &str) -> Vec<u8> {
    let (ressource_de_version, celle_du_programme) = (16, 1);
    let mut f = entree(0, 0, 0, &[]);
    f.extend(entree(
        ressource_de_version,
        celle_du_programme,
        LANGUE,
        &ressource(version),
    ));
    f
}

/// Une entrée : sa taille, celle de son en-tête, son genre et son nom en nombres, puis ses octets.
fn entree(genre: u16, nom: u16, langue: u16, octets: &[u8]) -> Vec<u8> {
    let taille = u32::try_from(octets.len()).expect("une ressource de version est petite");
    let mut e = Vec::new();
    e.extend(taille.to_le_bytes());
    e.extend(32u32.to_le_bytes());
    for n in [0xFFFF, genre, 0xFFFF, nom] {
        e.extend(n.to_le_bytes());
    }
    e.extend(0u32.to_le_bytes());
    e.extend(0u16.to_le_bytes());
    e.extend(langue.to_le_bytes());
    e.extend([0; 8]);
    e.extend(octets);
    caler(&mut e);
    e
}
