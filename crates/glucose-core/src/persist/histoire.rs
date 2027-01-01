//! **L'histoire d'un document** : ce qui s'écrit à la suite de la base, en ajout seul.
//!
//! # Pourquoi (fiche 33 § 5, fiche 36 phase 1)
//!
//! `Ctrl+S` relisait chaque image, en refaisait l'empreinte et réécrivait **tout** le fichier :
//! 180 Mo pour 96 Ko de document, deux secondes d'écran figé, et une image sur deux lue dans
//! le dossier temporaire de Windows. Ici, enregistrer coûte **ce qu'on a changé** : chaque
//! geste s'écrit à la suite, au fil du travail, et un plantage ne perd rien de ce qui a été
//! écrit. Remonter le temps, c'est relire cette suite.
//!
//! # La forme du fichier
//!
//! ```text
//! .glucose
//! ├── la BASE    le conteneur v2 inchangé : en-tête, table, manifeste, document, images
//! └── la QUEUE   des entrées à la suite, chacune :
//!                  0..1   nature        1 objet, 2 geste, 3 instantané, 4 jalon, 5 lien, 6 vue ;
//!                                       facultatives (PERSIST-5) : 129 auteur, 130 note,
//!                                       131 retrait, 132 largeurs, 135 arrivée
//!                  1..4   réservés, nuls
//!                  4..8   u32 LE        longueur du contenu
//!                  8..16  somme         chaînée à l'entrée précédente
//!                 16..    contenu
//! ```
//!
//! Un fichier v2 existant **est** un fichier de ce format, à la queue vide : rien n'est converti.
//! La première entrée ajoutée fait passer son en-tête à la version 3, pour qu'une build plus
//! ancienne refuse le fichier au lieu d'en montrer une base périmée.
//!
//! # La chaîne des sommes — la leçon du WAL de SQLite
//!
//! Une écriture interrompue laisse une fin déchirée, et une fin déchirée peut *ressembler* à
//! une entrée. Chaque somme couvre donc la précédente, la nature, la longueur et le contenu :
//! `somme(k) = SHA-256(somme(k−1) ‖ nature ‖ longueur ‖ H)[..8]`. La première lecture qui ne
//! suit pas la chaîne marque la fin — tout ce qui précède est intact, rien de ce qui suit
//! n'est cru. La graine est l'empreinte de la **table** de la base : une queue ne peut valider
//! qu'à la suite de sa propre base.
//!
//! Pour un **objet** (les octets d'une image), `H` est l'empreinte que l'entrée *annonce* :
//! ouvrir un document de 180 Mo ne hache pas 180 Mo. Les octets se vérifient contre elle
//! quand on les lit.

mod arrivee;
mod difference;
pub mod geste;
mod largeurs;
mod noms;
mod origines;
pub mod ouvrir;
pub mod recrire;
pub mod saisie;
pub mod vue;

pub use arrivee::contenu_arrivee;
pub use difference::calculees_sur_ce_fil as differences_calculees_sur_ce_fil;
pub use geste::Geste;
pub use largeurs::{contenu_largeurs, Largeurs};
pub use noms::contenu_nom;
pub use origines::contenu_origine;
pub use ouvrir::{
    etat_au_geste, mes_blocs_changes, ouvrir, ouvrir_dans, parcourir, perdus_depuis, prolonger,
    retour_au_geste, touches_depuis,
};
pub use ouvrir::{Abimee, EnTeteRefait, Ouvert, Pas, Perdus, Qui, Reperes};
pub use recrire::{comparer, recrire, Recrit};
pub use saisie::Saisie;
pub use vue::Vue;

use super::bytes::{Reader, Reste, Writer};
use super::container::{ENTRY_LEN, HEADER_LEN};
use crate::error::{CoreError, CoreResult};
use crate::hash::sha256;
use crate::monde::Ramenes;
use crate::types::Project;

