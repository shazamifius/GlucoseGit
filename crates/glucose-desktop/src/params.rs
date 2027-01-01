//! Structures de paramètres nommés partagées par le rendu et l'interface.
//!
//! **R-44 — pourquoi ce module existe.** `render_docks` a été appelée un jour
//! avec `scale` et `mouse_x` intervertis. Les deux étant des `f32` voisins dans
//! une liste de onze paramètres, le compilateur n'a rien pu dire : `scale` a
//! reçu 170, les polices ont été rastérisées à 2 040 px, la frame est montée à
//! 10 697 ms et la fenêtre est restée gelée au démarrage. `clippy::too_many_arguments`
//! l'aurait signalée, mais le lint était désactivé au niveau du crate.
//!
//! La parade n'est pas de découper les fonctions au hasard : c'est de donner un
//! **type nommé** aux scalaires qui vont ensemble, et de les construire avec
//! leurs champs explicites au point d'appel. Passer une position là où on
//! attend une échelle redevient alors une erreur de compilation.
//!
//! Corollaire à respecter : ces structures ne portent **aucune** méthode de
//! calcul. Elles nomment des paramètres, elles ne font rien (§ 2.2).

use crate::renderer::TextEditSession;
use glucose_core::quadtree::SpatialHash;
use glucose_core::smart_align::SnapGuides;
use glucose_core::types::Viewport;

/// Position du curseur, en unités logiques d'écran (§ 5.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
}

impl Pointer {
    /// **Aucune main n'est au-dessus de l'écran** (🐞 446) : rien n'est sous ce point.
    pub const NULLE_PART: Self = Self {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
}

/// Cadre de la fenêtre : dimensions utiles, hauteur du bandeau, échelle UI.
///
/// `scale` voisine ici trois longueurs, mais il est nommé : c'est précisément
/// ce qui manquait à la signature de `render_docks`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenFrame {
    pub width: f32,
    pub height: f32,
    pub header_h: f32,
    pub scale: f32,
}

/// Rectangle en unités logiques accompagné de l'échelle UI qui le gouverne.
///
/// Utilisé pour le contenu d'un panneau de dock et pour les boutons de la
/// barre d'outils : mêmes cinq scalaires, même risque d'inversion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
}

/// Où l'on pose du texte : sa **ligne de base** à l'écran, et son corps en pixels.
///
/// Trois `f32` de plus qui se ressemblent — une abscisse, une ordonnée, une taille — et que
/// rien ne distinguerait dans une liste de paramètres. Nommés, les intervertir ne compile plus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
}

/// État visuel d'un bouton. Deux `bool` consécutifs ne se distinguent pas
/// davantage que deux `f32` : ils sont nommés eux aussi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonState {
    pub active: bool,
    pub hover: bool,
    /// **Éteint** : ce qu'il ferait est refusé ici — un lecteur ne pose rien (LECTEUR-1).
    pub eteint: bool,
}

