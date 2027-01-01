//! Persistance : le format `.glucose` v2 (répare R-01).
//!
//! Tout ce module est **pur** : il transforme un [`Project`] en `Vec<u8>` et l'inverse. Aucune
//! ouverture de fichier, aucun dialogue, aucune horloge — l'I/O vit dans `glucose-desktop`,
//! ce qui rend le format testable sans fenêtre (standard § 7.1).
//!
//! # Le conteneur
//!
//! ```text
//! .glucose
//! ├── manifeste     version du schéma, nom, date, table des actifs (clé → sha256)
//! ├── document      projet, tableaux, images, annotations, dossiers, domaines, presets
//! └── actifs        un contenu par sha256 distinct, dédupliqué
//! ```
//!
//! La disposition exacte des octets de l'en-tête et de la table est documentée dans
//! [`container`]. Les conventions de champ (petit-boutiste, varints, `f64` par ses bits) le
//! sont dans [`bytes`].
//!
//! # Deux numéros de version, et pourquoi
//!
//! - [`container::CONTAINER_VERSION`] décrit l'**enveloppe** : en-tête, table, sommes de
//!   contrôle. Elle ne bougera que si la structure du fichier change.
//! - [`DOCUMENT_VERSION`] décrit le **schéma du modèle**. C'est celui qui bougera à chaque
//!   champ ajouté, et c'est sur lui que se brancheront les migrations chaînées `v1 → v2 → v3`
//!   du § 8.
//!
//! Les séparer évite de faire monter la version du conteneur — donc de casser la lecture par
//! les outils — à chaque évolution du modèle.
//!
//! # Ce que ce format laisse ouvert
//!
//! - **Le journal incrémental** : la nature de section [`container::KIND_JOURNAL`] est
//!   réservée et **sautée** à la lecture. Une build à journal peut donc écrire un fichier que
//!   cette build ouvre encore, en perdant seulement les commandes non fusionnées.
//! - **L'import v1** : un conteneur de version inférieure à
//!   [`container::MIN_READABLE_VERSION`] est refusé par un message qui nomme l'importeur
//!   manquant, au lieu d'un « fichier corrompu » trompeur.

pub mod bytes;
pub mod container;
pub mod excalidraw;
pub mod histoire;
pub mod inflate;
pub mod json_canvas;
pub mod manifest;
pub mod tauri;

mod annotation;
mod document;
mod image;
mod reserve;
mod storyboard;
mod tags;

use crate::error::{CoreError, CoreResult};
use crate::hash::sha256;
use crate::types::{AssetStore, Project};
use bytes::{Reader, Reste, Writer};
use container::Section;
use manifest::{AssetEntry, Manifest};
use std::collections::HashMap;
use std::sync::Arc;

