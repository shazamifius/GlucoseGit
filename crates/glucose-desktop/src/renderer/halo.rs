//! La lueur d'une carte : l'ombre portée de Glucose Tauri, reproduite.
//!
//! # Ce que Glucose Tauri dessine, et ce que celui-ci dessinait
//!
//! Glucose Tauri pose une ombre CSS sur la boîte de la carte (`HtmlAnnotationLayer.tsx`) :
//!
//! ```css
//! box-shadow: 0 0 60px 30px color-mix(in srgb, AURA 15%, transparent);
//! ```
//!
//! — la boîte **dilatée de 30**, puis **floutée de 60**, à 15 % d'opacité. Son conteneur
//! porte `translate(…) scale(…)`, donc ces longueurs sont des unités **monde** : la lueur
//! grandit avec la carte, comme le veut SCALE-1, et rien ici n'a besoin de l'exception
//! écran.
//!
//! Ici, c'était un **disque** de rayon `max(w, h) × 1,5 + 50`. Sur une carte de 240 × 60,
//! cela fait 410 : la lueur débordait de 380 unités au-dessus d'une carte qui n'en mesure
//! que 60 de haut, et plus une carte est large, plus la bulle déborde **verticalement**.
//! L'opacité, elle, était juste — 35 sur 255 contre les 38 de Tauri. Ce n'était donc pas
//! une question d'intensité : c'était une forme qui ne désignait plus sa carte.
//!
//! # HALO-1 — une ombre de boîte est SÉPARABLE, et c'est ce qui la rend gratuite
//!
//! Flouter un rectangle par une gaussienne, c'est multiplier deux profils d'une seule
//! dimension :
//!
//! ```text
//! α(x, y) = A · P(x ; gauche, droite) · P(y ; haut, bas)
//! P(t ; a, b) = Φ(t − a) − Φ(t − b)
//! ```
//!
//! C'est **exact**, et non une approximation : une gaussienne à deux dimensions est le
//! produit de deux gaussiennes à une dimension, et l'intégrale sur un rectangle se
//! factorise donc terme à terme. Il suffit d'une table de `Φ` — elle ne dépend que de
//! l'écart-type en pixels, donc du zoom, et une frame n'en construit qu'une —, d'un
//! tableau par carte, et d'une multiplication par pixel.
//!
//! La seule chose que le produit ne capture pas est le `border-radius: 32px` de la boîte
//! de Tauri : il sépare un rectangle **droit**, donc la lueur est très légèrement plus
//! carrée dans les coins. L'écart s'y borne à la différence d'aire entre le carré du coin
//! et son quart de disque, étalée par le flou — une douzaine de niveaux sur une lueur qui
//! plafonne à 76 (PARENTE-2). L'export SVG peint la même (fiche 106) : il montre ce que le
//! canevas montre.
//!
//! La comparaison de coût, à géométrie égale (une carte de 240 × 60 à ×1) :
//!
//! | | disque | ombre séparable |
//! |---|---|---|
//! | pixels touchés | π · 410² ≈ **528 000** | 432 × 252 ≈ **109 000** |
//! | par pixel | recherche d'anneau, composition | une multiplication, composition |
//!
//! # HALO-2 — la portée se déduit du huit bits, elle ne se règle pas
//!
//! Une gaussienne n'a pas de bord : il faut bien décider où l'on cesse de la dessiner. Ce
//! n'est pas un réglage. La lueur s'écrit sur huit bits, donc une contribution inférieure
//! à un demi-niveau ne change aucun pixel, et la table de `Φ` se tronque exactement là où
//! sa masse restante passe sous ce seuil — pas avant, jamais après. La portée qui en sort
//! dépend de l'opacité et de l'écart-type, et c'est [`EdgeProfile::reach`] qui la dit.
//!
//! # HALO-3 — pourquoi il n'y a *aucun* cache ici
//!
//! Un cache de lueurs pré-rastérisées achèterait de la mémoire — et une borne à tenir, et
//! une invalidation — pour supprimer une multiplication par pixel. La couleur d'une lueur et sa
//! force viennent de l'avis de l'IA sur son texte, décidé hors des images (PARENTE-2,
//! [`super::sens`]) : elles se lisent, elles ne se calculent pas ici.

use super::essais::lampe::Lampe;
use super::scale::WorldScale;
use crate::params::ViewPass;

use super::{PaintKit, TextEditSession};
use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};
use tiny_skia::PixmapMut;

