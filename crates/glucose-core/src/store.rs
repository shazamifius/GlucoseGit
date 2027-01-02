//! State Store, Machine d'État et pile Undo/Redo bornée à [`UNDO_DEPTH`] gestes — 0 dépendance.
//!
//! Architecture Pure Rust std avec Invariants UNDO-1 :
//! - Navigation transparente (pan, zoom, active board, dossier ne polluent jamais l'undo)
//! - Caméra préservée à travers undo/redo (pas de téléportation)
//! - Transactions live atomiques (begin_live_edit / end_live_edit)
//! - Cascade de suppression miroirs & flèches orphelines
//!
//! # Organisation (R-41 : 500 lignes par fichier)
//!
//! Le `Store` est une seule structure, mais ses méthodes sont réparties par domaine dans des
//! sous-modules. Ce sont des blocs `impl Store` : **l'API publique est strictement identique**
//! à celle du fichier unique d'origine, aucun appelant n'a à changer d'import.
//!
//! | Module | Responsabilité |
//! |---|---|
//! | `ids` | génération d'identifiants (R-22) et chargement de projet |
//! | `navigation` | board actif, viewport, pan/zoom, dossiers (jamais d'undo) |
//! | `selection` | sélection d'images, d'annotations, de dossiers |
//! | `undo` | pile undo/redo, transactions live |
//! | `images` | mutations d'images, déplacement, duplication, suppression |
//! | `annotations` | mutations d'annotations, miroirs, panneaux storyboard |
//! | `boards` | création, renommage et suppression de tableaux |
//! | `folders` | dossiers de canevas et leurs boards enfants |
//! | `catalog` | presets, zones de tableau, métadonnées de projet |
//! | `domains` | catalogue de domaines et pondérations des nœuds (DOM-1..DOM-3) |
//! | `resize` | la boîte d'un nœud, posée par le geste de redimensionnement (RESIZE-1) |
//! | `pousser` | un texte qui grandit pousse sa membrane (TEXT-FIT-2) |
//!
//! # R-35 — Les erreurs ne sont plus silencieuses
//!
//! Les opérations qui peuvent échouer exposent une variante `try_*` rendant un
//! [`crate::error::CoreResult`]. Les méthodes historiques sont conservées comme enveloppes
//! silencieuses et marquées `#[deprecated]` : le chemin de migration est explicite et aucun
//! appelant existant ne casse.

pub mod agents;
mod aligner;
mod allumer;
mod annotations;
pub mod arbre;
mod arret;
pub mod arriver;
pub use arret::Arret;
mod boards;
mod bouts;
mod catalog;
pub mod choix;
pub mod colonnes;
mod contours;
pub mod coupe;
mod dates;
pub(crate) mod domains;
mod double;
pub mod enclos;
pub mod fenetre;
mod folders;
mod garder;
mod glisser;
mod groupe;
mod grouper;
mod histoire_des_choix;
pub use histoire_des_choix::Choisis;
mod ids;
pub(crate) use ids::numeric_suffix;
mod images;
mod importer;
pub mod interdit;
pub mod journal;
mod lecteur;
mod lot;
mod membranes;
pub mod mesurer;
pub mod mettre_en_ordre;
pub mod miroir_disque;
mod navigation;
pub mod noms_de_tableaux;
mod order;
mod ordonner;
pub mod participation;
pub mod poussees;
pub mod pousser;
mod premiers_mots;
pub use premiers_mots::{est_vierge, premiers_mots};
mod ranger;
mod rassembler;
pub mod redresser;
mod relies;
mod retrouver;
pub mod videos;
pub use ordonner::Place as PlaceRangee;
pub use ranger::Rangement;
mod cadre;
mod entree_du_rideau;
mod entrer;
mod etaler;
mod etirer;
mod modes;
mod noeud_voisin;
pub mod passages;
mod perimer;
mod prete;
mod rapatrier;
mod rendre;
mod reprendre;
mod resize;
mod restaurer;
pub use restaurer::Restauration;
pub mod retour;
mod revenir;
mod rideau_ouvert;
pub use rideau_ouvert::{Ouverture, Retenue};
mod rideaux;
pub use rideaux::{PART_MAX, PART_MIN};
mod selection;
pub mod sorties;
pub mod storyboard;
mod textes;
mod undo;
mod voisine;
pub mod zones;

