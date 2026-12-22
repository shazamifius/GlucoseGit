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
    /// **L'image montrée en pixels nets** (fiche 214 ; le « nearest neighbor » de PureRef, sa
    /// touche `Alt+T`) : de près, chaque pixel de son original devient un carré net, au lieu
    /// d'un flou lissé — pour le pixel art, une capture, une texture. De loin, elle reste
    /// lissée : réduite, une image en pixels nets scintille sans rien montrer de plus
    /// ([`Self::montree_en_pixels_nets`]). Rien ne change dans ses octets.
    pub pixels_nets: bool,
    /// **L'image montrée en niveaux de gris** (fiche 215 ; le « Toggle grayscale » de PureRef,
    /// `Alt+G`) : chaque pixel prend le gris de sa clarté ([`crate::couleur::gris`]) — pour juger
    /// des valeurs. Rien ne change dans ses octets.
    pub gris: bool,
    /// **Son opacité, sur 255** (fiche 216 ; l'« opacité d'une image » de PureRef) : 255 opaque,
    /// jamais moins que ce que l'estompe garantit ([`Self::OPACITE_MINIMALE`]). Une matière de
    /// l'image, pas une lentille : elle se multiplie à sa présence ([`Self::presence_sous`]).
    pub opacite: u8,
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

    /// **Se montre-t-elle en pixels nets, à cette échelle ?** (fiche 214) — choisie en pixels
    /// nets, et grossie : un pixel de son original couvre plus d'un pixel de l'écran
    /// (`pixels_d_ecran_par_unite` contre [`Self::pixels_par_unite`]). Réduite, elle reste
    /// lissée. La seule loi : la voie processeur, la carte graphique et l'export l'appellent.
    pub fn montree_en_pixels_nets(&self, pixels_d_ecran_par_unite: f64) -> bool {
        self.pixels_nets && pixels_d_ecran_par_unite > self.pixels_par_unite()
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
            pixels_nets: false,
            gris: false,
            opacite: 255,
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

    /// **Le dossier d'où elle vient, sans son nom** (fiche 474) : ce que la clé d'un fichier posé
    /// (`fichier:<dossier>/<empreinte>/<nom>`) en garde. Deux photos du même dossier disent le même.
    pub fn dossier_d_origine(&self) -> Option<&str> {
        let suite = self
            .src
            .as_deref()?
            .strip_prefix(Self::PREFIXE_D_UN_FICHIER)?;
        suite.split_once('/').map(|(dossier, _)| dossier)
    }

    /// Ce qui ouvre la clé d'un fichier posé.
    pub const PREFIXE_D_UN_FICHIER: &str = "fichier:";

    /// **Son nom** (fiche 225) : le nom du fichier d'où elle vient, le dernier morceau de son
    /// chemin ou de son adresse. Une clé qui n'est pas un chemin — une image collée
    /// (`collee:…`), détourée (`detouree:…`) — n'en a pas : elle n'est venue d'aucun fichier.
    pub fn nom(&self) -> Option<&str> {
        let src = self.src.as_deref()?;
        let (_, nom) = src.rsplit_once(['/', '\\'])?;
        Some(nom).filter(|n| !n.is_empty())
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

    /// **La remettre à son origine** (fiche 213 ; le « Reset transform » et le « Reset cropping »
    /// de PureRef). [`Remise::TailleEtAngle`] : droite, sans miroir, et un pixel de son original
    /// par unité du canevas — la fenêtre que son recadrage garde —, autour de son centre ; la
    /// taille reste quand l'original est inconnu, ou quand une case de storyboard la règle.
    /// [`Remise::Cadre`] : toute l'image, sans que ce qu'on montrait bouge ([`Self::recadrer`]).
    pub fn remettre(&mut self, remise: Remise) {
        match remise {
            Remise::TailleEtAngle => {
                (self.width, self.height) = self.taille_d_origine();
                self.rotation = 0.0;
                self.miroir = false;
            }
            Remise::Cadre => self.recadrer(Recadrage::ENTIER),
            Remise::Opacite => self.opacite = 255,
        }
    }

    /// **Déjà à son origine** : la remettre ne changerait rien.
    pub fn est_remise(&self, remise: Remise) -> bool {
        match remise {
            Remise::TailleEtAngle => {
                self.rotation == 0.0
                    && !self.miroir
                    && self.taille_d_origine() == (self.width, self.height)
            }
            Remise::Cadre => self.crop.est_entier(),
            Remise::Opacite => self.opacite == 255,
        }
    }

    /// La taille d'origine de [`Remise::TailleEtAngle`] — la sienne quand rien ne la dit.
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

    /// **Pose ce recadrage sans que ce qu'on garde bouge** (RECADRAGE-1) : la boîte recule le
    /// long de son propre axe — une image penchée dont on retire la bande du haut ne recule pas
    /// selon l'axe de l'écran —, et une image retournée a sa gauche à droite (MIROIR-1). Le
    /// modèle place une image par son centre : c'est lui qui suit.
    pub fn recadrer(&mut self, nouveau: Recadrage) {
        let r = self.rect();
        let (x, y, w, h) = self
            .crop
            .boite_apres(nouveau, (r.left, r.top, r.width, r.height));
        let (dx, dy) = (x + w / 2.0 - self.x, y + h / 2.0 - self.y);
        let dx = if self.miroir { -dx } else { dx };
        let (cos, sin) = (self.rotation.cos(), self.rotation.sin());
        self.x += dx * cos - dy * sin;
        self.y += dx * sin + dy * cos;
        (self.width, self.height) = (w, h);
        self.crop = nouveau;
    }
}

/// **Une façon de montrer une image**, que le geste allume ou éteint (fiches 214, 215) : ses
/// pixels nets de près, ses niveaux de gris. Rien ne change dans ses octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affichage {
    PixelsNets,
    Gris,
}

