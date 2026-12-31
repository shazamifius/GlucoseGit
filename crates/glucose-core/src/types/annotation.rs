//! Les annotations — cartes, pense-bêtes, flèches, membranes — et ce qui les qualifie :
//! prédicats, opérateurs, modes, rideaux, ancres de texte.

use super::{
    DomainAssignment, Id, Reserve, StickyOperator, TemporalAnchor, DEFAULT_OPERATOR_HEIGHT,
    DEFAULT_STICKY_HEIGHT, DEFAULT_STICKY_WIDTH, DEFAULT_TEXT_CARD_HEIGHT, DEFAULT_TEXT_CARD_WIDTH,
};
use crate::geometry::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArrowPredicate {
    EstPrecurseur,
    Contredit,
    HeriteDe,
    Inspire,
    DependDe,
    Illustre,
}

impl ArrowPredicate {
    /// Les six prédicats, dans l'ordre où tout ce qui les propose les parcourt.
    pub const ALL: [Self; 6] = [
        Self::EstPrecurseur,
        Self::Contredit,
        Self::HeriteDe,
        Self::Inspire,
        Self::DependDe,
        Self::Illustre,
    ];

    /// Le rang d'un prédicat dans [`Self::ALL`] — ce par quoi une couleur, un sigle ou un
    /// raccourci le désignent.
    ///
    /// Il vit ici, dans le modèle, plutôt que d'être recompté par chaque table : trois
    /// tables qui numérotent les mêmes six valeurs finissent par les numéroter
    /// différemment, et c'est alors le sigle d'une relation qui s'affiche sur une autre.
    pub fn rank(self) -> usize {
        match self {
            Self::EstPrecurseur => 0,
            Self::Contredit => 1,
            Self::HeriteDe => 2,
            Self::Inspire => 3,
            Self::DependDe => 4,
            Self::Illustre => 5,
        }
    }

