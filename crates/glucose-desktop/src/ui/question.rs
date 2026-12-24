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
//! place de quelqu'un (VUE-1), elle se reposera.
//!
//! # Ce module est pur
//!
//! Il place ([`placer`]), dit quelle réponse est sous le doigt ([`reponse_sous`]) et dessine
//! ([`dessiner`]) : le dessin et le toucher lisent la même mise en page (loi L4).

use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::text::Selection;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Transform};

mod boutons;
mod clavier;
pub mod pastilles;
mod rails;
pub mod retenue;
pub use clavier::{deplacer_le_focus, echappatoire, evidence_retenue, reponse_en_evidence};

pub use boutons::Precision;
pub use rails::Rail;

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
    /// **Faire défiler la liste** de tant de rangées, sans répondre : les rangées « ↑ / ↓ »
    /// de la palette (fiche 72). La question reste posée.
    Defiler(isize),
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
    /// Ce qu'on fait de ce document, après un appui long dans la liste (DOCUMENTS-2).
    Gerer(std::path::PathBuf),
    /// Le renommer, du nom écrit dans le champ.
    Renommer(std::path::PathBuf),
    /// Le supprimer — c'est définitif.
    Supprimer(std::path::PathBuf),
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
    /// Laisser ouvert ce rideau, dont la reprise attend la salle.
    RenoncerALaReprise(String),
    /// Supprimer la sélection de ce tableau, avec le rideau qu'un autre de ses appareils y a ouvert.
    EmporterUnRideau(String),
    /// La fenêtre de la copie de secours en `.md`.
    CopieMd,
    /// La fenêtre « Mises à jour… ».
    MisesAJour,
    /// La fenêtre « Minicarte… » : sa taille (fiche 455).
    Minicarte,
    /// La fenêtre « Réglages… ».
    Reglages,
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
    /// **Une IA du nuage demande la porte** : sa demande, au guichet.
    AccordPublic(String),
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
    /// Écrire un script dans son fichier (fiche 486).
    Script(crate::interactions::script_disque::EnAttente),
    /// L'un des textes d'une case du storyboard, écrit dans le champ (STORYBOARD-1, fiche 67).
    EcrireLaCase {
        board: String,
        case: String,
        texte: glucose_core::store::storyboard::Texte,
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
        board: String,
        poses: Vec<crate::interactions::video::Pose>,
    },
    /// **Le nouveau nom de ce dossier** (RENOMMER-1, fiche 120).
    RenommerLeDossier { board: String, id: String },
    /// Le nom d'un champ de ce storyboard — son rang, ou `None` pour en ajouter un (fiches 67
    /// et 68).
    NommerLeChamp {
        board: String,
        storyboard: String,
        rang: Option<usize>,
    },
    /// Le chemin écrit à la main, là où aucun sélecteur n'a répondu (decisions/23, étape 3).
    Chemin(crate::dialogue::Attente),
}