/// Dilatation de la boîte avant le flou, en unités monde — le `30px` de Tauri.
pub const HALO_SPREAD: f32 = 30.0;

/// Rayon de flou, en unités monde — le `60px` de Tauri.
///
/// CSS définit ce rayon comme **le double** de l'écart-type de la gaussienne : σ vaut
/// donc 30 unités monde.
pub const HALO_BLUR: f32 = 60.0;

/// **La lueur d'un bloc**, sur 255 — les 15 % de Tauri (`color-mix(in srgb, AURA 15%,
/// transparent)`) : le contour qui dit « ici, un bloc de texte ». Le papier d'un texte est presque
/// le noir du canevas ; sans elle, un bloc n'a plus de bord (« le texte sur fond noir, le contour
/// en lueur »). Elle est là pour chaque texte, sûr ou non.
pub const LUEUR_DU_BLOC: u8 = 38;

/// **L'opacité de la lueur au repos quand l'IA est sûre** : 76 — son choix du 11/11/2026, devant
/// l'image (PARENTE-2, fiche 106). Les 38 de Tauri ne se voyaient plus sur une membrane colorée.
pub const HALO_ALPHA: u8 = 76;

/// **L'éclat d'une lueur, entre deux intensités — celles de Tauri** : au repos, et quand la
/// carte est **désignée** — la cible qu'une flèche en train de naître vise, les bouts d'une
/// flèche survolée (`isHighlightBox` : `0 0 80px 40px`, à 40 %).
///
/// C'est l'indice qui dit, pendant qu'on tire une flèche, à quoi elle va se lier. Et c'est une
/// **vivacité** continue, de 0 au repos à 1 désignée, parce que la lueur de Tauri passe de l'une
/// à l'autre en 0,2 s (LUEUR-2) : le module `animation::designation` la fait glisser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eclat {
    vivacite: f32,
    /// Son texte est sans papier (« Texte nu »), ou son halo est éteint (CONTOUR-1) : au repos, il n'a aucune lueur.
    nu: bool,
    /// Le rayon des coins qui la découpent, en unités monde : ceux du contour de son texte.
    rayon: f32,
}

/// La dilatation, l'écart-type et l'opacité d'une lueur désignée : `0 0 80px 40px` à 40 %.
const DESIGNEE: (f32, f32, f32) = (40.0, 80.0 / 2.0, 102.0);

impl Eclat {
    /// Au repos.
    pub const REPOS: Self = Self {
        vivacite: 0.0,
        nu: false,
        rayon: super::card::CORNER_RADIUS,
    };
    /// Désignée, pleinement.
    pub const DESIGNEE: Self = Self {
        vivacite: 1.0,
        nu: false,
        rayon: super::card::CORNER_RADIUS,
    };

    /// L'éclat d'une carte : sa vivacité parmi `designees`, le repos sinon.
    pub fn de(ann: &Annotation, designees: &[(String, f32)]) -> Self {
        let vivacite = crate::animation::designation::de(designees, ann.id());
        let vivacite = vivacite.map_or(0.0, |v| v.clamp(0.0, 1.0));
        let tour = ann.tour();
        Self {
            vivacite,
            nu: !tour.halo,
            rayon: super::card::contour::rayon(tour.contour),
        }
    }

    /// **Le texte porte le mot allumé** : il luit comme un texte désigné, sûr ou non, nu ou non (ALLUME-1).
    pub(crate) fn allume(self, allume: bool) -> Self {
        Self {
            vivacite: if allume { 1.0 } else { self.vivacite },
            ..self
        }
    }

    /// **L'éclat d'un texte sur ce papier** : sans papier, rien ne luit derrière les mots (fiche 682). Une lumière autour de lettres
    /// claires sur du sombre gêne les yeux astigmates, et rien ne dit qu'elle aide à lire. **Désigné, il luit** : une flèche dit
    /// encore à quoi elle va se lier, et la découpe de la carte garde cette lueur-là autour des mots.
    pub(crate) fn sur(self, papier: Option<glucose_core::couleur::Rgb>) -> Self {
        Self {
            nu: self.nu || papier.is_none(),
            ..self
        }
    }

    fn entre(self, repos: f32, designee: f32) -> f32 {
        repos + (designee - repos) * self.vivacite
    }

    /// **Combien elle éclaire de plus qu'au repos** (fiche 675) : la désignée tranche de loin comme de près.
    pub(crate) fn force(self) -> f32 {
        self.entre(1.0, DESIGNEE.2 / f32::from(LUEUR_DU_BLOC))
    }

