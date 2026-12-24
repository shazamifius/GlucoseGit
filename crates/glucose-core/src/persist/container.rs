//! Le conteneur `.glucose` v2 : en-tête versionné, table de sections, somme de contrôle par
//! section.
//!
//! # Disposition exacte des octets
//!
//! ```text
//! EN-TÊTE — 16 octets, toujours en tête du fichier
//!    0..8   magie          b"GLUCOSE\x1a"
//!    8..10  u16 LE         version du conteneur (3 aujourd'hui, 2 avant l'histoire)
//!   10..12  u16 LE         fanions, réservés, valent 0
//!   12..16  u32 LE         nombre de sections N
//!
//! TABLE DES SECTIONS — N entrées de 56 octets, contiguës après l'en-tête
//!    0..1   u8             nature : 1 manifeste, 2 document, 3 actif, 4 journal (réservé)
//!    1..8   7 octets       réservés, valent 0
//!    8..16  u64 LE         offset du contenu depuis le début du fichier
//!   16..24  u64 LE         longueur du contenu
//!   24..56  [u8; 32]       sha256(contenu)
//!
//! CONTENUS — concaténés, dans l'ordre de la table
//! ```
//!
//! # Pourquoi la table est de taille fixe
//!
//! Elle se lit d'un bloc, avant tout contenu : on connaît la liste complète des sections et
//! leurs sommes de contrôle après 16 + 56 N octets. Un fichier tronqué est donc détecté sans
//! avoir rien décodé, et une version future peut ajouter une nature de section (le journal,
//! nature 4) que cette version **saute** au lieu de refuser le fichier.
//!
//! # Pourquoi la somme de contrôle est un sha256 et pas un CRC
//!
//! Pour un actif, `sha256(contenu)` **est** son adresse de contenu (§ 8, « assets
//! content-addressed »). Le même champ sert donc de vérification d'intégrité et
//! d'identité : deux occurrences de la même image donnent la même entrée, donc un seul
//! contenu écrit. Le sha256 est déjà dans le dépôt — [`crate::hash::sha256`] — et ne coûte
//! aucune dépendance.

use crate::error::{CoreError, CoreResult};
use crate::hash::sha256;

/// Magie du conteneur. `0x1a` final = `Ctrl-Z`, qui stoppe l'affichage d'un `type` sous
/// Windows : un `.glucose` ouvert par erreur dans un terminal ne le remplit pas de binaire.
pub const MAGIC: [u8; 8] = *b"GLUCOSE\x1a";
/// Version du conteneur produite par cette build.
///
/// **3 depuis le 24/09/2026** : la base peut être suivie d'une histoire en ajout seul
/// (`persist::histoire`). Une base v2 est une base v3 à l'histoire vide — elle se lit telle
/// quelle, et passe à 3 quand sa première entrée s'ajoute, pour qu'une build plus ancienne la
/// refuse au lieu d'en montrer un état périmé.
pub const CONTAINER_VERSION: u16 = 3;
/// Plus ancienne version de conteneur que cette build sait lire.
pub const MIN_READABLE_VERSION: u16 = 2;
/// **4 depuis le 11/12/2026 : l'en-tête dit le plus haut schéma de document jamais écrit dans le
/// fichier** (🐞 97, fiche 324), en ses octets 10..12 — les « fanions », nuls jusque-là.
///
/// Chaque entrée de l'histoire s'écrit au plus petit schéma qui la dit (`au_plus_petit_schema`) ;
/// une version qui ne connaissait pas celui d'un geste le rejouait jusqu'à lui, s'arrêtait, puis
/// écrivait un instantané de cet état ancien : le travail plus récent était recouvert sans un mot.
/// Toute version d'avant refuse un en-tête v4 (« mets Glucose à jour ») avant de rejouer quoi que
/// ce soit ; une version d'aujourd'hui refuse un schéma qu'elle ne connaît pas. Le fichier ne
/// passe à 4 qu'à sa première entrée qu'une version encore en usage ne saurait pas lire (au-delà
/// de `SCHEMA_ECRIT_AU_MOINS`) : les autres restent ouverts à toutes.
pub const ENTETE_QUI_DIT_SON_SCHEMA: u16 = 4;

