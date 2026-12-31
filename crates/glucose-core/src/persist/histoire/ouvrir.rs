//! Ouvrir un document : sa base, puis son histoire, **sans lire ses images**.
//!
//! Un document de 180 Mo s'ouvre en lisant son en-tête, sa table, son manifeste, son
//! document, puis les en-têtes de son histoire et ses entrées légères. Les octets des images
//! sont enjambés : on retient seulement **où** ils sont, et l'empreinte qu'ils annoncent. Ils
//! se lisent — et se vérifient — le jour où l'on en a besoin.
//!
//! # L'état rejoué
//!
//! L'état s'obtient depuis le **dernier instantané** (ou la base), en appliquant dans l'ordre
//! les gestes et les vues qui le suivent. Un geste qui ne s'applique pas — ce qui voudrait
//! dire qu'une édition a contourné le journal — arrête le rejeu : le document s'ouvre dans le
//! dernier état cohérent, et [`Ouvert::geste_en_echec`] le dit.

use super::super::container::{
    version_et_schema, ENTRY_LEN, HEADER_LEN, KIND_ASSET, KIND_DOCUMENT, KIND_MANIFEST, MAGIC,
};
use super::super::manifest::{self, Manifest};
use super::{lire_geste_en_notant, lire_instantane, lire_jalon, lire_lien};
use super::{nature, suivante, vue, Auteur, Chaine, Jalon, Largeurs, Note, NoteVisee, Vue, ENTETE};
use crate::error::{CoreError, CoreResult};
use crate::hash::sha256;
use crate::monde::Ramenes;
use crate::persist::bytes::{trop_grand, Reader, Reste};
use crate::store::journal::{suivre_l_ecriture, suivre_les_mains, Provenances};
use crate::types::{NomsDesPhotos, Project};
use enjamber::Enjambee;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};

/// Où sont les octets d'une image dans le fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tranche {
    pub offset: u64,
    pub longueur: u64,
}

/// Un geste de l'histoire, repéré sans être relu : de quoi le retrouver, le dater, et savoir qui
/// l'a fait (MAIN-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repere {
    /// Position de son contenu dans le fichier, et longueur.
    pub tranche: Tranche,
    pub instant: i64,
    pub auteur: u64,
}

/// Un instantané de l'histoire : après combien de gestes, et où.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instantane {
    pub apres: usize,
    pub tranche: Tranche,
}