    /// La dilatation de la boîte avant le flou, en unités monde.
    fn etalement(self) -> f32 {
        self.entre(HALO_SPREAD, DESIGNEE.0)
    }

    /// L'écart-type de la gaussienne, en unités monde (CSS : `blur = 2σ`).
    fn sigma(self) -> f32 {
        self.entre(HALO_BLUR / 2.0, DESIGNEE.1)
    }

    /// **L'opacité au plateau**, sur 255 : au repos, la lueur du bloc, et ce que la sûreté de l'IA
    /// y ajoute jusqu'à la lueur sûre — l'opacité dit la sûreté (demande du 11/11/2026 :
    /// *« parfaitement d'accord »* ; *« un texte presque seul, un halo pâle »*, la page qu'il a
    /// approuvée) ; désignée, pleine quelle que soit la sûreté, puisqu'elle dit alors à quoi une
    /// flèche va se lier.
    pub fn alpha(self, surete: f32) -> u8 {
        let (bloc, sure) = (f32::from(LUEUR_DU_BLOC), f32::from(HALO_ALPHA));
        let repos = bloc + (sure - bloc) * surete.clamp(0.0, 1.0);
        let repos = if self.nu { 0.0 } else { repos };
        self.entre(repos, DESIGNEE.2).round() as u8
    }
}

/// **L'alpha d'une lueur montrée** : celui que son éclat et sa sûreté lui donnent, estompé avec son
/// nœud quand la frise chronologique l'écarte (ESTOMPE-1) — une seule loi, que les deux voies
/// appellent ([`draw_halos`], `voies::lueurs_a_poser`).
pub(crate) fn alpha_montre(eclat: Eclat, surete: f32, presence: f32) -> u8 {
    (f32::from(eclat.alpha(surete)) * presence).round() as u8
}

/// **La couleur et la sûreté d'une lueur montrée** : celles de son texte, ou l'encre du thème pour un
/// texte que le mot allume (ALLUME-1) — une seule couleur à la fois, qui n'est celle d'aucune famille.
/// Le mot vit dans le document qu'on regarde : un export, qui en lit une copie, garde ses couleurs.
pub(crate) fn lueur_montree(
    store: &Store,
    kit: PaintKit<'_>,
    ann: &Annotation,
) -> ((u8, u8, u8), f32) {
    if store.est_allume(ann.id()) {
        let encre = kit.theme.text_primary.to_color_u8();
        return ((encre.red(), encre.green(), encre.blue()), 1.0);
    }
    kit.sens.lueur(ann)
}

/// Le profil d'un bord flouté : la gaussienne cumulée, échantillonnée au pixel.
///
/// `Φ(t)` est la fraction de la lueur qui tombe à gauche de la distance `t`. Elle ne
/// dépend que de l'écart-type **en pixels écran**, donc du zoom : une seule table sert à
/// toutes les cartes d'une frame (HALO-1).
struct EdgeProfile {
    /// Masse cumulée aux frontières de pixel, de `0` à `1`. Sa longueur vaut `2r + 2`.
    cdf: Vec<f32>,
    /// Le rayon `r` du noyau, en pixels : `cdf[0]` est la masse à gauche de `−r − ½`.
    radius: f32,
}

impl EdgeProfile {
    /// Le profil d'une gaussienne d'écart-type `sigma`, en pixels écran.
    ///
    /// Un écart-type nul — ou sous le demi-pixel — donne un noyau d'un seul échantillon,
    /// c'est-à-dire exactement la marche d'un bord net. Ce cas ne demande donc aucune
    /// garde : il tombe de la construction.
    fn new(sigma: f32) -> Self {
        // Majorant d'allocation : au-delà de quatre écarts-types, la masse restante vaut
        // 3 · 10⁻⁵ — sous le demi-niveau de huit bits pour toute opacité admissible.
        // Ce n'est pas la portée : celle-ci est mesurée plus bas, sur la table obtenue.
        let radius = if sigma.is_finite() && sigma > 0.0 {
            (4.0 * sigma).ceil().min(4096.0)
        } else {
            0.0
        };
        let span = 2.0f32.mul_add(radius, 1.0) as usize;
        let two_sigma_squared = 2.0 * sigma * sigma;

        let mut cdf = Vec::with_capacity(span + 1);
        cdf.push(0.0);
        let mut total = 0.0f32;
        for k in 0..span {
            let d = k as f32 - radius;
            total += if two_sigma_squared > 0.0 {
                (-d * d / two_sigma_squared).exp()
            } else {
                f32::from(d == 0.0)
            };
            cdf.push(total);
        }
        for value in &mut cdf {
            *value /= total;
        }
        Self { cdf, radius }
    }