/// Les octets 8..12 d'un en-tête qui dit ce schéma.
pub fn entete_du_schema(schema: u16) -> [u8; 4] {
    let [a, b] = ENTETE_QUI_DIT_SON_SCHEMA.to_le_bytes();
    let [c, d] = schema.to_le_bytes();
    [a, b, c, d]
}

/// **La version et le schéma que dit un en-tête** (ses octets 8..12), refusés si cette build ne
/// les lit pas : le schéma vaut 0 avant la v4.
pub fn version_et_schema(octets: [u8; 4]) -> CoreResult<(u16, u16)> {
    let version = u16::from_le_bytes([octets[0], octets[1]]);
    let mot = u16::from_le_bytes([octets[2], octets[3]]);
    if version > ENTETE_QUI_DIT_SON_SCHEMA {
        return Err(CoreError::DeserializationError(format!(
            "projet écrit au format .glucose v{version}, cette version de Glucose lit jusqu'à \
             la v{ENTETE_QUI_DIT_SON_SCHEMA} — mets Glucose à jour pour l'ouvrir"
        )));
    }
    if version < MIN_READABLE_VERSION {
        return Err(CoreError::DeserializationError(format!(
            "projet écrit au format .glucose v{version}, antérieur au format binaire v{MIN_READABLE_VERSION} — \
             l'importeur des projets v1 (TypeScript) n'est pas encore livré, garde ce fichier tel quel"
        )));
    }
    if version < ENTETE_QUI_DIT_SON_SCHEMA && mot != 0 {
        return Err(CoreError::DeserializationError(format!(
            "fanions d'en-tête inconnus ({mot:#06x}) : ce projet utilise une extension du \
             format que cette version ignore — mets Glucose à jour"
        )));
    }
    if mot > super::DOCUMENT_VERSION {
        return Err(CoreError::DeserializationError(format!(
            "ce projet a été écrit par une version plus récente de Glucose (schéma v{mot}, \
             celle-ci lit jusqu'au v{}) — mets Glucose à jour pour l'ouvrir",
            super::DOCUMENT_VERSION
        )));
    }
    Ok((version, mot))
}

pub const HEADER_LEN: usize = 16;
pub const ENTRY_LEN: usize = 56;

pub const KIND_MANIFEST: u8 = 1;
pub const KIND_DOCUMENT: u8 = 2;
pub const KIND_ASSET: u8 = 3;
/// Réservé au journal incrémental du § 8. Cette version l'ignore au lieu de refuser le
/// fichier : un `.glucose` écrit par une build à journal reste ouvrable ici.
pub const KIND_JOURNAL: u8 = 4;

/// Une section prête à être écrite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub kind: u8,
    pub payload: Vec<u8>,
}

/// Une section lue et vérifiée, empruntée au tampon du fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedSection<'a> {
    pub kind: u8,
    pub digest: [u8; 32],
    pub payload: &'a [u8],
}

fn kind_name(kind: u8) -> &'static str {
    match kind {
        KIND_MANIFEST => "le manifeste",
        KIND_DOCUMENT => "le document",
        KIND_ASSET => "un actif",
        KIND_JOURNAL => "le journal",
        _ => "une section inconnue",
    }
}

/// Assemble un conteneur complet. Infaillible : tout est déjà en mémoire.
pub fn assemble(sections: &[Section]) -> Vec<u8> {
    let table_len = ENTRY_LEN * sections.len();
    let body_len: usize = sections.iter().map(|s| s.payload.len()).sum();
    let mut out = Vec::with_capacity(HEADER_LEN + table_len + body_len);

    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&CONTAINER_VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(sections.len() as u32).to_le_bytes());

    let mut offset = (HEADER_LEN + table_len) as u64;
    for section in sections {
        out.push(section.kind);
        out.extend_from_slice(&[0u8; 7]);
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&(section.payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&sha256(&section.payload));
        offset += section.payload.len() as u64;
    }

    for section in sections {
        out.extend_from_slice(&section.payload);
    }
    out
}

fn truncated(what: &str) -> CoreError {
    CoreError::DeserializationError(format!(
        "fichier .glucose tronqué : {what} manque — la sauvegarde a été interrompue, \
         rouvre la copie précédente du projet"
    ))
}