/// Ce qu'un fichier ouvert a rendu.
#[derive(Debug, Clone, PartialEq)]
pub struct Ouvert {
    /// L'état du document : la base ou le dernier instantané, et ce qui les suit.
    pub projet: Project,
    pub manifeste: Manifest,
    /// Les octets de chaque image, par empreinte.
    pub objets: HashMap<[u8; 32], Tranche>,
    /// Chaque clé d'image du document, liée à l'empreinte de ses octets.
    pub liens: HashMap<String, [u8; 32]>,
    /// Tous les gestes, dans l'ordre : c'est la réglette de la Time Machine.
    pub gestes: Vec<Repere>,
    /// Les jalons, chacun avec le nombre de gestes qui le précèdent.
    pub jalons: Vec<(usize, Jalon)>,
    /// **Qui sont les auteurs déclarés** (MAIN-1), par identifiant. Un identifiant absent est
    /// un lancement de Glucose par l'humain.
    pub auteurs: HashMap<u64, Auteur>,
    /// **Les écrits attachés aux gestes** (NOTE-1), dans l'ordre où ils ont été écrits.
    pub notes: Vec<Note>,
    /// **Les écrits que l'humain a retirés** de ce que les IA relisent (RETRAIT-1, fiche 153) :
    /// toujours dans [`Self::notes`], pour la Time Machine.
    pub retires: HashSet<NoteVisee>,
    /// **La largeur de chaque rideau**, telle qu'on l'a tirée ici : la dernière écrite.
    pub largeurs: Largeurs,
    /// **Le nom de chaque photo** que sa clé ne dit pas (fiche 329).
    pub noms: NomsDesPhotos,
    /// **Quand on est arrivé dans le canevas d'un autre** : les gestes d'avant portent cette heure au plus tard, et non la leur.
    /// `None` : il est né ici, ou une version d'avant l'a rejoint.
    pub arrivee: Option<i64>,
    /// **Les nœuds qu'un agent a posés et que l'humain n'a pas touchés depuis** (MAIN-1), relus
    /// dans l'histoire — seulement quand un agent y est déclaré : un document où seul l'humain a
    /// travaillé n'en relit aucun geste de plus.
    pub des_agents: HashSet<String>,
    /// **Qui a écrit chaque nœud, et quand** (MCP-AUTEUR, fiche 181), relu geste après geste.
    pub provenances: Provenances,
    pub instantanes: Vec<Instantane>,
    /// Là où la prochaine entrée s'écrira, et la chaîne à y reprendre.
    pub fin: u64,
    pub chaine: Chaine,
    /// La chaîne juste après le dernier geste — la graine s'il n'y en a aucun. C'est à ce
    /// point qu'un texte en cours de frappe s'accroche ([`super::saisie`]).
    pub dernier_geste: Chaine,
    /// Octets de fin qui ne suivaient pas la chaîne — une écriture interrompue. Zéro pour un
    /// fichier intact.
    pub fin_ignoree: u64,
    /// La version de conteneur lue dans l'en-tête : 2 tant que rien n'a été ajouté.
    pub version_du_conteneur: u16,
    /// Le plus haut schéma que l'en-tête dit écrit dans le fichier (🐞 97) : 0 avant la v4.
    pub schema_de_l_entete: u16,
    /// Octets de gestes écrits depuis le dernier instantané, et taille de celui-ci : de quoi
    /// décider quand en écrire un autre.
    pub octets_depuis_l_instantane: u64,
    pub taille_de_l_instantane: u64,
    /// Le rang du geste qui n'a pas pu se rejouer, s'il y en a un.
    pub geste_en_echec: Option<usize>,
    /// **Les entrées abîmées qu'on a enjambées** (fiche 328) : leur place, et le rang du geste
    /// en échec qui les tient dans la réglette — un geste, ou une entrée dont la nature n'est
    /// pas sûre. Vide pour un fichier intact.
    pub abimees: Vec<Abimee>,
    /// **Les en-têtes abîmés retrouvés entiers** (fiche 330) : l'octet abîmé n'était pas dans le
    /// contenu, la bonne valeur est connue. Vide pour un fichier intact.
    pub en_tetes_refaits: Vec<EnTeteRefait>,
    /// Le document de la base, et son schéma : le point de départ du temps.
    pub base: Tranche,
    pub version_de_la_base: u16,
    /// Ce que cette lecture peut encore recopier au-delà de ce que le fichier porte (🐞 302).
    reste: Reste,
}

