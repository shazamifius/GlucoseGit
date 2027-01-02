//! **QUESTION-1 — la question que Glucose dessine lui-même** (fiches 56 et 58).
//!
//! # Pourquoi
//!
//! Glucose posait ses questions — un document neuf, un travail non enregistré, une mise à
//! jour, le journal technique — par les dialogues du système (`rfd`). Android n'en a aucun
//! qu'on puisse appeler ainsi (fiche 56). Et sous Windows, une boîte du système **tient la
//! boucle** de Glucose tant qu'elle est ouverte : la fenêtre ne se repeint plus. Posée à
//! l'ouverture, avant la première image — la question du journal technique —, elle laissait
//! une fenêtre noire, la boîte parfois derrière : *« il faut voyager dans le noir total, faire
//! Tab puis Entrée »* (08/10, POPUP-1, fiche 58).
//!
//! La question se dessine donc ici, **partout**, dans le langage de `docs/style.md` — un voile, une
//! carte plate, un filet, du texte, des réponses en rangées de 48 points, la cible d'un doigt.
//! Elle ne **bloque** rien : elle s'affiche, Glucose continue de se dessiner, et la réponse
//! arrive plus tard. Ce qu'elle décide s'exécute alors par sa **suite**
//! ([`crate::interactions::question`]).
//!
//! # Au clavier (POPUP-1)
//!
//! Comme les popups de Blender et le motif de dialogue du W3C : **Entrée** donne la réponse en
//! évidence, cernée d'un filet ([`Question::focus`]) ; **Tab** et les flèches la déplacent ;
//! **Échap** donne « Annuler », la réponse qui ne change rien ([`echappatoire`]). Une question
//! sans « Annuler » — le journal technique — se retire sans réponse : on ne répond jamais à la
//! place de quelqu'un (VUE-1), elle se reposera. Une question que personne n'a demandée s'ouvre
//! sans évidence ([`Question::venue_seule`]).
//!
//! # Ce module est pur
//!
//! Il place ([`placer`]), dit quelle réponse est sous le doigt ([`reponse_sous`]) et dessine
//! ([`dessiner`]) : le dessin et le toucher lisent la même mise en page (loi L4).

use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Transform};

mod boutons;
mod champ;
mod chiffres;
mod clavier;
mod fenetre;
#[cfg(test)]
pub(crate) use fenetre::rangs_montres;
pub mod interrupteurs;
mod lecture;
pub mod pastilles;
mod place;
mod rails;
pub mod retenue;
pub mod tuiles;
mod venue;
pub use champ::fenetre;
pub use clavier::{deplacer_le_focus, echappatoire, evidence_retenue, reponse_en_evidence};

pub use boutons::Precision;
pub use place::{placer, tiennent};
pub use rails::{places_de, rangees_qui_tiennent, Rail};

/// L'écart minimal entre la carte et le bord de l'écran.
const MARGE_ECRAN: f32 = 16.0;
/// La carte ne s'élargit pas au-delà : une ligne plus longue se lit mal.
const LARGEUR_MAX: f32 = 420.0;
/// La marge intérieure de la carte.
const PAD: f32 = 20.0;
/// Le corps du titre, puis celui du texte — ceux des dialogues d'Android.
const TITRE: f32 = 17.0;
const CORPS: f32 = 15.0;
/// L'interligne, en corps.
const INTERLIGNE: f32 = 1.4;
/// Une réponse : la cible d'un doigt (Android, Material), qui convient aussi à la souris.
const BOUTON: f32 = crate::theme::CIBLE_DU_DOIGT;
/// Le rayon des coins, celui du menu et de la barre d'action.
const RAYON: f32 = 6.0;

