//! Les images posées sur le canvas, et la référence vers leurs octets.

use super::{DomainAssignment, Id, Recadrage, TemporalAnchor};
use crate::geometry::Rect;

mod redresser;

/// Référence à un asset binaire (image, vidéo, fichier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetRef {
    Embed {
        sha256: String,
        mime: String,
        size_bytes: Option<u64>,
    },
    Link {
        href: String,
        sha256: Option<String>,
        size_bytes: Option<u64>,
    },
}

impl AssetRef {
    pub fn is_embed(&self) -> bool {
        matches!(self, AssetRef::Embed { .. })
    }

    pub fn is_link(&self) -> bool {
        matches!(self, AssetRef::Link { .. })
    }
}

/// **Les choix d'une vidéo**, chacun le sien (VIDEO-2 ; sa réponse du 25/11, `relais-q-videos` :
/// « que ce soit l'utilisateur qui choisit à chaque fois […] on peut indiquer si la vidéo
/// autoplay ou demande un bouton »). Le défaut — au bouton, dans le document — est ce que
/// VIDEO-1 faisait, et s'écrit au schéma 6 (une beta.6 le lit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChoixVideo {
    /// Elle joue seule (son coupé, en boucle) dès qu'elle est à l'écran, plutôt qu'à son ▶.
    pub lecture_auto: bool,
    /// Ses octets restent **à côté** du document (son chemin sur le disque) plutôt que dedans :
    /// le document reste léger, mais elle ne se joue plus si le fichier bouge (son affiche reste).
    pub a_cote: bool,
}

impl ChoixVideo {
    /// Rien de choisi : ce qu'une vidéo est sans qu'on y touche.
    pub fn est_neutre(self) -> bool {
        self == Self::default()
    }
}

// ── Images ──────────────────────────────────────────────────────────────────
/// Une image posée sur le canvas (centre ancré en x, y).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardImage {
    pub id: Id,
    pub membrane_id: Option<Id>,
    pub asset: Option<AssetRef>,
    pub src: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    /// **MIROIR-1 — l'image retournée de gauche à droite**, autour de son centre, avant sa
    /// rotation. Un seul interrupteur suffit à tous les retournements : retourner de haut en bas,
    /// c'est retourner de gauche à droite puis faire un demi-tour ([`Self::retourner`]). Sa
    /// capture du 17/11 : *« crée une option de flip pour les images »*.
    pub miroir: bool,
    pub locked: bool,
    pub tags: Vec<String>,
    pub slot_id: Option<String>,
    pub source_url: Option<String>,
    pub original_width: f64,
    pub original_height: f64,
    pub is_video: bool,
    /// **Les choix d'une vidéo** (VIDEO-2) : rien pour une photo.
    pub video: ChoixVideo,
    /// **L'affiche d'une vidéo gardée à côté** : la clé de sa première image, une petite photo
    /// scellée dans le document (fiche 195). Le fichier ne voyage pas ; elle, si — les autres
    /// appareils d'une salle la voient, et lui aussi quand le fichier a bougé.
    pub affiche: Option<String>,
    /// **Ce qu'on retire des bords de cette image** (RECADRAGE-1).
    ///
    /// Non destructif : les octets du fichier ne bougent pas, et deux poses de la meme photo
    /// peuvent etre cadrees differemment. [`Recadrage::ENTIER`] est l'etat de toute image
    /// qu'on n'a jamais cadree -- il n'y a pas d'`Option`, parce que « pas de recadrage » et
    /// « recadrage qui garde tout » sont le meme etat.
    pub crop: Recadrage,
    pub fit: Option<String>,
    pub domains: Vec<DomainAssignment>,
    pub mirror_of: Option<Id>,
    pub temporal_anchor: Option<TemporalAnchor>,
}

impl BoardImage {
    /// **Combien de pixels de son original elle montre par unité du canevas** (fiche 207) —
    /// recadrage compris : seule sa fenêtre visible s'étale sur sa boîte. Le plus serré des deux
    /// axes ; zéro pour une photo sans boîte ou dont on ne connaît pas l'original.
    pub fn pixels_par_unite(&self) -> f64 {
        if self.width <= 0.0 || self.height <= 0.0 {
            return 0.0;
        }
        let largeur = self.original_width * self.crop.largeur_visible() / self.width;
        let hauteur = self.original_height * self.crop.hauteur_visible() / self.height;
        largeur.max(hauteur)
    }

