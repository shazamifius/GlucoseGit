//! Composants graphiques d'interface de Glucose (TopBar, BoardTabs, Minimap, Toasts).

use crate::params::Pointer;
use crate::theme::Theme;
use crate::typography::Typography;
use glucose_core::store::Store;
use tiny_skia::PixmapMut;

pub const TOPBAR_HEIGHT: f32 = 44.0;
pub mod action_bar;
pub mod allumes;
pub mod ancrage;
pub mod arret;
pub mod bande;
pub mod bande_vivante;
pub mod bas;
pub mod boutons;
pub mod breadcrumb;
pub mod cadre;
pub mod choix_de_page;
pub mod chrome;
pub mod context_menu;
pub mod couleurs;
pub mod decision;
pub mod fenetre;
pub mod frise;
pub mod ligne_de_mise_a_jour;
pub mod minimap;
pub(crate) mod mise_en_lignes;
pub mod neuve;
pub mod nom_du_bouton;
pub mod onglets;
pub mod options_de_fleche;
pub mod outil;
pub mod question;
pub mod rail;
pub mod rideaux;
pub mod roue;
pub mod toast;
pub mod visible;
pub mod zen;

pub use boutons::{
    draw_action_button, draw_tool_button, layout_topbar, TopbarButtonDef, TopbarLayout,
};
pub use minimap::{layout_minimap, point_minimap, MinimapBounds, MinimapCache};
pub use onglets::{layout_tabs, TabButtonLayout};
pub use outil::ActiveTool;
pub use toast::{Toast, ToastRepaint};

pub const TABS_HEIGHT: f32 = 34.0;
pub const TOTAL_HEADER_HEIGHT: f32 = TOPBAR_HEIGHT + TABS_HEIGHT;

/// **Le témoin du partage** (SYNCHRO-1, demande du 25/11 : *« je perds la
/// synchronisation […] je note plein de trucs dans le vide »*) : ce que la rangée des onglets dit
/// d'un canevas partagé. Le lien coupé ne perdait rien — ses gestes attendent dans le fichier et
/// partent au retour —, mais rien ne le disait : il écrivait en se croyant entendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Synchro {
    /// Relié à sa salle, et à jour : ses gestes partent.
    Reliee,
    /// Il se relie, ou le canevas arrive.
    EnRoute,
    /// Le lien est coupé : ses gestes restent ici, et partiront au retour — combien attendent.
    Coupee(usize),
    /// Un code qui ne fait que regarder : ses gestes ne partent jamais.
    Regarde,
    /// **Il devrait être dans sa salle, et n'y est pas** (🐞 365) : ce qu'on écrit reste ici. Qui l'a quittée exprès le
    /// sait, et ne le lit qu'une fois, en partant.
    Dehors,
    /// **Le disque refuse** (🐞 278), partagé ou non : ce qu'on fait attend, et s'écrira dès qu'il acceptera —
    /// combien d'écritures, et si elles survivraient à Glucose, gardées sur un autre disque.
    PasEcrit(usize, bool),
    /// **Un autre programme a remplacé ou effacé le fichier** (🐞 281) : ce qu'on fait n'est plus sous ce nom.
    Remplace,
    /// **Le fichier n'est plus à sa place** (🐞 455), déplacé ou à la corbeille : on y écrit encore, et la vider perd tout.
    Parti,
}

/// **COUDE-1 — le coude qu'un clic droit vise** : la flèche, son rang, et l'itinéraire à figer en
/// coudes si elle contournait sans coude (FLECHE-5). Sa capture du 17/11 : *« aucun système
/// permettant de supprimer des points orange d'une flèche »* — le double-clic le faisait, sans
/// que rien ne le dise ; le menu le dit.
#[derive(Debug, Clone, PartialEq)]
pub struct CoudeVise {
    pub fleche: String,
    pub rang: usize,
    pub a_figer: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    SelectTool(ActiveTool),
    AddImages,
    Ranger,
    Organize,
    ToggleTimer,
    /// Ouvre ou ferme la Time Machine — ce que fait `Ctrl+H`.
    ToggleTimeMachine,
    ToggleStoryboard,
    ToggleMagnet,
    TransDomain,
    /// Le clic est à l'interface, et ne demande rien : il ne descend pas au canevas.
    Rien,
    ToggleCollab,
    /// Le mot « GLUCOSE », en haut à gauche : la fenêtre des réglages.
    Reglages,
    ExportMenu,
    TogglePlugins,
    TogglePreset,
    ToggleDomains,
    SelectBoard(String),
    /// Les languettes des rideaux (RIDEAU-2, fiche 277) : ouvrir ce tableau, en créer un, revenir.
    OuvrirLeRideau(String),
    /// Un onglet de la bande : montrer ce rideau dans la bande, sans quitter le focus (🐞 88).
    MontrerLeRideau(String),
    /// L'étiquette d'une étirée arrêtée : voler jusqu'à la photo qui l'arrête (fiche 314).
    VolerVersLeMur(String),
    CreerUnRideau,
    /// Demander à qui est ouvert le rideau où l'on est (PARTAGE-4).
    AQuiEstLeRideau,
    RevenirALaMembrane,
    /// Le mode de la membrane du focus : minimisée ou étirée (fiche 278).
    ChangerLeMode(glucose_core::types::MembraneMode),
    /// Le bord intérieur de la bande des rideaux, pris pour la tirer (la main le tient).
    PrendreLaBande,
    /// La croix d'un onglet : le supprimer (BOARDS-1).
    CloseBoard(String),
    /// « … N » : la liste de tous les onglets, ceux que la rangée cache compris (🐞 190).
    ListeDesOnglets,
    AddBoard,
    MinimapPan(f64, f64),
    /// La ligne de la mise à jour, touchée : rouvrir la question, ou réessayer (🐞 189).
    MiseAJour,
    /// Le témoin du partage, touché : sa phrase entière, en toast (🐞 198).
    DireLeTemoin(Synchro),
}

