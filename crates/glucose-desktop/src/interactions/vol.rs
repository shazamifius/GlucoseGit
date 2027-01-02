//! Le vol de caméra : aller quelque part sans y être téléporté.
//!
//! # Ce que la téléportation coûte, et pourquoi ce module existe
//!
//! Poser la vue ailleurs d'une image à l'autre fait perdre le fil : rien ne dit d'où l'on
//! vient, et l'œil doit reconstruire la carte entière. Un déplacement continu, lui, se suit —
//! c'est la même information, rendue lisible par le mouvement.
//!
//! L'utilisateur l'a dit de la minimap : « il faut cliquer et ça nous téléporte instantanément
//! là où on a cliqué, or sur Glucose tu peux maintenir directement la minimap et tu voyages
//! comme ça, en plus d'avoir un smooth ».
//!
//! # Deux vols : on suit, ou l'on part
//!
//! **Suivre** — la minimap qu'on maintient, dont la destination change à chaque mouvement du
//! curseur : on comble à chaque image une fraction de l'écart ([`Vol::viser`]).
//!
//! **Partir** — `F`, un signet : une destination fixe, parfois lointaine. Suivre y faisait des
//! « parcours chelous » : le zoom arrivait vite, le centre traînait, et la carte défilait à
//! toute allure une fois zoomé. Un départ suit désormais le chemin de van Wijk et Nuij
//! ([`glucose_core::chemin`]), où zoom et translation avancent ensemble et où l'on prend de la
//! hauteur quand c'est loin ; il le parcourt à une allure constante pour l'œil, avec un départ
//! et une arrivée en douceur ([`Vol::voler_vers`]).
//!
//! # Suivre : deux mouvements indépendants, parce que ce sont deux grandeurs différentes
//!
//! Le suivi n'interpole **pas** les trois nombres du cadrage. Il interpole :
//!
//! * le **point du monde au centre de l'écran** — un déplacement, en unités du monde ;
//! * l'**altitude**, c'est-à-dire l'échelle **en octaves** — une grandeur multiplicative.
//!
//! Interpoler l'échelle elle-même donnerait un vol qui se précipite puis rampe : passer de ×1
//! à ×20 en ligne droite passe la moitié du trajet au-dessus de ×10. En octaves, chaque
//! fraction du trajet double ou dédouble d'autant — le mouvement est uniforme **à l'œil**,
//! qui perçoit les rapports et non les différences.
//!
//! C'est la même unité que la molette et le pincement ([`super::pan_zoom`]), pour la même
//! raison. Le zoom est multiplicatif partout dans Glucose, donc il s'additionne partout.
//!
//! # Il n'y a pas de point d'origine, et c'est le fond de l'affaire
//!
//! La touche `F` remettait le cadrage à sa valeur par défaut — l'origine, à l'échelle un.
//! Dans un canva infini cette origine **n'existe pas** : ce n'est le centre de rien, et rien
//! ne garantit qu'il reste quoi que ce soit à y voir. Ce module ne connaît que des
//! destinations calculées à partir du contenu.

use glucose_core::chemin::Chemin;
use glucose_core::geometry::Rect;
use glucose_core::membrane_focus::{fit_viewport, focus_consts, ScreenSize};
use glucose_core::types::Viewport;

/// Constante de temps du vol, en secondes.
///
/// Ce qu'elle vaut se lit ainsi : après `TAU`, il reste 37 % du chemin ; après trois `TAU`,
/// 5 %. Un vol se **voit** donc durer à peu près une demi-seconde, sans jamais s'arrêter net.
///
/// Elle est plus courte que l'amortissement d'un glissement ([`super::elan`]) parce qu'elle
/// répond à une demande **ponctuelle** et non à un geste continu : on a dit où aller, et on
/// veut y être. Traîner davantage donnerait l'impression que le logiciel hésite.
const TAU: f64 = 0.18;