    pub fn new(id: impl Into<String>, x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            id: id.into(),
            membrane_id: None,
            asset: None,
            src: None,
            x,
            y,
            width,
            height,
            rotation: 0.0,
            miroir: false,
            locked: false,
            tags: Vec::new(),
            slot_id: None,
            source_url: None,
            original_width: width,
            original_height: height,
            is_video: false,
            video: ChoixVideo::default(),
            affiche: None,
            crop: Recadrage::ENTIER,
            fit: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
        }
    }

    /// **Les clés dont les octets voyagent avec le document** — par la salle, au scribe : sa
    /// photo, sauf une vidéo gardée à côté (son fichier reste sur le disque), puis son affiche.
    pub fn cles_qui_voyagent(&self) -> impl Iterator<Item = &str> {
        let src = self.src.as_deref().filter(|_| !self.video.a_cote);
        src.into_iter().chain(self.affiche.as_deref())
    }

    /// La boîte de l'image. Une image est ancrée par son **centre** (`x`, `y`) — c'est la
    /// convention du modèle, et ce calcul est le seul endroit qui doit la connaître.
    pub fn rect(&self) -> Rect {
        Rect::new(
            self.x - self.width / 2.0,
            self.y - self.height / 2.0,
            self.width,
            self.height,
        )
    }

    /// **La boîte qui englobe l'image tournée** — celle de [`Self::rect`] quand elle ne l'est
    /// pas. C'est elle que l'index range et qu'une flèche contourne (FLECHE-5) : le coin d'une
    /// photo penchée qui dépasse de sa boîte droite est de la photo aussi. La rotation est celle
    /// de [`crate::rotate::place`], autour du centre.
    pub fn bounds(&self) -> Rect {
        if self.rotation == 0.0 {
            return self.rect();
        }
        let (c, s) = (self.rotation.cos().abs(), self.rotation.sin().abs());
        let (hx, hy) = (
            (self.width * c + self.height * s) / 2.0,
            (self.width * s + self.height * c) / 2.0,
        );
        Rect::new(self.x - hx, self.y - hy, 2.0 * hx, 2.0 * hy)
    }

    /// **Retourne l'image à l'écran, sur elle-même** (MIROIR-1) : son miroir s'inverse, et sa
    /// rotation se reflète. Écrite `R(θ)·M^m` — le miroir d'abord, la rotation ensuite —,
    /// l'image retournée de gauche à droite est `M·R(θ)·M^m = R(−θ)·M^(m+1)` ; de haut en bas,
    /// c'est la même suivie d'un demi-tour, `R(π − θ)·M^(m+1)`. Deux fois le même sens rendent
    /// l'image telle qu'elle était, une image penchée comprise.
    pub fn retourner(&mut self, sens: Retournement) {
        self.miroir = !self.miroir;
        self.rotation = crate::rotate::normalize(match sens {
            Retournement::Horizontal => -self.rotation,
            Retournement::Vertical => std::f64::consts::PI - self.rotation,
        });
    }

    /// **Sa taille et son angle d'origine** (ORIGINE-1, fiche 213 ; le « Reset transform » de
    /// PureRef) : droite, sans miroir, et un pixel de son original par unité du canevas — la
    /// fenêtre que son recadrage garde, pas plus —, autour de son centre, qui ne bouge pas. Le
    /// recadrage reste : il dit ce qu'on montre, pas comment. La taille reste aussi quand
    /// l'original est inconnu, ou quand une case de storyboard la règle.
    pub fn remettre_a_l_origine(&mut self) {
        let (largeur, hauteur) = self.taille_d_origine();
        self.rotation = 0.0;
        self.miroir = false;
        self.width = largeur;
        self.height = hauteur;
    }

    /// **Déjà droite, sans miroir, à sa taille d'origine** : la remettre ne changerait rien.
    pub fn est_a_l_origine(&self) -> bool {
        self.rotation == 0.0 && !self.miroir && self.taille_d_origine() == (self.width, self.height)
    }

    /// La taille d'origine de [`Self::remettre_a_l_origine`] — la sienne quand rien ne la dit.
    fn taille_d_origine(&self) -> (f64, f64) {
        if self.original_width > 0.0 && self.original_height > 0.0 && self.slot_id.is_none() {
            (
                self.original_width * self.crop.largeur_visible(),
                self.original_height * self.crop.hauteur_visible(),
            )
        } else {
            (self.width, self.height)
        }
    }
}

/// Le sens d'un retournement, **vu à l'écran** : de gauche à droite, ou de haut en bas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retournement {
    Horizontal,
    Vertical,
}