/// Ce qu'on peut répondre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reponse {
    Oui,
    Non,
    /// **La réponse qui ne change rien** : Échap la donne (POPUP-1).
    Annuler,
    /// Le n-ième élément d'une liste — un document à ouvrir.
    Choix(usize),
    /// **La n-ième rangée d'une liste qui en côtoie d'autres** sous la même suite : son nom dit laquelle.
    De(Famille, usize),
    /// **Faire défiler la liste** de tant de rangées, sans répondre : les rangées « ↑ / ↓ »
    /// de la palette (fiche 72). La question reste posée.
    Defiler(isize),
    /// **Épingler le n-ième document**, ou le détacher (RECENTS-3), sans répondre non plus.
    Epingler(usize),
    /// **Lire la suite d'un texte coupé**, après tant de signes, sans répondre non plus (LIRE-1).
    LireLaSuite(usize),
    /// **Montrer les autres réponses**, à partir de ce rang, sans répondre non plus (LIRE-1).
    Montrer(usize),
    /// **Coller dans le champ vide** ce qui est copié, sans répondre non plus (🐞 445).
    Coller,
}

/// **De quelle liste est cette rangée.** Collaborer en montre plusieurs, à qui une seule suite répond : distinguées
/// par des nombres (« 200 et plus : fermer la porte »), deux ont fini par prendre les mêmes, et « Répondre à
/// Claude » aurait fermé la porte à quelqu'un (fiche 560).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Famille {
    /// Une IA de la porte publique, à retirer.
    IaARetirer,
    /// La même, qui attend de savoir ce qu'elle garde.
    IaARepondre,
    /// L'un des documents ouverts à une IA.
    DocumentDUneIa,
    /// Une adresse refusée qui a redemandé : la laisser demander encore.
    AdresseRefusee,
    /// Un appareil du canevas partagé : lui fermer la porte, la lui rouvrir.
    AppareilAFermer,
    AppareilARouvrir,
    /// Laisser cet appareil brancher une IA, ou le lui retirer.
    IaPermise,
    IaRefusee,
    /// Une membrane à donner à une IA.
    Membrane,
    /// Une IA du canevas partagé, et l'un de ses réglages qui se sont croisés.
    IaDuCanevas,
    /// Une IA de cet appareil, à faire passer par le canevas.
    IaAFairePasser,
    Reglage,
    /// Une fonction de Glucose, sous les textes d'une recherche (fiche 666).
    Fonction,
}