/// Lit un document entier depuis un lecteur à accès direct.
pub fn ouvrir<R: Read + Seek>(r: &mut R) -> CoreResult<Ouvert> {
    let taille = r.seek(SeekFrom::End(0)).map_err(io)?;
    let base = lire_la_base(r, taille)?;
    let manifeste = manifest::decode(&lire_section(r, &base.manifeste)?)?;
    super::super::check_document_version(manifeste.document_version)?;
    let document = super::super::decode_document_v(
        &lire_section(r, &base.document)?,
        manifeste.document_version,
    )?;
    let mut ouvert = Ouvert {
        base: Tranche {
            offset: base.document.offset,
            longueur: base.document.longueur,
        },
        version_de_la_base: manifeste.document_version,
        taille_de_l_instantane: base.document.payload.len() as u64,
        projet: document,
        objets: base.objets,
        liens: manifeste
            .assets
            .iter()
            .map(|a| (a.key.clone(), a.digest))
            .collect(),
        manifeste,
        gestes: Vec::new(),
        jalons: Vec::new(),
        auteurs: HashMap::new(),
        notes: Vec::new(),
        retires: HashSet::new(),
        largeurs: Largeurs::new(),
        noms: NomsDesPhotos::default(),
        arrivee: None,
        des_agents: HashSet::new(),
        provenances: Provenances::new(),
        instantanes: Vec::new(),
        fin: base.fin,
        chaine: base.graine,
        dernier_geste: base.graine,
        fin_ignoree: 0,
        version_du_conteneur: base.version,
        schema_de_l_entete: base.schema,
        octets_depuis_l_instantane: 0,
        geste_en_echec: None,
        abimees: Vec::new(),
        en_tetes_refaits: Vec::new(),
        reste: Reste::entier(),
    };
    lire_jusqu_au_bout(r, &mut ouvert)?;
    Ok(ouvert)
}

/// **Prolonge une histoire ouverte** des seules entrées écrites depuis (fiche 183) : ce que
/// [`ouvrir`] rendrait du fichier d'aujourd'hui, sans relire ce qui précède `o.fin` — sur son
/// document, ~115 ms pour tout rouvrir, presque rien pour deux gestes neufs. Le fichier ne
/// fait que grandir derrière sa chaîne ; s'il a raccourci, ou s'il faudrait enjamber une
/// entrée qui ne la suit pas, ce n'est plus celui qu'on a lu, et l'erreur le dit. Une erreur laisse `o` à moitié prolongé : le jeter, et rouvrir.
pub fn prolonger<R: Read + Seek>(r: &mut R, o: &mut Ouvert) -> CoreResult<()> {
    let abimees = o.abimees.len();
    lire_jusqu_au_bout(r, o)?;
    // Une écriture qui ne fait qu'ajouter suit la chaîne : enjamber ici, c'est que le fichier
    // n'est plus celui qu'on a lu (remplacé, abîmé derrière nous). La relecture entière, elle,
    // enjambe au bon endroit (fiche 328).
    if o.abimees.len() > abimees {
        return Err(CoreError::DeserializationError(
            "l'histoire ne suit plus ce qui a été lu : à relire entière".to_string(),
        ));
    }
    Ok(())
}

/// Lit et rejoue tout ce qui suit `o.fin`, en enjambant ce qui est abîmé.
fn lire_jusqu_au_bout<R: Read + Seek>(r: &mut R, o: &mut Ouvert) -> CoreResult<()> {
    let taille = r.seek(SeekFrom::End(0)).map_err(io)?;
    if taille < o.fin {
        return Err(super::tronque("l'histoire déjà lue"));
    }
    o.reste = Reste::entier();
    let a_rejouer = lire_la_queue(r, taille, o)?;
    o.reste = Reste::entier();
    rejouer(o, a_rejouer)
}

fn io(e: std::io::Error) -> CoreError {
    CoreError::IoError(e.to_string())
}

/// Une section de la base, repérée : sa place et son empreinte, sans son contenu.
struct Section {
    offset: u64,
    longueur: u64,
    empreinte: [u8; 32],
    /// Le contenu, pour les deux sections qu'on lit toujours ; vide pour une image.
    payload: Vec<u8>,
}

pub(super) struct Base {
    version: u16,
    pub(super) schema: u16,
    manifeste: Section,
    document: Section,
    objets: HashMap<[u8; 32], Tranche>,
    pub(super) fin: u64,
    pub(super) graine: Chaine,
}