    /// La distance, en pixels, au-delà de laquelle la lueur ne peut plus changer un pixel.
    ///
    /// Elle ne se règle pas, elle se mesure (HALO-2). À la distance `d` au-delà d'un bord,
    /// la lueur vaut au plus `alpha · Q(d)`, où `Q` est la masse que la table laisse
    /// derrière elle ; elle s'arrondit donc à zéro dès que `Q(d)` passe sous `½ / alpha`.
    ///
    /// **La portée est le point où `Q` franchit ce seuil, pas la dernière frontière avant
    /// lui.** Entre deux frontières de pixel, [`Self::cumulative`] interpole : la queue y passe
    /// encore au-dessus du seuil sur une fraction de pixel. S'arrêter à la frontière coupait
    /// une rangée de lueur au niveau un, à la même place sur les deux voies — ce qui la rendait
    /// invisible à leur épreuve d'accord ; c'est la loi calculée pixel par pixel qui l'a vue
    /// (LUEUR-1).
    fn reach(&self, alpha: u8) -> f32 {
        let negligible = 0.5 / f32::from(alpha).max(1.0);
        let Some(i) = self.cdf.iter().rposition(|&mass| 1.0 - mass >= negligible) else {
            return 0.0;
        };
        let (q_i, q_suivant) = (
            1.0 - self.cdf[i],
            self.cdf.get(i + 1).map_or(0.0, |mass| 1.0 - mass),
        );
        let fraction = if q_i > q_suivant {
            (q_i - negligible) / (q_i - q_suivant)
        } else {
            0.0
        };
        // `i` est une frontière de pixel ; sa distance au centre est `i − (r + ½)`.
        (i as f32 - self.radius - 0.5 + fraction).max(0.0)
    }

    /// `Φ(t)` : la fraction de la lueur qui tombe à gauche de la distance `t`, en pixels.
    fn cumulative(&self, t: f32) -> f32 {
        let u = t + self.radius + 0.5;
        if u <= 0.0 {
            return 0.0;
        }
        let last = self.cdf.len() - 1;
        if u >= last as f32 {
            return 1.0;
        }
        let index = u as usize;
        let fraction = u - index as f32;
        self.cdf[index] + (self.cdf[index + 1] - self.cdf[index]) * fraction
    }

    /// La part de la lueur qu'une bande `[a, b]` dépose à la position `t`.
    ///
    /// C'est `∫ₐᵇ g(t − s) ds` : le changement de variable `u = t − s` le rend égal à
    /// `Φ(t − a) − Φ(t − b)`, soit une soustraction de deux lectures de table.
    fn band(&self, t: f32, a: f32, b: f32) -> f32 {
        self.cumulative(t - a) - self.cumulative(t - b)
    }
}

/// La boîte **dilatée** d'une carte, en pixels écran : celle que le flou étale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HaloBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// L'écart-type de la gaussienne, en pixels écran.
    pub sigma: f32,
    /// La carte que la lueur entoure, en pixels écran — ou rien pour une lueur libre.
    ///
    /// LUEUR-1 : l'ombre de Tauri est une `box-shadow`, et CSS la **découpe** à l'intérieur de
    /// la boîte qui la porte. La carte ne pose donc jamais sa lueur sous son propre texte :
    /// c'est ce qui fait « le texte sur fond noir, le contour en lueur ».
    pub carte: Option<glucose_core::membrane_forme::Arrondi>,
}

/// Première rangée (ou colonne) dont le centre de pixel atteint `position`, bornée à l'écran.
fn first_pixel_at_or_after(position: f32, limit: i32) -> i32 {
    if !position.is_finite() {
        return if position.is_sign_negative() {
            0
        } else {
            limit
        };
    }
    let index = (position - 0.5).ceil();
    if index <= 0.0 {
        0
    } else if index >= limit as f32 {
        limit
    } else {
        index as i32
    }
}

