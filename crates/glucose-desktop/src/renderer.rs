//! Moteur de rendu 2D haute fidélité pour Glucose Desktop (PureRef-style).
//! Utilise tiny-skia pour le rendu vectoriel anti-aliasé et fontdue pour la typographie.
//!
//! Ce fichier n'est plus que l'**ordonnanceur** d'une frame : il tient les caches, fait la
//! requête spatiale (loi L1) et appelle les passes dans l'ordre. Chaque passe vit dans son
//! module, avec ses mesures et ses tests :
//!
//! | Module | Passe |
//! |---|---|
//! | [`scale`] | l'unique mise à l'échelle monde → écran (standard § 4.4) |
//! | [`sens`] | la couleur de chaque texte : ce que l'IA dit de sa parenté (PARENTE-2) |
//! | [`domain`] | la réglette de domaines et la table de teintes qui l'alimente |
//! | [`scene`] | grille, membranes, images, guides, boîte de sélection |
//! | [`halo`] | les halos d'ambiance |
//! | [`card`] | les cartes de texte |
//! | [`note`] | les pense-bêtes et les flèches |
//! | [`handles`] | les poignées de redimensionnement, là où le test de clic les cherche |
//! | [`wrap`] | le découpage d'un paragraphe en lignes (WRAP-1) |

pub mod apercu;
pub mod arrivage;
mod arrondi;
pub mod arrow;
pub mod arrow_label;
pub mod atelier;
pub mod cadrage;
pub mod card;
mod cible;
pub mod composants;
pub(crate) mod curseur;
pub mod curseurs;
mod date;
#[cfg(test)]
mod debord_tests;
mod decision;
pub mod domain;
pub(crate) mod estompe;
pub mod export;
mod fenetre_d_ancrage;
mod fils;
pub mod focus;
pub mod folder;
pub(crate) mod gif;
mod glissade;
#[cfg(test)]
mod glissade_tests;
pub mod grille;
pub mod halo;
pub mod handles;
mod hexa;
pub mod lecture;
pub mod magasin;
pub mod math;
pub mod note;
pub mod pass;
pub mod passages;
pub mod photo;
pub mod predicate;
pub mod reduites;
pub mod richtext;
#[cfg(test)]
mod rien_ne_se_tait_tests;
pub mod scale;
pub mod scene;
pub mod sens;
pub mod storyboard;
mod surface;
pub mod svg;
pub mod tuiles;
pub(crate) mod vectoriel;
pub(crate) mod video;
pub use video::annoncer_les_greffons;
pub mod vignette;
pub mod wrap;
pub mod zone;

use crate::params::{Pointer, SceneOverlay, ViewPass};
use crate::theme::Theme;
use crate::typography::Typography;
use crate::ui::{render_ui, UiState};
pub(crate) use arrondi::push_rounded_rect;
use arrow::Contournement;
use domain::DomainTints;
use glucose_core::quadtree::SpatialHash;
use glucose_core::store::Store;
use glucose_core::text::Selection;
pub(crate) use hexa::{parse_hex_color, parse_hex_rgb};
use tiny_skia::PixmapMut;

#[derive(Debug, Clone)]
pub struct TextEditSession {
    pub ann_id: String,
    pub buffer: String,
    /// Ce qui est sélectionné, et où le curseur clignote : sa tête (SEL-1). Une sélection
    /// vide **est** un curseur — il n'y a donc qu'un état à tenir, pas deux.
    pub selection: Selection,
    /// L'abscisse que `↑` et `↓` cherchent à retrouver, en unités monde.
    ///
    /// # COLUMN-1 — la colonne se mémorise, elle ne se recalcule pas
    ///
    /// Descendre d'une ligne pose le curseur sur la frontière de caractère la plus proche de
    /// l'abscisse visée, jamais exactement dessus. Recalculer l'abscisse depuis cette nouvelle
    /// position à chaque pas fait **dériver** le curseur vers la gauche, un peu à chaque ligne
    /// — le défaut le plus connu des éditeurs qui ne gardent pas cette valeur.
    ///
    /// Elle est posée au premier mouvement vertical et oubliée dès qu'autre chose bouge le
    /// curseur, pour que la colonne suive alors la nouvelle position.
    pub goal_x: Option<f32>,
    /// Quand la phase du clignotement a commencé.
    ///
    /// Sert à **décider** de la phase et à caler le réveil ([`crate::app`]) ; le rendu, lui,
    /// ne la lit pas — voir [`TextEditSession::curseur_visible`].
    pub blink_timer: std::time::Instant,
    /// Le curseur est-il dans sa demi-seconde allumée ?
    ///
    /// # BLINK-1 — un rastériseur qui lit l'horloge n'est pas reproductible
    ///
    /// La visibilité se déduisait de `blink_timer.elapsed()` **dans le dessin**, à deux
    /// endroits. Deux conséquences, et la seconde est la vraie :
    ///
    /// * le test d'aspect des cartes échouait au hasard depuis trois sessions — il posait un
    ///   `blink_timer` en phase éteinte, et le second de ses deux rendus arrivait parfois une
    ///   demi-seconde plus tard, curseur rallumé. Il est nommé « instable » dans la fiche 17
    ///   § 5 depuis, sans que la cause ait été cherchée ;
    /// * plus grave : **le même état rendait deux images différentes**. La fiche 05 § 4.4 le
    ///   dit — le renderer *lit*, il ne calcule pas. Une horloge dans une passe de dessin
    ///   rend toute épreuve d'aspect non reproductible, et interdit de comparer deux voies.
    ///
    /// La phase se décide donc là où le temps avance — la boucle de réveil, qui la calculait
    /// **déjà** pour savoir quand se réveiller — et le dessin ne fait plus que la lire.
    pub curseur_visible: bool,
}