pub struct UiState {
    pub active_tool: ActiveTool,
    /// Où sont les octets des images : ce que le menu n'offre que si un fichier est ici.
    pub objets: std::sync::Arc<crate::persist::objets::Objets>,
    /// **Le clavier** : les couches de raccourcis, la plus haute l'emportant (P4, fiche 72) —
    /// ce que les touches, le menu et la palette lisent.
    pub clavier: glucose_core::raccourcis::Clavier,
    /// **Autour de quoi la sélection entière se transforme** — le point de pivot de Blender :
    /// l'origine du groupe, ou celle de chaque nœud (fiche 53 § 10).
    pub origine_du_groupe: glucose_core::groupe::Origine,
    pub smart_align: bool,
    /// **La barre du système est retirée** : la bande déplace la fenêtre, et porte ses boutons
    /// (BARRE-1). Faux tant que Windows n'a pas accepté : jamais de fenêtre sans moyen de la fermer.
    pub cadre_maison: bool,
    /// La fenêtre est-elle agrandie ? Son bouton le dit par son dessin.
    pub fenetre_agrandie: bool,
    /// Ce que le pointeur survole dans la bande, tel que la souris l'a vu en dernier : c'est
    /// ce qui lui dit si un mouvement change quelque chose à redessiner.
    pub survol: bande::Survol,
    /// La flèche que la souris survole : ce qu'elle ancre brille dans ses cartes (FLECHE-4).
    pub fleche_survolee: Option<String>,
    /// Le nœud que la souris survole, de toute sorte : ses liens se montrent pleins (LIEN-1).
    pub noeud_survole: Option<String>,
    /// **Le nœud survolé et la souris que la dernière image entière montre** (LIEN-1, LIEN-4) :
    /// la main ne refait l'image que si elle change un lien d'au moins un niveau depuis eux.
    pub survole_des_liens: Option<String>,
    pub souris_des_liens: Option<(f64, f64)>,
    /// Un appui dans la fenêtre des liens, pas encore relâché (LIEN-3).
    pub appui_dans_la_fenetre: Option<crate::interactions::fenetre::Appui>,
    /// Sous l'outil Flèche armé, le nœud dont une flèche partirait si l'on appuyait ici : sa
    /// lueur s'avive avant même le premier geste (LUEUR-1).
    pub noeud_pressenti: Option<String>,
    /// Flèche en main, le texte déjà touché : il attend l'autre (fiche 725).
    pub depart: Option<crate::interactions::fleche_touchee::Depart>,
    /// Sous un outil de création armé, l'élément à naître, là où il se poserait (PLACEMENT-1).
    pub placement: crate::interactions::placement::Placement,
    /// La zone de gabarit choisie, et celle que la main tient (PRESET-1).
    pub zones: crate::interactions::zone::ZonesUi,
    /// La case du storyboard choisie, et celle que la main tient (STORYBOARD-1).
    pub storyboard: crate::interactions::storyboard::StoryboardUi,
    /// **L'animatique en cours**, s'il y en a une (fiche 67).
    pub lecture: Option<crate::interactions::lecture::Lecture>,
    /// L'éditeur d'ancres d'une flèche, quand il est ouvert (FLECHE-4).
    pub ancrage: Option<ancrage::Ancrage>,
    /// La roue de couleur, quand elle est ouverte (ROUE-1, fiche 99).
    pub roue: Option<crate::interactions::roue::RoueOuverte>,
    /// Les adresses posées depuis l'ouverture, et ce qu'on peut en faire (fiche 523).
    pub pages: Vec<choix_de_page::PagePosee>,
    /// **La frise chronologique**, quand elle est ouverte (FRISE-1, fiche 114).
    pub frise: Option<frise::Frise>,
    pub current_toast: Option<Toast>,
    /// **Le dernier rangement dont on peut revenir** : par le bouton de son message, puis par « Défaire le rangement ».
    pub rangement: Option<toast::ARevenir>,
    /// La suppression que le message raconte, tant que son « Annuler » vaut (🐞 591).
    pub suppression: Option<crate::interactions::suppression::Suppression>,
    /// Le menu contextuel ouvert, et le point où il l'a été. `None` quand il est fermé.
    ///
    /// Dans l'état d'interface et non dans l'application : un menu ouvert n'est pas un geste
    /// en cours, c'est quelque chose qui est **affiché**, au même titre qu'un toast.
    pub context_menu_at: Option<(f32, f32)>,
    /// **Le menu ouvert l'a été au doigt** (fiche 56) : ses entrées prennent la taille d'un
    /// doigt, et taisent les raccourcis d'un clavier qu'on n'a pas.
    pub menu_au_doigt: bool,
    /// **La main est un doigt**, tant qu'aucune souris n'est revenue (fiche 676) ; relu avant chaque image, donc ce que la main
    /// prend est ce qu'elle voyait.
    pub au_doigt: bool,
    /// On regarde le passé (la Time Machine) : le menu n'offre que ce qui n'y change rien.
    pub au_passe: bool,
    /// « Coller », proposé sous le doigt qui tient un champ, et ce champ (🐞 445).
    pub(crate) coller: Option<((f32, f32), crate::interactions::clipboard::collage::Cible)>,
    /// **La question posée** (QUESTION-1, POPUP-1), et ce que sa réponse déclenchera.
    pub question: Option<(question::Question, question::Suite)>,
    /// Le dernier texte de question lu jusqu'au bout, page après page (LIRE-1).
    pub texte_lu: String,
    /// **Ce que la molette a parcouru sur la palette sans faire une rangée** : le pavé avance
    /// par fractions, le geste suivant les complète (fiche 72 ; la loi partagée, 🐞 111).
    pub molette_de_la_palette: crate::dock::molette::Molette,
    /// **La dernière recherche** et le résultat où l'on est allé : `F3` va au suivant (fiche 89).
    pub derniere_recherche: Option<(String, usize)>,
    /// **Le mot allumé** (ALLUME-1, fiche 714), sa phrase et ses ronds.
    pub allumage: Option<allumes::Allumage>,
    /// **L'index de la recherche**, et le document et la version qu'il lit : il se refait quand le
    /// document change, pas à chaque lettre (fiche 89).
    pub index_de_recherche: crate::commandes::palette::chercher::IndexTenu,
    /// **Les documents se rangent d'eux-mêmes** dans `documents/` et se rouvrent par une
    /// liste, là où le système n'a pas de sélecteur de fichiers qu'on appelle — Android
    /// (DOCUMENTS-1).
    pub documents_ranges: bool,
    /// **La fenêtre a le droit de partir** (SAVE-3) : la boucle s'arrête à son prochain tour.
    /// Une réponse arrive dans un clic, loin de la boucle ; elle le dit ici (POPUP-1).
    pub fermer_la_fenetre: bool,
    /// **L'échelle de l'interface** : celle de l'écran, fois [`Self::echelle_choisie`]
    /// (ECHELLE-1, fiche 121). Tout ce qui dessine la chrome et tout ce qui y reçoit un clic la
    /// lit — jamais le canevas.
    pub scale_factor: f32,
    /// **L'échelle que l'utilisateur a choisie**, en pour cent — un cran de
    /// [`crate::interactions::echelle::CRANS`].
    pub echelle_choisie: u16,
    /// Le fond de la minimap, déjà dessiné (voir [`MinimapCache`]).
    pub minimap_cache: Option<MinimapCache>,
    /// Sa taille choisie, quand elle se montre, et ce qu'on en voit à cette image.
    pub minicarte: minimap::Reglee,
    /// Ce qu'on essaie sur cet appareil (fiche 715).
    pub essais: crate::essais::Essais,
    /// La barre et les onglets, déjà dessinés (voir [`bande::BandeCache`]).
    pub bande_cache: Option<bande::BandeCache>,
    /// Le fil d'Ariane, déjà dessiné (voir [`breadcrumb::ArianeCache`]).
    pub ariane_cache: Option<breadcrumb::ArianeCache>,
    /// Ce qu'on est en train de faire aux onglets : les renommer, les glisser (BOARDS-1).
    pub onglets: onglets::EtatDesOnglets,
    /// **Le coude sous le clic droit**, que le menu propose de retirer (COUDE-1).
    pub coude_vise: Option<CoudeVise>,
    /// Les « + » du nœud choisi, tels que l'image les montre et que la main les prend (fiche 666).
    pub plus: Vec<glucose_core::plus::Plus>,
    /// Le geste que le menu a armé sur les photos choisies (fiche 654).
    pub geste_de_photo: Option<crate::interactions::geste_de_photo::Arme>,
    /// On a déjà dit, depuis le lancement, qu'une photo recadrée reste entière chez les autres.
    pub photo_entiere_dite: bool,
    /// Le script choisi a-t-il un ancien à montrer ? Lu sur ce poste à l'ouverture du menu (fiche 486).
    pub ancien_du_script: bool,
    pub script_a_son_fichier: bool,
    /// Y a-t-il de quoi coller ? Demandé à l'ouverture du menu ; `None`, le système ne le dit pas sans qu'on le lise.
    pub a_coller: Option<bool>,
    /// **Le mode de la fenêtre** (FENETRE-1, fiche 120) : normale, plein écran, ou référence —
    /// sans cadre, sans interface, toujours devant (fiche 51 § 5).
    pub fenetre: fenetre::ModeDeFenetre,
    /// **Le mode zen** (`Maj+F11`, ZEN-1, fiche 115) : plus aucune interface, la fenêtre telle qu'elle
    /// est ; « ZEN · Maj+F11 » en haut à droite le referme.
    pub zen: bool,
    /// **La porte aux IA publiques est ouverte** (fiche 116) : « Collaborer » s'allume.
    pub porte_ouverte: bool,
    /// **Combien d'agents attendent sa réponse** (« Plus tard ») : un petit nombre sur « Collaborer », à part de la porte ouverte (qui l'allume).
    pub agent_attend: usize,
    /// **Le témoin du partage** (SYNCHRO-1) : rien hors d'un canevas partagé.
    pub synchro: Option<Synchro>,
    /// **La ligne de la mise à jour** (🐞 189) : une version à installer, ou l'échec de la
    /// vérification ; rien quand tout est à jour.
    pub mise_a_jour: Option<ligne_de_mise_a_jour::Ligne>,
    /// La barre sur le côté, quand elle ne tient plus en haut (fiche 55), et son dessin gardé.
    pub rail: rail::Rail,
    pub rail_cache: Option<rail::RailCache>,
    /// **L'interface neuve**, allumée (fiche 708) : la barre en bas, deux coins en haut. Éteinte, rien.
    pub neuve: Option<neuve::Neuve>,
    /// Les languettes des rideaux, quand l'application en montre (RIDEAU-2).
    pub rideaux: Option<rideaux::Rideaux>,
    pub rideaux_cache: Option<rideaux::RideauxCache>,
    /// La bulle de la languette survolée (🐞 85).
    pub infobulle_cache: Option<rideaux::infobulle::InfobulleCache>,
    /// Le bouton muet que la souris survole, et sa bulle (fiche 523).
    pub nom_du_bouton: nom_du_bouton::NomDuBouton,
    /// L'autre espace, vivant, dans la bande (fiche 277, chantier B).
    pub bande_vivante: bande_vivante::BandeVivante,
    /// Le bord de la bande tenu : la part suit la main, le noyau la reçoit au relâchement.
    pub bande_tenue: bool,
    rideaux_vus: Option<rideaux::Vu>,
    /// **Le propriétaire du rideau où l'on est, quand lui seul y écrit** : les outils qui posent sont éteints.
    pub montre_par: Option<String>,
    /// **Le rideau où l'on est attend d'être repris** : il ne se lit plus que.
    pub reprise_attendue: bool,
    /// Les étirées arrêtées par un mur, lues une fois par version (l'avertissement).
    pub arrets: Option<arret::Vus>,
    /// Le rideau que la bande montre, par membrane, quand un onglet l'a choisi (🐞 88) : un regard.
    pub rideaux_choisis: std::collections::HashMap<String, String>,
    /// Ce que le système réserve au bord de l'écran, et le clavier (BORD-1, fiche 57).
    pub marges: crate::plateforme::marges::Marges,
}