/// Pose UNE lueur, sans rien preparer d'avance.
///
/// Les lueurs des cartes se preparent toutes d'un coup ([`LueurPrete`]), pour que le
/// preambule ne se refasse pas par bande. Celle-ci sert une lueur isolee : les epreuves
/// d'aspect, et le passage qu'une fleche survolee fait briller (FLECHE-4).
pub(crate) fn draw_halo(dst: &mut PixmapMut, halo: HaloBox, rgb: (u8, u8, u8), alpha: u8) {
    let (largeur, hauteur) = (dst.width() as i32, dst.height() as i32);
    if let Some(prete) =
        LueurPrete::nouvelle(halo, rgb, alpha, (0, 0, largeur, hauteur), &mut Vec::new())
    {
        prete.peindre(dst, 0);
    }
}

/// **PIPETTE-1 — jusqu'où la lueur d'une carte se voit**, en unités monde autour de la boîte
/// qu'elle montre : l'étalement au repos, puis la portée du flou au-delà de laquelle elle ne change
/// plus un pixel (HALO-2) pour l'opacité que sa sûreté lui donne. Rien de choisi : la loi même du
/// dessin ([`halo_geometry`]). La pipette vise un texte par sa lueur — c'est là que sa couleur se
/// voit, son papier restant gris (demande du 23/11).
pub(crate) fn portee_de_la_lueur(surete: f32, scale: WorldScale) -> f64 {
    let eclat = Eclat::REPOS;
    let flou = EdgeProfile::new(scale.world(eclat.sigma())).reach(eclat.alpha(surete));
    let par_unite = scale.world(1.0).max(f32::EPSILON);
    f64::from(eclat.etalement() + flou / par_unite)
}

/// La boîte dilatée de la lueur d'une carte, ou `None` si elle ne touche pas le cadre.
///
/// `rect` est la boîte que la carte **montre** ([`super::card::boite_montree`]), et non celle
/// que le document retient : pendant une saisie, la carte a déjà grandi (fiche 100).
pub(crate) fn halo_geometry(
    rect: Rect,
    (vp, scale): (&Viewport, WorldScale),
    (screen_w, screen_h, header_h): (f32, f32, f32),
    eclat: Eclat,
) -> Option<HaloBox> {
    let (sx, sy) = vp.vers_l_ecran((rect.left, rect.top));
    let (sx, sy) = (sx as f32, sy as f32);
    let (w, h) = (
        scale.world(rect.width as f32),
        scale.world(rect.height as f32),
    );
    // Toutes ces longueurs sont des unités monde mises à l'échelle : la lueur grandit
    // avec sa carte (SCALE-1), et rien ici ne demande l'exception écran.
    let spread = scale.world(eclat.etalement());
    let halo = HaloBox {
        left: sx - spread,
        top: sy - spread,
        right: sx + w + spread,
        bottom: sy + h + spread,
        sigma: scale.world(eclat.sigma()),
        carte: Some(super::card::forme_de_la_carte(
            (sx, sy),
            (w, h),
            scale.world(eclat.rayon),
        )),
    };

    // Frustum culling : la lueur déborde de la portée du flou, et pas d'un pixel de plus.
    //
    // La condition dit ce qu'il faut pour dessiner, et non les quatre façons de sortir.
    // Ce n'est pas qu'une question de lisibilité : un viewport brisé rend des bornes
    // `NaN`, toute comparaison avec `NaN` est fausse, et une condition de **rejet** les
    // laissait donc toutes passer — `halo_geometry` annonçait alors une boîte qui n'existe
    // pas. Écrite en positif, elle les rejette sans avoir à les nommer. La portée est celle
    // d'une lueur sûre : une moins sûre s'éteint plus tôt, dans la même boîte (PARENTE-2).
    let reach = EdgeProfile::new(halo.sigma).reach(eclat.alpha(1.0));
    let visible = halo.right + reach >= 0.0
        && halo.left - reach <= screen_w
        && halo.bottom + reach >= header_h
        && halo.top - reach <= screen_h;
    visible.then_some(halo)
}

/// **La portée du flou** : la distance au-delà de laquelle une lueur d'opacité `alpha` ne peut
/// plus changer un pixel, en pixels d'écran (HALO-2).
///
/// Elle ne se règle pas, elle se mesure sur la table obtenue — voir [`EdgeProfile::reach`].
/// La voie graphique en a besoin pour dimensionner le quad d'une lueur : au-delà, elle
/// dessinerait des pixels dont elle a déjà prouvé qu'ils ne bougeront pas.
pub(crate) fn portee_du_flou(sigma: f32, alpha: u8) -> f32 {
    EdgeProfile::new(sigma).reach(alpha)
}