/// Ce avec quoi une passe peint, et qui ne change pas de la frame : la police, la table des
/// teintes de domaine et le thème. Un seul paramètre au lieu de trois (R-44).
#[derive(Clone, Copy)]
pub struct PaintKit<'a> {
    pub typography: &'a Typography,
    pub math: &'a math::MathRenderer,
    /// Les mises en page des nœuds de texte, gardées d'une image à l'autre (P8 bis).
    pub mises_en_page: &'a card::MisesEnPage,
    pub tints: &'a DomainTints,
    pub theme: &'a Theme,
    /// La couleur de chaque texte et la sûreté qu'elle porte (PARENTE-2).
    pub sens: &'a sens::SensDesTextes,
}

/// La zone du monde qu'une image a cadrée, et ses rangs (PHOTO-1).
type CadrageGarde = ((f64, f64, f64, f64), Vec<u32>);

pub struct Renderer {
    pub theme: Theme,
    /// Tout ce qui sert à poser une image : le cache, les vignettes, les échecs, et les fils
    /// qui décodent pendant que la scène continue de se dessiner (DECODE-1).
    pub magasin: magasin::Magasin,
    pub typography: Typography,
    /// **La typographie de l'interface** (GRILLE-1, fiche 120) : les mêmes polices, posées sur la
    /// grille de l'écran. La bande, les panneaux, les menus et les messages l'écrivent ; le
    /// canevas garde la sienne, qui vit dans le monde.
    pub typo_ecran: Typography,
    pub math: math::MathRenderer,
    /// Les mises en page des nœuds de texte, gardées d'une image à l'autre : elles ne dépendent
    /// pas du zoom (P8 bis, fiche 73 § 7).
    pub mises_en_page: card::MisesEnPage,
    /// Ce que l'IA dit des textes, en couleurs (PARENTE-2, fiche 106).
    pub sens_des_textes: sens::SensDesTextes,
    /// Combien de nœuds la dernière image a retenus à l'écran (CHARGE-1).
    pub noeuds_visibles: usize,
    /// Combien de requêtes spatiales ont été faites : une par image sur la voie graphique (PHOTO-1).
    pub requetes_spatiales: u64,
    /// **Les nœuds poussés qui glissent encore** (🐞 57, fiche 292) : l'écart entre leur place vue
    /// et leur place vraie. Jamais dans le document.
    pub glissements: crate::animation::glissement::Glissements,
    /// L'heure des glissades, posée par l'application à chaque image ; `None` (export, épreuves) :
    /// tout se voit à sa place vraie.
    pub horloge_ms: Option<f64>,
    /// Le lot que le rendu a proposé à la carte (LOT-1).
    lot: voies::Lot,
    /// **Ce que l'image en cours a déjà cadré** : la zone du monde et ses rangs, gardés le temps
    /// d'une seule image (PHOTO-1). Le dessous, le confié et le dessus regardent la même vue.
    cadrage_de_l_image: Option<CadrageGarde>,
    /// Garde-t-on ce cadrage ? Seulement pendant `rendre_les_couches`, où le document ne bouge pas.
    garder_le_cadrage: bool,
    /// `domain_id → teinte`, reconstruite une fois par version du document (DOMAIN-TINT-1).
    pub domain_tints: DomainTints,
    /// Ce que cette machine coûte, appris de ce qu'elle vient de faire (COUT-1).
    ///
    /// Il vit ici, et non dans le magasin : il ne décrit pas les images mais **la machine**,
    /// et il servira à toutes les passes le jour où elles sauront dire ce qu'elles vont
    /// écrire. Aujourd'hui il ne connaît que les pixels de photos, qui sont le gros poste.
    pub cout: glucose_core::cout::Cout,
    /// Les tuiles deja peintes, memoisees par empreinte (TUILE-1, voir [`grille`]).
    ///
    /// C'est ce qui remplace le cache de vignettes pour tout ce qui bouge : ancre au monde et
    /// non a l'ecran, un deplacement de la vue ne l'invalide pas.
    pub tuiles: tuiles::Tuiles,
    /// Ce que l'écran porte en tuiles, relevé une fois par image et lu deux fois : avant le
    /// fond, pour savoir s'il se verra, et pendant la pose. Gardé ici pour n'allouer qu'une
    /// fois (fiche 05 § 4.3).
    couverture: grille::Couverture,
    pub spatial_hash: SpatialHash,
    pub tableau_cible: Option<String>, // si ce n'est pas l'actif : `cible.rs`, fiche 277
    pub spatial_version: u64,
    /// Les itinéraires des flèches pour cette version du document (FLECHE-5) : oubliés quand
    /// l'index se resynchronise, parce qu'ils dépendent exactement de ce qu'il range.
    pub itineraires: arrow::Itineraires,
    pub active_board_id: String,
    /// Ce que la carte laisse aux photos, et le cran qu'on en a déduit (ETAGES-3).
    pub carte: voies::cran::EtatDeLaCarte,
    /// Le mode Focus d'une membrane : ce qui se voit, et le fond (MEMB-2).
    pub focus: focus::FocusDuRendu,
    /// Les membranes minimisées : leur contenu, à leur échelle (fiche 278).
    pub reduites: reduites::ReduitesDuRendu,
    /// Ce que le geste en cours a touché, que l'index ne connaîtra qu'à sa fin (GESTE-1).
    suivi_du_geste: glucose_core::quadtree::SuiviDuGeste,
    /// Le texte qu'on écrit et la boîte qu'il montre, posés à chaque image (FLECHE-EDITION).
    pub boite_vivante: Option<(String, glucose_core::geometry::Rect)>,
    /// Combien de pixels physiques font un pixel logique sur l'écran de cette image (DPI-1) :
    /// l'échelle de l'interface, relue à chaque image — une fenêtre qui change d'écran change
    /// de densité.
    densite: f32,
}