/// **Ce qu'une réponse déclenche** : la suite de la question, que
/// [`crate::interactions::question`] exécute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suite {
    /// « Nouveau document » : oui, il naît (NOUVEAU-1).
    NouveauDocument,
    /// Le journal technique : « oui » l'envoie, « non » l'arrête et l'efface.
    Telemetrie,
    /// Retirer ce document introuvable de la liste des documents (RECENTS-1).
    Oublier(std::path::PathBuf),
    /// Un document reçu d'une autre application, déjà rangé : « oui » l'ouvre.
    OuvrirLeRecu(std::path::PathBuf),
    /// Ce document faisait tomber Glucose : « oui » le rouvre (🐞 590).
    Rouvrir(std::path::PathBuf),
    /// Ce qu'on fait de ce document, après un appui long dans la liste (DOCUMENTS-2).
    Gerer(std::path::PathBuf),
    /// Le renommer, du nom écrit dans le champ.
    Renommer(std::path::PathBuf),
    /// Les documents jetés, au téléphone : où est chacun, dans l'ordre montré (fiche 732).
    Jetes(Vec<std::path::PathBuf>),
    /// Les effacer pour de bon.
    ViderLesJetes,
    /// Le travail non enregistré, quand la fenêtre se ferme ; puis ce qui suit la fermeture
    /// (SAVE-3, POPUP-1).
    Fermer(crate::persist::close::Apres),
    /// Le travail sans nom qu'on quitte ; puis ce qu'on ouvre à sa place (BROUILLON-1).
    Laisser(crate::persist::close::Ensuite),
    /// Une version plus récente : oui, elle se télécharge (fiche 48).
    MiseAJour(crate::mise_a_jour::Proposition),
    /// **Un agent demande à travailler dans Glucose** (AGENTS-1, fiche 75) : son nom, tel qu'il
    /// se présente.
    Agent(String),
    /// Retirer l'accord de tous les agents (fiche 75).
    OublierLesAgents,
    /// **« Collaborer »** : partager ce canevas, le rejoindre, ses codes (fiche 117).
    Collaborer,
    /// À qui ce rideau (son tableau) est ouvert (PARTAGE-4).
    OuvrirMonRideau(String),
    /// Supprimer la sélection de ce tableau, avec le rideau qu'un autre de ses appareils y a ouvert.
    EmporterUnRideau(String),
    /// La fenêtre de la copie de secours en `.md`.
    CopieMd,
    /// La fenêtre « Mises à jour… ».
    MisesAJour,
    /// La fenêtre « Essais » : ce qu'on allume pour voir (fiche 715).
    Essais,
    /// Le grain de leur lumière (fiche 717).
    Grain,
    /// La couleur de la fenêtre allumée (fiche 731).
    Teinte,
    /// La fenêtre « Minicarte… » : sa taille (fiche 455).
    Minicarte,
    /// La fenêtre « Réglages… ».
    Reglages,
    /// Le premier contour d'un canevas partagé : ce qu'il coûte, avant de le poser (fiche 708).
    PremierContour(glucose_core::store::Entourage),
    /// Cette main est-elle celle de la personne ? Et ce qu'on cherchait, pour y revenir.
    CEstMoi { main: u64, cherche: String },
    /// Ce qu'on tapait dans un canevas qui ne se modifie plus : le copier.
    TexteDeloge(String),
    /// Croire les certificats de cet ordinateur ? (fiche 530)
    Certificats,
    /// Essayer l'interface neuve ? Une seule fois (🐞 589).
    InterfaceNeuve,
    /// Où lire les fichiers que nomme un canevas d'Obsidian (fiche 503).
    Canevas,
    /// Un domaine importé porte un nom d'ici : le même sujet ? (fiche 504)
    Sujets,
    /// **Réparer un fichier abîmé ?** (fiche 334)
    Reparer,
    /// **Garder, enregistrer ailleurs ou supprimer cette copie de secours ?** (fiche 455)
    CopieDeSecours(std::path::PathBuf),
    /// **Rejoindre un canevas** par le code écrit dans le champ (REJOINDRE-1).
    Rejoindre,
    /// Ce code est celui de la salle de ce document : y revenir, ou l'ouvrir à part (🐞 402).
    Retrouver(glucose_core::salle::code::Code),
    /// **Son nom et sa couleur** dans un canevas partagé (Q19, IDENTITE-2) : le champ et les
    /// pastilles ; puis, la première fois, le partage ou l'entrée qui attendait.
    Identite(Option<crate::app::collaborer::nommer::Puis>),
    /// La porte aux IA publiques, ouverte ou fermée (fiche 116).
    PortePublique,
    /// **« L'API publique »** : le menu des IA gratuites, et le résultat de l'essai (fiche 128).
    ApiPublique,
    /// La clé d'un fournisseur, écrite dans le champ (fiche 128).
    ClefIa(crate::ia::modeles::Fournisseur),
    /// Retirer l'une des IA qui ont la porte, dans l'ordre de la liste.
    RetirerUneIa,
    /// **Où une IA du nuage travaille** : ce qu'on a déjà choisi pour elle (fiche 560).
    AccordPublic(Box<crate::app::porte_publique::acces::EnCours>),
    /// La porte du canevas partagé, et l'accès de chacune de ses IA (fiche 648).
    PorteDuCanevas(Box<crate::app::porte_publique::canevas::reglages::Page>),
    /// La marque d'une IA sur sa membrane, touchée : son identité.
    UnAcces(String),
    /// Lequel de ses documents reprendre à cette IA : ce qui les reconnaît, dans l'ordre des rangées.
    SesDocuments {
        client: String,
        documents: Vec<String>,
    },
    /// « Signets… » : voler vers l'un, ou en poser un ici (ACCES-1).
    Signets,
    /// Les neuf signets pris : celui qui prend la vue d'ici.
    RemplacerUnSignet,
    /// « Importer un document… » au téléphone : l'un de ces documents rangés (ACCES-1).
    Ajouter(Vec<std::path::PathBuf>),
    /// Exporter sans sélecteur : le format, puis la feuille de partage (PARTAGE-2).
    Exporter,
    /// **L'image à 100 %, ou aux originaux** (fiche 207) : puis elle s'écrit là.
    ExporterEnImage(std::path::PathBuf),
    /// Les photos du SVG ou de la page, à 100 % ou aux originaux (fiche 210), puis l'export.
    ExporterLesPhotos(std::path::PathBuf, crate::persist::export::Format),
    /// **Arrêter l'export en cours** (fiche 208) : oui, il est lâché.
    ArreterLExport,
    /// **Une flèche relie déjà ces deux nœuds** (fiche 149 § 2) : tracer la seconde, ou choisir
    /// l'ancienne.
    FlecheEnDouble {
        board: String,
        source: String,
        cible: String,
        ancienne: String,
    },
    /// Montrer le fichier d'une tuile posée par un autre.
    OuvrirLaTuile(String),
    /// Coller des fichiers rangés sur un autre ordinateur.
    Ailleurs(Box<crate::interactions::clipboard::ailleurs::EnAttente>),
    /// Écrire un script dans son fichier (fiche 486).
    Script(crate::interactions::script_disque::EnAttente),
    /// L'un des textes d'une case du storyboard, écrit dans le champ (STORYBOARD-1, fiche 67).
    EcrireLaCase {
        board: String,
        case: String,
        texte: glucose_core::store::storyboard::Texte,
        /// Le champ où l'on écrit, retenu par son nom (🐞 508) ; rien pour la description.
        champ: Option<glucose_core::store::storyboard::ChampVu>,
    },
    /// **Dater ce qui est choisi** (DATE-1, fiche 113) : le tableau, les nœuds, et ce que le champ
    /// disait quand les ères proposées ont été calculées.
    Dater {
        board: String,
        ids: Vec<String>,
        ecrit: String,
    },
    /// **La palette de commandes** (P4, fiche 72) : son filtre, sa fenêtre, son évidence.
    Palette(crate::commandes::palette::Etat),
    /// **Le nouvel accord de cette commande** (P4, fiche 74) : la touche qu'on frappe le donne ;
    /// les boutons retirent son raccourci, ou rendent celui de Glucose.
    Raccourci(crate::commandes::Commande),
    /// Rendre tous les raccourcis de Glucose, en oubliant ceux de l'utilisateur.
    RetablirLesRaccourcis,
    /// **Le preset choisi** parmi ceux-là (PRESET-2, fiche 219).
    Preset(Vec<String>),
    /// **Le nom du preset qu'on enregistre**, écrit dans le champ (PRESET-3, fiche 220).
    EnregistrerLePreset,
    /// Une étape de l'installation d'un plugin (fiche 258).
    Plugin(crate::app::plugins::Etape),
    /// **Des vidéos déposées** : dans le document, ou à côté (VIDEO-2, fiche 170).
    Videos {
        poses: Vec<crate::interactions::video::Pose>,
    },
    /// **Le nouveau nom de ce dossier** (RENOMMER-1, fiche 120).
    RenommerLeDossier { board: String, id: String },
    /// Le nom d'un champ de ce storyboard — celui qu'on a montré (🐞 508), ou `None` pour en ajouter un (fiches 67
    /// et 68).
    NommerLeChamp {
        board: String,
        storyboard: String,
        champ: Option<glucose_core::store::storyboard::ChampVu>,
    },
    /// Le chemin écrit à la main, là où aucun sélecteur n'a répondu (decisions/23, étape 3).
    Chemin(crate::dialogue::Attente),
}