/// **Un champ de texte** dans une question — le nom d'un document qu'on renomme
/// (DOCUMENTS-2). Le clavier du système y écrit par le miroir (CLAVIER-1) ; la question le
/// dessine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Champ {
    pub texte: String,
    pub selection: Selection,
}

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
    /// Le champ où l'on écrit, sous le texte, s'il y en a un.
    pub champ: Option<Champ>,
    /// **Le clavier du système n'en sort qu'au toucher du champ** (RECENTS-2) : au téléphone, la
    /// liste des documents se lit d'abord — sorti dès l'ouverture, le clavier en couvrait la moitié.
    pub clavier_au_toucher: bool,
    /// Les couleurs qu'on choisit, sous le champ, s'il y en a (PASTILLES-1).
    pub pastilles: Option<pastilles::Pastilles>,
    /// **La réponse qu'Entrée donne** (POPUP-1), le rang de l'un des choix, cerné d'un filet :
    /// la première, sauf quand elle détruit — « Supprimer » laisse l'évidence à « Annuler »,
    /// comme le veut le motif de dialogue du W3C.
    pub focus: usize,
    /// **Ce que certaines réponses disent de plus**, à droite de leur nom (RECENTS-1) : le dossier
    /// et l'âge d'un document, en rouge s'il est introuvable.
    pub precisions: Vec<(Reponse, Precision)>,
    /// **Une réponse retenue** (fiche 334) : grise, puis rouge après son compte ; muette avant.
    pub retenue: Option<retenue::Retenue>,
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
    /// Chaque ligne du texte, et le haut de son texte.
    pub texte: Vec<(String, f32)>,
    /// Chaque réponse : sa rangée, son libellé, ce qu'elle répond.
    pub boutons: Vec<(Rangee, String, Reponse)>,
    /// Le champ, s'il y en a un : sa rangée, et ce qu'il porte.
    pub champ: Option<(Rangee, Champ)>,
    /// Les pastilles, s'il y en a (PASTILLES-1).
    pub pastilles: Option<pastilles::Placees>,
    /// Le rang de la réponse en évidence (POPUP-1).
    pub focus: usize,
    /// Ce que certaines réponses disent de plus (RECENTS-1).
    pub precisions: Vec<(Reponse, Precision)>,
    /// La réponse retenue, et la part écoulée de son compte (fiche 334).
    pub retenue: Option<(Reponse, f32)>,
    /// Les corps du titre et du texte, et le bord gauche du texte.
    pub corps: (f32, f32),
    pub gauche: f32,
}

/// **Place la question** au centre de l'écran, à la largeur que l'écran laisse.
pub fn placer(q: &Question, typo: &Typography, (w, h): (f32, f32), scale: f32) -> Placee {
    let s = crate::theme::clamp_ui_scale(scale);
    let (corps_titre, corps_texte) = (TITRE * s, CORPS * s);
    // Une liste qui situe ses réponses s'élargit : un nom à gauche, sa précision à droite.
    let max = match q.precisions.is_empty() {
        true => LARGEUR_MAX,
        false => boutons::LARGEUR_LISTE,
    };
    let largeur = (w - 2.0 * MARGE_ECRAN * s).min(max * s).max(1.0);
    let interieur = (largeur - 2.0 * PAD * s).max(1.0);
    let titre = lignes(typo, &q.titre, (corps_titre, Face::Bold), interieur);
    let mut texte = lignes(typo, &q.texte, (corps_texte, Face::Regular), interieur);
    let (pas_titre, pas_texte) = (corps_titre * INTERLIGNE, corps_texte * INTERLIGNE);
    let entre = if titre.is_empty() { 0.0 } else { PAD * s / 2.0 };
    // Le champ prend la hauteur d'une réponse : la cible d'un doigt.
    let du_champ = if q.champ.is_some() { BOUTON * s } else { 0.0 };
    let des_pastilles = if q.pastilles.is_some() {
        BOUTON * s
    } else {
        0.0
    };
    let du_champ = du_champ + des_pastilles;
    // **Les réponses restent à l'écran** (POPUP-1) : un texte trop long — les notes d'une
    // mise à jour — se coupe à ce que l'écran laisse, et le dit.
    let fixe = PAD * s * 2.0 + titre.len() as f32 * pas_titre + entre + du_champ;
    let place = h - 2.0 * MARGE_ECRAN * s - fixe - q.choix.len() as f32 * BOUTON * s;
    let tiennent = (place / pas_texte).floor().max(0.0) as usize;
    if texte.len() > tiennent {
        texte.truncate(tiennent.saturating_sub(1));
        if tiennent > 0 {
            texte.push("…".into());
        }
    }
    let haut_du_texte = titre.len() as f32 * pas_titre + entre + texte.len() as f32 * pas_texte;
    let hauteur = PAD * s * 2.0 + haut_du_texte + du_champ + q.choix.len() as f32 * BOUTON * s;
    let x = (w - largeur) / 2.0;
    let y = ((h - hauteur) / 2.0).max(MARGE_ECRAN * s);
    let (titre, apres_le_titre) = superposer(titre, y + PAD * s, pas_titre);
    let (texte, _) = superposer(texte, apres_le_titre + entre, pas_texte);
    let champ = q.champ.as_ref().map(|c| {
        let haut = y + PAD * s * 1.5 + haut_du_texte;
        let rangee = (x + PAD * s, haut, largeur - 2.0 * PAD * s, BOUTON * s);
        (rangee, c.clone())
    });
    // Sous le champ, ou là où il serait.
    let pastilles = q.pastilles.as_ref().map(|p| {
        let haut = y + PAD * s * 1.5 + haut_du_texte + du_champ - des_pastilles;
        pastilles::placer(p, (x + PAD * s, haut, largeur - 2.0 * PAD * s, BOUTON * s))
    });
    let mut haut = y + PAD * s * 2.0 + haut_du_texte + du_champ;
    let boutons = q
        .choix
        .iter()
        .map(|(libelle, reponse)| {
            let rangee = (x, haut, largeur, BOUTON * s);
            haut += BOUTON * s;
            let avance = |c| typo.advance(c, corps_texte, Face::Regular);
            // Une réponse précisée se coupe au dessin, à la place que sa précision lui laisse.
            let libelle = match q.precisions.iter().any(|(r, _)| r == reponse) {
                true => libelle.clone(),
                false => crate::renderer::wrap::tronquer(libelle, interieur, avance),
            };
            (rangee, libelle, *reponse)
        })
        .collect();
    Placee {
        carte: (x, y, largeur, hauteur),
        titre,
        texte,
        boutons,
        champ,
        pastilles,
        focus: q.focus,
        precisions: q.precisions.clone(),
        retenue: q.retenue.as_ref().map(retenue::Retenue::maintenant),
        corps: (corps_titre, corps_texte),
        gauche: x + PAD * s,
    }
}

