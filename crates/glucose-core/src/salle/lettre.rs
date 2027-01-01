//! **La lettre** (fiche 117) : ce qu'un participant dit à la salle, en clair, avant d'être scellé —
//! qui parle (sa marque, son nom, et la main : lui, ou un de ses agents), puis **la base** du
//! canevas, **un geste**, **son curseur**, ou **ce qu'il a choisi**.
//!
//! Écrite dans la forme du disque (`persist::bytes`), préfixée du schéma de document de l'émetteur :
//! un geste et une base se relisent au schéma où ils ont été écrits, comme l'histoire d'un fichier.
//! Un schéma plus récent que le sien se refuse en le disant — l'autre a une version plus neuve.

use crate::error::{CoreError, CoreResult};
use crate::persist::bytes::{Reader, Reste, Writer};
use crate::persist::histoire::geste::{ecrire_partage, lire_partage};
use crate::persist::{decode_document_dans, DOCUMENT_VERSION};
use crate::salle::morceaux;
use crate::store::interdit::ecarter;
use crate::store::journal::partage::GestePartage;
use crate::store::journal::reste_ici::sans_une_porte_sur_elle_meme;
use crate::store::journal::Main;
use crate::types::Project;

const BASE: u8 = 1;
const GESTE: u8 = 2;
const CURSEUR: u8 = 3;
const OBJET: u8 = 4;
const DEMANDE: u8 = 5;
const SELECTION: u8 = 6;
const VIDEO_DEMANDE: u8 = 7;
const VIDEO_MORCEAU: u8 = 8;
const ECRIT: u8 = 9;
const LECTURE: u8 = 10;
const NOM_DE_PHOTO: u8 = 11;
const EMPREINTE: u8 = 12;

/// **Ce que dit la lettre.**
#[derive(Debug, Clone, PartialEq)]
pub enum Corps {
    /// Le canevas au moment où il a été partagé : le premier message de toute salle.
    Base(Box<Project>),
    Geste(GestePartage),
    /// Où est sa souris : le tableau qu'il regarde, et le point du monde.
    Curseur {
        tableau: String,
        x: f64,
        y: f64,
    },
    /// **Les octets d'une photo** (B1) : ce qu'un geste pose et que les autres n'ont pas — passés par
    /// la salle sans y être gardés.
    Objet {
        cle: String,
        octets: Vec<u8>,
    },
    /// **Les photos qui manquent ici**, par leur clé : qui les a les renvoie. `bonjour` : celui qui
    /// demande vient d'entrer — il a peut-être ce qui manque aux autres, qui redemandent.
    Demande {
        cles: Vec<String>,
        bonjour: bool,
    },
    /// **Faire venir une vidéo entière** (fiche 239) : sa clé, et l'octet d'où reprendre (0 au
    /// début, ce qui est déjà arrivé après une coupure). Elle part à tous ; seul l'appareil qui a
    /// posé cette vidéo à côté répond, au seul demandeur.
    VideoDemande {
        cle: String,
        depuis: u64,
    },
    /// **Un morceau de vidéo**, adressé au seul demandeur : les octets de `debut` à
    /// `debut + octets.len()`, sur `total`.
    VideoMorceau {
        cle: String,
        debut: u64,
        total: u64,
        octets: Vec<u8>,
        /// **L'empreinte SHA-256 du fichier entier**, dite par celui qui le sert : le demandeur la
        /// vérifie quand tout est arrivé, et n'adopte jamais un fichier qui n'y correspond pas
        /// (un partiel d'un autre fichier de même chemin). Vide d'un appareil qui ne la sait pas.
        empreinte: Option<[u8; 32]>,
    },
    /// **Ce qu'il a choisi en dernier** (REGARD-1, fiche 177 ; demande du 24/11 :
    /// *« les derniers éléments sélectionnés par les utilisateurs, même à
    /// distance, pour savoir sur quoi ils se sont focalisés »*) : le tableau, les nœuds dans
    /// l'ordre du choix — ceux qui tiennent dans un curseur ([`Lettre::tenir_dans_un_curseur`]),
    /// sur `en_tout` —, et depuis combien de secondes. Elle passe comme un curseur, ni gardée ni
    /// numérotée : une version qui ne la connaît pas l'ignore sans bruit (la beta.6 jette tout
    /// curseur qu'elle ne sait pas lire).
    Selection {
        tableau: String,
        ids: Vec<String>,
        en_tout: usize,
        age: u64,
    },
    /// **L'écrit d'une IA sur un geste** (fiche 269) :
    /// le nom du geste dans la salle (`<marque>-<compteur>`, celui
    /// de sa lettre) et ce qu'elle en écrit. Gardée et numérotée comme un geste : celui qui entre
    /// plus tard la reçoit après lui. Une version qui ne la connaît pas la dit illisible, sans
    /// rien perdre d'autre.
    Ecrit {
        geste: String,
        texte: String,
    },
    /// **Jusqu'où il lit** (🐞 99, fiche 329) : le plus haut schéma de lettre que sa version sait
    /// relire. Elle part comme un curseur, juste avant chaque sélection : qui la reçoit sait ce
    /// qu'il peut lui écrire sans qu'elle saute en silence ce qu'il pose. Une version qui ne la
    /// connaît pas la jette (la beta.6) ou la dit illisible dans son journal, sans rien perdre.
    Lecture {
        jusqu_au_schema: u16,
    },
    /// **Le nom d'une photo** (fiche 329), que sa clé ne dit pas : il ne part que si celui qui la pose envoie ses photos
    /// entières, juste après ses octets. Elle passe, ni gardée ni numérotée : une version qui ne la connaît pas la dit
    /// illisible dans son journal, sans rien perdre.
    NomDePhoto {
        cle: String,
        nom: String,
    },
    /// **Ce que je vois, en nombres** (EMPREINTE-1, fiche 594) : après le geste `n` de la salle, et sans rien qui attende, un
    /// nombre par tableau partagé ([`super::empreinte`]) ; les premiers seulement s'ils ne tiennent pas dans un curseur. Elle
    /// passe comme lui, ni gardée ni numérotée : une version qui ne la connaît pas la dit illisible dans son journal, sans
    /// rien perdre.
    Empreinte {
        n: u64,
        tableaux: Vec<(u64, u64)>,
    },
}