    /// Ce qu'un prédicat dit, en français, pour qui le lit dans un menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::EstPrecurseur => "est précurseur de",
            Self::Contredit => "contredit",
            Self::HeriteDe => "hérite de",
            Self::Inspire => "inspire",
            Self::DependDe => "dépend de",
            Self::Illustre => "illustre",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EstPrecurseur => "est_precurseur",
            Self::Contredit => "contredit",
            Self::HeriteDe => "herite_de",
            Self::Inspire => "inspire",
            Self::DependDe => "depend_de",
            Self::Illustre => "illustre",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MembraneMode {
    #[default]
    Classic,
    Minimized,
    Stretched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CurtainVisibility {
    #[default]
    Private,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CurtainEditable {
    #[default]
    Owner,
    Everyone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurtainNote {
    pub id: Id,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MembraneCurtain {
    pub id: Id,
    pub owner_id: String,
    pub owner_name: String,
    pub owner_color: String,
    pub visibility: CurtainVisibility,
    pub editable: CurtainEditable,
    pub collapsed_ratio: Option<f64>,
    pub expanded_ratio: Option<f64>,
    pub board_id: Option<Id>,
    pub notes: Vec<CurtainNote>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextAnchor {
    pub start: i64,
    pub end: i64,
    pub quote: String,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextSelection {
    Legacy(String),
    Anchors(Vec<TextAnchor>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// Union discriminée stricte de toutes les annotations de Glucose.
#[derive(Debug, Clone, PartialEq)]
pub enum Annotation {
    Text {
        id: Id,
        x: f64,
        y: f64,
        width: Option<f64>,
        height: Option<f64>,
        text: String,
        font_size: Option<f64>,
        color: Option<String>,
        cursor_pos: Option<usize>,
        source_file: Option<String>,
        membrane_id: Option<Id>,
        domains: Vec<DomainAssignment>,
        mirror_of: Option<Id>,
        temporal_anchor: Option<TemporalAnchor>,
        /// Ce que d'autres versions de Glucose y ont écrit (RESERVE-1), comme dans chaque sorte.
        reserve: Reserve,
        /// **TEXT-FIT-3 (fiche 197)** : sa largeur suit ce qu'on y écrit — la plus longue ligne,
        /// jusqu'à la mesure d'un texte —, jusqu'à ce qu'on tire son bord. Un texte posé par
        /// l'outil naît libre ; ceux d'avant gardent leur largeur.
        libre: bool,
    },
    Sticky {
        id: Id,
        x: f64,
        y: f64,
        width: Option<f64>,
        height: Option<f64>,
        text: String,
        font_size: Option<f64>,
        color: Option<String>,
        bg_color: Option<String>,
        cursor_pos: Option<usize>,
        operator: Option<StickyOperator>,
        source_file: Option<String>,
        membrane_id: Option<Id>,
        domains: Vec<DomainAssignment>,
        mirror_of: Option<Id>,
        temporal_anchor: Option<TemporalAnchor>,
        reserve: Reserve,
    },
    Arrow {
        id: Id,
        x: f64,
        y: f64,
        x2: f64,
        y2: f64,
        text: Option<String>,
        font_size: Option<f64>,
        color: Option<String>,
        arrow_type: Option<String>,
        arrow_bidirectional: bool,
        predicate: Option<ArrowPredicate>,
        stroke_width: Option<f64>,
        waypoints: Vec<Point2D>,
        source_id: Option<Id>,
        target_id: Option<Id>,
        source_block_id: Option<String>,
        target_block_id: Option<String>,
        source_text_sel: Option<TextSelection>,
        target_text_sel: Option<TextSelection>,
        long_text: Option<String>,
        target_board_id: Option<Id>,
        membrane_id: Option<Id>,
        domains: Vec<DomainAssignment>,
        mirror_of: Option<Id>,
        temporal_anchor: Option<TemporalAnchor>,
        reserve: Reserve,
    },
    Membrane {
        id: Id,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        color: Option<String>,
        text: Option<String>,
        mode: MembraneMode,
        curtains: Vec<MembraneCurtain>,
        membrane_id: Option<Id>,
        domains: Vec<DomainAssignment>,
        mirror_of: Option<Id>,
        temporal_anchor: Option<TemporalAnchor>,
        reserve: Reserve,
    },
}

/// **Un champ que les quatre sortes portent** (`id`, la place, la membrane, les domaines, la
/// date) : le standard § 2.1 voudrait qu'il remonte dans un tronc commun ; tant que le modèle n'est
/// pas composé, ce `match` à quatre bras s'écrit **une fois**, ici, au lieu d'une fois par
/// accesseur. `champ_commun!(self, domains => domains)` lie le champ et rend l'expression.
macro_rules! champ_commun {
    ($soi:expr, $champ:ident => $rend:expr) => {
        match $soi {
            Self::Text { $champ, .. }
            | Self::Sticky { $champ, .. }
            | Self::Arrow { $champ, .. }
            | Self::Membrane { $champ, .. } => $rend,
        }
    };
}

impl Annotation {
    /// Une carte de texte, avec ses seuls champs obligatoires.
    ///
    /// # Pourquoi ces constructeurs existent
    ///
    /// Une `Annotation::Text` a quatorze champs dont douze sont vides à la création. Sans
    /// constructeur, chaque site qui en crée une recopie les douze — et le projet en compte
    /// plus de cent cinquante. C'est la « répétition structurelle » que la fiche 05 nomme, et
    /// elle a un coût réel : ajouter un champ au modèle oblige à visiter tous ces sites, et la
    /// moindre valeur par défaut oubliée passe inaperçue.
    ///
    /// Les champs facultatifs se posent ensuite, nommément, sur la valeur rendue. Le code neuf
    /// passe par ici ; les sites existants restent à convertir.
    pub fn text(id: impl Into<Id>, x: f64, y: f64, text: impl Into<String>) -> Self {
        Self::Text {
            id: id.into(),
            x,
            y,
            width: None,
            height: None,
            text: text.into(),
            font_size: None,
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Reserve::default(),
            libre: false,
        }
    }

    /// Un pense-bête, avec ses seuls champs obligatoires. Voir [`Annotation::text`].
    pub fn sticky(id: impl Into<Id>, x: f64, y: f64, text: impl Into<String>) -> Self {
        Self::Sticky {
            id: id.into(),
            x,
            y,
            width: None,
            height: None,
            text: text.into(),
            font_size: None,
            color: None,
            bg_color: None,
            cursor_pos: None,
            operator: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Reserve::default(),
        }
    }

    /// Une flèche d'un point à un autre. Voir [`Annotation::text`].
    pub fn arrow(id: impl Into<Id>, x: f64, y: f64, x2: f64, y2: f64) -> Self {
        Self::Arrow {
            id: id.into(),
            x,
            y,
            x2,
            y2,
            text: None,
            font_size: None,
            color: None,
            arrow_type: None,
            arrow_bidirectional: false,
            predicate: None,
            stroke_width: None,
            waypoints: Vec::new(),
            source_id: None,
            target_id: None,
            source_block_id: None,
            target_block_id: None,
            source_text_sel: None,
            target_text_sel: None,
            long_text: None,
            target_board_id: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Reserve::default(),
        }
    }

    /// Une membrane classique, sans rideau. Voir [`Annotation::text`].
    pub fn membrane(id: impl Into<Id>, x: f64, y: f64, width: f64, height: f64) -> Self {
        Self::Membrane {
            id: id.into(),
            x,
            y,
            width,
            height,
            color: None,
            text: None,
            mode: MembraneMode::Classic,
            curtains: Vec::new(),
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Reserve::default(),
        }
    }

    pub fn id(&self) -> &str {
        champ_commun!(self, id => id)
    }

    /// La taille d'une annotation, tailles de naissance comprises. `None` pour une flèche :
    /// elle a deux extrémités, pas une boîte.
    /// Le texte que ce nœud porte en propre, s'il en porte un.
    ///
    /// Une flèche n'en a pas ; une membrane en a un facultatif, qui est son nom. C'est la
    /// seule réponse à « qu'y a-t-il d'écrit ici », et elle vit sur le type plutôt que dans
    /// chaque appelant — le dessin, la copie et l'export posaient tous la même question, et
    /// chacun y répondait dans son coin.
    /// **Ce nœud a-t-il une couleur à lui ?** (COULEUR-1, fiche 98) Un texte, un post-it, une
    /// membrane ; pas une flèche, dont la couleur dit sa relation, ni un opérateur, dont la
    /// pilule a la couleur de son mot — les colorer ne montrerait rien.
    pub fn se_colore(&self) -> bool {
        match self {
            Self::Text { .. } | Self::Membrane { .. } => true,
            Self::Sticky { operator, .. } => operator.is_none(),
            Self::Arrow { .. } => false,
        }
    }

    /// **Sa couleur à lui**, celle que `Store::colorer` écrit — `None` pour sa couleur par
    /// défaut, ou s'il ne se colore pas.
    pub fn couleur_propre(&self) -> Option<&str> {
        match self {
            _ if !self.se_colore() => None,
            Self::Sticky { bg_color: c, .. }
            | Self::Membrane { color: c, .. }
            | Self::Text { color: c, .. } => c.as_deref(),
            Self::Arrow { .. } => None,
        }
    }

    pub fn own_text(&self) -> Option<String> {
        match self {
            Self::Text { text, .. } | Self::Sticky { text, .. } => Some(text.clone()),
            Self::Membrane { text, .. } => text.clone(),
            Self::Arrow { .. } => None,
        }
    }

    pub fn size(&self) -> Option<(f64, f64)> {
        match self {
            Self::Text { width, height, .. } => Some((
                width.unwrap_or(DEFAULT_TEXT_CARD_WIDTH),
                height.unwrap_or(DEFAULT_TEXT_CARD_HEIGHT),
            )),
            // Un pense-bête qui porte un opérateur est une pilule, pas un papier : il naît
            // à la taille de son mot.
            Self::Sticky {
                width,
                height,
                operator: Some(op),
                ..
            } => Some((
                width.unwrap_or(op.default_width()),
                height.unwrap_or(DEFAULT_OPERATOR_HEIGHT),
            )),
            Self::Sticky { width, height, .. } => Some((
                width.unwrap_or(DEFAULT_STICKY_WIDTH),
                height.unwrap_or(DEFAULT_STICKY_HEIGHT),
            )),
            Self::Membrane { width, height, .. } => Some((*width, *height)),
            Self::Arrow { .. } => None,
        }
    }

    /// La boîte d'une annotation, tailles de naissance comprises — **la seule** façon d'obtenir
    /// la boîte d'une carte ou d'un pense-bête dont le document ne fixe pas la taille. `None`
    /// pour une flèche.
    pub fn rect(&self) -> Option<Rect> {
        let (width, height) = self.size()?;
        Some(Rect::new(self.x(), self.y(), width, height))
    }

    /// La boîte englobante de l'annotation : sa boîte ([`Annotation::rect`]) — ou, pour une
    /// flèche, l'enveloppe de ses extrémités et de ses points de passage. Le culling et la
    /// sélection élastique regardent [`Annotation::encre`], qui y ajoute le titre d'une membrane.
    pub fn bounds(&self) -> Rect {
        if let Some(rect) = self.rect() {
            return rect;
        }
        let Self::Arrow {
            x,
            y,
            x2,
            y2,
            waypoints,
            ..
        } = self
        else {
            unreachable!("une annotation sans boîte est une flèche");
        };
        let (mut left, mut top, mut right, mut bottom) =
            (x.min(*x2), y.min(*y2), x.max(*x2), y.max(*y2));
        for wp in waypoints {
            left = left.min(wp.x);
            top = top.min(wp.y);
            right = right.max(wp.x);
            bottom = bottom.max(wp.y);
        }
        Rect::new(left, top, right - left, bottom - top)
    }

    /// Déplace l'annotation de `(dx, dy)` — pour une flèche, ses deux extrémités et ses points
    /// de passage avec elle. C'est **la** translation ; toute autre écriture de `x` et `y` est
    /// une façon d'oublier un point de passage.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        match self {
            Self::Text { x, y, .. } | Self::Sticky { x, y, .. } | Self::Membrane { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Self::Arrow {
                x,
                y,
                x2,
                y2,
                waypoints,
                ..
            } => {
                *x += dx;
                *y += dy;
                *x2 += dx;
                *y2 += dy;
                for wp in waypoints {
                    wp.x += dx;
                    wp.y += dy;
                }
            }
        }
    }

    /// **Pose l'annotation à `origine` translatée de `(dx, dy)`**, sans toucher au reste
    /// (GLISSER-1) : chaque coordonnée vaut celle de l'origine plus le vecteur — **la même
    /// addition** que [`Self::translate`] ferait sur l'origine, donc le même résultat au bit
    /// près. Une origine d'une autre nature ne pose rien.
    pub fn placer_depuis(&mut self, origine: &Annotation, (dx, dy): (f64, f64)) {
        match (self, origine) {
            (
                Self::Text { x, y, .. } | Self::Sticky { x, y, .. } | Self::Membrane { x, y, .. },
                Self::Text { x: ox, y: oy, .. }
                | Self::Sticky { x: ox, y: oy, .. }
                | Self::Membrane { x: ox, y: oy, .. },
            ) => {
                *x = ox + dx;
                *y = oy + dy;
            }
            (
                Self::Arrow {
                    x,
                    y,
                    x2,
                    y2,
                    waypoints,
                    ..
                },
                Self::Arrow {
                    x: ox,
                    y: oy,
                    x2: ox2,
                    y2: oy2,
                    waypoints: owp,
                    ..
                },
            ) => {
                *x = ox + dx;
                *y = oy + dy;
                *x2 = ox2 + dx;
                *y2 = oy2 + dy;
                for (wp, o) in waypoints.iter_mut().zip(owp) {
                    wp.x = o.x + dx;
                    wp.y = o.y + dy;
                }
            }
            _ => {}
        }
    }

    /// Pose l'origine de l'annotation en `(x, y)` sans la déformer — une flèche garde son
    /// vecteur et ses points de passage.
    pub fn move_to(&mut self, x: f64, y: f64) {
        self.translate(x - self.x(), y - self.y());
    }

    pub fn x(&self) -> f64 {
        champ_commun!(self, x => *x)
    }

    pub fn y(&self) -> f64 {
        champ_commun!(self, y => *y)
    }

    pub fn membrane_id(&self) -> Option<&str> {
        champ_commun!(self, membrane_id => membrane_id.as_deref())
    }

    /// Une autre identité — ce qu'une copie prend (la fenêtre des liens, LIEN-3).
    pub fn set_id(&mut self, nouvelle: Id) {
        champ_commun!(self, id => *id = nouvelle)
    }

    pub fn set_membrane_id(&mut self, mid: Option<Id>) {
        champ_commun!(self, membrane_id => *membrane_id = mid)
    }

    /// Les pondérations de domaine portées par cette annotation.
    ///
    /// Contrepartie en lecture de [`Annotation::domains_mut`]. Les deux ne devraient pas
    /// exister : `domains` est recopié dans les quatre variantes de l'énumération, ce que le
    /// standard § 2.1 interdit (« un champ présent dans plusieurs variantes remonte dans le
    /// tronc commun »). Tant que le modèle n'est pas composé, ces deux accesseurs sont le seul
    /// moyen de ne pas répéter un `match` à quatre bras à chaque lecture.
    pub fn domains(&self) -> &[DomainAssignment] {
        champ_commun!(self, domains => domains)
    }

    pub fn domains_mut(&mut self) -> &mut Vec<DomainAssignment> {
        champ_commun!(self, domains => domains)
    }

    /// **La date de ce nœud** (DATE-1, fiche 113), s'il en porte une — même raison d'être que
    /// [`Annotation::domains`] : le champ est recopié dans les quatre variantes.
    pub fn temporal_anchor(&self) -> Option<&TemporalAnchor> {
        champ_commun!(self, temporal_anchor => temporal_anchor.as_ref())
    }

    pub fn temporal_anchor_mut(&mut self) -> &mut Option<TemporalAnchor> {
        champ_commun!(self, temporal_anchor => temporal_anchor)
    }

    /// Ce que d'autres versions de Glucose y ont écrit (RESERVE-1).
    pub fn reserve(&self) -> &Reserve {
        champ_commun!(self, reserve => reserve)
    }

    pub fn reserve_mut(&mut self) -> &mut Reserve {
        champ_commun!(self, reserve => reserve)
    }
}