/// Les natures d'entrée. INVARIANT PERSIST-4 : un numéro attribué ne bouge jamais.
///
/// **PERSIST-5 — une nature à bit haut est facultative** (fiche 108) : son entrée ne change pas
/// l'état du document — qui a fait un geste, ce qu'on en a écrit. Une version qui ne la connaît
/// pas l'**enjambe**, sa chaîne vérifiée, au lieu de refuser le document : la règle des morceaux
/// « ancillaires » du PNG, qu'un décodeur « peut ignorer sans risque ». Les versions d'avant
/// cette règle refusent un document qui en porte ; un document que seul l'humain a touché, sans
/// note, n'en porte aucune.
pub mod nature {
    /// Les octets d'une image : son empreinte, puis ses octets.
    pub const OBJET: u8 = 1;
    /// Une transaction du journal : ce qu'un geste a changé.
    pub const GESTE: u8 = 2;
    /// Le document entier, pour ne pas avoir à tout rejouer.
    pub const INSTANTANE: u8 = 3;
    /// Un point nommé de l'histoire.
    pub const JALON: u8 = 4;
    /// Une clé d'image du document, liée à l'empreinte de ses octets.
    pub const LIEN: u8 = 5;
    /// La navigation : tableau actif, caméras, signets.
    pub const VUE: u8 = 6;
    /// Le bit des natures facultatives (PERSIST-5).
    pub const FACULTATIVE: u8 = 0x80;
    /// **Qui est un auteur** (MAIN-1) : son identifiant, son genre, son nom — déclaré une fois
    /// par document, avant son premier geste.
    pub const AUTEUR: u8 = 0x81;
    /// **Un écrit attaché à un geste** (NOTE-1) : ce qu'une IA ou l'humain en comprend, et
    /// pourquoi il compte — sans toucher le geste, comme une note de git sur un commit.
    pub const NOTE: u8 = 0x82;
    /// **Un écrit retiré, ou remis** (RETRAIT-1, fiche 153) : l'humain retire l'écrit d'une IA de
    /// ce que les IA relisent. L'écrit reste dans l'histoire, et ce retrait aussi : rien ne
    /// disparaît en silence. Une version qui ne le connaît pas montre l'écrit, comme avant.
    pub const RETRAIT: u8 = 0x83;
    /// **La largeur de chaque rideau**, telle qu'on l'a tirée ici : une façon de regarder, comme la vue.
    pub const LARGEURS: u8 = 0x84;
    /// **Le nom d'une photo**, que sa clé ne dit plus : il reste dans ce fichier (fiche 329).
    pub const NOM: u8 = 0x85;
    /// **D'où viennent des mots collés** : l'IA d'internet qui les a écrits, dans un autre document (fiche 561).
    pub const ORIGINE: u8 = 0x86;
    /// **Quand on est arrivé dans le canevas d'un autre** : ce qui s'y était fait avant porte ici cette heure, et non la sienne.
    pub const ARRIVEE: u8 = 0x87;
}

/// Longueur de l'en-tête d'une entrée.
pub const ENTETE: usize = 16;

/// La somme qui suit `somme` pour une entrée de cette nature, de cette longueur, dont le
/// contenu a pour empreinte `h`.
fn suivante(somme: [u8; 8], nature: u8, longueur: u32, h: &[u8; 32]) -> [u8; 8] {
    let mut couvert = Vec::with_capacity(8 + 1 + 4 + 32);
    couvert.extend_from_slice(&somme);
    couvert.push(nature);
    couvert.extend_from_slice(&longueur.to_le_bytes());
    couvert.extend_from_slice(h);
    let e = sha256(&couvert);
    let mut s = [0u8; 8];
    s.copy_from_slice(&e[..8]);
    s
}

/// L'état de la chaîne : la somme de la dernière entrée écrite ou lue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chaine(pub [u8; 8]);