/// **L'allure d'un départ**, en longueur de chemin par seconde ([`Chemin::longueur`]).
///
/// Trois : glisser d'une largeur d'écran — qui vaut `√2` — prend un peu moins d'une
/// demi-seconde, zoomer d'un facteur deux un sixième de seconde, et revenir d'un zoom de mille
/// à tout le contenu une seconde et demie. Au plus vite, à mi-vol, l'œil voit passer quatre
/// largeurs d'écran par seconde — jamais la carte entière d'un coup.
///
/// **Ce nombre se juge à l'écran**, comme [`TAU`] : aucune loi ne le donne. Plus bas, un
/// départ lointain traîne ; plus haut, on revient aux images qui défilent.
const VITESSE: f64 = 3.0;

/// **Le profil de secousse minimale** : la part du chemin parcourue à la fraction `x` du
/// temps (Flash et Hogan, 1985).
///
/// C'est le mouvement que fait un bras humain qui va d'un point à un autre, et le plus doux
/// qui soit : vitesse et accélération nulles au départ comme à l'arrivée, et nulle secousse
/// entre les deux. Une allure constante démarrerait et s'arrêterait d'un coup.
fn secousse_minimale(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (10.0 - 15.0 * x + 6.0 * x * x)
}

/// Un vol en cours, ou rien.
///
/// Pour **suivre**, l'état tient en une destination : à chaque image on regarde où l'on est et
/// où l'on va, et on comble une fraction de l'écart. Redéfinir la destination en plein vol est
/// donc gratuit et sans discontinuité — c'est exactement ce que demande une minimap qu'on
/// maintient. Pour **partir**, il s'y ajoute le chemin, tracé au premier pas depuis la vue
/// d'alors, et le temps déjà passé dessus.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vol {
    /// **Le tableau où l'on vole** (🐞 673) : sa destination n'a de sens que là.
    tableau: Option<String>,
    cible: Option<Viewport>,
    depart: Option<Depart>,
    /// Une boîte du monde sur laquelle poser la vue dès que l'écran sera connu — une carte
    /// rouverte en édition au lancement, avant que la fenêtre existe.
    a_poser: Option<Rect>,
    /// **Un départ vient d'être décidé** depuis une vue au repos : l'image suivante, qui la
    /// connaît, la retient pour `Alt+Z` (RETOUR-1). Un vol redirigé en route n'en ajoute pas.
    parti: bool,
}

/// Un départ vers une destination fixe : son chemin, une fois tracé, et le temps écoulé.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Depart {
    chemin: Option<Chemin>,
    ecoule: f64,
}

impl crate::app::GlucoseApp {
    /// **Part vers cette vue du tableau actif.** La porte de tous les vols : un vol appartient à son tableau.
    pub(crate) fn voler(&mut self, cible: Viewport) {
        self.arriver_ailleurs();
        self.vol.voler_vers(cible);
        self.vol.tableau = Some(self.store.project.active_board_id.clone());
    }

    /// Y arrive, sans voler : le système demande moins de mouvement.
    pub(crate) fn voler_d_un_coup(&mut self, cible: Viewport) {
        self.voler(cible);
        self.vol.arriver(cible);
    }

    /// **On a changé de tableau en plein vol** : il arrive chez lui, d'un coup, et celui qu'on regarde ne bouge pas. Il l'emportait, et
    /// le montrait vide (🐞 673). Rend si c'était le cas.
    pub(crate) fn arriver_ailleurs(&mut self) -> bool {
        let ici = &self.store.project.active_board_id;
        let Some(la) = self.vol.tableau.take_if(|t| t != ici) else {
            return false;
        };
        if let Some(cible) = self.vol.cible {
            self.store.set_viewport(&la, cible);
        }
        self.vol.poser();
        self.vol.parti = false;
        true
    }
}

impl Vol {
    /// Pose la vue sur cette boîte à la prochaine image : sans vol, puisque le document vient
    /// de changer et que la vue d'avant ne mène nulle part.
    pub fn poser_sur(&mut self, boite: Rect) {
        self.poser();
        self.a_poser = Some(boite);
    }