/// **Une lettre** : qui, et quoi.
#[derive(Debug, Clone, PartialEq)]
pub struct Lettre {
    /// Sa marque (ID-2) : ce qui le distingue des autres, dans ses noms de nœuds et ses messages.
    pub marque: String,
    /// La marque de son appareil (PARTAGE-4), vide d'une version qui ne la dit pas : seul l'appareil qui a ouvert un rideau y
    /// écrit. Elle voyage scellée, à la suite de la marque ; la salle ne la lit pas.
    pub appareil: String,
    /// Le nom qu'il se donne.
    pub nom: String,
    /// Sa couleur : un rang dans la palette des participants (les dix de Glucose Tauri).
    pub couleur: u8,
    /// **La main** : `Humain` pour lui, `Agent` pour une IA qui travaille dans le Glucose installé. Chez
    /// celui qui reçoit, l'humain devient un participant ([`Lettre::main_chez_moi`]).
    pub main: Main,
    pub corps: Corps,
}

impl Lettre {
    /// **Écrit la lettre**, au plus petit schéma qui la dit.
    pub fn ecrire(&self) -> Vec<u8> {
        // Au plus petit schéma qui la dit : une beta.6 lit encore ce qui ne parle pas de ses
        // champs neufs (VIDEO-2, fiche 170).
        crate::persist::au_plus_petit_schema(|w| {
            w.u16(w.schema());
            match self.appareil.is_empty() {
                true => w.text(&self.marque),
                false => w.text(&format!("{}.{}", self.marque, self.appareil)),
            }
            w.text(&self.nom);
            w.u8(self.couleur);
            match &self.main {
                Main::Agent(nom) => {
                    w.u8(1);
                    w.text(nom);
                }
                // Un participant ne renvoie jamais un geste reçu : seule sa main ou ses agents parlent.
                Main::Humain | Main::Participant { .. } => w.u8(0),
            }
            ecrire_corps(w, &self.corps);
        })
        .1
    }

    /// **Le schéma d'une lettre**, lu sans la déchiffrer : celui de la version de Glucose de son
    /// expéditeur. Plus grand que `DOCUMENT_VERSION`, la lettre est refusée parce que l'autre appareil est
    /// plus neuf (BETA6-2, fiche 238) : l'appelant le dit à l'écran au lieu de se taire.
    pub fn schema_de(octets: &[u8]) -> Option<u16> {
        Reader::new(octets).u16().ok()
    }