/// Les lignes, l'une sous l'autre depuis `haut`, et le haut de ce qui les suit.
fn superposer(lignes: Vec<String>, haut: f32, pas: f32) -> (Vec<(String, f32)>, f32) {
    let n = lignes.len() as f32;
    let posees = lignes
        .into_iter()
        .enumerate()
        .map(|(i, l)| (l, haut + i as f32 * pas))
        .collect();
    (posees, haut + n * pas)
}

/// **Le texte coupé en lignes** qui tiennent dans `largeur` (WRAP-1). Un retour à la ligne
/// du texte en commence une ; une ligne vide sépare deux paragraphes ; les blancs d'une ligne
/// se lisent comme un seul.
fn lignes(typo: &Typography, texte: &str, (corps, face): (f32, Face), largeur: f32) -> Vec<String> {
    let mut sortie = Vec::new();
    for brute in texte.lines() {
        let ligne = brute.split_whitespace().collect::<Vec<_>>().join(" ");
        if ligne.is_empty() {
            if sortie.last().is_some_and(|l: &String| !l.is_empty()) {
                sortie.push(String::new());
            }
            continue;
        }
        let avance = |_: usize, c: char| typo.advance(c, corps, face);
        for (debut, fin) in crate::renderer::wrap::wrap_paragraph(&ligne, largeur, avance) {
            sortie.push(ligne[debut..fin].to_string());
        }
    }
    while sortie.last().is_some_and(String::is_empty) {
        sortie.pop();
    }
    sortie
}

/// La réponse sous ce point, s'il y en a une.
pub fn reponse_sous(p: &Placee, px: f32, py: f32) -> Option<Reponse> {
    p.boutons
        .iter()
        .find(|(r, _, _)| dans(*r, px, py))
        .and_then(|(_, _, reponse)| retenue::libre(p.retenue, *reponse))
}

/// Ce point tombe-t-il dans le champ ?
pub fn champ_sous(p: &Placee, px: f32, py: f32) -> bool {
    p.champ.as_ref().is_some_and(|(r, _)| dans(*r, px, py))
}