pub use aligner::{Bord, Rangee};
pub use annotations::Reglage;
pub use contours::Entourage;
pub use domains::{cle_de_domaine, lignee_de, DomainPatch};
pub use garder::Garde;
pub use groupe::Depart;
pub use importer::{Homonyme, Reponses, Sujet};
pub use journal::UNDO_DEPTH;
pub use lot::{inventaire, Inventaire, Provenance};
pub use membranes::Emport;
pub use navigation::build_folder_stack;
pub use order::StackMove;
pub use participation::{
    Arrivee, Croisement, Envoi, OngletPerdu, OngletRendu, Participation, PasPerdu, Remis, Retire,
    Sortant, Supprime,
};
pub(crate) use rendre::trouver;
pub use rendre::{le_seul_disparu, Alors, Quoi, Rendu, RienARendre};
pub use revenir::{appartient::BIENVENUE, dernier_a_toucher};
pub use revenir::{CeQueLaSalleGarde, Connu, DAvant, Manquee, Relecture, Revenu, Touches};
pub use selection::Sorte;
pub use voisine::Voisine;

use crate::types::{AssetStore, Project};

#[derive(Debug, Clone)]
pub struct Store {
    pub project: Project,
    pub assets: AssetStore,
    pub selected_image_ids: choix::Choix,
    pub selected_annotation_ids: choix::Choix,
    /// **Les dossiers choisis** (DOSSIER-2, fiche 130) : une liste, comme les photos et les
    /// annotations — un seul dossier, qui effaçait le reste, laissait le rectangle de sélection les
    /// oublier.
    pub selected_folder_ids: choix::Choix,
    /// **Les échelles figées pendant un glisser** (fiche 278) : un nœud tenu est en transit, il
    /// n'appartient à aucune étendue ; le contenu des minimisées garde son échelle sous la main.
    /// Posé à l'appui, levé au lâcher (qui les recalcule d'un coup).
    pub k_fige: Option<std::collections::HashMap<String, f64>>,
    /// **La membrane où l'on est entré** (🐞 229) : un regard, jamais dans le document ni dans le journal,
    /// comme la caméra. Une minimisée s'y montre à sa taille vraie : ce qui dit où l'œil voit un nœud
    /// hors du rendu — la minicarte, [`Store::bornes_vues`] — le lit ici.
    pub focus: Option<String>,
    /// Les membranes parties ou revenues, et de combien a bougé ce qu'elles portaient ([`Store::prendre_les_passages`]).
    passages: Vec<passages::Passage>,
    /// **La membrane où ce qui se pose prend la place d'un nœud parti** ([`Store::poser_chez`]).
    chez: Option<String>,
    pub folder_stack: Vec<(String, String)>,
    /// **La largeur des rideaux de chaque membrane, tirée ici** : un regard, comme la caméra. Son fichier la garde, à côté
    /// des gestes ; la salle d'un canevas partagé ne la reçoit jamais.
    pub largeurs_des_rideaux: crate::persist::histoire::Largeurs,
    /// **La plage que la frise chronologique garde** (ESTOMPE-1, fiche 114) : une lentille sur ce
    /// qu'on regarde, jamais dans le document ni dans le journal — comme la caméra.
    pub temporal_filter: Option<crate::timeline::TemporalFilter>,
    /// **Le domaine regardé** (DOMAINE-1, fiche 115) : l'autre lentille — ce qui ne lui appartient
    /// pas pâlit, selon son poids (`lentille`). Hors du document et du journal, comme la frise.
    pub domaine_regarde: Option<crate::types::Id>,
    /// **Ce qu'un mot cherché allume** ([`Store::allumer`]) : une lentille aussi.
    allumes: Option<crate::lentille::Allumes>,
    /// Les lieux d'où la caméra est partie, pour `Alt+Z` (RETOUR-1, fiche 99).
    pub histoire_de_la_vue: retour::HistoireDeLaVue,
    /// **La fenêtre des liens**, si elle est ouverte (LIEN-3, fiche 102) : un tableau de copies,
    /// montré à la place du tableau actif, à côté du projet — jamais dans le document.
    fenetre_des_liens: Option<fenetre::FenetreDesLiens>,
    /// Le tableau du passé qu'on regarde, et que le présent n'a plus (🐞 404).
    prete: Option<crate::types::Board>,
    /// **Ce que la dernière adoption a ramené dans le monde** (fiche 409) : chaque nœud et ce
    /// qu'il avait de plus loin. La porte qui a adopté le prend et le dit.
    pub ramenes_au_monde: Vec<crate::monde::Ramene>,
    /// **La dernière adoption a-t-elle changé l'état qu'on lui donnait ?** Un rideau raccroché, un sujet disparu, un nœud ou une
    /// caméra ramenés au monde.
    pub remis_d_aplomb: bool,