pub const WELCOME_TOAST: &str = "Bienvenue dans Glucose !";

/// `new` ne prend aucun argument : `Default` est donc exactement le même constructeur.
/// Le déclarer évite qu'un appelant générique ait à connaître le nom `new`.
impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}

impl UiState {
    /// **Retient ce que l'image entière montre de la main** (LIEN-1, LIEN-4) : le nœud survolé et
    /// la souris auxquels chaque lien vient d'être refait. Une région repeinte n'en refait que
    /// quelques-uns : elle ne les retient pas.
    pub(crate) fn retenir_la_main_des_liens(&mut self, scene: &crate::params::SceneOverlay<'_>) {
        self.survole_des_liens = scene.survole.map(str::to_owned);
        self.souris_des_liens = scene.souris;
    }

    /// Un état d'interface **neutre** : aucun message affiché, aucune horloge en marche.
    ///
    /// # Pourquoi le toast de bienvenue n'est plus ici
    ///
    /// Il y était, et il rendait le rendu **non déterministe** : un toast porte un `Instant` de
    /// naissance et une opacité qui en dépend, donc deux frames de la même scène ne donnaient
    /// pas les mêmes pixels — environ sept mille par frame. Rien ne le voyait, parce que rien
    /// ne comparait jamais deux frames ; c'est le banc de capture qui l'a trouvé, le jour même
    /// où il a existé.
    ///
    /// Au-delà de la mesure, un constructeur d'état ne devrait pas déclencher une notification :
    /// « quel est l'état de l'interface » et « que vient-il de se passer » sont deux questions
    /// différentes. Le mot d'accueil est donc posé par [`crate::app::GlucoseApp::new`], là où le
    /// démarrage a lieu.
    pub fn new() -> Self {
        Self {
            active_tool: ActiveTool::Select,
            objets: Default::default(),
            clavier: crate::commandes::clavier_de_glucose().0,
            origine_du_groupe: glucose_core::groupe::Origine::Commune,
            smart_align: true,
            cadre_maison: false,
            fenetre_agrandie: false,
            survol: bande::Survol::default(),
            fleche_survolee: None,
            noeud_survole: None,
            survole_des_liens: None,
            souris_des_liens: None,
            appui_dans_la_fenetre: None,
            noeud_pressenti: None,
            depart: None,
            placement: Default::default(),
            zones: Default::default(),
            storyboard: Default::default(),
            lecture: None,
            ancrage: None,
            roue: None,
            pages: Vec::new(),
            frise: None,
            current_toast: None,
            rangement: None,
            suppression: None,
            context_menu_at: None,
            menu_au_doigt: false,
            a_coller: None,
            au_doigt: false,
            au_passe: false,
            coller: None,
            question: None,
            texte_lu: String::new(),
            molette_de_la_palette: Default::default(),
            derniere_recherche: None,
            allumage: None,
            index_de_recherche: Default::default(),
            documents_ranges: cfg!(target_os = "android"),
            fermer_la_fenetre: false,
            scale_factor: 1.0,
            echelle_choisie: 100,
            minimap_cache: None,
            minicarte: Default::default(),
            essais: Default::default(),
            bande_cache: None,
            ariane_cache: None,
            onglets: onglets::EtatDesOnglets::default(),
            coude_vise: None,
            plus: Vec::new(),
            geste_de_photo: None,
            photo_entiere_dite: false,
            ancien_du_script: false,
            script_a_son_fichier: false,
            fenetre: fenetre::ModeDeFenetre::Normale,
            zen: false,
            porte_ouverte: false,
            agent_attend: 0,
            synchro: None,
            mise_a_jour: None,
            rail: rail::Rail::default(),
            rail_cache: None,
            neuve: None,
            rideaux: None,
            rideaux_cache: None,
            infobulle_cache: None,
            nom_du_bouton: Default::default(),
            bande_vivante: Default::default(),
            bande_tenue: false,
            rideaux_vus: None,
            montre_par: None,
            reprise_attendue: false,
            arrets: None,
            rideaux_choisis: Default::default(),
            marges: Default::default(),
        }
    }