impl Chaine {
    /// La graine d'une base : l'empreinte de sa table des sections.
    ///
    /// `base` commence au premier octet du fichier et couvre au moins sa table.
    pub fn de_la_base(base: &[u8]) -> CoreResult<Self> {
        let n = base
            .get(12..16)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize)
            .ok_or_else(|| tronque("l'en-tête de la base"))?;
        let table = base
            .get(HEADER_LEN..HEADER_LEN + ENTRY_LEN * n)
            .ok_or_else(|| tronque("la table de la base"))?;
        let e = sha256(table);
        let mut s = [0u8; 8];
        s.copy_from_slice(&e[..8]);
        Ok(Self(s))
    }

    /// L'en-tête d'une entrée à écrire. La chaîne avance.
    pub fn entete(&mut self, nature: u8, longueur: u32, h: &[u8; 32]) -> [u8; ENTETE] {
        self.0 = suivante(self.0, nature, longueur, h);
        let mut e = [0u8; ENTETE];
        e[0] = nature;
        e[4..8].copy_from_slice(&longueur.to_le_bytes());
        e[8..16].copy_from_slice(&self.0);
        e
    }

    /// Une entrée entière — en-tête puis contenu — pour un contenu déjà en mémoire.
    ///
    /// Un objet (image) ne passe pas par ici : son en-tête se chaîne sur l'empreinte annoncée,
    /// voir [`Chaine::entete_d_objet`].
    pub fn encadrer(&mut self, nature: u8, contenu: &[u8]) -> Vec<u8> {
        let mut e = Vec::with_capacity(ENTETE + contenu.len());
        e.extend_from_slice(&self.entete(nature, contenu.len() as u32, &sha256(contenu)));
        e.extend_from_slice(contenu);
        e
    }

    /// L'en-tête d'un objet et son empreinte, à faire suivre des `longueur` octets de l'image.
    pub fn entete_d_objet(&mut self, empreinte: &[u8; 32], longueur: u64) -> CoreResult<Vec<u8>> {
        let total = u32::try_from(longueur + 32).map_err(|_| {
            CoreError::SerializationError(
                "une image de plus de 4 Go ne tient pas dans une entrée".to_string(),
            )
        })?;
        let mut e = Vec::with_capacity(ENTETE + 32);
        e.extend_from_slice(&self.entete(nature::OBJET, total, empreinte));
        e.extend_from_slice(empreinte);
        Ok(e)
    }
}

fn tronque(quoi: &str) -> CoreError {
    CoreError::DeserializationError(format!(
        "fichier .glucose tronqué : {quoi} manque — rouvre la copie précédente du projet"
    ))
}

/// Un point nommé de l'histoire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jalon {
    pub instant: i64,
    pub genre: Genre,
    pub libelle: String,
}

/// **Qui est un auteur de l'histoire** (MAIN-1) : l'identifiant que ses gestes portent
/// ([`Geste::auteur`]), et ce qu'il est. Un identifiant que rien ne déclare est un lancement de
/// Glucose par l'humain — tout ce qu'écrivaient les versions d'avant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auteur {
    pub id: u64,
    pub agent: bool,
    /// Le nom qu'il se donne : celui du client d'un agent (« claude-code »), vide pour l'humain.
    pub nom: String,
}

/// Le nom de l'IA de Glucose dans l'histoire (RECTIF-1).
pub const L_IA_DE_GLUCOSE: &str = "l'IA de Glucose";

impl Auteur {
    /// **L'identifiant d'un agent** : tiré de son nom, le même d'un lancement à l'autre et d'un
    /// document à l'autre — ses gestes se reconnaissent partout.
    pub fn d_un_agent(nom: &str) -> Self {
        Self {
            id: identifiant(&format!("glucose/agent/{nom}")),
            agent: true,
            nom: nom.to_string(),
        }
    }

    /// **Un autre humain d'un canevas partagé** (CLIENT-1, fiche 117) : son identifiant se tire de
    /// sa marque — deux participants du même nom restent deux —, il n'est pas un agent, et il porte
    /// le nom qu'il se donne. Une version d'avant le lit comme l'humain.
    pub fn d_un_participant(marque: &str, nom: &str) -> Self {
        Self {
            id: identifiant(&format!("glucose/participant/{marque}")),
            agent: false,
            nom: nom.to_string(),
        }
    }

    /// **L'auteur que cette main déclare** : un agent, un participant — rien pour l'humain de ce
    /// lancement, que le fichier n'a pas à déclarer. Une seule loi, pour le scribe et ses lecteurs.
    pub fn d_une_main(main: &crate::store::journal::Main) -> Option<Self> {
        use crate::store::journal::Main;
        match main {
            Main::Humain => None,
            Main::Agent(nom) => Some(Self::d_un_agent(nom)),
            Main::Participant { marque, nom } => Some(Self::d_un_participant(marque, nom)),
        }
    }

    /// **L'IA de Glucose elle-même** (RECTIF-1, fiche 110) : celle qui écrit le journal des
    /// rectifications. Son identifiant ne se tire pas d'un nom d'agent : un agent qui se nommerait
    /// comme elle garde le sien, et se montre « agent » — un nom est déclaré, jamais vérifié.
    pub fn de_glucose() -> Self {
        Self {
            id: identifiant("glucose/ia-de-glucose"),
            agent: true,
            nom: L_IA_DE_GLUCOSE.to_string(),
        }
    }