/// **Un champ de texte** dans une question — le nom d'un document qu'on renomme
/// (DOCUMENTS-2). Le clavier du système y écrit par le miroir (CLAVIER-1) ; la question le
/// dessine.
pub type Champ = crate::interactions::text_entry::TextEntry;

/// **Une question** : son titre, son texte, et ses réponses, dans l'ordre où elles s'affichent
/// — chacune avec son libellé, qui dit ce qu'elle fait.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub titre: String,
    pub texte: String,
    pub choix: Vec<(String, Reponse)>,
    /// **La réponse pressée**, qui ne part que si le bouton se relève dessus (APPUI-1) —
    /// comme un bouton d'Android : un doigt qui glisse ailleurs, ou qui tient jusqu'à l'appui
    /// long, n'a rien répondu. Et le doigt qui ouvre la question depuis un menu ne lui répond
    /// pas en se levant.
    pub sous_le_doigt: Option<Reponse>,
    /// **Une feuille qui monte du bas** (fiche 708), comme tout ce qui s'ouvre au téléphone dans l'interface neuve. Elle prend toute
    /// la hauteur sous la bande, dont voici le bas en pixels : son champ ne bouge pas pendant que la liste change sous lui.
    pub feuille: Option<f32>,
    /// Le champ où l'on écrit, sous le texte, s'il y en a un.
    pub champ: Option<Champ>,
    /// **Ce champ ne prend que des chiffres**, tant exactement ([`Question::suivre_les_chiffres`]).
    pub chiffres: Option<usize>,
    /// Un texte est copié, et ce champ peut le recevoir : vide, il montre « Coller » (🐞 445).
    pub collable: bool,
    /// **Le clavier du système n'en sort qu'au toucher du champ** (RECENTS-2) : au téléphone, la
    /// liste des documents se lit d'abord — sorti dès l'ouverture, le clavier en couvrait la moitié.
    pub clavier_au_toucher: bool,
    /// Les couleurs qu'on choisit, sous le champ, s'il y en a (PASTILLES-1).
    pub pastilles: Option<pastilles::Pastilles>,
    /// **La réponse qu'Entrée donne** (POPUP-1), le rang de l'un des choix, cerné d'un filet :
    /// la première, sauf quand elle détruit — « Supprimer » laisse l'évidence à « Annuler »,
    /// comme le veut le motif de dialogue du W3C.
    pub focus: usize,
    /// **Personne ne l'a demandée** (🐞 433) : elle s'ouvre sans réponse en évidence, et Entrée n'y fait rien tant qu'on
    /// n'en a pas choisi une. Un accord est un geste voulu, jamais la fin d'une phrase tapée pendant qu'elle arrivait.
    pub venue_seule: bool,
    /// **On vient d'en montrer d'autres réponses, du doigt** (🐞 657) : la première qui paraît n'est pas choisie pour autant. Rien
    /// n'est encadré jusqu'aux flèches.
    pub defilee: bool,
    /// **Ce que certaines réponses disent de plus**, à droite de leur nom (RECENTS-1) : le dossier
    /// et l'âge d'un document, en rouge s'il est introuvable.
    pub precisions: Vec<(Reponse, Precision)>,
    /// **Ce que certaines réponses allument** (fiche 715) : leur rangée porte une image et un interrupteur.
    pub interrupteurs: Vec<(Reponse, interrupteurs::Interrupteur)>,
    /// **Une réponse retenue** (fiche 334) : grise, puis rouge après son compte ; muette avant.
    pub retenue: Option<retenue::Retenue>,
    /// **Les réponses éteintes** (fiche 560) : grises et muettes, au doigt comme au clavier, tant qu'il manque
    /// un choix.
    pub eteintes: Vec<Reponse>,
    /// **Ce qui est déjà lu d'un texte coupé** (LIRE-1), en signes, les blancs à part : tourner l'écran recoupe les
    /// lignes, et n'en saute aucune.
    pub lues: usize,
    /// Ce texte a été lu jusqu'au bout.
    pub lu: bool,
    /// Les réponses qui attendent qu'il le soit ([`Suite::engage`]).
    pub apres_lecture: Vec<Reponse>,
    /// **Ce qui était choisi quand elle s'est posée** (🐞 509) : sa réponse se fait sous ce choix-là. Rien : une fenêtre qui se
    /// récrit elle-même, et ne regarde pas ce qui est choisi.
    pub choisis: Option<glucose_core::store::Choisis>,
}