    #[inline]
    pub fn scale(&self) -> f32 {
        crate::theme::clamp_ui_scale(self.scale_factor)
    }

    /// **La barre du haut descend jusque sous la barre d'état** (BORD-1) : son fond la couvre,
    /// ses boutons se posent dessous ([`Self::marge_du_haut`]). Tout ce qui se mesure sur elle —
    /// les onglets, le canevas — glisse d'autant, sans rien savoir des marges.
    #[inline]
    pub fn topbar_height(&self) -> f32 {
        let barre = match self.neuve {
            Some(_) => 0.0,
            None => self.rail.barre(),
        };
        self.chrome() * (self.marges.haut + barre * TOPBAR_HEIGHT * self.scale())
    }

    /// Ce que la barre d'état prend en haut de la barre : ses boutons commencent dessous.
    #[inline]
    pub fn marge_du_haut(&self) -> f32 {
        self.chrome() * self.marges.haut
    }

    #[inline]
    pub fn tabs_height(&self) -> f32 {
        let haut = match self.neuve_etroite() {
            true => neuve::HAUT_ETROIT,
            false => TABS_HEIGHT,
        };
        self.chrome() * haut * self.scale()
    }

    #[inline]
    pub fn header_height(&self) -> f32 {
        self.topbar_height() + self.tabs_height()
    }