/// `new` ne prend aucun argument : `Default` est donc exactement le même constructeur.
/// Le déclarer évite qu'un appelant générique ait à connaître le nom `new`.
impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

pub use cadrage::{Cadrage, Couche, Regard, SceneReduite};

impl Renderer {
    pub fn new() -> Self {
        let typography = Typography::new();
        Self {
            theme: Theme::dark(),
            magasin: magasin::Magasin::nouveau(),
            typo_ecran: typography.posee_sur_l_ecran(),
            typography,
            math: math::MathRenderer::new(),
            mises_en_page: Default::default(),
            sens_des_textes: Default::default(),
            noeuds_visibles: 0,
            requetes_spatiales: 0,
            glissements: Default::default(),
            horloge_ms: None,
            lot: voies::Lot::default(),
            cadrage_de_l_image: None,
            garder_le_cadrage: false,
            domain_tints: DomainTints::new(),
            cout: glucose_core::cout::Cout::nouveau(),
            tuiles: tuiles::Tuiles::nouveau(),
            couverture: grille::Couverture::default(),
            spatial_hash: SpatialHash::new(1000.0),
            tableau_cible: None,
            spatial_version: 0,
            itineraires: arrow::Itineraires::default(),
            active_board_id: String::new(),
            carte: Default::default(),
            focus: Default::default(),
            reduites: Default::default(),
            suivi_du_geste: Default::default(),
            boite_vivante: None,
            densite: 1.0,
        }
    }