    /// **Qui est cet auteur, en mots** : « l'IA de Glucose », « agent » et son nom, ou le nom d'un
    /// participant — rien pour l'humain, que chaque lecteur nomme à sa façon (« toi » dans la Time
    /// Machine, « humain » pour un agent).
    pub fn en_mots(&self) -> Option<String> {
        if !self.agent {
            (!self.nom.is_empty()).then(|| self.nom.clone())
        } else if self.id == Self::de_glucose().id {
            Some(L_IA_DE_GLUCOSE.to_string())
        } else {
            Some(format!("agent {}", self.nom))
        }
    }
}

/// Un identifiant d'auteur : les huit premiers octets de l'empreinte de ce nom.
fn identifiant(nom: &str) -> u64 {
    let e = sha256(nom.as_bytes());
    let mut id = [0u8; 8];
    id.copy_from_slice(&e[..8]);
    u64::from_le_bytes(id)
}

/// **Un écrit attaché à un geste** (NOTE-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub instant: i64,
    /// Qui l'écrit : un identifiant d'auteur, comme un geste.
    pub auteur: u64,
    /// Le rang du geste qu'elle commente dans l'histoire, à partir de zéro.
    pub geste: u64,
    pub texte: String,
    /// **Les nœuds dont elle parle** (RECTIF-1, fiche 110) : une rectification nomme le texte ou la
    /// flèche que l'humain a repris à l'IA — un geste peut en toucher beaucoup, et suivre une flèche
    /// n'est pas un geste. Champ de queue : un écrit d'avant n'en a pas.
    pub sujets: Vec<String>,
}

impl Note {
    /// **Ce qui désigne cet écrit** : son auteur, son geste, son instant.
    pub fn visee(&self) -> NoteVisee {
        NoteVisee {
            auteur: self.auteur,
            geste: self.geste,
            instant: self.instant,
        }
    }
}

/// **Ce qui désigne un écrit** (RETRAIT-1) : un écrit n'a pas d'identifiant, mais son auteur, le
/// geste qu'il commente et l'instant où il l'a écrit le distinguent de tout autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteVisee {
    pub auteur: u64,
    pub geste: u64,
    pub instant: i64,
}

/// **L'humain retire un écrit de ce que les IA relisent, ou l'y remet** (RETRAIT-1) — le dernier
/// mot l'emporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retrait {
    pub instant: i64,
    pub note: NoteVisee,
    /// Retiré ; `false` : remis.
    pub retire: bool,
}

/// Qui a posé un jalon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    /// L'utilisateur, en le nommant.
    Nomme,
    /// `Ctrl+S` : « ici, c'était bien ».
    Enregistrement,
}

// ── Les contenus ────────────────────────────────────────────────────────────

/// **Le schéma de document d'une entrée**, pour celles qui en portent un (un geste, un
/// instantané : leurs deux premiers octets) — ce que l'en-tête doit dire avant qu'elle s'écrive
/// (🐞 97).
pub fn schema_de_l_entree(nature: u8, contenu: &[u8]) -> Option<u16> {
    let porte = nature == nature::GESTE || nature == nature::INSTANTANE;
    let deux = contenu.get(0..2).filter(|_| porte)?;
    Some(u16::from_le_bytes([deux[0], deux[1]]))
}

/// Un geste, préfixé du schéma de document auquel ses éléments sont écrits.
pub fn contenu_geste(g: &Geste) -> Vec<u8> {
    super::au_plus_petit_schema(|w| {
        w.u16(w.schema());
        geste::ecrire(w, g);
    })
    .1
}

/// Le document entier, préfixé de son schéma.
pub fn contenu_instantane(p: &Project) -> Vec<u8> {
    super::au_plus_petit_schema(|w| {
        w.u16(w.schema());
        super::document::write_project(w, p);
    })
    .1
}

pub fn contenu_jalon(j: &Jalon) -> Vec<u8> {
    let mut w = Writer::new();
    w.i64(j.instant);
    w.u8(match j.genre {
        Genre::Nomme => 0,
        Genre::Enregistrement => 1,
    });
    w.text(&j.libelle);
    w.into_bytes()
}

pub fn contenu_auteur(a: &Auteur) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(a.id);
    w.u8(u8::from(a.agent));
    w.text(&a.nom);
    w.into_bytes()
}