/// Version du schéma du document produite par cette build.
///
/// **Passée à 2 le 22/09/2026** : les images portent leur recadrage (RECADRAGE-1). Un document
/// v1 reste lisible — ses images sont entières, ce qu'elles étaient avant que le geste
/// n'existe — et c'est la première migration chaînée que le § 8 annonçait.
///
/// **Passée à 3 le 13/10/2026** : un tableau porte la grille de son storyboard (STORYBOARD-2).
///
/// **Passée à 4 le 14/10/2026** : une case porte sa durée, son plan et ses champs ; le
/// storyboard, la durée d'une case et le nom de ses champs (fiche 67).
///
/// **Passée à 5 le 14/10/2026** : un tableau porte plusieurs storyboards, et chaque case nomme
/// le sien (fiche 68). Le schéma 4 n'a vécu qu'une après-midi, mais une build l'a écrit chez
/// lui : il se relit, et son témoin est écrit par cette build-là.
///
/// **Passée à 6 le 17/11/2026** : une image porte son miroir (MIROIR-1, fiche 118). Un document
/// v5 se relit, ses images non retournées ; une version d'avant refuse un document v6 par son
/// message (« mets Glucose à jour »), jamais en silence.
///
/// **Passée à 7 le 25/11/2026** : une vidéo porte ses choix (VIDEO-2). Et depuis, **chaque document
/// s'écrit au plus petit schéma qui le dit** ([`au_plus_petit_schema`]) : 6 tant qu'aucune vidéo
/// n'a de choix — la beta.6 d'un téléphone continue de lire ses lettres et ses documents.
///
/// **Passée à 8 le 28/11/2026** : une vidéo gardée à côté porte son affiche (fiche 195) — 8 pour
/// le seul document qui en a une.
///
/// **Passée à 9 le 28/11/2026** : un texte dit si sa largeur suit son texte (TEXT-FIT-3, fiche
/// 197) — 9 pour le seul document qui en a un.
///
/// **Passée à 10 le 29/11/2026** : un storyboard dit le papier de ses planches (fiche 205) — 10
/// pour le seul document dont un storyboard les veut sombres.
///
/// **Passée à 11 le 29/11/2026** : un storyboard dit où s'écrit le numéro d'une case et comment
/// il se compte (fiche 206) — 11 pour le seul document qui en change un.
///
/// **Passée à 12 le 29/11/2026** : chaque champ d'un storyboard dit s'il s'écrit sous les cases
/// (fiche 209) — 12 pour le seul document qui en montre un.
///
/// **Passée à 13 le 29/11/2026** : une image dit si elle se montre en pixels nets (fiche 214) —
/// 13 pour le seul document qui en a une.
///
/// **Passée à 14 le 29/11/2026** : une image dit si elle se montre en niveaux de gris (fiche
/// 215) — 14 pour le seul document qui en a une.
///
/// **Passée à 15 le 29/11/2026** : une image dit son opacité (fiche 216) — 15 pour le seul
/// document qui en a une moins qu'opaque.
///
/// **Passée à 16 le 11/12/2026** : dans l'histoire du fichier, l'après d'une case peut s'écrire
/// comme ce qui change depuis son avant (fiche 325) — 16 pour le seul geste qui y gagne ; la
/// salle ne l'écrit jamais.
///
/// **Passée à 17 pour la réserve** (RESERVE-1, fiches 671 et 677) : une image et chaque sorte d'annotation finissent par ce que
/// d'autres versions y ont écrit — 17 pour le seul nœud qui en porte. Aucune version n'y connaît encore rien.
pub const DOCUMENT_VERSION: u16 = 17;

/// Le schéma depuis lequel une image porte son recadrage (RECADRAGE-1).
///
/// Nommé plutôt qu'écrit en chiffre à l'endroit du test : un `if version < 2` au fond d'un
/// lecteur ne dit pas de quel champ il parle, et le jour où le schéma monte à 3, personne ne
/// sait plus lequel des `2` disséminés désignait celui-ci.
pub const RECADRAGE_DEPUIS: u16 = 2;
/// Le schéma depuis lequel un tableau porte la grille de son storyboard (STORYBOARD-2).
pub const STORYBOARD_DEPUIS: u16 = 3;
/// Le schéma depuis lequel une case porte sa durée, son plan et ses champs (fiche 67).
pub const ANIMATIQUE_DEPUIS: u16 = 4;
/// Le schéma depuis lequel un tableau porte plusieurs storyboards (fiche 68).
pub const SEQUENCES_DEPUIS: u16 = 5;
/// Le schéma depuis lequel une image porte son miroir (MIROIR-1, fiche 118).
pub const MIROIR_DEPUIS: u16 = 6;
/// Le schéma depuis lequel une vidéo porte ses choix (VIDEO-2, fiche 170).
pub const VIDEO_DEPUIS: u16 = 7;
/// Le schéma depuis lequel une vidéo gardée à côté porte son affiche (fiche 195).
pub const AFFICHE_DEPUIS: u16 = 8;
/// Le schéma depuis lequel un texte dit si sa largeur suit son texte (TEXT-FIT-3, fiche 197).
pub const LIBRE_DEPUIS: u16 = 9;
/// Le schéma depuis lequel un storyboard dit le papier de ses planches (fiche 205).
pub const PLANCHE_DEPUIS: u16 = 10;
/// Le schéma depuis lequel un storyboard dit la place et le compte de ses numéros (fiche 206).
pub const NUMERO_DEPUIS: u16 = 11;
/// Le schéma depuis lequel un champ de storyboard dit s'il s'écrit sous les cases (fiche 209).
pub const CHAMPS_DEPUIS: u16 = 12;
/// Le schéma depuis lequel une image dit si elle se montre en pixels nets (fiche 214).
pub const PIXELS_NETS_DEPUIS: u16 = 13;
/// Le schéma depuis lequel une image dit si elle se montre en niveaux de gris (fiche 215).
pub const GRIS_DEPUIS: u16 = 14;
/// Le schéma depuis lequel une image dit son opacité (fiche 216).
pub const OPACITE_DEPUIS: u16 = 15;
/// Le schéma depuis lequel l'après d'une case du fichier peut s'écrire en différence (fiche 325).
pub const APRES_EN_DIFFERENCE_DEPUIS: u16 = 16;
/// Le schéma depuis lequel une image et une annotation finissent par leur réserve (RESERVE-1).
pub const RESERVE_DEPUIS: u16 = 17;
/// **Le plus ancien schéma qu'on écrit encore** : celui de la beta.6. Chaque champ venu après ne
/// le fait dépasser qu'à un document qui s'en sert — un Glucose plus ancien ne refuse que ce
/// qu'il ne saurait pas dire.
pub const SCHEMA_ECRIT_AU_MOINS: u16 = MIROIR_DEPUIS;
/// Plus ancien schéma de document que cette build sait lire.
pub const MIN_READABLE_DOCUMENT_VERSION: u16 = 1;
/// Extension de fichier, sans le point.
pub const FILE_EXTENSION: &str = "glucose";