    /// **L'interface est-elle cachée ?** En mode référence (fiche 51 § 5), en mode zen (ZEN-1,
    /// fiche 115), et pendant une lecture (fiche 67) : ni bande, ni panneaux, ni barre d'action —
    /// le canevas seul. Un seul
    /// prédicat, que la bande, les panneaux, les clics et le dessin lisent.
    #[inline]
    pub fn en_reference(&self) -> bool {
        self.fenetre == fenetre::ModeDeFenetre::Reference
    }

    pub fn sans_interface(&self) -> bool {
        self.en_reference() || self.zen || self.lecture.is_some()
    }

    /// La bande existe-t-elle ? Zéro sans interface : tout ce qui se mesure sur elle — le
    /// canevas, les clics, les panneaux — la voit disparaître d'un même nombre.
    #[inline]
    fn chrome(&self) -> f32 {
        if self.sans_interface() {
            0.0
        } else {
            1.0
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.current_toast = Some(Toast::new(msg));
    }

    /// **Un message de plus, sans effacer celui qui est là** : au lancement, ses raccourcis et
    /// son thème peuvent avoir chacun une faute à dire, et un seul message s'affiche à la fois.
    pub fn ajouter_au_toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        match self.current_toast.take() {
            Some(la) => {
                self.current_toast = Some(Toast {
                    alerte: la.alerte,
                    ..Toast::a_lire(toast::a_la_suite(&la.message, &msg))
                })
            }
            None => self.show_toast(msg),
        }
    }

    /// **Un message qui demande d'être lu**, plus long à l'écran (MOTEUR-1).
    pub fn show_toast_a_lire(&mut self, msg: impl Into<String>) {
        self.current_toast = Some(Toast::a_lire(msg));
    }

    /// Le message du toast affiché, s'il y en a un — ce que les tests lisent.
    #[cfg(test)]
    pub fn toast_message(&self) -> Option<&str> {
        self.current_toast.as_ref().map(|t| t.message.as_str())
    }
}

/// Ce que dit Trans-domaines tant que sa fonction est en recherche (demande du 15/10 :
/// « j'ai une intention, mais je n'ai pas fini mon raisonnement sur ce que j'entends par
/// domaine ») — un bouton ne fait jamais semblant (R1, fiche 71).
pub const NOT_YET_TRANS_DOMAINES: &str = "Trans-domaines : bientôt — en recherche";

/// **La chrome permanente, par la voie processeur** : chaque morceau composé dans le tampon,
/// dans l'ordre que [`chrome::parcourir`] dit — le même que la carte pose (CHROME-1).
pub fn render_ui(
    pixmap: &mut PixmapMut,
    store: &Store,
    ui: &mut UiState,
    kit: (&Typography, &Theme, &crate::renderer::sens::SensDesTextes),
    pointer: Pointer,
) {
    let taille = (pixmap.width() as f32, pixmap.height() as f32);
    chrome::parcourir(store, ui, kit, (taille, pointer), |morceau| {
        morceau.poser(pixmap)
    });
}