    /// La boîte en attente, s'il y en a une.
    pub fn prendre_la_boite_a_poser(&mut self) -> Option<Rect> {
        self.a_poser.take()
    }

    /// **Suit** cette destination — la minimap. Remplace une destination précédente sans
    /// secousse.
    pub fn viser(&mut self, cible: Viewport) {
        self.parti |= !self.en_cours();
        self.cible = Some(cible);
        self.depart = None;
    }

    /// **Part** vers cette destination — `F`, un signet : par le chemin de van Wijk et Nuij,
    /// tracé depuis la vue où l'on sera à la prochaine image.
    ///
    /// Partir ailleurs en plein vol retrace le chemin depuis là où l'on est : la vue ne saute
    /// pas, elle repart.
    pub fn voler_vers(&mut self, cible: Viewport) {
        self.parti |= !self.en_cours();
        self.cible = Some(cible);
        self.depart = Some(Depart {
            chemin: None,
            ecoule: 0.0,
        });
    }

    /// **Arrive** à cette destination dès la prochaine image, sans voler : le système demande moins
    /// de mouvement. C'est un départ dont le temps est déjà passé — le lieu quitté se retient de même
    /// (`Alt+Z`).
    pub fn arriver(&mut self, cible: Viewport) {
        self.voler_vers(cible);
        if let Some(depart) = self.depart.as_mut() {
            depart.ecoule = f64::INFINITY;
        }
    }

    /// **Ce qu'on allait voir a bougé** : l'arrivée le suit, de `pas` pixels, et la vue repart d'où elle est.
    pub fn decaler(&mut self, pas: (f64, f64)) {
        if let Some(cible) = self.cible.as_mut() {
            (cible.x, cible.y) = (cible.x + pas.0, cible.y + pas.1);
        }
        if let Some(depart) = self.depart.as_mut() {
            depart.chemin = None;
            // Un départ sans vol arrive toujours dès la prochaine image.
            if depart.ecoule.is_finite() {
                depart.ecoule = 0.0;
            }
        }
    }

    /// Abandonne le vol en cours : la vue reste où elle est.
    ///
    /// Appelé dès que la main reprend la navigation — un vol est une intention passée, et
    /// elle ne doit jamais discuter avec le geste présent.
    pub fn poser(&mut self) {
        self.cible = None;
        self.depart = None;
    }

    /// **Un départ vient-il d'être décidé ?** Une seule fois par départ (RETOUR-1).
    pub fn prendre_le_depart(&mut self) -> bool {
        std::mem::take(&mut self.parti)
    }

    pub fn en_cours(&self) -> bool {
        self.cible.is_some()
    }

    /// La destination du vol en cours, s'il y en a un.
    pub fn cible(&self) -> Option<Viewport> {
        self.cible
    }

    /// Rapproche `vue` de la destination du temps qui s'est écoulé.
    ///
    /// Rend le nouveau cadrage, ou `None` s'il n'y a rien à faire. La fraction comblée est
    /// `1 − e^(−dt/τ)`, l'intégrale **exacte** de l'amortissement sur la durée de l'image :
    /// le trajet ne dépend donc pas de la cadence, et une image longue rattrape d'elle-même
    /// ce que trois images courtes auraient fait.
    pub fn avancer(&mut self, vue: Viewport, ecran: ScreenSize, dt: f64) -> Option<Viewport> {
        let cible = self.cible?;
        if let Some(depart) = self.depart.as_mut() {
            let chemin = *depart
                .chemin
                .get_or_insert_with(|| Chemin::entre(vue, cible, ecran));
            depart.ecoule += dt;
            let duree = chemin.longueur() / VITESSE;
            if depart.ecoule >= duree {
                self.poser();
                return Some(cible);
            }
            return Some(
                chemin.vue_a(chemin.longueur() * secousse_minimale(depart.ecoule / duree)),
            );
        }
        // Moins d'un demi-pixel d'écart où que ce soit : on **pose** exactement la cible,
        // plutôt que de s'en approcher indéfiniment sans jamais l'atteindre.
        if ecart_max_en_pixels(vue, cible, ecran) < 0.5 {
            self.cible = None;
            return Some(cible);
        }
        let part = 1.0 - (-dt / TAU).exp();
        let (depart, altitude_depart) = decomposer(vue, ecran);
        let (arrivee, altitude_arrivee) = decomposer(cible, ecran);
        let centre = (
            depart.0 + (arrivee.0 - depart.0) * part,
            depart.1 + (arrivee.1 - depart.1) * part,
        );
        let altitude = altitude_depart + (altitude_arrivee - altitude_depart) * part;
        Some(composer(centre, altitude, ecran))
    }
}