/// Lit l'en-tête et rend le nombre de sections annoncé.
fn read_header(bytes: &[u8]) -> CoreResult<usize> {
    if bytes.len() < HEADER_LEN {
        return Err(truncated("l'en-tête"));
    }
    if bytes[0..8] != MAGIC {
        return Err(CoreError::DeserializationError(
            "ce fichier n'est pas un projet Glucose : sa signature ne correspond pas — \
             vérifie que tu ouvres bien un fichier .glucose"
                .to_string(),
        ));
    }

    version_et_schema([bytes[8], bytes[9], bytes[10], bytes[11]])?;

    let count = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    usize::try_from(count).map_err(|_| {
        CoreError::DeserializationError(
            "nombre de sections hors des capacités de cette machine — fichier corrompu".to_string(),
        )
    })
}

/// Lit une entrée de la table et vérifie les bornes puis la somme de contrôle du contenu.
///
/// Les contenus se suivent, comme [`assemble`] les écrit : chacun commence où `fin` dit que le précédent s'arrête, ou plus
/// loin. Mille sections posées sur les mêmes octets les feraient relire mille fois (🐞 302).
fn read_entry<'a>(bytes: &'a [u8], entry: &[u8], fin: &mut usize) -> CoreResult<ParsedSection<'a>> {
    let kind = entry[0];
    if entry[1..8] != [0u8; 7] {
        return Err(CoreError::DeserializationError(format!(
            "octets réservés non nuls dans la table de sections pour {} — fichier corrompu",
            kind_name(kind)
        )));
    }

    let offset = u64::from_le_bytes([
        entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
    ]);
    let length = u64::from_le_bytes([
        entry[16], entry[17], entry[18], entry[19], entry[20], entry[21], entry[22], entry[23],
    ]);
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&entry[24..56]);

    let start = usize::try_from(offset).map_err(|_| truncated("un contenu de section"))?;
    let len = usize::try_from(length).map_err(|_| truncated("un contenu de section"))?;
    let end = start
        .checked_add(len)
        .ok_or_else(|| truncated("un contenu de section"))?;
    if end > bytes.len() {
        return Err(CoreError::DeserializationError(format!(
            "fichier .glucose tronqué : {} annonce {} octets à l'offset {}, le fichier n'en compte que {} — \
             rouvre la copie précédente du projet",
            kind_name(kind),
            len,
            start,
            bytes.len()
        )));
    }

    if start < *fin {
        return Err(CoreError::DeserializationError(format!(
            "{} commence avant la fin de ce qui le précède — fichier corrompu",
            kind_name(kind)
        )));
    }
    *fin = end;

    let payload = &bytes[start..end];
    if sha256(payload) != digest {
        return Err(CoreError::DeserializationError(format!(
            "somme de contrôle fausse pour {} : le fichier a été altéré ou l'écriture a été \
             interrompue — rouvre la copie précédente du projet",
            kind_name(kind)
        )));
    }

    Ok(ParsedSection {
        kind,
        digest,
        payload,
    })
}

/// Vérifie l'en-tête, la table et **toutes** les sommes de contrôle, puis rend les sections.
///
/// Aucun contenu n'est décodé ici : le conteneur est prouvé intègre avant que le moindre
/// champ du document ne soit interprété.
pub fn parse(bytes: &[u8]) -> CoreResult<Vec<ParsedSection<'_>>> {
    let count = read_header(bytes)?;
    let table_end = HEADER_LEN
        .checked_add(
            ENTRY_LEN
                .checked_mul(count)
                .ok_or_else(|| truncated("la table des sections"))?,
        )
        .ok_or_else(|| truncated("la table des sections"))?;
    if bytes.len() < table_end {
        return Err(truncated("la table des sections"));
    }

    let mut sections = Vec::with_capacity(count.min(64));
    let mut fin = table_end;
    for index in 0..count {
        let start = HEADER_LEN + index * ENTRY_LEN;
        sections.push(read_entry(
            bytes,
            &bytes[start..start + ENTRY_LEN],
            &mut fin,
        )?);
    }
    Ok(sections)
}

/// Rend l'unique section de la nature demandée, ou une erreur qui dit laquelle manque.
pub fn require<'a>(sections: &[ParsedSection<'a>], kind: u8) -> CoreResult<ParsedSection<'a>> {
    sections
        .iter()
        .find(|s| s.kind == kind)
        .copied()
        .ok_or_else(|| {
            CoreError::DeserializationError(format!(
                "{} est absent du fichier .glucose — le projet est incomplet, rouvre la copie précédente",
                kind_name(kind)
            ))
        })
}