impl BoardImage {
    /// **Est-elle montrée ainsi ?**
    pub fn affiche(&self, affichage: Affichage) -> bool {
        match affichage {
            Affichage::PixelsNets => self.pixels_nets,
            Affichage::Gris => self.gris,
        }
    }

    /// **La montrer ainsi, ou non.**
    pub fn afficher(&mut self, affichage: Affichage, oui: bool) {
        match affichage {
            Affichage::PixelsNets => self.pixels_nets = oui,
            Affichage::Gris => self.gris = oui,
        }
    }
}

impl BoardImage {
    /// **L'opacité la plus basse qu'une image puisse prendre** : celle de l'estompe
    /// ([`crate::timeline::ESTOMPE`]) — *rien ne se cache* (VISION § 2) ; une image qu'on rend
    /// transparente reste là, comme ce qu'une lentille écarte.
    pub const OPACITE_MINIMALE: u8 = (crate::timeline::ESTOMPE * 255.0 + 0.5) as u8;

    /// **Son opacité de `0..=1`.**
    pub fn opacite(&self) -> f32 {
        f32::from(self.opacite) / 255.0
    }

    /// **L'opacité `opacite` (de `0..=1`), ramenée à ce qu'une image peut prendre** : sur 255, au
    /// plus proche, jamais sous [`Self::OPACITE_MINIMALE`].
    pub fn opacite_permise(opacite: f64) -> u8 {
        (opacite.clamp(0.0, 1.0) * 255.0)
            .round()
            .max(f64::from(Self::OPACITE_MINIMALE)) as u8
    }

    /// **Sa présence à l'écran sous la présence `lentilles`** que les lentilles lui laissent : leur
    /// produit — une image à moitié opaque, que la frise écarte, est à moitié de ce qu'elle
    /// écarte —, jamais sous l'estompe.
    pub fn presence_sous(&self, lentilles: f32) -> f32 {
        (lentilles * self.opacite()).max(crate::timeline::ESTOMPE)
    }
}

/// **Ce qu'on remet à son origine** (fiches 213, 216) : sa taille et son angle, son cadre, son
/// opacité.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remise {
    TailleEtAngle,
    Cadre,
    /// Opaque (fiche 216).
    Opacite,
}

/// Le sens d'un retournement, **vu à l'écran** : de gauche à droite, ou de haut en bas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retournement {
    Horizontal,
    Vertical,
}

/// **Ce qu'on rend égal en normalisant** (fiche 226 ; le « Normalize » de PureRef) : la hauteur,
/// la largeur, le plus grand côté, l'aire, ou l'échelle — combien de pixels de son original chaque
/// image montre par unité du canevas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mesure {
    Hauteur,
    Largeur,
    Taille,
    Aire,
    Echelle,
}

impl BoardImage {
    /// **Sa longueur selon cette mesure** (fiche 226) : une grandeur qu'agrandir l'image de `k`
    /// multiplie par `k` — l'aire par sa racine, l'échelle par les unités que couvre un pixel de
    /// son original. `None` pour ce qui ne se mesure pas : une image sans boîte, ou dont on ne
    /// connaît pas l'original.
    pub fn longueur(&self, mesure: Mesure) -> Option<f64> {
        let l = match mesure {
            Mesure::Hauteur => self.height,
            Mesure::Largeur => self.width,
            Mesure::Taille => self.width.max(self.height),
            Mesure::Aire => (self.width * self.height).sqrt(),
            Mesure::Echelle => 1.0 / self.pixels_par_unite(),
        };
        (l.is_finite() && l > 0.0 && self.width > 0.0 && self.height > 0.0).then_some(l)
    }
}