/// Le point du monde au centre de l'écran, et l'altitude en octaves.
fn decomposer(vue: Viewport, ecran: ScreenSize) -> ((f64, f64), f64) {
    let centre = vue.vers_le_monde((ecran.width / 2.0, ecran.height / 2.0));
    (centre, vue.scale.log2())
}

/// L'opération inverse de [`decomposer`].
fn composer(centre: (f64, f64), altitude: f64, ecran: ScreenSize) -> Viewport {
    let scale = altitude.exp2();
    Viewport {
        scale,
        x: ecran.width / 2.0 - centre.0 * scale,
        y: ecran.height / 2.0 - centre.1 * scale,
    }
}

/// De combien de pixels un point de l'écran bouge, au pire, en passant de `a` à `b`.
///
/// # Pourquoi les quatre coins suffisent, et pourquoi c'est exact
///
/// Le déplacement d'un point du monde `p` vaut `p·(s_b − s_a) + (t_b − t_a)` : il est
/// **affine** en `p`. Une fonction affine sur un rectangle atteint ses extrêmes à un sommet —
/// examiner les quatre coins donne donc le maximum exact, sans échantillonner ni majorer.
///
/// C'est ce qui permet un critère d'arrêt en pixels, la seule unité dans laquelle « c'est
/// arrivé » veut dire quelque chose : un dixième d'octave ne se voit pas de la même façon
/// selon qu'on regarde une vignette ou un mur d'images.
pub fn ecart_max_en_pixels(a: Viewport, b: Viewport, ecran: ScreenSize) -> f64 {
    let coins = [
        (0.0, 0.0),
        (ecran.width, 0.0),
        (0.0, ecran.height),
        (ecran.width, ecran.height),
    ];
    coins
        .into_iter()
        .map(|(sx, sy)| {
            // Le coin, exprimé dans le monde tel que `a` le voit — puis regardé par `b`.
            let vu_par_b = b.vers_l_ecran(a.vers_le_monde((sx, sy)));
            (vu_par_b.0 - sx).hypot(vu_par_b.1 - sy)
        })
        .fold(0.0, f64::max)
}

/// **La vue qui montre une boîte à la taille naturelle de ce qu'elle porte** — l'échelle 1,
/// l'identité —, centrée ; réduite seulement si la boîte ne tient pas. C'est la vue d'une
/// carte qu'on reprend en édition : lisible comme quand on l'écrivait.
pub fn vue_sur(boite: Rect, ecran: ScreenSize, bandeau: f64) -> Viewport {
    vue_a(boite, 1.0, ecran, bandeau)
}

/// **La vue qui montre une boîte à cette échelle**, centrée ; réduite seulement si la boîte ne tient
/// pas.
pub fn vue_a(boite: Rect, echelle: f64, ecran: ScreenSize, bandeau: f64) -> Viewport {
    let cadre = cadrage_du_contenu(boite, ecran, bandeau);
    if cadre.scale >= echelle {
        let utile = (ecran.height - bandeau).max(1.0);
        let centre = boite.center();
        Viewport {
            scale: echelle,
            x: ecran.width / 2.0 - centre.x * echelle,
            y: bandeau + utile / 2.0 - centre.y * echelle,
        }
    } else {
        cadre
    }
}