/// Un rectangle de l'écran : gauche, haut, largeur, hauteur.
pub type Rangee = (f32, f32, f32, f32);

/// **La question, placée à l'écran.**
#[derive(Clone, Debug, PartialEq)]
pub struct Placee {
    /// La carte.
    pub carte: (f32, f32, f32, f32),
    /// Chaque ligne du titre, et le haut de son texte.
    pub titre: Vec<(String, f32)>,
    /// Chaque ligne du texte montrée, et le haut de son texte.
    pub texte: Vec<(String, f32)>,
    /// Le texte est coupé : où le toucher, et ce que cela montre (LIRE-1).
    pub suite: Option<(Rangee, Reponse)>,
    /// Il ne tient pas du tout, pas même par morceaux.
    pub cache: bool,
    /// Chaque réponse : sa rangée, son libellé, ce qu'elle répond.
    pub boutons: Vec<(Rangee, String, Reponse)>,
    /// Le champ, s'il y en a un : sa rangée, et ce qu'il porte.
    pub champ: Option<(Rangee, Champ)>,
    /// « Coller », au bout du champ vide.
    pub coller: Option<Rangee>,
    /// Les pastilles, s'il y en a (PASTILLES-1).
    pub pastilles: Option<pastilles::Placees>,
    /// La réponse en évidence (POPUP-1), son rang parmi celles qu'on montre.
    pub focus: usize,
    /// Ce que certaines réponses disent de plus (RECENTS-1).
    pub precisions: Vec<(Reponse, Precision)>,
    pub interrupteurs: Vec<(Reponse, interrupteurs::Interrupteur)>,
    /// La réponse retenue, et la part écoulée de son compte (fiche 334).
    pub retenue: Option<(Reponse, f32)>,
    pub eteintes: Vec<Reponse>,
    /// Les corps du titre et du texte, et le bord gauche du texte.
    pub corps: (f32, f32),
    pub gauche: f32,
}