/// Éléments transitoires superposés à la scène pour une frame : guides
/// d'alignement, rectangle de sélection en cours, session d'édition de texte.
///
/// Ils ne font pas partie du document : ils vivent le temps d'un geste.
///
/// `Copy` parce que tous ses champs le sont, et parce qu'une scene qui se rend en DEUX
/// couches doit le donner deux fois (voir `Renderer::rendre_les_couches`).
#[derive(Clone, Copy)]
pub struct SceneOverlay<'a> {
    pub guides: &'a SnapGuides,
    /// `(x0, y0, x1, y1)` en coordonnées monde, `None` hors sélection rectangle.
    pub selection_box: Option<(f64, f64, f64, f64)>,
    pub editing: Option<&'a TextEditSession>,
    /// Les images en train d'arriver d'un dépôt web, là où elles se poseront.
    pub arrivages: &'a [Arrivage],
    /// Les passages de cartes à faire briller : ce qu'une flèche survolée désigne, ou ce que
    /// l'éditeur d'ancres sélectionne (FLECHE-4).
    pub eclairages: &'a [Eclairage],
    /// **L'effacement des pastilles de relation que la souris survole**, de 0 à 1 par flèche
    /// (BADGE-1) : une pastille survolée s'efface pour laisser voir et prendre ce qu'elle
    /// couvre — le milieu d'une flèche, où l'on crée ses coudes.
    pub badges: &'a [(String, f32)],
    /// **Les cartes désignées, et leur vivacité** : la cible qu'une flèche en train de naître
    /// vise, les bouts d'une flèche survolée qui ne désigne pas de passage. Leur lueur s'avive —
    /// l'indice qui dit à quoi une flèche va se lier (LUEUR-1, l'`isHighlightBox` de Tauri) —,
    /// en glissant de l'un à l'autre (LUEUR-2). Les textes du fil qu'on a choisi y sont aussi, à moitié (fiche 681). Rangée par
    /// nom, comme `badges` : [`crate::animation::designation::de`] y cherche.
    pub designees: &'a [(String, f32)],
    /// Sous un outil de création armé, l'élément à naître là où il se poserait, en unités
    /// monde (PLACEMENT-1).
    pub fantome: Option<glucose_core::geometry::Rect>,
    /// **Ce que la main tient**, quand le fantôme est la place que l'aimant lui propose.
    pub tenu: Option<Tenu>,
    /// **Le gabarit qui suit le curseur** : une boîte par zone, là où un clic le poserait
    /// (PRESET-1).
    pub gabarit: &'a [glucose_core::geometry::Rect],
    /// **Le nœud sous la souris** : ses liens se montrent pleins à toute distance (LIEN-1).
    pub survole: Option<&'a str>,
    /// **La souris, en coordonnées du monde** : elle rapproche les liens des nœuds qu'elle
    /// approche (LIEN-4). Rien au doigt.
    pub souris: Option<(f64, f64)>,
    /// **Les curseurs des autres participants** d'un canevas partagé (fiche 117).
    pub curseurs: &'a [CurseurDuPair],
    /// Les IA qui n'ont qu'une membrane, sur la leur (fiche 560).
    pub acces: &'a [MarqueDAcces],
    /// **Les points de ce qui attend d'être lu** (LU-1) : centre et rayon, à l'écran.
    pub non_lus: &'a [(f32, f32, f32)],
    /// **Le dossier où lâcher range ce qu'on glisse**, en unités monde (RANGER-2) : il se dessine
    /// comme le fantôme d'un nœud à naître — « ça arrivera ici ».
    pub depot: Option<glucose_core::geometry::Rect>,
    /// **Les essais allumés sur cet appareil** (fiche 715) : l'écran seul les montre, jamais un export.
    pub essais: crate::essais::Essais,
    /// Où des textes effacés ont vécu, quand cet essai est allumé.
    pub traces: &'a [crate::essais::trace::Trace],
}

/// **Ce que la main tient**, là où on le voit : sa boîte et le rayon de ses coins, en unités monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tenu {
    pub boite: glucose_core::geometry::Rect,
    pub rayon: f32,
}

/// **Le curseur d'un autre participant** : où est sa souris dans le monde, sa couleur, son nom.
#[derive(Debug, Clone, PartialEq)]
pub struct CurseurDuPair {
    pub monde: (f64, f64),
    pub couleur: [u8; 3],
    pub nom: String,
}

/// **La marque d'une IA sur sa membrane** : sa place à l'écran (gauche, haut, largeur, hauteur), ce qu'elle dit.
#[derive(Debug, Clone, PartialEq)]
pub struct MarqueDAcces {
    pub place: (f32, f32, f32, f32),
    pub texte: String,
}

impl<'a> SceneOverlay<'a> {
    /// **La scène seule, rien par-dessus** : ce que rendent un banc, un témoin, une épreuve.
    ///
    /// Trente et un littéraux recopiaient les mêmes cinq champs vides ; un champ de plus les
    /// aurait tous fait changer.
    pub fn sans_rien(guides: &'a SnapGuides) -> Self {
        Self {
            guides,
            selection_box: None,
            editing: None,
            arrivages: &[],
            eclairages: &[],
            badges: &[],
            designees: &[],
            fantome: None,
            tenu: None,
            gabarit: &[],
            survole: None,
            souris: None,
            curseurs: &[],
            acces: &[],
            non_lus: &[],
            depot: None,
            essais: Default::default(),
            traces: &[],
        }
    }
}

/// **Un passage à faire briller** dans une carte de texte (FLECHE-4).
#[derive(Debug, Clone, PartialEq)]
pub struct Eclairage {
    /// La carte.
    pub carte: String,
    /// Ses plages, en octets de sa source.
    pub plages: Vec<(usize, usize)>,
    /// Sa couleur — celle de la carte, si `None`.
    pub teinte: Option<(u8, u8, u8)>,
}