/// Le cadrage qui montre **tout le contenu**, sous le bandeau, avec sa marge.
///
/// # Ce que cette fonction remplace
///
/// La touche `F` posait [`Viewport::default`] : l'origine, à l'échelle un. Dans un canva
/// infini, cette origine n'est le centre de rien — rien ne garantit qu'il y ait quoi que ce
/// soit à y voir, et s'y retrouver après coup demande autant de travail qu'avant. Cadrer sur
/// le contenu, en revanche, répond toujours à la question qu'on se pose en appuyant : « où
/// sont mes affaires ? ».
///
/// # Trois soins, et chacun répare une façon de rater le cadrage
///
/// * la hauteur utile **exclut le bandeau**, et le résultat est décalé d'autant : sinon le
///   contenu se centre sur la fenêtre, donc trop haut, et sa première ligne passe dessous ;
/// * la marge est [`focus_consts::FIT_PADDING`], celle du mode focus — le contenu ne colle
///   pas aux bords, et aucune constante nouvelle n'apparaît ici ;
/// * l'échelle est bornée par [`Viewport::SCALE_RANGE`], puis le centrage est **refait** à
///   partir d'elle. Un seul nœud dans un tableau vide demanderait sinon un grossissement que
///   le modèle refuse, et le cadrage se retrouverait à côté de sa propre cible.
pub fn cadrage_du_contenu(contenu: Rect, ecran: ScreenSize, bandeau: f64) -> Viewport {
    let utile = ScreenSize {
        width: ecran.width.max(1.0),
        height: (ecran.height - bandeau).max(1.0),
    };
    let (min, max) = Viewport::SCALE_RANGE;
    let scale = fit_viewport(contenu, utile, focus_consts::FIT_PADDING)
        .scale
        .clamp(min, max);
    let centre = (
        contenu.left + contenu.width / 2.0,
        contenu.top + contenu.height / 2.0,
    );
    Viewport {
        scale,
        x: utile.width / 2.0 - centre.0 * scale,
        y: bandeau + utile.height / 2.0 - centre.1 * scale,
    }
}

impl crate::app::GlucoseApp {
    /// Cadre la vue sur tout le contenu du tableau — `Alt+F`, et `F` quand rien n'est choisi.
    ///
    /// Un vol, pas un saut : d'où l'on revient fait partie de ce qu'on apprend en appuyant.
    pub fn cadrer_sur_le_contenu(&mut self, ecran: ScreenSize, bandeau: f64) {
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let Some(contenu) = self.store.content_bounds(&tableau.id.clone()) else {
            // Rien à cadrer, et surtout pas l'origine : dans un canva infini elle ne vaut pas
            // mieux que l'endroit où l'on est déjà.
            self.ui.show_toast("Rien a cadrer : ce tableau est vide");
            return;
        };
        self.vol
            .voler_vers(cadrage_du_contenu(contenu, ecran, bandeau));
        self.sonder();
    }

    /// **Cadre la vue sur la sélection** — la touche `F` (fiche 53 § 8) —, ou sur tout le
    /// contenu quand rien n'est choisi : sans sélection, il n'y a qu'une chose à regarder.
    ///
    /// C'est le « cadrer la sélection » de Maya et d'Unity. Le même vol que pour tout cadrer, la
    /// même marge : seule la boîte change.
    pub fn cadrer_sur_la_selection(&mut self, ecran: ScreenSize, bandeau: f64) {
        let tableau = self.store.project.active_board_id.clone();
        // Là où l'œil voit la sélection : un nœud d'une minimisée, dans sa boîte (🐞 91).
        let carte = self.renderer.reduites.carte();
        let Some(choisi) = self.store.selection_bounds_dessinee(&tableau, carte) else {
            self.cadrer_sur_le_contenu(ecran, bandeau);
            return;
        };
        self.vol
            .voler_vers(cadrage_du_contenu(choisi, ecran, bandeau));
        self.sonder();
    }