/// Détecte si un clic souris se situe sur l'interface et retourne l'action associée
pub fn handle_ui_click(
    x: f32,
    y: f32,
    screen_w: f32,
    screen_h: f32,
    store: &Store,
    ui: &mut UiState,
    typo: &Typography,
) -> Option<UiAction> {
    if ui.sans_interface() {
        return None;
    }
    let topbar_h = ui.topbar_height();
    let header_h = ui.header_height();
    let s = ui.scale();
    if let Some(action) = rideaux::clic((x, y), (screen_w, screen_h), ui) {
        return Some(action);
    }
    if let Some(mur) = arret::clic((x, y), store, ui, typo) {
        return Some(UiAction::VolerVersLeMur(mur));
    }
    if let Some(action) = rail::clic((x, y), (screen_w, screen_h), ui, typo) {
        return Some(action);
    }

    if y < topbar_h && ui.neuve.is_none() {
        let img_count = store.nombre_d_images();
        let layout = layout_topbar(screen_w, ui, typo, img_count);
        // Le mot « GLUCOSE » : de la marge au premier bouton, il ouvre les réglages.
        let premier = layout.buttons.first().map_or(0.0, |b| b.x);
        if x < premier {
            return Some(UiAction::Reglages);
        }
        for btn in layout.buttons {
            if x >= btn.x && x < btn.x + btn.w && y >= btn.y && y < btn.y + btn.h {
                return boutons::effet_du_bouton(ui, btn.action);
            }
        }
    } else if y >= topbar_h && y < header_h {
        // Le témoin du partage dit sa phrase entière (🐞 198) ; la ligne de la mise à jour, à
        // sa gauche, couvre les onglets qui iraient jusque-là (🐞 189).
        let bout = onglets::bout(store, ui, typo, screen_w);
        let bord = bout.bord_du_temoin(screen_w);
        if let Some(synchro) = ui.synchro.filter(|_| x >= bord) {
            return Some(UiAction::DireLeTemoin(synchro));
        }
        let touchable =
            (ui.mise_a_jour.as_ref()).is_some_and(ligne_de_mise_a_jour::Ligne::touchable);
        if touchable && bout.ligne.is_some_and(|l| l.sous((x, y))) {
            return Some(UiAction::MiseAJour);
        }
        // Les onglets : la même géométrie que le dessin (loi L4).
        return onglets::cible(&layout_tabs(store, ui, typo, screen_w), x, y).map(|c| match c {
            onglets::CibleOnglet::Onglet(id) => UiAction::SelectBoard(id),
            onglets::CibleOnglet::Fermer(id) => UiAction::CloseBoard(id),
            onglets::CibleOnglet::Liste => UiAction::ListeDesOnglets,
            onglets::CibleOnglet::Plus => UiAction::AddBoard,
        });
    } else if let Some((wx, wy)) = point_minimap(
        store,
        x,
        y,
        (screen_w, screen_h),
        (s, ui.ecran_visible((screen_w, screen_h))),
    ) {
        return Some(UiAction::MinimapPan(wx, wy));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typography::Typography;
    use crate::ui::boutons::{ACTION_LABEL_FONT, ACTION_LABEL_PAD_RIGHT, ACTION_LABEL_X};
    use std::time::{Duration, Instant};

    /// Fiche 06 § 9 et § 10 — minimap 180 × 120 à 12 px des bords ; barre d'outils 44 px,
    /// onglets 34 px, boutons d'outil 30 × 30.
    #[test]
    fn test_the_chrome_metrics_are_those_of_the_spec() {
        assert_eq!(TOPBAR_HEIGHT, 44.0);
        assert_eq!(TABS_HEIGHT, 34.0);
        let ui = UiState::new();
        let typo = Typography::new();
        let layout = layout_topbar(1440.0, &ui, &typo, 0);
        let tool = layout
            .buttons
            .iter()
            .find(|b| matches!(b.action, UiAction::SelectTool(_)))
            .expect("un outil");
        assert_eq!((tool.w, tool.h), (30.0, 30.0));
        let store = Store::new("m");
        let mm = layout_minimap(
            &store,
            1440.0,
            900.0,
            1.0,
            crate::ui::visible::Visible::nu((1440.0, 900.0)),
        )
        .expect("la minimap");
        assert_eq!((mm.mm_w, mm.mm_h), (180.0, 120.0));
        assert_eq!(
            (mm.mm_x + mm.mm_w, mm.mm_y + mm.mm_h),
            (1440.0 - 12.0, 900.0 - 12.0)
        );
    }

    #[test]
    fn test_topbar_no_overlap_across_all_resolutions() {
        let ui = UiState::new();
        let typo = Typography::new();
        let test_widths = [640.0, 800.0, 1024.0, 1280.0, 1440.0, 1920.0, 2560.0, 3840.0];

        for width in test_widths {
            let layout = layout_topbar(width, &ui, &typo, 5);
            assert!(
                !layout.buttons.is_empty(),
                "Buttons should not be empty for width {}",
                width
            );

            // Vérifier que chaque bouton a une largeur et hauteur positive
            for btn in &layout.buttons {
                assert!(
                    btn.w > 0.0,
                    "Button width must be positive for width {}",
                    width
                );
                assert!(
                    btn.h > 0.0,
                    "Button height must be positive for width {}",
                    width
                );
            }

            // Vérifier qu'aucun bouton ne se chevauche
            for i in 0..layout.buttons.len() {
                for j in (i + 1)..layout.buttons.len() {
                    let b1 = &layout.buttons[i];
                    let b2 = &layout.buttons[j];
                    let overlap_x = b1.x < (b2.x + b2.w) && (b1.x + b1.w) > b2.x;
                    let overlap_y = b1.y < (b2.y + b2.h) && (b1.y + b1.h) > b2.y;
                    assert!(
                        !(overlap_x && overlap_y),
                        "Collision detected at screen width {} between button {} and button {} (b1: [{}, {}], b2: [{}, {}])",
                        width, i, j, b1.x, b1.x + b1.w, b2.x, b2.x + b2.w
                    );
                }
            }
        }
    }

    /// R-51 — le libellé d'un bouton d'action tient dans son cadre, en gras comme en maigre.
    #[test]
    fn test_topbar_labels_fit_inside_their_buttons_whatever_the_weight() {
        let ui = UiState::new();
        let typo = Typography::new();
        for width in [1440.0, 1920.0] {
            let layout = layout_topbar(width, &ui, &typo, 0);
            for btn in layout.buttons.iter().filter(|b| !b.label.is_empty()) {
                // La topbar n'écrit qu'en maigre et en gras : l'italique et la chasse fixe
                // appartiennent au contenu, pas à la chrome.
                for face in [
                    crate::typography::Face::Regular,
                    crate::typography::Face::Bold,
                ] {
                    let (text_w, _) =
                        typo.measure_text(btn.label, ACTION_LABEL_FONT * ui.scale(), face);
                    let right_edge = ACTION_LABEL_X * ui.scale() + text_w;
                    assert!(
                        right_edge <= btn.w - ACTION_LABEL_PAD_RIGHT * ui.scale() + 0.01,
                        "« {} » ({face:?}) finit a {right_edge:.1} px dans un bouton de {:.1} px",
                        btn.label,
                        btn.w
                    );
                }
            }
        }
    }

    #[test]
    fn test_topbar_responsive_collapse() {
        let ui = UiState::new();
        let typo = Typography::new();

        let mots = |largeur: f32| -> Vec<&str> {
            let barre = layout_topbar(largeur, &ui, &typo, 2);
            let muets = barre.buttons.iter().filter(|b| b.label.is_empty());
            assert!(muets.into_iter().all(|b| b.w == 30.0), "un muet est carré");
            (barre.buttons.iter().map(|b| b.label))
                .filter(|l| !l.is_empty())
                .collect()
        };
        // Une fenêtre qui rétrécit perd ses mots un par un, jamais deux d'un coup, et ne finit qu'en icônes.
        let mut avant = mots(3000.0);
        assert_eq!(avant.len(), 13, "{avant:?}");
        let mut cedes = Vec::new();
        for largeur in (600..3000).rev() {
            let ici = mots(largeur as f32);
            assert!(
                avant.len() - ici.len() <= 1,
                "à {largeur} : {avant:?} {ici:?}"
            );
            assert!(ici.iter().all(|m| avant.contains(m)), "un mot revient");
            cedes.extend(avant.iter().filter(|m| !ici.contains(m)).copied());
            avant = ici;
        }
        assert!(avant.is_empty(), "{avant:?}");
        // Ce qui n'existe pas encore se tait le premier ; les deux qui se ressemblent, les derniers.
        assert_eq!(cedes[0], "Trans-domaines", "{cedes:?}");
        assert_eq!(cedes[11..], ["Trier", "Ranger"], "{cedes:?}");

        // Sur son écran (2 560 pixels à 150 % : 1 707 de large), seul se tait ce qui n'existe pas encore. Un bouton de plus qui
        // ferait taire un autre mot chez lui fait tomber cette épreuve — à trancher, pas à repousser.
        let chez_lui = mots(1707.0);
        assert!(chez_lui.len() >= 12, "{chez_lui:?}");
        assert!(chez_lui.contains(&"Domaines"));
    }

    #[test]
    fn test_click_tabs_selects_correct_board() {
        let mut store = Store::new("Tabs Test");
        let b1 = store.project.active_board_id.clone();
        let b2 = store.add_board("Very Long Custom Board Name That Could Shift Layout");
        let b3 = store.add_board("Short");
        let b4 = store.add_board("Board 4");

        let mut ui = UiState::new();
        let typo = Typography::new();

        // Tester en activant tour à tour chaque onglet pour prouver l'absence de dérive (R-07)
        for target_id in [&b1, &b2, &b3, &b4] {
            store.set_active_board_id(target_id);

            let tabs = layout_tabs(&store, &ui, &typo, 1440.0);
            assert_eq!(tabs.len(), 5); // 4 boards + 1 bouton '+'

            for tab in &tabs {
                let click_x = tab.x + tab.width / 2.0;
                let click_y = tab.y + tab.height / 2.0;

                let action =
                    handle_ui_click(click_x, click_y, 1440.0, 900.0, &store, &mut ui, &typo);
                if tab.bouton == onglets::Bouton::Plus {
                    assert_eq!(action, Some(UiAction::AddBoard));
                } else {
                    assert_eq!(action, Some(UiAction::SelectBoard(tab.board_id.clone())));
                }
            }
        }
    }

    #[test]
    fn test_minimap_click_returns_minimap_pan() {
        let mut store = Store::new("Minimap Test");
        let bid = store.project.active_board_id.clone();
        let img = glucose_core::types::BoardImage::new("img1", 500.0, 300.0, 400.0, 300.0);
        store.add_image(&bid, img);

        let mut ui = UiState::new();
        let typo = Typography::new();

        let mb = layout_minimap(
            &store,
            1440.0,
            900.0,
            ui.scale(),
            ui.ecran_visible((1440.0, 900.0)),
        )
        .expect("Minimap should have valid layout");

        // Clic au centre de la minimap
        let click_x = mb.mm_x + mb.mm_w / 2.0;
        let click_y = mb.mm_y + mb.mm_h / 2.0;

        let action = handle_ui_click(click_x, click_y, 1440.0, 900.0, &store, &mut ui, &typo);
        assert!(
            matches!(action, Some(UiAction::MinimapPan(..))),
            "Minimap click must produce MinimapPan action"
        );
    }

    #[test]
    fn test_ui_dpi_scaling_and_hit_testing_at_150_percent() {
        let mut store = Store::new("DPI Test");
        let b1 = store.project.active_board_id.clone();
        let b2 = store.add_board("Scaled Board");
        store.set_active_board_id(&b2);

        let mut ui = UiState::new();
        ui.scale_factor = 1.5;
        let typo = Typography::new();

        // 1. Topbar à 150 %
        assert_eq!(ui.topbar_height(), 44.0 * 1.5);
        assert_eq!(ui.tabs_height(), 34.0 * 1.5);
        assert_eq!(ui.header_height(), 78.0 * 1.5);

        let layout = layout_topbar(1920.0, &ui, &typo, 1);
        let first_tool = &layout.buttons[0];
        assert_eq!(first_tool.w, 30.0 * 1.5);
        assert_eq!(first_tool.h, 30.0 * 1.5);

        // Clic sur l'outil Pan à 150 %
        let pan_btn = &layout.buttons[1];
        let click_pan_x = pan_btn.x + pan_btn.w / 2.0;
        let click_pan_y = pan_btn.y + pan_btn.h / 2.0;
        let act = handle_ui_click(
            click_pan_x,
            click_pan_y,
            1920.0,
            1080.0,
            &store,
            &mut ui,
            &typo,
        );
        assert_eq!(act, Some(UiAction::SelectTool(ActiveTool::Pan)));

        // 2. Tabs à 150 %
        let tabs = layout_tabs(&store, &ui, &typo, 1920.0);
        assert_eq!(tabs.len(), 3); // b1, b2, plus
        let first_tab = &tabs[0];
        assert_eq!(first_tab.height, 34.0 * 1.5);
        assert_eq!(first_tab.y, 44.0 * 1.5);

        // Clic sur le premier onglet (b1)
        let click_tab_x = first_tab.x + first_tab.width / 2.0;
        let click_tab_y = first_tab.y + first_tab.height / 2.0;
        let tab_act = handle_ui_click(
            click_tab_x,
            click_tab_y,
            1920.0,
            1080.0,
            &store,
            &mut ui,
            &typo,
        );
        assert_eq!(tab_act, Some(UiAction::SelectBoard(b1)));

        // 3. Minimap à 150 %
        let mb = layout_minimap(
            &store,
            1920.0,
            1080.0,
            ui.scale(),
            ui.ecran_visible((1920.0, 1080.0)),
        )
        .expect("Minimap valid layout");
        assert_eq!(mb.mm_w, 180.0 * 1.5);
        assert_eq!(mb.mm_h, 120.0 * 1.5);

        let mm_click_x = mb.mm_x + mb.mm_w / 2.0;
        let mm_click_y = mb.mm_y + mb.mm_h / 2.0;
        let mm_act = handle_ui_click(
            mm_click_x, mm_click_y, 1920.0, 1080.0, &store, &mut ui, &typo,
        );
        assert!(matches!(mm_act, Some(UiAction::MinimapPan(..))));
    }

    #[test]
    fn test_toast_alpha_phases_and_plateau() {
        let toast = Toast::new("Test Toast");
        let base_instant = Instant::now();

        // 1. Début du fondu entrant (0 ms)
        toast.montre_depuis.set(Some(base_instant));
        assert_eq!(toast.alpha(), 0.0);

        // Fiche 07 § 1 : 2 400 ms de vie, 180 ms d'apparition.
        assert_eq!(Toast::DURATION_MS, 2400);
        assert_eq!(Toast::FADE_IN_MS, 180.0);

        // 2. Mi-course du fondu entrant (90 ms / 180 ms)
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(90)));
        assert!((toast.alpha() - 0.5).abs() < 0.05);

        // 3. Fin du fondu entrant (180 ms)
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(180)));
        assert_eq!(toast.alpha(), 1.0);

        // 4. Plateau statique où aucun repaint n'est requis (1000 ms) : le toast demande
        // à dormir exactement jusqu'au début du fondu sortant.
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(1000)));
        assert_eq!(toast.alpha(), 1.0);
        assert_eq!(toast.repaint_need(), ToastRepaint::Sleep(1000));
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(90)));
        assert_eq!(
            toast.repaint_need(),
            ToastRepaint::Redraw,
            "en plein fondu entrant"
        );
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(2200)));
        assert_eq!(
            toast.repaint_need(),
            ToastRepaint::Redraw,
            "en plein fondu sortant"
        );
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(2400)));
        assert_eq!(toast.repaint_need(), ToastRepaint::Gone);

        // 5. Début du fondu sortant (2000 ms = 2400 - 400)
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(2000)));
        assert_eq!(toast.alpha(), 1.0);

        // 6. Mi-course du fondu sortant (2200 ms = 2400 - 200)
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(2200)));
        assert!((toast.alpha() - 0.5).abs() < 0.05);

        // 7. Expiration (>= 2400 ms)
        toast
            .montre_depuis
            .set(Some(base_instant - Duration::from_millis(2400)));
        assert_eq!(toast.alpha(), 0.0);
        assert!(toast.is_expired());
    }
}