pub(super) fn lire_la_base<R: Read + Seek>(r: &mut R, taille: u64) -> CoreResult<Base> {
    let mut entete = [0u8; HEADER_LEN];
    r.seek(SeekFrom::Start(0)).map_err(io)?;
    r.read_exact(&mut entete)
        .map_err(|_| super::tronque("l'en-tête"))?;
    let (version, schema) = verifier_l_entete(&entete)?;
    let n = u32::from_le_bytes([entete[12], entete[13], entete[14], entete[15]]) as u64;
    let longueur_table = n
        .checked_mul(ENTRY_LEN as u64)
        .filter(|l| HEADER_LEN as u64 + l <= taille)
        .ok_or_else(|| super::tronque("la table des sections"))?;
    let mut prefixe = entete.to_vec();
    prefixe.resize(HEADER_LEN + longueur_table as usize, 0);
    r.read_exact(&mut prefixe[HEADER_LEN..])
        .map_err(|_| super::tronque("la table des sections"))?;
    let graine = Chaine::de_la_base(&prefixe)?;
    let mut sections = Vec::with_capacity(n as usize);
    let mut fin = prefixe.len() as u64;
    for i in 0..n as usize {
        let e = &prefixe[HEADER_LEN + i * ENTRY_LEN..HEADER_LEN + (i + 1) * ENTRY_LEN];
        let offset = u64::from_le_bytes(e[8..16].try_into().unwrap_or([0; 8]));
        let longueur = u64::from_le_bytes(e[16..24].try_into().unwrap_or([0; 8]));
        let bout = offset
            .checked_add(longueur)
            .filter(|b| *b <= taille)
            .ok_or_else(|| super::tronque("un contenu de section"))?;
        fin = fin.max(bout);
        let mut empreinte = [0u8; 32];
        empreinte.copy_from_slice(&e[24..56]);
        sections.push((e[0], offset, longueur, empreinte));
    }
    let prendre = |nature: u8, nom: &str| -> CoreResult<Section> {
        let (_, offset, longueur, empreinte) =
            *sections.iter().find(|s| s.0 == nature).ok_or_else(|| {
                CoreError::DeserializationError(format!(
                    "{nom} est absent du fichier .glucose — le projet est incomplet, rouvre la \
                     copie précédente"
                ))
            })?;
        Ok(Section {
            offset,
            longueur,
            empreinte,
            payload: Vec::new(),
        })
    };
    let objets = sections
        .iter()
        .filter(|s| s.0 == KIND_ASSET)
        .map(|&(_, offset, longueur, empreinte)| (empreinte, Tranche { offset, longueur }))
        .collect();
    let mut base = Base {
        version,
        schema,
        manifeste: prendre(KIND_MANIFEST, "le manifeste")?,
        document: prendre(KIND_DOCUMENT, "le document")?,
        objets,
        fin,
        graine,
    };
    base.document.payload = lire_section(r, &base.document)?;
    Ok(base)
}

/// Les seize premiers octets : la signature, puis une version et un schéma que cette build sait
/// lire (🐞 97). Rend les deux.
fn verifier_l_entete(entete: &[u8; HEADER_LEN]) -> CoreResult<(u16, u16)> {
    if entete[0..8] != MAGIC {
        return Err(CoreError::DeserializationError(
            "ce fichier n'est pas un projet Glucose : sa signature ne correspond pas — \
             vérifie que tu ouvres bien un fichier .glucose"
                .to_string(),
        ));
    }
    version_et_schema([entete[8], entete[9], entete[10], entete[11]])
}

/// Le contenu d'une section, vérifié contre son empreinte.
fn lire_section<R: Read + Seek>(r: &mut R, s: &Section) -> CoreResult<Vec<u8>> {
    if !s.payload.is_empty() {
        return Ok(s.payload.clone());
    }
    let mut contenu = vec![0u8; s.longueur as usize];
    r.seek(SeekFrom::Start(s.offset)).map_err(io)?;
    r.read_exact(&mut contenu)
        .map_err(|_| super::tronque("un contenu de section"))?;
    if sha256(&contenu) != s.empreinte {
        return Err(CoreError::DeserializationError(
            "somme de contrôle fausse dans la base : le fichier a été altéré — rouvre la \
             copie précédente du projet"
                .to_string(),
        ));
    }
    Ok(contenu)
}