    /// **Vole jusqu'à ce nœud du tableau actif, à sa taille de lecture** ([`vue_sur`] de son
    /// emprise, flèches comprises) : un résultat de `Ctrl+F`, une place d'un domaine, l'étape d'un
    /// ancrage. Rend faux si le tableau actif ne le porte pas — la vue reste alors où elle est.
    pub fn voler_vers_le_noeud(&mut self, id: &str) -> bool {
        let Some(boite) = self.emprise_vue(id) else {
            return false;
        };
        let (ecran, bandeau) = self.ecran_du_vol();
        self.voler(vue_sur(boite, ecran, bandeau));
        self.sonder();
        true
    }

    /// **L'emprise d'un nœud du tableau actif, là où l'œil le voit** : dans le passé que la Time
    /// Machine montre, s'il le montre. `None` si le tableau ne le porte pas.
    pub(crate) fn emprise_vue(&self, id: &str) -> Option<Rect> {
        let boite = self
            .vu()
            .active_board()
            .and_then(|b| glucose_core::arrow::emprise(b, id))?;
        // Un nœud d'une minimisée se voit dans sa boîte, à l'échelle réduite (fiche 278) : c'est
        // là que l'œil le cherche — voler à sa place vraie, à 1 600, emmenait dans le vide.
        let boite = self.renderer.reduites.montree(id, boite);
        Some(boite)
    }

    /// **Va montrer ces nœuds, s'ils ne se voient pas en entier**, sans changer d'échelle tant qu'ils y tiennent. Leur boîte
    /// se lit dans le document : posés à l'instant, le dessin ne les connaît pas encore.
    pub(crate) fn montrer_s_il_le_faut(&mut self, ids: &[String]) {
        let board = self.store.active_board_id().to_string();
        let boites = ids
            .iter()
            .filter_map(|id| (self.store.boite_vue(&board, id)).or_else(|| self.emprise_vue(id)));
        let Some(boite) = boites.reduce(|a, b| a.union(b)) else {
            return;
        };
        let (ecran, bandeau) = self.ecran_du_vol();
        let vue = self.store.viewport();
        let (gauche, haut) = vue.vers_le_monde((0.0, bandeau));
        let (droite, bas) = vue.vers_le_monde((ecran.width, ecran.height));
        if Rect::new(gauche, haut, droite - gauche, bas - haut).contains_rect(boite) {
            return;
        }
        let vers = vue_a(boite, vue.scale, ecran, bandeau);
        self.voler(vers);
        self.sonder();
    }

    /// L'écran d'un vol, et ce que le bandeau en couvre.
    pub(crate) fn ecran_du_vol(&self) -> (ScreenSize, f64) {
        let (l, h) = self.taille_de_la_fenetre();
        let ecran = ScreenSize {
            width: f64::from(l),
            height: f64::from(h),
        };
        (ecran, f64::from(self.ui.header_height()))
    }

    /// Vise le point du monde que la minimap désigne, en gardant l'échelle courante.
    ///
    /// Appelé à l'appui **et à chaque mouvement tant que le bouton tient** : la destination
    /// suit le curseur, et le vol la poursuit. C'est le voyage continu que l'utilisateur
    /// décrit, au lieu d'une téléportation par clic.
    pub fn viser_par_la_minimap(&mut self, monde: (f64, f64), ecran: ScreenSize, bandeau: f64) {
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let scale = tableau.viewport.scale;
        let utile = (ecran.height - bandeau).max(1.0);
        let vers = Viewport {
            scale,
            x: ecran.width / 2.0 - monde.0 * scale,
            y: bandeau + utile / 2.0 - monde.1 * scale,
        };
        self.arriver_ailleurs();
        self.vol.viser(vers);
        self.vol.tableau = Some(self.store.project.active_board_id.clone());
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