    /// **Relit une lettre** écrite par n'importe quelle version jusqu'à celle-ci. Un geste qui touche au rideau qu'un autre
    /// appareil a ouvert n'y dit plus rien : en direct comme au retour, tous l'écartent au même numéro.
    pub fn lire(octets: &[u8]) -> CoreResult<Self> {
        Self::lire_dans(octets, usize::MAX)
    }

    /// La même, si le document qu'elle porte tient dans `place` octets de mémoire (🐞 540) : sinon [`CoreError::PasLaPlace`].
    pub fn lire_dans(octets: &[u8], place: usize) -> CoreResult<Self> {
        let mut r = Reader::new(octets);
        let schema = r.u16()?;
        if schema > DOCUMENT_VERSION {
            return Err(CoreError::DeserializationError(format!(
                "une lettre du schéma {schema}, plus récent que celui-ci ({DOCUMENT_VERSION}) : \
                 l'autre a une version de Glucose plus neuve"
            )));
        }
        let dite = r.text()?;
        let (marque, appareil) = dite.split_once('.').unwrap_or((&dite, ""));
        let (marque, appareil) = (marque.to_string(), appareil.to_string());
        let nom = r.text()?;
        let couleur = r.u8()?;
        let main = match r.u8()? {
            0 => Main::Humain,
            1 => Main::Agent(r.text()?),
            m => {
                return Err(CoreError::DeserializationError(format!(
                    "une main inconnue ({m})"
                )))
            }
        };
        let corps = match lire_corps(&mut r, schema, place)? {
            Corps::Geste(g) => Corps::Geste(ecarter(g, (&appareil, Some(&nom)))),
            Corps::Base(mut p) => {
                sans_une_porte_sur_elle_meme(&mut p);
                Corps::Base(p)
            }
            autre => autre,
        };
        r.finish()?;
        Ok(Self {
            marque,
            appareil,
            nom,
            couleur,
            main,
            corps,
        })
    }

    /// **Une sélection qui tient dans un curseur** : la salle n'en passe qu'un morceau
    /// ([`morceaux::CURSEUR_CLAIR`]). Les derniers choisis s'en vont jusqu'à ce qu'elle tienne ;
    /// `en_tout` garde leur nombre. Toute autre lettre reste telle quelle.
    pub fn tenir_dans_un_curseur(mut self) -> Self {
        let trop = self.ecrire().len().saturating_sub(morceaux::CURSEUR_CLAIR);
        if let Corps::Empreinte { tableaux, .. } = &mut self.corps {
            // Seize octets chacun ; les noms sont triés, donc tous gardent les mêmes.
            tableaux.truncate(tableaux.len().saturating_sub(trop.div_ceil(16)));
        }
        if let Corps::Selection { ids, .. } = &mut self.corps {
            // Chaque nœud retiré rend son nom et sa longueur ; le compte de la suite ne fait que
            // rétrécir, `en_tout` ne bouge pas.
            let mut rendu = 0;
            while rendu < trop {
                let Some(id) = ids.pop() else { break };
                let mut w = Writer::new();
                w.text(&id);
                rendu += w.into_bytes().len();
            }
        }
        self
    }

    /// **La main qui signe ce geste chez celui qui le reçoit** : un autre humain y est un
    /// participant, jamais « l'humain » de ce Glucose ; une IA reste une IA, sous son nom.
    pub fn main_chez_moi(&self) -> Main {
        match &self.main {
            Main::Agent(nom) => Main::Agent(nom.clone()),
            Main::Humain | Main::Participant { .. } => Main::Participant {
                marque: self.marque.clone(),
                nom: self.nom.clone(),
            },
        }
    }
}