/// Ce qui reste à rejouer après le dernier instantané : les gestes et les vues, dans l'ordre.
enum ARejouer {
    Geste(usize, Vec<u8>),
    Vue(Vue),
    /// Un geste abîmé : le rejeu s'y arrête, comme devant un geste qui ne se rejoue pas.
    Abime(usize),
}

/// Suit la chaîne jusqu'à sa fin. Rend ce qu'il faudra rejouer depuis le dernier instantané.
///
/// Trop relue pour s'enjamber, la suite est mise de côté, comme une fin déchirée ([`enjamber::Relu`]).
fn lire_la_queue<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    o: &mut Ouvert,
) -> CoreResult<Vec<ARejouer>> {
    let mut a_rejouer = Vec::new();
    let mut pos = o.fin;
    let r = &mut enjamber::Relu::nouveau(r, taille);
    r.seek(SeekFrom::Start(pos)).map_err(io)?;
    loop {
        let lue = match entree_suivante(r, taille, pos, &mut o.chaine)? {
            Some((n, contenu, longueur)) => Enjambee::Entiere(n, contenu, longueur, o.chaine),
            None if r.trop() => break,
            None => match enjamber::enjamber(r, taille, pos, o.chaine)? {
                Some(enjambee) => {
                    enjamber::noter_l_en_tete(o, pos, &enjambee);
                    enjambee
                }
                None => break,
            },
        };
        let debut = pos + ENTETE as u64;
        let tranche = |longueur: u32| Tranche {
            offset: debut,
            longueur: u64::from(longueur),
        };
        pos = match lue {
            Enjambee::Entiere(n, contenu, longueur, apres) => {
                o.chaine = apres;
                ranger(o, &mut a_rejouer, n, contenu, tranche(longueur))?;
                debut + u64::from(longueur)
            }
            Enjambee::Abimee(dite, longueur, apres) => {
                o.chaine = apres;
                enjamber::ranger_l_abimee(o, &mut a_rejouer, dite, tranche(longueur));
                debut + u64::from(longueur)
            }
        };
    }
    o.fin_ignoree = taille - pos;
    o.fin = pos;
    Ok(a_rejouer)
}

/// L'entrée qui commence à `pos`, si elle suit la chaîne. Rend sa nature, son contenu (sauf
/// pour un objet, dont seule l'empreinte est lue) et sa longueur.
pub(super) fn entree_suivante<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    pos: u64,
    chaine: &mut Chaine,
) -> CoreResult<Option<(u8, Vec<u8>, u32)>> {
    if pos + ENTETE as u64 > taille {
        return Ok(None);
    }
    let mut e = [0u8; ENTETE];
    r.seek(SeekFrom::Start(pos)).map_err(io)?;
    r.read_exact(&mut e).map_err(io)?;
    let longueur = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
    if e[1..4] != [0, 0, 0] || pos + ENTETE as u64 + u64::from(longueur) > taille {
        return Ok(None);
    }
    let (contenu, h) = if e[0] == nature::OBJET {
        if longueur < 32 {
            return Ok(None);
        }
        let mut empreinte = [0u8; 32];
        r.read_exact(&mut empreinte).map_err(io)?;
        (empreinte.to_vec(), empreinte)
    } else {
        let mut contenu = vec![0u8; longueur as usize];
        r.read_exact(&mut contenu).map_err(io)?;
        let h = sha256(&contenu);
        (contenu, h)
    };
    let attendue = suivante(chaine.0, e[0], longueur, &h);
    if e[8..16] != attendue {
        return Ok(None);
    }
    chaine.0 = attendue;
    Ok(Some((e[0], contenu, longueur)))
}