/// **Jusqu'où une lueur au repos déborde de sa carte**, en pixels, à cette échelle : sa
/// dilatation, puis la portée de son flou. Au-delà, elle ne change plus un pixel — la marge
/// d'un export (EXPORT-PNG-1).
pub(crate) fn debord_au_repos(echelle: f32) -> f32 {
    Eclat::REPOS.debord(echelle)
}

/// **Jusqu'où une lueur, quelle qu'elle soit, déborde de sa carte**, en pixels, à cette échelle :
/// la plus large des deux, au repos ou désignée. C'est la marge d'une région repeinte (🐞 50,
/// fiche 280) : elle valait deux dilatations, et la queue du flou passait au-delà.
pub(crate) fn debord_maximal(echelle: f32) -> f32 {
    Eclat::REPOS
        .debord(echelle)
        .max(Eclat::DESIGNEE.debord(echelle))
}

impl Eclat {
    /// Sa dilatation, puis la portée de son flou à pleine sûreté, en pixels à cette échelle.
    fn debord(self, echelle: f32) -> f32 {
        self.etalement() * echelle + portee_du_flou(self.sigma() * echelle, self.alpha(1.0))
    }
}

/// Passe de rendu des lueurs d'ambiance (L1 : ne parcourt que les cartes visibles). Chaque
/// lueur épouse sa carte telle qu'elle se montre — celle qu'on édite comprise (fiche 100).
pub(crate) fn draw_halos(
    pixmap: &mut PixmapMut,
    (store, kit): (&Store, PaintKit<'_>),
    (pass, designees, edition): (ViewPass<'_>, &[(String, f32)], Option<&TextEditSession>),
    (zone, lampe): (Option<(f32, f32, f32, f32)>, Option<Lampe>),
) {
    let header_h = pass.header_h;
    let vp = &pass.vp;
    let Some(board) = pass.board else {
        return;
    };

    let screen_w = pixmap.width() as f32;
    let screen_h = pixmap.height() as f32;

    // On va droit aux nœuds visibles (CULL-1). La version précédente parcourait le tableau
    // entier en demandant de chacun s'il était visible : sur un million de nœuds dont cinq
    // cents à l'écran, c'était un million de hachages de chaîne pour cette seule passe.
    //
    // **Deux temps** : chaque lueur lit sa couleur et sa sûreté, déjà décidées par l'IA
    // (PARENTE-2) ; puis seize fils peuvent les peindre ensemble.
    let mut a_peindre: Vec<(HaloBox, (u8, u8, u8), u8)> = Vec::new();
    for ann in pass.visibles_de(board).annotations() {
        let papier = super::card::papier_du(kit).de(ann, edition);
        let eclat = (Eclat::de(ann, designees).sur(papier)).allume(store.est_allume(ann.id()));
        let ecran = (screen_w, screen_h, header_h);
        let mesure = (kit.typography, kit.math, kit.mises_en_page);
        let Some(boite) = super::card::boite_montree(mesure, ann, edition, kit.defilement.murs())
        else {
            continue;
        };
        // Sa famille, ou la couleur qu'on lui a choisie (COULEUR-4) ; sa sûreté, l'opacité.
        let (rgb, surete) = lueur_montree(store, kit, ann);
        let alpha = alpha_montre(eclat, surete, store.presence(ann.regard()));
        if alpha == 0 {
            continue;
        }
        let Some(halo) = halo_geometry(boite, (vp, pass.echelle()), ecran, eclat) else {
            continue;
        };
        // Une fenêtre allumée derrière lui, ou tout près (fiche 723).
        let laisse = |l: Lampe| {
            let c = halo.carte?;
            Some(l.laisse([c.gauche, c.haut, c.droite, c.bas]))
        };
        let reste = lampe.and_then(laisse).unwrap_or(1.0);
        a_peindre.push((halo, rgb, (f32::from(alpha) * reste).round() as u8));
    }
    peindre_en_bandes(pixmap, &a_peindre, zone);
}

mod bandes;
mod pixels;
pub(super) mod svg;

#[cfg(test)]
use pixels::{arrondi_positif, blend_pixel, div255, LevelSource};

#[cfg(test)]
use bandes::{peindre_en, preparer};
use bandes::{peindre_en_bandes, LueurPrete};

#[cfg(test)]
mod glisser_102_tests;
#[cfg(test)]
mod naissance_341_tests;
#[cfg(test)]
pub(in crate::renderer) mod tests;
#[cfg(test)]
mod texte_nu_tests;
#[cfg(test)]
mod variantes_tests;