    /// Met l'index spatial à jour si le document a changé depuis la dernière fois.
    ///
    /// Appelée par le rendu **et par le picking**. Le clic en dépendait autrefois par effet de
    /// bord : l'index n'était synchronisé que dans `render`, si bien qu'un nœud créé puis
    /// cliqué avant la frame suivante était introuvable. Un geste ne doit pas dépendre de ce
    /// qu'une autre passe a bien voulu faire avant lui.
    ///
    /// Ne coûte rien quand rien n'a changé : la comparaison de version précède le balayage.
    pub fn sync_spatial_index(&mut self, store: &Store) {
        let Some(board) = self.cible(store) else {
            return;
        };
        if self.spatial_version != store.version || self.active_board_id != board.id {
            self.spatial_hash.index_board(board);
            self.itineraires
                .document_change(self.active_board_id == board.id);
            if !self.active_board_id.is_empty() && self.active_board_id != board.id {
                // Un autre tableau : ce qui glissait ailleurs ne glisse pas ici (🐞 57).
                self.glissements.poser_tout();
            }
            self.spatial_version = store.version;
            self.active_board_id = board.id.clone();
        }
    }

    /// **Ce qu'une flèche lit pour contourner** (FLECHE-5) : les itinéraires retenus et le geste
    /// en cours.
    pub fn contournement(&self) -> Contournement<'_> {
        Contournement::de(
            &self.itineraires,
            &self.suivi_du_geste,
            (self.boite_vivante.as_ref(), self.reduites.carte()),
        )
    }

    /// Remet les caches du rendu d'accord avec le document, avant de dessiner quoi que ce soit.
    ///
    /// # Ce que cette méthode a coûté d'être anonyme
    ///
    /// Ces trois lignes vivaient au début de `render`, dans le silence, et le chronomètre les
    /// comptait sous l'étiquette `cull`. Le nom mentait : le culling est la requête qui suit,
    /// et elle répond en une fraction de milliseconde. Ce qui coûtait, c'était **ceci** — deux
    /// passes sur le document entier et une reconstruction d'index — et personne ne le
    /// cherchait là, puisque le poste semblait être du culling.
    ///
    /// Mesuré sur un million de nœuds : 315 ms par image sans qu'aucune mutation n'ait eu
    /// lieu, et jusqu'à 2 100 ms après une. Un poste de mesure qui porte le nom d'autre chose
    /// est pire qu'un poste absent : il envoie chercher au mauvais endroit.
    /// Les trois postes sont chronométrés séparément : ils reparcourent tous le document, mais
    /// pas pour les mêmes raisons ni au même prix, et un poste agrégé les rendrait
    /// indiscernables. Mesuré à un million de nœuds, la première image après une mutation :
    /// l'index pèse 1 100 ms quand une image est ajoutée et 4 ms quand c'est une note.
    fn synchroniser_les_caches(&mut self, store: &Store, ui: &mut UiState, ecran: (u32, u32)) {
        // **Barre ou rail, avant toute chose** (fiche 55) : la scène se pose sous la bande, et
        // la bande dépend du rail. Décidé dans l'interface, il arrivait une image trop tard — la
        // première image plaçait le canevas sous une barre qui n'existait plus à la seconde.
        crate::ui::rail::decider(ui, &self.typography, store, ecran.0 as f32);
        // Ce que les fils de fond ont fini entre deux images entre dans les caches ici, et
        // nulle part ailleurs : le rendu voit ensuite un cache qui ne bouge pas sous ses
        // pieds. Une récolte est une remise d'accord comme les trois autres, et c'est bien
        // ici qu'elle appartient.
        self.magasin.recolter();
        self.magasin
            .regler_la_vue_d_ensemble((store, self.cible(store)), ecran);
        // Ce que l'image d'avant n'a pas mis en page, ni écrit, s'oublie (P8 bis, fiche 104).
        self.mises_en_page.nouvelle_image();
        self.typography.nouvelle_image();
        self.sens_des_textes.nouvelle_image();
        crate::perf::stage("recolte");
        self.domain_tints.refresh(store, &self.theme);
        crate::perf::stage("teintes");
        self.itineraires.ouvrir_la_tranche();
        self.sync_spatial_index(store);
        crate::perf::stage("index");
    }

    pub fn render(
        &mut self,
        pixmap: &mut PixmapMut,
        store: &Store,
        ui: &mut UiState,
        overlay: SceneOverlay<'_>,
        pointer: Pointer,
        regard: Regard,
    ) {
        self.magasin.ouvrir();
        self.synchroniser_les_caches(store, ui, (pixmap.width(), pixmap.height()));
        let debut = std::time::Instant::now();
        self.rendre_la_scene(pixmap, store, ui, overlay, ui.header_height(), regard);
        noter_le_cout_de_la_scene(debut);

        // 9. Interface utilisateur complete (TopBar, Tabs, Minimap, Toasts)
        render_ui(pixmap, store, ui, &self.typo_ecran, &self.theme, pointer);
        self.magasin.fermer();
    }

    /// La scene rendue **plus petite que la fenetre**, puis agrandie, puis l'interface nette.
    ///
    /// # Ce que cela achete, et ce que cela coute
    ///
    /// Les passes qui couvrent l'ecran -- le fond, la grille, les halos, l'aura et le cadre
    /// d'une carte zoomee -- coutent proportionnellement au nombre de pixels qu'elles
    /// ecrivent. Les rendre dans une image `f` fois plus petite coute donc `f²` fois moins, et
    /// c'est la seule facon connue de borner **toutes** les passes a la fois : aucune
    /// optimisation passe par passe ne repond a un cout qui vient de la surface.
    ///
    /// L'agrandissement passe par REPORT-1 au plus proche voisin, la primitive la moins chere
    /// du programme -- un texel lu, aucun melange. C'est la pixelisation assumee de la charte.
    ///
    /// **L'interface, elle, reste nette.** Elle ne suit pas la vue, elle ne coute pas la
    /// surface de l'ecran, et une barre d'outils floue se remarque bien plus qu'un canevas
    /// grossier pendant un geste.
    pub fn rendre_reduit(
        &mut self,
        plein: &mut PixmapMut,
        scene: SceneReduite<'_>,
        store: &Store,
        ui: &mut UiState,
        overlay: SceneOverlay<'_>,
        pointer: Pointer,
    ) {
        self.magasin.ouvrir();
        self.synchroniser_les_caches(store, ui, (plein.width(), plein.height()));
        let f = scene.facteur.max(1);
        let debut = std::time::Instant::now();
        self.rendre_la_region(
            &mut scene.tampon.as_mut(),
            store,
            ui,
            overlay,
            ui.header_height() / f as f32,
            Cadrage::reduit(f),
        );
        noter_le_cout_de_la_scene(debut);
        agrandir(plein, scene.tampon, f);
        crate::perf::stage("agrandir");

        render_ui(plein, store, ui, &self.typo_ecran, &self.theme, pointer);
        self.magasin.fermer();
    }

    /// Ce qui suit la vue : le fond, la grille, les halos, les conteneurs, les images, les
    /// annotations et les repères de geste. Tout ce que `world_to_screen` place.
    ///
    /// # Pourquoi c'est separe de la chrome (prealable a A.1)
    ///
    /// Un banc a pose la question qui decide de toute la vague A : **rendre une region
    /// donne-t-il les memes pixels que rendre tout ?** Sur l'ecran entier, oui, au bit pres.
    /// Sur une region, non : 11 a 46 % d'ecart, des la premiere ligne.
    ///
    /// La cause n'etait pas la scene mais l'**interface**, qui se place sur la taille du
    /// pixmap et non sur la vue : dans une sous-fenetre, elle se redessine au mauvais endroit.
    /// La scene, elle, se decale exactement avec `vp` -- decaler la vue de `-x0` revient a
    /// deplacer l'origine de l'ecran en `x0`, puisque `world_to_screen` vaut
    /// `monde x echelle + vp`.
    ///
    /// Les deux n'ont donc pas la meme loi et ne peuvent pas partager une salissure : la scene
    /// se salit en coordonnees **monde**, la chrome en coordonnees **ecran**. Les separer
    /// n'est pas un rangement, c'est la condition pour que l'une puisse se rendre par region
    /// pendant que l'autre ne bouge pas.
    ///
    /// `header_h` est passe plutot que lu sur l'interface : dans une region qui commence en
    /// `y0`, le bandeau se trouve `y0` pixels plus haut, et peut etre entierement au-dessus.
    pub fn rendre_la_scene(
        &mut self,
        pixmap: &mut PixmapMut,
        store: &Store,
        ui: &UiState,
        overlay: SceneOverlay<'_>,
        header_h: f32,
        regard: Regard,
    ) {
        let cadrage = Cadrage::plein().sous_le_regard(regard);
        self.rendre_la_region(pixmap, store, ui, overlay, header_h, cadrage);
    }

    /// La scène, rendue comme si l'origine de l'écran était `origine` (A.1).
    ///
    /// `world_to_screen` vaut `monde x echelle + vp` : décaler la vue de `-origine` déplace
    /// donc l'origine de l'écran d'autant, exactement. Rendre la région `(x0, y0, w, h)` dans
    /// une image de `w x h` revient à rendre la scène entière avec `vp.x -= x0`.
    ///
    /// Aucune passe n'a besoin de le savoir, et c'est tout l'intérêt : la scène ignore
    /// qu'elle est partielle. Le culling, lui, se resserre tout seul -- il part des bords du
    /// pixmap, qui sont ceux de la région.
    ///
    /// `bench_zone` mesure que le résultat est identique au bit près à un rendu complet, à
    /// condition de déborder de la portée du flou des halos.
    /// Ce qu'une passe de dessin lit sans le modifier : la typographie, les formules, les
    /// teintes, le thème.
    ///
    /// Publique parce que la voie graphique rend une carte **hors contexte** — à la demande,
    /// quand sa texture manque — et n'a alors que le moteur sous la main.
    pub fn kit(&self) -> PaintKit<'_> {
        PaintKit {
            typography: &self.typography,
            math: &self.math,
            mises_en_page: &self.mises_en_page,
            tints: &self.domain_tints,
            theme: &self.theme,
            sens: &self.sens_des_textes,
        }
    }

    /// Rend **vrai** si cette couche a reçu de l'encre — la seule question dont dépend le
    /// téléversement de la couche du dessous (voir [`voies::Confie`]).
    pub fn rendre_la_region(
        &mut self,
        pixmap: &mut PixmapMut,
        store: &Store,
        ui: &UiState,
        overlay: SceneOverlay<'_>,
        header_h: f32,
        cadrage: Cadrage,
    ) -> bool {
        let (width, height) = (pixmap.width(), pixmap.height());
        self.densite = ui.scale();
        let (vp, rangs, densite) = self.cadrer(store, (width, height), header_h, cadrage);
        let boites = (self.boite_vivante.as_ref(), self.reduites.carte());
        let contour = Contournement::de(&self.itineraires, &self.suivi_du_geste, boites);
        let vues = self.vues_en_glissade(store);
        let pass = ViewPass {
            board: self.cible(store),
            vp,
            visibles: &rangs,
            vues: &vues,
            index: &self.spatial_hash,
            contournement: Some(contour),
            header_h,
            densite,
        };
        // Par champs et non par `self.kit()` : les passes qui suivent empruntent d'autres
        // champs en ecriture, et un emprunt disjoint ne se prouve qu'a travers des champs.
        let kit = PaintKit {
            typography: &self.typography,
            math: &self.math,
            mises_en_page: &self.mises_en_page,
            tints: &self.domain_tints,
            theme: &self.theme,
            sens: &self.sens_des_textes,
        };

        let mut encre = false;
        if cadrage.couche.porte_le_dessous() {
            encre = dessiner_sous_les_photos(
                grille::Fond {
                    couverture: &mut self.couverture,
                    tuiles: &self.tuiles,
                    theme: &self.theme,
                },
                pixmap,
                (store, pass, kit),
                (cadrage, overlay.editing, &self.reduites.sous_vues),
                header_h,
            );
        }

        if cadrage.couche.porte_les_photos() {
            grille::poser_les_photos(
                grille::Atelier {
                    store,
                    magasin: &mut self.magasin,
                    cout: &mut self.cout,
                    tuiles: &mut self.tuiles,
                    index: &self.spatial_hash,
                    kit,
                },
                pixmap,
                (store, pass),
                (cadrage, &self.couverture, &self.reduites.sous_vues),
            );
        }

        if cadrage.couche.porte_le_dessus() {
            let passe = (cadrage, &self.reduites.sous_vues[..]);
            dessiner_sur_les_photos(pixmap, (store, pass, kit), (ui, overlay), passe);
            // ▶ et le son des vidéos, par-dessus, comme les ornements (VIDEO-1).
            if ui.lecture.is_none() {
                video::commandes::poser(pixmap, (store, pass), &self.magasin);
                video::legende::poser(pixmap, (store, pass), &self.magasin, kit.typography);
            }
            // Le dessus porte toujours la chrome, donc toujours de l'encre.
            encre = true;
        }
        encre
    }
}