/// La réponse sous ce point, s'il y en a une ; l'étoile d'un document passe avant lui.
pub fn reponse_sous(p: &Placee, px: f32, py: f32) -> Option<Reponse> {
    let sous = p.boutons.iter().find(|(r, _, _)| dans(*r, px, py));
    sous.and_then(|bouton| tuiles::etoile_sous(p, bouton, px))
        .or_else(|| sous.and_then(|(_, _, reponse)| retenue::libre(p.retenue, *reponse)))
        .filter(|reponse| !p.eteintes.contains(reponse))
        .or_else(|| {
            p.suite
                .filter(|(r, _)| dans(*r, px, py))
                .map(|(_, suite)| suite)
        })
        .or_else(|| sur_coller(p, px, py).then_some(Reponse::Coller))
}

fn sur_coller(p: &Placee, px: f32, py: f32) -> bool {
    p.coller.is_some_and(|r| dans(r, px, py))
}

/// Ce point tombe-t-il là où le champ s'écrit ? « Coller » est un bouton.
pub fn champ_sous(p: &Placee, px: f32, py: f32) -> bool {
    p.champ.as_ref().is_some_and(|(r, _)| dans(*r, px, py)) && !sur_coller(p, px, py)
}

fn dans((x, y, w, h): (f32, f32, f32, f32), px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Ce qui est derrière une question attend sa réponse : l'écran s'assombrit d'autant.
pub const VOILE: f32 = 150.0 / 255.0;

/// **Dessine la question**, devant son voile ([`super::decision`]) : la carte, le texte, les réponses — la
/// première en blanc, les autres en gris ; celle sous le pointeur, éclairée.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    p: &Placee,
    (typo, theme): (&Typography, &Theme),
    pointer: (f32, f32),
    scale: f32,
) {
    let s = crate::theme::clamp_ui_scale(scale);
    // Une feuille va d'un bord à l'autre : son filet n'a pas de côtés. Ils changeaient d'un niveau de gris d'une ligne à l'autre, et
    // la carte recevait le bas vide de la feuille comme un dessin.
    let (x, y, l, h) = p.carte;
    let carte = match x <= 0.0 && x + l >= pixmap.width() as f32 {
        true => (x - s, y, l + 2.0 * s, h),
        false => p.carte,
    };
    remplir(
        pixmap,
        carte,
        RAYON * s,
        theme.bg_panel,
        Some(theme.border_medium),
    );
    let ecrire = |pixmap: &mut PixmapMut, texte: &str, (gauche, haut), style: TextStyle| {
        typo.draw_text(pixmap, texte, gauche, haut, style);
    };
    for (ligne, haut) in &p.titre {
        let style = TextStyle {
            size: p.corps.0,
            color: theme.text_primary,
            face: Face::Bold,
        };
        ecrire(pixmap, ligne, (p.gauche, *haut), style);
    }
    for (rang, (ligne, haut)) in p.texte.iter().enumerate() {
        // La ligne qui se touche se voit.
        let la_suite = p.suite.is_some() && rang + 1 == p.texte.len();
        let style = TextStyle {
            size: p.corps.1,
            color: match la_suite {
                true => theme.text_primary,
                false => theme.text_secondary,
            },
            face: Face::Regular,
        };
        ecrire(pixmap, ligne, (p.gauche, *haut), style);
    }
    if let Some((rangee, champ)) = &p.champ {
        champ::dessiner(pixmap, (*rangee, champ), (typo, theme), p.corps.1, s);
    }
    if let Some(rangee) = p.coller {
        let dessus = dans(rangee, pointer.0, pointer.1);
        champ::dessiner_coller(pixmap, rangee, (typo, theme), (p.corps.1, dessus), s);
    }
    if let Some(pastilles) = &p.pastilles {
        pastilles::dessiner(pixmap, pastilles, theme.selection_frame, s);
    }
    boutons::dessiner(pixmap, p, (typo, theme), pointer, s);
}