    /// **La hauteur que chaque texte montre, quand elle n'est pas la sienne** (🐞 203, fiche 442) :
    /// le bureau, qui a les polices, la pose avant chaque ordre d'un agent et la retire après. Ce
    /// qu'un agent lit d'un texte, et ce qu'une pose évite, est alors ce que l'humain voit. Vide
    /// sans polices : la boîte enregistrée.
    pub hauteurs_montrees: std::collections::HashMap<String, f64>,

    /// La clé qu'une photo prend en sortant de son dossier du disque ([`sorties`]).
    pub cles: sorties::Cles,

    /// Pile d'annulation. Voir [`journal`] pour la loi de coût JRN-1.
    pub journal: journal::Journal,
    /// Compteur monotone d'identifiants.
    ///
    /// INVARIANT ID-1 — il est toujours >= au plus grand suffixe numérique présent dans le
    /// projet. C'est ce qui rend `generate_id` O(1) : il n'a plus à vérifier l'absence de
    /// collision (R-22). Le seul point où l'invariant peut être rompu est l'injection d'un
    /// projet venu du disque : [`Store::load_project`] le rétablit par un unique scan.
    pub next_id: u64,
    /// **Le participant d'un canevas partagé** (ID-2, fiche 116 § 8) : sa marque entre dans chaque
    /// identifiant qu'il crée (`txt-k3f9-44`). Deux participants qui créent au même instant ne donnent
    /// jamais le même nom — que l'application par le nom (PARTAGE-1) confondrait. Seul, aucune.
    pub participant: Option<String>,
    /// **Le canevas partagé auquel on participe** (CLIENT-1, fiche 117) : ses gestes en attente, sa
    /// pile par le nom, ce qui part et ce qui arrive. Seul, rien.
    pub partage: Option<participation::Participation>,
    pub version: u64,
    /// **L'identité du document chargé** (fiche 80) : un agent range sous elle ce qu'il en a vu.
    /// L'instant du chargement par défaut — deux documents ne la partagent jamais ; l'application
    /// la remplace par le chemin du fichier quand le document en vient, pour qu'elle survive d'une
    /// session à l'autre. Chaque document nomme son premier tableau `main` : sans elle, un agent
    /// prendrait un autre document pour celui qu'il connaît, et ses nœuds absents pour des retraits.
    pub identite: String,
    /// Ce que l'histoire doit rendre ([`participation`], son témoin).
    #[cfg(test)]
    temoin: Option<participation::Temoin>,
    /// **Qui je suis, pour mes rideaux** (PARTAGE-3, 🐞 137) : le propriétaire que portent les
    /// rideaux que je crée (`owner_id`, encore le nom, 🐞 82). Ce qui arrive de la salle ne touche
    /// jamais le tableau de l'un d'eux. Inconnu : tous les rideaux personnels sont protégés.
    pub proprietaire: Option<String>,

    /// **La marque de cet appareil** (PARTAGE-4) : un rideau ouvert la porte dans son nom, et seul cet appareil y écrit. Elle
    /// vit dans son dossier, jamais dans le document : une copie du fichier ailleurs n'en est pas propriétaire. Vide tant
    /// qu'on ne la sait pas : aucun rideau ne s'ouvre.
    pub appareil: String,
    /// **Ce qui rend le nom de mes lettres imprévisible** (PARTAGE-6) : tiré au sort à chaque lancement, jamais écrit ni envoyé.
    pub secret_des_lettres: Option<[u8; 32]>,
    /// Le propriétaire du rideau où un geste vient d'être refusé : ce qu'on dit à qui l'a fait.
    pub rideau_refuse: Option<String>,
    /// Mes rideaux ouverts qui se sont fermés ici sans moi : retirés de chez les autres par un de mes appareils, ou absents de la
    /// salle à mon retour. L'interface le dit, et remet à zéro.
    pub rideaux_refermes: usize,
    /// Ceux d'un autre qui ne partent pas dans une salle neuve : le nom de qui les avait ouverts, un par rideau.
    pub rideaux_laisses: Vec<String>,
    /// Pourquoi un pas de ma pile n'a pas rouvert un rideau : l'interface le dit, et l'efface.
    pub rideau_retenu: Option<Retenue>,
    /// **Mes rideaux ouverts que j'ai retirés avec leur membrane**, par leur nom : sur le disque de cet appareil,
    /// jamais dans le document. Sans lui, au retour, un rideau retiré se confond avec un que ce fichier n'a jamais eu.
    pub rideaux_retires: std::collections::BTreeSet<String>,
    /// Le geste en cours a l'accord de retirer un rideau ouvert depuis un autre appareil du même propriétaire.
    emporte: bool,
    /// Le retour dans la salle pose ici ce que d'autres ont écrit dans leurs rideaux.
    revient: bool,