pub fn contenu_note(n: &Note) -> Vec<u8> {
    let mut w = Writer::new();
    w.i64(n.instant);
    w.u64(n.auteur);
    w.u64(n.geste);
    w.text(&n.texte);
    w.seq(&n.sujets, |w, s| w.text(s));
    w.into_bytes()
}

pub fn contenu_retrait(r: &Retrait) -> Vec<u8> {
    let mut w = Writer::new();
    w.i64(r.instant);
    w.u64(r.note.auteur);
    w.u64(r.note.geste);
    w.i64(r.note.instant);
    w.u8(u8::from(r.retire));
    w.into_bytes()
}

pub(crate) fn lire_retrait(r: &mut Reader<'_>) -> CoreResult<Retrait> {
    Ok(Retrait {
        instant: r.i64()?,
        note: NoteVisee {
            auteur: r.u64()?,
            geste: r.u64()?,
            instant: r.i64()?,
        },
        retire: r.u8()? != 0,
    })
}

fn lire_auteur(r: &mut Reader<'_>) -> CoreResult<Auteur> {
    Ok(Auteur {
        id: r.u64()?,
        agent: r.u8()? != 0,
        nom: r.text()?,
    })
}

fn lire_note(r: &mut Reader<'_>) -> CoreResult<Note> {
    Ok(Note {
        instant: r.i64()?,
        auteur: r.u64()?,
        geste: r.u64()?,
        texte: r.text()?,
        // NOTE n'a jamais été publié : son format s'allonge par la queue, et un écrit d'avant les
        // sujets se lit sans eux.
        sujets: if r.remaining() > 0 {
            r.seq(|r| r.text())?
        } else {
            Vec::new()
        },
    })
}

pub fn contenu_lien(cle: &str, empreinte: &[u8; 32]) -> Vec<u8> {
    let mut w = Writer::new();
    w.text(cle);
    w.raw(empreinte);
    w.into_bytes()
}

pub fn contenu_vue(v: &Vue) -> Vec<u8> {
    let mut w = Writer::new();
    vue::ecrire(&mut w, v);
    w.into_bytes()
}

fn lire_jalon(r: &mut Reader<'_>) -> CoreResult<Jalon> {
    Ok(Jalon {
        instant: r.i64()?,
        genre: match r.u8()? {
            0 => Genre::Nomme,
            1 => Genre::Enregistrement,
            autre => return Err(super::tags::unknown("genre de jalon", autre)),
        },
        libelle: r.text()?,
    })
}

fn lire_lien(r: &mut Reader<'_>) -> CoreResult<(String, [u8; 32])> {
    Ok((r.text()?, r.digest()?))
}

/// Relit le schéma, puis le geste : chaque état qu'il porte est ramené dans le monde (fiche 436).
pub fn lire_geste(contenu: &[u8]) -> CoreResult<Geste> {
    lire_geste_en_notant(contenu, &mut Ramenes::default(), &mut Reste::entier())
}

/// Relit un geste, et note ce qui en a été ramené. `reste` est ce que les gestes d'avant ont laissé à celui-ci : ils
/// vont au même document.
pub(crate) fn lire_geste_en_notant(
    contenu: &[u8],
    notes: &mut Ramenes,
    reste: &mut Reste,
) -> CoreResult<Geste> {
    let mut r = Reader::avec(contenu, *reste);
    let lu = lire_geste_tel_quel(&mut r);
    *reste = r.reste();
    let mut g = lu?;
    g.transaction.ramener(notes);
    Ok(g)
}

/// Le geste tel que ses octets le disent : à ramener avant de s'en servir.
fn lire_geste_tel_quel(r: &mut Reader<'_>) -> CoreResult<Geste> {
    let version = r.u16()?;
    super::check_document_version(version)?;
    let g = geste::lire(r, version)?;
    r.finish()?;
    Ok(g)
}

/// Relit un instantané.
pub fn lire_instantane(contenu: &[u8]) -> CoreResult<Project> {
    lire_instantane_dans(contenu, &mut Reste::entier())
}

/// Le même, dans la place qui `reste`.
fn lire_instantane_dans(contenu: &[u8], reste: &mut Reste) -> CoreResult<Project> {
    let mut r = Reader::new(contenu);
    let version = r.u16()?;
    super::check_document_version(version)?;
    super::decode_document_dans(r.take(r.remaining())?, version, reste)
}