/// Un filet d'un pixel sur toute la largeur de la carte, sur la grille de pixels.
fn filet(pixmap: &mut PixmapMut, (x, y, largeur): (f32, f32, f32), couleur: Color) {
    if let Some(rect) = Rect::from_xywh(x, y, largeur, 1.0) {
        crate::renderer::scale::fill_crisp(pixmap, rect, couleur);
    }
}

/// Un cadre d'un pixel autour de cette rangée, en retrait de `retrait`, sur la grille de
/// pixels.
fn cerner(pixmap: &mut PixmapMut, (x, y, w, h): Rangee, retrait: f32, couleur: Color) {
    let (x, y) = ((x + retrait).round(), (y + retrait).round());
    let (w, h) = ((w - 2.0 * retrait).round(), (h - 2.0 * retrait).round());
    for (a, b, l, e) in [
        (x, y, w, 1.0),
        (x, y + h - 1.0, w, 1.0),
        (x, y, 1.0, h),
        (x + w - 1.0, y, 1.0, h),
    ] {
        if let Some(rect) = Rect::from_xywh(a, b, l, e) {
            crate::renderer::scale::fill_crisp(pixmap, rect, couleur);
        }
    }
}

/// Un rectangle aux coins arrondis, rempli, et cerné d'un filet s'il en a un.
fn remplir(
    pixmap: &mut PixmapMut,
    (x, y, w, h): (f32, f32, f32, f32),
    rayon: f32,
    fond: Color,
    bord: Option<Color>,
) {
    let mut pb = PathBuilder::new();
    crate::renderer::push_rounded_rect(&mut pb, x, y, w, h, rayon);
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(fond);
    pixmap.remplir(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
    );
    if let Some(bord) = bord {
        paint.set_color(bord);
        let trait_fin = tiny_skia::Stroke {
            width: 1.0,
            ..Default::default()
        };
        pixmap.tracer(&path, &paint, &trait_fin, Transform::identity());
    }
}

#[cfg(test)]
mod tests;