    /// Les bornes du contenu, gardées d'une image à l'autre (invariant BORNES-1, documenté
    /// sur [`Store::content_bounds`]). Mutabilité intérieure : répondre vite à une question
    /// de lecture ne doit pas obliger l'appelant à tenir le document en écriture. Le moteur
    /// est strictement mono-thread (R-40), donc le `RefCell` ne coûte qu'un drapeau.
    bornes: std::cell::RefCell<navigation::BornesDuContenu>,

    /// Le cadre du groupe, gardé tant que ni le document ni la sélection ne changent (fiche 53
    /// § 10) : le dessin et le clic le lisent à chaque image.
    groupe: std::cell::RefCell<groupe::CadreGarde>,

    /// Ce que les membranes donnent du domaine regardé (🐞 544) : chaque nœud dessiné le demande.
    donnes: std::cell::RefCell<crate::lentille::Gardee>,

    /// Le glisser en cours, s'il y en a un : ce qu'il emporte et d'où chaque chose part
    /// (GLISSER-1).
    glisser: Option<glisser::Glisser>,

    /// Les pas de la sélection, pour `Ctrl+Z` (CHOIX-2, fiche 294) : hors du document et du journal.
    histoire_des_choix: histoire_des_choix::HistoireDesChoix,

    /// Qui a poussé qui, d'où, jusqu'où : de quoi rendre leur place aux poussés ([`poussees`]).
    poussees: poussees::Poussees,

    /// **Les étirées arrêtées par un mur, à cette version** (fiche 314) : `(tableau, membrane)`.
    /// La reprise naît du passage de « arrêtée » à « libre » ([`arret`]), pas d'un état.
    arretees: Option<(u64, Vec<(String, String)>)>,
}

impl Store {
    pub fn new(project_name: impl Into<String>) -> Self {
        Self {
            project: Project::new(project_name),
            assets: AssetStore::new(),
            selected_image_ids: choix::Choix::default(),
            selected_annotation_ids: choix::Choix::default(),
            selected_folder_ids: choix::Choix::default(),
            k_fige: None,
            focus: None,
            passages: Vec::new(),
            chez: None,
            folder_stack: Vec::new(),
            largeurs_des_rideaux: crate::persist::histoire::Largeurs::new(),
            temporal_filter: None,
            domaine_regarde: None,
            allumes: None,
            cles: sorties::Cles::default(),
            journal: journal::Journal::new(UNDO_DEPTH),
            #[cfg(test)]
            temoin: None,
            next_id: 1,
            participant: None,
            partage: None,
            version: 1,
            identite: ids::identite_d_instant(),
            proprietaire: None,
            appareil: String::new(),
            secret_des_lettres: None,
            rideau_refuse: None,
            rideaux_refermes: 0,
            rideaux_laisses: Vec::new(),
            rideau_retenu: None,
            rideaux_retires: std::collections::BTreeSet::new(),
            emporte: false,
            revient: false,
            bornes: std::cell::RefCell::default(),
            groupe: std::cell::RefCell::default(),
            donnes: std::cell::RefCell::default(),
            glisser: None,
            poussees: poussees::Poussees::default(),
            arretees: None,
            histoire_des_choix: histoire_des_choix::HistoireDesChoix::default(),
            histoire_de_la_vue: retour::HistoireDeLaVue::default(),
            fenetre_des_liens: None,
            prete: None,
            ramenes_au_monde: Vec::new(),
            remis_d_aplomb: false,
            hauteurs_montrees: std::collections::HashMap::new(),
        }
    }

    /// **Un numéro que nul autre Store n'a jamais porté** (fiche 399 § 4) : les caches du dessin
    /// se règlent sur lui, et le passé de la Time Machine est un second Store dessiné à la place
    /// du présent — deux compteurs à part finiraient par se rencontrer, et une image du présent
    /// servirait dans le passé. Un seul compteur pour tout le programme, qui ne fait que monter.
    pub fn bump_version(&mut self) {
        self.version = prochaine_version();
    }
}

/// Le compteur commun des versions ([`Store::bump_version`]), plus haut que toute version
/// déjà donnée — un Store neuf part de 1.
fn prochaine_version() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static DONNEES: AtomicU64 = AtomicU64::new(2);
    DONNEES.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
#[path = "store/version_tests.rs"]
mod version_tests;