/// **Une image qui arrive** : un dépôt web annoncé, pas encore livré.
///
/// Elle vit hors du document — rien n'est posé tant que rien n'est arrivé, et un `Ctrl+Z`
/// n'a rien à défaire —, mais elle a déjà sa place dans le monde : celle où le curseur a
/// lâché, figée à l'annonce. La vue peut bouger pendant la seconde d'attente ; l'image
/// arrivera quand même là où on l'a déposée.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrivage {
    /// Le numéro de l'annonce, que la livraison porte aussi.
    pub numero: u64,
    /// Le point du monde où l'image se posera.
    pub monde: (f64, f64),
    /// Le lien qu'elle remplacera : son marqueur se tient au-dessus de lui, sans le couvrir.
    pub lien: Option<glucose_core::geometry::Rect>,
    /// Le site d'où elle vient : ce que le marqueur dit, et rien qu'il ne sache pas.
    pub hote: String,
}

/// Tranche visible en cours de dessin : ce que la requête spatiale a retenu
/// (loi L1) et le repère nécessaire pour la projeter à l'écran.
#[derive(Clone, Copy)]
pub struct ViewPass<'a> {
    pub vp: Viewport,
    /// **Le tableau que cette passe dessine** (fiche 277, chantier B) : les rangs ci-dessous sont
    /// les siens. Une passe le lit ici, jamais par un « tableau actif » global.
    pub board: Option<&'a glucose_core::types::Board>,
    /// Ce que la requête spatiale a retenu, par tranches — rien d'autre ne se dessine.
    ///
    /// Une passe y va droit, au lieu de filtrer le document entier. Le coût cesse alors de
    /// dépendre de la taille du document pour ne plus dépendre que de ce qu'on regarde
    /// (CULL-1). L'ensemble de noms qui vivait ici auparavant obligeait chaque passe à faire
    /// l'inverse du culling : parcourir tout le tableau pour demander de chaque nœud s'il
    /// était dedans.
    pub visibles: &'a [u32],
    /// **Les nœuds qui se voient ailleurs que dans le document** (🐞 57 et 80, fiche 292) : un nœud
    /// poussé glisse jusqu'à sa place vraie. Vide, presque toujours ; les passes lisent les nœuds
    /// par [`ViewPass::visibles_de`], qui le sait, et jamais par `Visibles::nouvelles` seul.
    pub vues: &'a [(u32, glucose_core::quadtree::Vu)],
    /// L'index spatial d'où sortent ces rangs, synchronisé sur le tableau actif.
    ///
    /// Le culling n'en a pas besoin — il a déjà sa réponse — mais le calcul d'une teinte, si :
    /// elle dépend des cartes voisines, et les chercher dans le tableau coûterait un parcours
    /// par carte (HALO-4).
    pub index: &'a SpatialHash,
    /// Ce qu'une flèche lit pour contourner (FLECHE-5) : les itinéraires retenus pour l'état
    /// présent du document, et le geste en cours. Sans, chaque lecture d'un tracé cherche le
    /// sien dans l'index tel qu'il est.
    pub contournement: Option<crate::renderer::arrow::Contournement<'a>>,
    /// Hauteur du bandeau : sommet de la zone de canevas, en unités logiques.
    pub header_h: f32,
    /// Combien de pixels du tampon font un pixel logique (DPI-1) : la densité de l'écran,
    /// divisée par la réduction quand la scène se rend plus petite que la fenêtre.
    pub densite: f32,
}

impl<'a> ViewPass<'a> {
    /// **Les nœuds visibles de ce tableau, tels qu'ils se voient** : les rangs retenus, et les
    /// annotations en glissade à leur place vue.
    pub fn visibles_de<'b>(
        &self,
        board: &'b glucose_core::types::Board,
    ) -> glucose_core::quadtree::Visibles<'b>
    where
        'a: 'b,
    {
        glucose_core::quadtree::Visibles::nouvelles(self.visibles, board).avec(self.vues)
    }
}

impl ViewPass<'_> {
    /// **L'échelle de cette passe** : le zoom de sa vue, et la densité de son tampon.
    pub fn echelle(&self) -> crate::renderer::scale::WorldScale {
        crate::renderer::scale::WorldScale::new(self.vp.scale, self.densite)
    }
}