/// **Range un geste** : de quoi le dater et le signer sans le relire, la provenance qu'il change
/// (MAIN-1), et sa place parmi ce qui reste à rejouer.
fn ranger_un_geste(
    o: &mut Ouvert,
    a_rejouer: &mut Vec<ARejouer>,
    contenu: Vec<u8>,
    tranche: Tranche,
) -> CoreResult<()> {
    // 🐞 97 : un geste d'un schéma que cette build ne connaît pas arrête l'ouverture, avant tout
    // rejeu — jamais un état à moitié rejoué, qu'on écrirait ensuite comme le présent.
    if let Some(schema) = super::schema_de_l_entree(nature::GESTE, &contenu) {
        super::super::check_document_version(schema)?;
    }
    // Le schéma (deux octets), puis l'instant et l'auteur : de quoi dater et signer le
    // geste sans le relire.
    let mot = |de: usize| {
        contenu
            .get(de..de + 8)
            .and_then(|c| c.try_into().ok())
            .map_or(0, u64::from_le_bytes)
    };
    let (instant, auteur) = (mot(2) as i64, mot(10));
    o.gestes.push(Repere {
        tranche,
        instant,
        auteur,
    });
    // Qui a écrit quoi (MCP-AUTEUR) : chaque geste se relit — ~25 ms pour les 2 793 gestes de
    // son document (19 Mo, mesuré le 26/11). La provenance de MAIN-1 : le geste d'un agent la
    // change ; celui de l'humain, seulement s'il reste quelque chose à un agent.
    if let Ok(g) = lire_geste_en_notant(&contenu, &mut Ramenes::default(), &mut o.reste) {
        let qui = o.auteurs.get(&auteur);
        let agent = qui.is_some_and(|a| a.agent);
        if agent || !o.des_agents.is_empty() {
            suivre_les_mains(&mut o.des_agents, &g.transaction, agent);
        }
        suivre_l_ecriture(&mut o.provenances, &g.transaction, qui, instant);
    }
    o.dernier_geste = o.chaine;
    o.octets_depuis_l_instantane += tranche.longueur;
    a_rejouer.push(ARejouer::Geste(o.gestes.len() - 1, contenu));
    Ok(())
}

/// Range une entrée lue et vérifiée.
fn ranger(
    o: &mut Ouvert,
    a_rejouer: &mut Vec<ARejouer>,
    n: u8,
    contenu: Vec<u8>,
    tranche: Tranche,
) -> CoreResult<()> {
    match n {
        nature::OBJET => {
            let mut empreinte = [0u8; 32];
            empreinte.copy_from_slice(&contenu);
            o.objets.insert(
                empreinte,
                Tranche {
                    offset: tranche.offset + 32,
                    longueur: tranche.longueur - 32,
                },
            );
        }
        nature::GESTE => ranger_un_geste(o, a_rejouer, contenu, tranche)?,
        nature::INSTANTANE => {
            o.instantanes.push(Instantane {
                apres: o.gestes.len(),
                tranche,
            });
            o.projet = lire_instantane(&contenu)?;
            // Le rejeu repart de lui : un échec d'avant ne l'arrête plus.
            o.geste_en_echec = None;
            o.taille_de_l_instantane = tranche.longueur;
            o.octets_depuis_l_instantane = 0;
            a_rejouer.clear();
        }
        nature::JALON => {
            let jalon = lire_jalon(&mut Reader::new(&contenu))?;
            o.jalons.push((o.gestes.len(), jalon));
        }
        nature::LIEN => {
            let (cle, empreinte) = lire_lien(&mut Reader::new(&contenu))?;
            o.liens.insert(cle, empreinte);
        }
        nature::VUE => a_rejouer.push(ARejouer::Vue(vue::lire(&mut Reader::new(&contenu))?)),
        autre if autre & nature::FACULTATIVE != 0 => facultatives::ranger(o, autre, &contenu)?,
        autre => {
            return Err(CoreError::DeserializationError(format!(
                "entrée d'histoire de nature {autre} : ce document vient d'une version plus \
                 récente de Glucose, mets-la à jour pour l'ouvrir"
            )))
        }
    }
    Ok(())
}