/// Le contenu complet d'un fichier `.glucose` relu.
#[derive(Debug, Clone, PartialEq)]
pub struct GlucoseFile {
    pub project: Project,
    pub assets: AssetStore,
    pub manifest: Manifest,
    /// Le nom de ses photos, que leur clé ne dit pas (fiche 329).
    pub noms: crate::types::NomsDesPhotos,
    /// D'où viennent les mots qu'une IA d'internet y a écrits (fiche 561).
    pub origines: Vec<crate::store::journal::Origine>,
}

#[cfg(test)]
mod schema_tests;

#[cfg(test)]
mod essais_du_format_tests;

#[cfg(test)]
mod un_geste_de_chaque_tests;

// ── Document seul ───────────────────────────────────────────────────────────

/// **Écrit au plus petit schéma qui dit tout** et rend ce schéma avec les octets : `ecrire` part
/// au [`SCHEMA_ECRIT_AU_MOINS`] ; si une valeur ne s'y dit pas, l'écrivain l'a noté
/// ([`Writer::exiger`]) et tout se réécrit une fois, au schéma qu'elle exige. Les écrivains
/// disent eux-mêmes ce qu'ils n'ont pas pu dire : aucune liste à tenir à côté d'eux.
pub fn au_plus_petit_schema(ecrire: impl Fn(&mut Writer)) -> (u16, Vec<u8>) {
    let mut w = Writer::au_schema(SCHEMA_ECRIT_AU_MOINS);
    ecrire(&mut w);
    match w.exige() {
        Some(schema) => {
            let mut w = Writer::au_schema(schema);
            ecrire(&mut w);
            (schema, w.into_bytes())
        }
        None => (SCHEMA_ECRIT_AU_MOINS, w.into_bytes()),
    }
}

/// Écrit le document dans un tampon, au schéma du tampon (une lettre de la salle le porte).
pub(crate) fn ecrire_le_document(w: &mut Writer, project: &Project) {
    document::write_project(w, project);
}

/// Le document nu, au plus petit schéma qui le dit.
pub fn encode_document_au_plus_petit(project: &Project) -> (u16, Vec<u8>) {
    au_plus_petit_schema(|w| document::write_project(w, project))
}

/// Sérialise le document nu, sans conteneur ni somme de contrôle.
///
/// Utile pour un test d'aller-retour ciblé et, demain, pour le journal incrémental qui aura
/// besoin d'écrire un point de reprise sans réécrire les actifs.
pub fn encode_document(project: &Project) -> Vec<u8> {
    let mut w = Writer::with_capacity(4096);
    document::write_project(&mut w, project);
    w.into_bytes()
}