/// Ce que la scene a coute, elle seule, en microsecondes.
///
/// Mesure a part parce que c'est la **seule** part du temps d'une image qui suive la surface :
/// l'interface, les panneaux, l'agrandissement et le televersement coutent ce qu'ils coutent,
/// que la scene soit grande ou petite. Les confondre a deja conduit a rapetisser une scene qui
/// ne coutait rien, jusqu'a l'illisible, sans rien gagner (voir [`crate::resolution`]).
fn noter_le_cout_de_la_scene(debut: std::time::Instant) {
    crate::perf::compteur("img_scene_us", debut.elapsed().as_micros() as f64);
}

/// Etale la scene reduite sur toute la fenetre, au plus proche voisin.
///
/// Le facteur est un entier, donc chaque texel devient un carre exact de `f x f` pixels :
/// aucun reechantillonnage, aucun texel invente, et le resultat est reproductible au bit
/// pres. C'est ce qui permet de dire que la seule chose perdue est la finesse, et rien d'autre.
fn agrandir(plein: &mut PixmapMut, scene: &tiny_skia::Pixmap, f: u32) {
    let (largeur, hauteur) = (plein.width(), plein.height());
    let (texels, _) = scene.data().as_chunks::<4>();
    let Some(vue) = glucose_core::report::Vue::nouvelle(texels, scene.width(), scene.height())
    else {
        return;
    };
    let (pixels, _) = plein.data_mut().as_chunks_mut::<4>();
    let Some(mut cible) = glucose_core::report::VueMut::nouvelle(pixels, largeur, hauteur) else {
        return;
    };
    let pose = glucose_core::report::Pose {
        x: 0.0,
        y: 0.0,
        largeur: (scene.width() * f) as f32,
        hauteur: (scene.height() * f) as f32,
    };
    let clip = glucose_core::occlusion::Boite::nouvelle(0.0, 0.0, largeur as f32, hauteur as f32);
    glucose_core::report::reporter(
        &mut cible,
        &vue,
        pose,
        clip,
        // `Remplacer` : la scene reduite EST l'image, elle ne se compose sur rien.
        glucose_core::report::Melange::Remplacer,
        glucose_core::report::Filtre::PlusProche,
    );
}

