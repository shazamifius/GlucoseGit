//! **La sélection telle qu'elle part vers une autre application** (COPIER-1, fiche 59) : ses
//! formes ([`Formes`], et lesquelles partent : [`Formes::offertes`]), et les pixels qu'un
//! presse-papiers rend ([`Pixels`]). Des données seulement : les gestes qui les rassemblent vivent
//! dans [`crate::interactions::clipboard`], ce que chaque système en fait à côté d'ici
//! (`selection_windows`, `selection_x11`, `selection_wayland`) — audit de l'architecture du
//! 11/12, point 4 : le système ne nomme pas les gestes.

use std::sync::Arc;

/// Ce que le presse-papiers reçoit d'une image : un PNG, et ses pixels.
pub struct ImagePosee {
    pub png: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
    /// Rangée par rangée, du haut vers le bas, quatre octets par pixel.
    pub rgba: Vec<u8>,
}

/// Une image telle qu'elle partira en fichier : son nom, et ses octets d'origine.
pub struct Fichier {
    pub nom: String,
    pub octets: Arc<Vec<u8>>,
}

/// La sélection sous toutes ses formes.
pub struct Formes {
    /// Le lot de nœuds : un `.glucose`, images comprises (fiche 51 § 2).
    pub lot: Vec<u8>,
    /// Le texte des nœuds de texte, s'il y en a.
    pub texte: Option<String>,
    /// **L'image seule**, en PNG et en pixels : ce que pose « Copier l'image » d'un navigateur.
    pub image: Option<ImagePosee>,
    /// Les images du lot, une par fichier, dans l'ordre du document — une image posée deux fois
    /// n'est qu'un fichier.
    pub fichiers: Vec<Fichier>,
    /// La date du lot, à la nanoseconde : le nom du dossier où ses fichiers s'écriront.
    pub date: i64,
    /// Les photos dont les octets n'ont pas pu se lire : le lot les nomme sans les porter (🐞 503).
    pub absentes: Vec<String>,
}

/// Pour quoi la sélection part : ses formes n'y sont pas les mêmes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pour {
    PressePapiers,
    Glisser,
}

/// Une forme de la sélection, telle qu'une autre application la prend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forme {
    Lot,
    Texte,
    /// L'image seule : un PNG, et ses pixels là où le système les veut à part.
    Image,
    /// Chaque image en fichier, octets d'origine.
    Fichiers,
}

impl Formes {
    /// **Les formes qui partent — la règle de COPIER-1, la même sur chaque système**, que chacun
    /// dit dans ses formats.
    ///
    /// * **toujours** le lot de Glucose (un bloc recolle un bloc), et le texte s'il y en a ;
    /// * **au presse-papiers, une image seule part en image, et pas en fichier** : Chromium — donc
    ///   Discord, Google Docs, tout navigateur — fait une pièce jointe de chaque fichier **et** une
    ///   de l'image présente (`data_object.cc`, lu à la source), sous Windows (`CF_HDROP`,
    ///   `CF_DIB`) comme sous Linux (`text/uri-list`, `image/png`) : les deux en feraient deux ;
    /// * **sinon, les fichiers dès une image** — plusieurs images au presse-papiers, et toute
    ///   image d'un glisser, que les cibles de dépôt prennent en fichiers.
    pub fn offertes(&self, pour: Pour) -> Vec<Forme> {
        let mut formes = vec![Forme::Lot];
        if self.texte.is_some() {
            formes.push(Forme::Texte);
        }
        if pour == Pour::PressePapiers && self.image.is_some() {
            formes.push(Forme::Image);
        } else if !self.fichiers.is_empty() {
            formes.push(Forme::Fichiers);
        }
        formes
    }
}

/// **Au-delà, un collage se renonce** (🐞 305). Rien n'est figé pendant ce temps — il se lit sur un fil à
/// lui — : la borne ne garde que d'une application qui goutte sans fin, et d'un collage oublié qui se poserait
/// sous une main occupée ailleurs. Large, pour qu'un presse-papiers partagé avec une autre machine ait le temps.
pub const RENONCE: std::time::Duration = std::time::Duration::from_secs(120);

/// **Des pixels RGBA**, rangée après rangée — ce que le presse-papiers donne d'une image. Un
/// type à Glucose : celui d'`arboard` n'existe pas là où `arboard` ne compile pas (Android).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

/// **L'image que porte un presse-papiers** : ses octets, quand l'autre application en a posé que Glucose garde tels quels — un
/// JPEG réencodé en PNG pèserait plusieurs fois son poids (🐞 463) —, sinon des pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    Octets(Vec<u8>),
    Pixels(Pixels),
}