/// Relit un document nu produit par [`encode_document`], au schéma de cette build.
///
/// Un document nu n'a pas de manifeste, donc rien ne dit de quel schéma il vient : il ne
/// s'emploie que pour un aller-retour dans la même build. Un fichier `.glucose`, lui, passe
/// par [`decode_document_v`], qui reçoit la version que son manifeste porte.
pub fn decode_document(payload: &[u8]) -> CoreResult<Project> {
    decode_document_v(payload, DOCUMENT_VERSION)
}

/// Relit un document nu écrit au schéma `version`.
pub fn decode_document_v(payload: &[u8], version: u16) -> CoreResult<Project> {
    decode_document_dans(payload, version, &mut Reste::entier())
}

/// Le même, dans la place qui `reste` : elle en sort entamée, que le document y tienne ou non.
pub(crate) fn decode_document_dans(
    payload: &[u8],
    version: u16,
    reste: &mut Reste,
) -> CoreResult<Project> {
    let mut r = Reader::avec(payload, *reste);
    let lu = document::read_project(&mut r, version);
    *reste = r.reste();
    let mut project = lu?;
    r.finish()?;
    project.ramener_en_lisant();
    Ok(project)
}

// ── Fichier complet ─────────────────────────────────────────────────────────

/// Construit le fichier `.glucose` complet.
///
/// `saved_at` est fourni par l'appelant (millisecondes Unix) : le noyau ne lit jamais l'horloge,
/// sinon deux encodages du même projet ne seraient plus comparables en test.
///
/// Les actifs sont **dédupliqués par contenu** : deux clés portant les mêmes octets partagent
/// une unique section, et un actif présent deux fois n'est écrit qu'une fois.
pub fn encode(project: &Project, assets: &AssetStore, saved_at: i64) -> Vec<u8> {
    let mut entries: Vec<AssetEntry> = assets
        .blobs
        .iter()
        .map(|(key, data)| AssetEntry {
            key: key.clone(),
            digest: sha256(data),
            size: data.len() as u64,
        })
        .collect();
    // Ordre stable : deux enregistrements du même projet donnent les mêmes octets.
    entries.sort_by(|a, b| a.key.cmp(&b.key));

    let (schema, document) = encode_document_au_plus_petit(project);
    let mut sections = Vec::with_capacity(2 + entries.len());
    sections.push(Section {
        kind: container::KIND_MANIFEST,
        payload: manifest::encode(&Manifest {
            document_version: schema,
            project_name: project.name.clone(),
            saved_at,
            assets: entries.clone(),
        }),
    });
    sections.push(Section {
        kind: container::KIND_DOCUMENT,
        payload: document,
    });

    let mut written: Vec<[u8; 32]> = Vec::with_capacity(entries.len());
    for entry in &entries {
        if written.contains(&entry.digest) {
            continue;
        }
        let Some(data) = assets.get(&entry.key) else {
            continue;
        };
        written.push(entry.digest);
        sections.push(Section {
            kind: container::KIND_ASSET,
            payload: data.to_vec(),
        });
    }

    container::assemble(&sections)
}

/// Le même, suivi d'**entrées facultatives** : ce qu'un lot copié dit de plus que ses nœuds. Une version d'avant les enjambe.
pub fn encode_avec(
    (project, assets, saved_at): (&Project, &AssetStore, i64),
    entrees: impl IntoIterator<Item = (u8, Vec<u8>)>,
) -> Vec<u8> {
    let mut fichier = encode(project, assets, saved_at);
    let Ok(mut chaine) = histoire::Chaine::de_la_base(&fichier) else {
        return fichier;
    };
    for (nature, contenu) in entrees {
        fichier.extend(chaine.encadrer(nature, &contenu));
    }
    fichier
}

/// Relit un fichier `.glucose` complet, **histoire comprise**, depuis la mémoire.
///
/// L'intégrité de la base est prouvée avant tout décodage : en-tête, table, puis **chaque**
/// somme de contrôle. L'histoire qui la suit est rejouée ([`histoire::ouvrir`]) : l'état rendu
/// est celui du document au dernier geste écrit, jamais celui d'une base périmée. Un fichier
/// tronqué ou altéré rend une [`CoreError::DeserializationError`] dont le message dit quoi
/// faire (standard § 6.5), jamais une panique ni un document à moitié juste.
///
/// Le bureau n'emploie pas cette fonction : il ouvre sans lire les images
/// ([`histoire::ouvrir`] sur le fichier). Elle sert à relire d'un bloc — les épreuves, les
/// outils.
pub fn decode(file: &[u8]) -> CoreResult<GlucoseFile> {
    decode_dans(file, usize::MAX)
}