pub mod voies;

pub use voies::Confie;
use voies::{dessiner_sous_les_photos, dessiner_sur_les_photos};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::ScreenFrame;
    use glucose_core::smart_align::SnapGuides;
    use tiny_skia::Pixmap;

    /// Budget de temps d'une frame complète (scène + docks) en 1440x900, en debug.
    ///
    /// Garde-fou de démarrage : une frame qui dépasse ce budget affame la pompe
    /// de messages de l'OS et produit une fenêtre blanche « Ne répond pas ».
    const FULL_FRAME_BUDGET_MS: u128 = 2_000;

    fn render_one_frame(
        renderer: &mut Renderer,
        pixmap: &mut Pixmap,
        store: &Store,
        ui: &mut UiState,
        dock: &crate::dock::DockManager,
    ) {
        let guides = SnapGuides::default();
        let mut view = pixmap.as_mut();
        let overlay = SceneOverlay::sans_rien(&guides);
        let origin = Pointer { x: 0.0, y: 0.0 };
        renderer.render(
            &mut view,
            store,
            ui,
            overlay,
            origin,
            crate::renderer::Regard::immobile(),
        );
        crate::dock::render_docks(
            &mut view,
            dock,
            store,
            &crate::dock::DockPass {
                typo: &renderer.typo_ecran,
                theme: &renderer.theme,
                screen: ScreenFrame {
                    width: 1440.0,
                    height: 900.0,
                    header_h: ui.header_height(),
                    scale: ui.scale_factor,
                },
                pointer: origin,
                cache: None,
            },
        );
    }

    #[test]
    fn test_full_frame_render_stays_within_time_budget() {
        let mut pixmap = Pixmap::new(1440, 900).expect("pixmap 1440x900");
        let mut store = Store::new("Budget");
        let board_id = store.project.active_board_id.clone();
        store.add_annotation(&board_id, card::tests::probe_card("budget-1", 0.0, 0.0));

        let mut renderer = Renderer::new();
        let mut ui = UiState::new();
        let dock = crate::dock::DockManager::new();

        // Frame de chauffe : remplit le cache de glyphes et l'index spatial.
        render_one_frame(&mut renderer, &mut pixmap, &store, &mut ui, &dock);

        let started = std::time::Instant::now();
        render_one_frame(&mut renderer, &mut pixmap, &store, &mut ui, &dock);
        let elapsed = started.elapsed().as_millis();

        assert!(
            elapsed < FULL_FRAME_BUDGET_MS,
            "frame complète : {elapsed} ms (budget {FULL_FRAME_BUDGET_MS} ms)"
        );
        // Ce que la frame coûte au cache de glyphes, phases sous-pixel comprises (GLYPH-1).
        crate::dire!(
            "[perf] frame complète : {elapsed} ms, {} variantes de glyphes en cache",
            renderer.typography.cached_glyph_count()
        );
    }

    /// **Le rendu oublie les tailles qu'il ne montre plus** (fiche 104) : chaque image commence
    /// par oublier les lettres que la précédente n'a pas demandées. Après un détour par un autre
    /// zoom, le cache tient ce qu'il tenait avant — pas les lettres du détour en plus.
    #[test]
    fn test_lettres_4_le_rendu_oublie_les_tailles_qu_il_ne_montre_plus() {
        let mut pixmap = Pixmap::new(1440, 900).expect("pixmap 1440x900");
        let mut store = Store::new("Lettres");
        let board_id = store.project.active_board_id.clone();
        store.add_annotation(&board_id, card::tests::probe_card("lettres-1", 0.0, 0.0));
        let mut renderer = Renderer::new();
        let mut ui = UiState::new();
        let dock = crate::dock::DockManager::new();
        // Trois images par vue : la première après un changement en demande un peu plus que
        // les suivantes ; à la troisième, le cache tient ce qu'une vue immobile demande.
        let mut trois_images = |store: &mut Store, scale: f64| {
            store.set_viewport(
                &board_id,
                glucose_core::types::Viewport {
                    x: 100.0,
                    y: 100.0,
                    scale,
                },
            );
            for _ in 0..3 {
                render_one_frame(&mut renderer, &mut pixmap, store, &mut ui, &dock);
            }
            renderer.typography.cached_glyph_count()
        };
        // La première image dessine toute l'interface : on part d'un état établi.
        trois_images(&mut store, 1.0);
        let avant = trois_images(&mut store, 1.0);
        let detour = trois_images(&mut store, 1.37);
        let apres = trois_images(&mut store, 1.0);
        assert!(avant > 0 && detour > 0, "des lettres à chaque zoom");
        assert_eq!(apres, avant, "le détour ({detour} lettres) s'est oublié");
    }

    /// **GRILLE-1 — le rendu réduit écrit la bande comme le rendu plein** (fiche 120) : nette, par
    /// la typographie de l'écran, au bit près sur ses rangées ; à l'envers, la typographie du
    /// canevas l'écrit autrement. Chaque rendu part d'une interface neuve : la bande garde son
    /// dessin en cache, et un cache partagé cacherait la typographie qui l'a écrit. Les sabotages
    /// avaient trouvé ce chemin aveugle.
    #[test]
    fn test_grille_1_le_rendu_reduit_ecrit_la_bande_comme_le_rendu_plein() {
        let (w, h) = (1440u32, 900u32);
        let mut renderer = Renderer::new();
        let store = Store::new("reduit");
        let guides = SnapGuides::default();
        let pointer = Pointer { x: 0.0, y: 0.0 };
        let mut plein = Pixmap::new(w, h).expect("un pixmap");
        let overlay = SceneOverlay::sans_rien(&guides);
        let regard = Regard::immobile();
        let mut ui = UiState::new();
        renderer.render(
            &mut plein.as_mut(),
            &store,
            &mut ui,
            overlay,
            pointer,
            regard,
        );
        let bande = ui.topbar_height() as usize * w as usize * 4;
        let mut reduit = Pixmap::new(w, h).expect("un pixmap");
        let mut petit = Pixmap::new(w / 2, h / 2).expect("un pixmap");
        let scene = SceneReduite {
            tampon: &mut petit,
            facteur: 2,
        };
        let overlay = SceneOverlay::sans_rien(&guides);
        let mut ui = UiState::new();
        renderer.rendre_reduit(
            &mut reduit.as_mut(),
            scene,
            &store,
            &mut ui,
            overlay,
            pointer,
        );
        assert!(plein.data()[..bande] == reduit.data()[..bande]);
        let mut monde = Pixmap::new(w, h).expect("un pixmap");
        let (typo, theme) = (&renderer.typography, &renderer.theme);
        crate::ui::render_ui(
            &mut monde.as_mut(),
            &store,
            &mut UiState::new(),
            typo,
            theme,
            pointer,
        );
        assert!(
            monde.data()[..bande] != reduit.data()[..bande],
            "la typographie du canevas écrirait une autre bande : l'épreuve distingue"
        );
    }
}