fn dans((x, y, w, h): (f32, f32, f32, f32), px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// **Dessine la question** : le voile sur tout l'écran, la carte, le texte, les réponses — la
/// première en blanc, les autres en gris ; celle sous le pointeur, éclairée.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    p: &Placee,
    (typo, theme): (&Typography, &Theme),
    pointer: (f32, f32),
    scale: f32,
) {
    let s = crate::theme::clamp_ui_scale(scale);
    // Le voile : ce qui est derrière attend la réponse.
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    if let Some(tout) = Rect::from_xywh(0.0, 0.0, w, h) {
        crate::renderer::scale::fill_crisp(pixmap, tout, Color::from_rgba8(0, 0, 0, 150));
    }
    remplir(
        pixmap,
        p.carte,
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
    for (ligne, haut) in &p.texte {
        let style = TextStyle {
            size: p.corps.1,
            color: theme.text_secondary,
            face: Face::Regular,
        };
        ecrire(pixmap, ligne, (p.gauche, *haut), style);
    }
    if let Some((rangee, champ)) = &p.champ {
        dessiner_le_champ(pixmap, (*rangee, champ), (typo, theme), p.corps.1, s);
    }
    if let Some(pastilles) = &p.pastilles {
        pastilles::dessiner(pixmap, pastilles, theme.selection_frame, s);
    }
    boutons::dessiner(pixmap, p, (typo, theme), pointer, s);
}

/// **Le champ** : un cadre plat, le texte qui glisse pour garder la tête de la sélection en
/// vue, la sélection surlignée, le curseur quand elle est vide.
fn dessiner_le_champ(
    pixmap: &mut PixmapMut,
    ((x, y, w, h), champ): (Rangee, &Champ),
    (typo, theme): (&Typography, &Theme),
    corps: f32,
    s: f32,
) {
    remplir(
        pixmap,
        (x, y, w, h),
        RAYON * s,
        theme.bg_canvas,
        Some(theme.border_medium),
    );
    let texte = champ.texte.as_str();
    let borne = |i: usize| {
        let mut i = i.min(texte.len());
        while !texte.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let (ancre, tete) = (borne(champ.selection.anchor), borne(champ.selection.head));
    let mesure = |a: usize, b: usize| typo.measure_text(&texte[a..b], corps, Face::Regular).0;
    let marge = PAD * s / 2.0;
    let (debut, fin) = fenetre(texte, tete, (w - 2.0 * marge).max(1.0), mesure);
    let (gauche, haut) = (x + marge, y + (h - corps) / 2.0);
    let (bas, haut_sel) = (
        ancre.min(tete).clamp(debut, fin),
        ancre.max(tete).clamp(debut, fin),
    );
    let trait_ = |a: f32, b: f32| Rect::from_xywh(a, haut - corps * 0.15, b - a, corps * 1.3);
    if bas < haut_sel {
        let (a, b) = (
            gauche + mesure(debut, bas),
            gauche + mesure(debut, haut_sel),
        );
        if let Some(rect) = trait_(a, b) {
            crate::renderer::scale::fill_crisp(pixmap, rect, theme.text_selection);
        }
    }
    let style = TextStyle {
        size: corps,
        color: theme.text_primary,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, &texte[debut..fin], gauche, haut, style);
    if ancre == tete {
        let a = gauche + mesure(debut, tete);
        if let Some(rect) = trait_(a, a + s.max(1.0)) {
            crate::renderer::scale::fill_crisp(pixmap, rect, theme.text_primary);
        }
    }
}

/// **La part du texte qui tient dans `place` et montre la tête** : on retire au début ce qui
/// pousse la tête hors du champ, puis à la fin ce qui dépasse. Des bornes de lettres.
pub fn fenetre(
    texte: &str,
    tete: usize,
    place: f32,
    mesure: impl Fn(usize, usize) -> f32,
) -> (usize, usize) {
    let suivant = |i: usize| glucose_core::text::selection::next_char(texte, i);
    let precedent = |i: usize| glucose_core::text::selection::prev_char(texte, i);
    let mut debut = 0;
    while debut < tete && mesure(debut, tete) > place {
        debut = suivant(debut);
    }
    let mut fin = texte.len();
    while fin > tete && mesure(debut, fin) > place {
        fin = precedent(fin);
    }
    (debut, fin)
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