/// Le même, si ses nœuds tiennent dans `place` octets de mémoire (🐞 540) : sinon [`CoreError::PasLaPlace`].
pub fn decode_dans(file: &[u8], place: usize) -> CoreResult<GlucoseFile> {
    container::parse(file)?;
    let ouvert = histoire::ouvrir_dans(&mut std::io::Cursor::new(file), place)?;
    let assets = rebuild_assets(file, &ouvert)?;
    Ok(GlucoseFile {
        origines: ouvert.provenances.origines_de(&ouvert.projet),
        noms: ouvert.noms,
        project: ouvert.projet,
        assets,
        manifest: ouvert.manifeste,
    })
}

fn check_document_version(version: u16) -> CoreResult<()> {
    if version > DOCUMENT_VERSION {
        return Err(CoreError::DeserializationError(format!(
            "document au schéma v{version}, cette version de Glucose lit jusqu'au schéma \
             v{DOCUMENT_VERSION} — mets Glucose à jour pour ouvrir ce projet"
        )));
    }
    if version < MIN_READABLE_DOCUMENT_VERSION {
        return Err(CoreError::DeserializationError(format!(
            "document au schéma v{version}, antérieur au plus ancien schéma lisible \
             (v{MIN_READABLE_DOCUMENT_VERSION}) — la migration de ce schéma n'est pas encore livrée"
        )));
    }
    Ok(())
}

/// Réassocie chaque clé d'image au contenu qui porte son empreinte, et le vérifie — **une fois par contenu** : mille clés
/// d'une même image ne coûtent qu'elle (🐞 302).
fn rebuild_assets(file: &[u8], ouvert: &histoire::Ouvert) -> CoreResult<AssetStore> {
    let mut store = AssetStore::new();
    let mut lus: HashMap<[u8; 32], Arc<Vec<u8>>> = HashMap::new();
    let annonces: HashMap<&str, u64> = ouvert
        .manifeste
        .assets
        .iter()
        .map(|a| (a.key.as_str(), a.size))
        .collect();
    for (cle, empreinte) in &ouvert.liens {
        let absent = || {
            CoreError::DeserializationError(format!(
                "l'actif « {cle} » est annoncé par le manifeste mais absent du fichier — \
                 le projet a été enregistré incomplètement, rouvre la copie précédente"
            ))
        };
        let tranche = ouvert.objets.get(empreinte).ok_or_else(absent)?;
        let debut = usize::try_from(tranche.offset).map_err(|_| absent())?;
        let octets = file
            .get(debut..debut + tranche.longueur as usize)
            .ok_or_else(absent)?;
        if let Some(&taille) = annonces.get(cle.as_str()) {
            if octets.len() as u64 != taille {
                return Err(CoreError::DeserializationError(format!(
                    "l'actif « {cle} » fait {} octets au lieu des {taille} annoncés — fichier corrompu",
                    octets.len()
                )));
            }
        }
        if let Some(deja) = lus.get(empreinte) {
            store.insert(cle.clone(), Arc::clone(deja));
            continue;
        }
        if sha256(octets) != *empreinte {
            return Err(CoreError::DeserializationError(format!(
                "l'image « {cle} » ne correspond plus à son empreinte — fichier corrompu"
            )));
        }
        let octets = Arc::new(octets.to_vec());
        lus.insert(*empreinte, Arc::clone(&octets));
        store.insert(cle.clone(), octets);
    }
    Ok(store)
}

/// Nombre de sections d'actif réellement écrites — la preuve de la déduplication.
pub fn asset_section_count(file: &[u8]) -> CoreResult<usize> {
    Ok(container::parse(file)?
        .iter()
        .filter(|s| s.kind == container::KIND_ASSET)
        .count())
}