/// **Relit ce que dit la lettre** : son code, puis ses champs, au schéma de son expéditeur.
fn lire_corps(r: &mut Reader<'_>, schema: u16, place: usize) -> CoreResult<Corps> {
    Ok(match r.u8()? {
        BASE => {
            let reste = r.take(r.remaining())?;
            let projet = decode_document_dans(reste, schema, &mut Reste::dans(place))?;
            Corps::Base(Box::new(projet))
        }
        GESTE => Corps::Geste(lire_partage(r, schema)?),
        CURSEUR => Corps::Curseur {
            tableau: r.text()?,
            x: crate::monde::coordonnee(r.f64()?),
            y: crate::monde::coordonnee(r.f64()?),
        },
        OBJET => Corps::Objet {
            cle: r.text()?,
            octets: r.blob()?,
        },
        DEMANDE => {
            let bonjour = r.flag()?;
            Corps::Demande {
                bonjour,
                cles: r.seq(|r| r.text())?,
            }
        }
        VIDEO_DEMANDE => Corps::VideoDemande {
            cle: r.text()?,
            depuis: r.uvarint()?,
        },
        VIDEO_MORCEAU => Corps::VideoMorceau {
            cle: r.text()?,
            debut: r.uvarint()?,
            total: r.uvarint()?,
            octets: r.blob()?,
            empreinte: if r.flag()? { Some(r.digest()?) } else { None },
        },
        SELECTION => Corps::Selection {
            tableau: r.text()?,
            ids: r.seq(|r| r.text())?,
            en_tout: r.count()?,
            age: r.uvarint()?,
        },
        ECRIT => Corps::Ecrit {
            geste: r.text()?,
            texte: r.text()?,
        },
        LECTURE => Corps::Lecture {
            jusqu_au_schema: r.u16()?,
        },
        NOM_DE_PHOTO => Corps::NomDePhoto {
            cle: r.text()?,
            nom: r.text()?,
        },
        EMPREINTE => Corps::Empreinte {
            n: r.uvarint()?,
            tableaux: r.seq(|r| Ok((r.u64()?, r.u64()?)))?,
        },
        s => {
            return Err(CoreError::DeserializationError(format!(
                "une lettre inconnue ({s})"
            )))
        }
    })
}

/// L'empreinte d'un fichier entier, si l'appareil qui le sert la sait.
fn ecrire_l_empreinte_d_un_fichier(w: &mut Writer, empreinte: Option<&[u8; 32]>) {
    w.flag(empreinte.is_some());
    if let Some(e) = empreinte {
        w.raw(e);
    }
}

/// Une empreinte après le geste `n` : un nombre par tableau.
fn ecrire_une_empreinte(w: &mut Writer, n: u64, tableaux: &[(u64, u64)]) {
    w.uvarint(n);
    w.seq(tableaux, |w, (nom, somme)| {
        w.u64(*nom);
        w.u64(*somme);
    });
}

/// **Écrit ce que dit la lettre** : son code, puis ses champs.
fn ecrire_corps(w: &mut Writer, corps: &Corps) {
    match corps {
        Corps::Base(p) => {
            w.u8(BASE);
            crate::persist::ecrire_le_document(w, p);
        }
        Corps::Geste(g) => {
            // Lisible d'une version d'avant, qui le pose nœud entier (fiche 367) : le schéma ne
            // monte pas, l'ancêtre de REVENIR se rebâtit comme le fichier l'a lu.
            w.u8(GESTE);
            ecrire_partage(w, g);
        }
        Corps::Curseur { tableau, x, y } => {
            w.u8(CURSEUR);
            w.text(tableau);
            w.f64(*x);
            w.f64(*y);
        }
        Corps::Objet { cle, octets } => {
            w.u8(OBJET);
            w.text(cle);
            w.blob(octets);
        }
        Corps::Demande { cles, bonjour } => {
            w.u8(DEMANDE);
            w.flag(*bonjour);
            w.seq(cles, |w, c| w.text(c));
        }
        Corps::VideoDemande { cle, depuis } => {
            w.u8(VIDEO_DEMANDE);
            w.text(cle);
            w.uvarint(*depuis);
        }
        Corps::VideoMorceau {
            cle,
            debut,
            total,
            octets,
            empreinte,
        } => {
            w.u8(VIDEO_MORCEAU);
            w.text(cle);
            w.uvarint(*debut);
            w.uvarint(*total);
            w.blob(octets);
            ecrire_l_empreinte_d_un_fichier(w, empreinte.as_ref());
        }
        Corps::Selection {
            tableau,
            ids,
            en_tout,
            age,
        } => {
            w.u8(SELECTION);
            w.text(tableau);
            w.seq(ids, |w, id| w.text(id));
            w.count(*en_tout);
            w.uvarint(*age);
        }
        Corps::Ecrit { geste, texte } => {
            w.u8(ECRIT);
            w.text(geste);
            w.text(texte);
        }
        Corps::Lecture { jusqu_au_schema } => {
            w.u8(LECTURE);
            w.u16(*jusqu_au_schema);
        }
        Corps::NomDePhoto { cle, nom } => {
            w.u8(NOM_DE_PHOTO);
            w.text(cle);
            w.text(nom);
        }
        Corps::Empreinte { n, tableaux } => {
            w.u8(EMPREINTE);
            ecrire_une_empreinte(w, *n, tableaux);
        }
    }
}