/// Applique, dans l'ordre, ce qui suit le dernier instantané — rien, si un geste a déjà
/// échoué depuis : l'état reste le dernier cohérent, quoi qu'on ait écrit après.
/// Un geste qui se déploie trop n'est pas abîmé (🐞 302) : le document ne s'ouvre pas, et rien ne s'écrit derrière lui.
fn rejouer(o: &mut Ouvert, a_rejouer: Vec<ARejouer>) -> CoreResult<()> {
    if o.geste_en_echec.is_some() {
        return Ok(());
    }
    for entree in a_rejouer {
        match entree {
            ARejouer::Vue(v) => v.poser(&mut o.projet),
            ARejouer::Abime(rang) => {
                o.geste_en_echec = Some(rang);
                return Ok(());
            }
            ARejouer::Geste(rang, contenu) => {
                let ramenes = &mut o.projet.ramenes;
                let applique = lire_geste_en_notant(&contenu, ramenes, &mut o.reste)
                    .map(|g| g.transaction.apply(&mut o.projet))
                    .unwrap_or(false);
                if o.reste.depasse() {
                    return Err(trop_grand());
                }
                if !applique {
                    o.geste_en_echec = Some(rang);
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

// ── Le retour dans le temps ─────────────────────────────────────────────────

pub(super) fn lire_la_tranche<R: Read + Seek>(r: &mut R, t: Tranche) -> CoreResult<Vec<u8>> {
    let mut contenu =
        vec![0u8; usize::try_from(t.longueur).map_err(|_| super::tronque("une entrée"))?];
    r.seek(SeekFrom::Start(t.offset)).map_err(io)?;
    r.read_exact(&mut contenu)
        .map_err(|_| super::tronque("une entrée"))?;
    Ok(contenu)
}

/// **L'état du document après ses `k` premiers gestes** — ce que la Time Machine montre.
///
/// Il part du dernier instantané qui précède le geste `k` (ou de la base), et rejoue ce qui
/// sépare les deux : jamais plus que le poids d'un instantané, par la règle qui les pose.
/// Les vues ne sont pas rejouées : on regarde le passé depuis là où l'on est.
pub fn etat_au_geste<R: Read + Seek>(r: &mut R, o: &Ouvert, k: usize) -> CoreResult<Project> {
    let k = k.min(o.gestes.len());
    let depart = o.instantanes.iter().rev().find(|i| i.apres <= k);
    let (mut projet, premier) = match depart {
        Some(i) => (lire_instantane(&lire_la_tranche(r, i.tranche)?)?, i.apres),
        None => (
            super::super::decode_document_v(&lire_la_tranche(r, o.base)?, o.version_de_la_base)?,
            0,
        ),
    };
    let mut reste = Reste::entier();
    for (rang, repere) in o.gestes.iter().enumerate().take(k).skip(premier) {
        enjamber::abime(o, rang)?;
        let contenu = lire_la_tranche(r, repere.tranche)?;
        let g = lire_geste_en_notant(&contenu, &mut projet.ramenes, &mut reste)?;
        if !g.transaction.apply(&mut projet) {
            return Err(CoreError::DeserializationError(
                "un geste de l'histoire ne se rejoue pas : ce point du passé est inaccessible"
                    .to_string(),
            ));
        }
    }
    Ok(projet)
}

mod retour;
pub use retour::retour_au_geste;

mod parcourir;
pub use parcourir::{parcourir, touches_depuis, Pas};

mod mes_blocs;
mod perdus;
pub use mes_blocs::mes_blocs_changes;
pub use perdus::{perdus_depuis, Perdus, Qui};

mod enjamber;
mod facultatives;
pub use enjamber::{Abimee, EnTeteRefait};

#[cfg(test)]
mod enjamber_tests;
#[cfg(test)]
mod tests;
