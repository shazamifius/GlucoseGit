//! Le menu contextuel du clic droit.
//!
//! # Le conflit qu'il fallait résoudre d'abord
//!
//! Dans Glucose, le clic droit **déplace la vue** — c'est écrit dans la spécification
//! d'origine, et c'est un geste qu'on fait des centaines de fois par séance. La même
//! spécification annonce pourtant un menu contextuel au clic droit. Les deux ne peuvent pas
//! cohabiter naïvement : ouvrir un menu à chaque fin de pan serait insupportable.
//!
//! La résolution est celle de PICK-1 : **le geste se décide au relâchement**. Un clic droit
//! qui a déplacé le curseur était un pan, et rien ne s'ouvre. Un clic droit relâché sur
//! place — moins de quelques pixels — était une demande de menu. Aucun mode, aucun
//! modificateur, aucun réglage : l'intention se lit dans le geste lui-même.
//!
//! # Ce qu'il propose, et ce qu'il tait
//!
//! Seulement des gestes qui existent. La spécification d'origine décrit aussi « Couper »,
//! « Copier », « Grouper dans une nouvelle membrane » et « Créer un sous-dossier » ; les trois
//! premiers sont écrits depuis (fiche 51, fiche 98), le dernier ne l'est pas, donc il n'est pas
//! proposé. Un menu qui offre ce qui n'existe pas est
//! la même faute qu'un bouton qui affiche un toast sans rien faire (R-33).
//!
//! Chaque entrée porte son raccourci. C'est la seule façon qu'un menu a d'apprendre à s'en
//! passer.
//!
//! # Les dimensions sont assumées, pas relevées
//!
//! La référence n'a jamais eu ce composant — `ContextMenu.tsx` est décrit dans la
//! spécification d'origine et n'existe dans aucun commit du dépôt. Il n'y a donc aucune
//! capture à égaler : les valeurs ci-dessous sont choisies pour s'accorder à la barre
//! d'action, qui est la surface flottante voisine, et n'ont pas à être défendues comme une
//! parité.

use super::ActiveTool;
use crate::commandes::Commande;
use crate::interactions::echelle::Vers;
use crate::interactions::video::Choix;
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use colonnes::{en_colonnes, hauteur_de, poser, tenir_en_largeur};
use entrees::entrees;
use glucose_core::raccourcis::Clavier;
use glucose_core::types::{Affichage, Remise, Retournement};
use std::borrow::Cow;

/// Une entrée posée : son action, son libellé, et ce qui se dit à côté.
type Ligne = Option<(MenuAction, Cow<'static, str>, String)>;

/// **Ce qui se dit à côté d'une entrée** : au doigt, rien — il n'y a pas de clavier sous la
/// main ; pour une commande, le premier accord que le clavier lui lie ; sans accord, ou pour un
/// geste d'onglet, l'indication du geste (« + », « déposer ici ») — jamais un raccourci écrit à
/// la main, qu'un preset aurait pu retirer.
fn raccourci((action, indication): (MenuAction, &str), clavier: &Clavier, doigt: bool) -> String {
    if doigt {
        return String::new();
    }
    match action.commande() {
        Some(c) => clavier
            .accords_de(&c.id())
            .first()
            .map(|a| a.dire())
            .unwrap_or_else(|| indication.to_string()),
        None => indication.to_string(),
    }
}

impl MenuAction {
    /// **La commande de cette entrée** (P4, fiche 72) — toutes, sauf les gestes d'un onglet,
    /// qui portent son nom.
    pub fn commande(self) -> Option<Commande> {
        Some(match self {
            MenuAction::Ecrire => Commande::Outil(ActiveTool::Text),
            MenuAction::Relier => Commande::Outil(ActiveTool::Arrow),
            MenuAction::Entourer => Commande::Outil(ActiveTool::Membrane),
            MenuAction::AjouterDesImages => Commande::ImporterDesImages,
            MenuAction::DossierDuDisque => Commande::DossierDuDisque,
            MenuAction::Copier => Commande::Copier,
            MenuAction::NouveauDocument => Commande::NouveauDocument,
            MenuAction::OuvrirUnDocument => Commande::OuvrirUnDocument,
            MenuAction::ModeReference => Commande::ModeReference,
            MenuAction::PleinEcran => Commande::PleinEcran,
            MenuAction::BarreDuSysteme => Commande::BarreDuSysteme,
            MenuAction::RenommerLeDossier => Commande::RenommerLeDossier,
            MenuAction::GarderLesPhotos => Commande::GarderLesPhotos,
            MenuAction::ModeZen => Commande::ModeZen,
            MenuAction::AgrandirLInterface => Commande::Echelle(Vers::PlusGrand),
            MenuAction::ReduireLInterface => Commande::Echelle(Vers::PlusPetit),
            MenuAction::Couper => Commande::Couper,
            MenuAction::Duplicate => Commande::Dupliquer,
            MenuAction::EnregistrerLImage => Commande::EnregistrerLImage,
            MenuAction::RetrouverLeFichier => Commande::RetrouverLeFichier,
            MenuAction::EnregistrerLeScript => Commande::EnregistrerLeScript,
            MenuAction::EnregistrerLeScriptSous => Commande::EnregistrerLeScriptSous,
            MenuAction::MontrerLAncienScript => Commande::MontrerLAncienScript,
            MenuAction::RemplacerParLImage => Commande::RemplacerParLImage,
            MenuAction::Dater => Commande::Dater,
            MenuAction::Repondre => Commande::Repondre,
            MenuAction::ToggleLock => Commande::Verrouiller,
            MenuAction::TrimBorders => Commande::RetirerLesBordures,
            MenuAction::RetournerH => Commande::Retourner(Retournement::Horizontal),
            MenuAction::RetournerV => Commande::Retourner(Retournement::Vertical),
            MenuAction::Origine => Commande::Remettre(Remise::TailleEtAngle),
            MenuAction::CadreDOrigine => Commande::Remettre(Remise::Cadre),
            MenuAction::RendreOpaque => Commande::Remettre(Remise::Opacite),
            MenuAction::PixelsNets => Commande::Affichage(Affichage::PixelsNets),
            MenuAction::Gris => Commande::Affichage(Affichage::Gris),
            MenuAction::LectureAutomatique => Commande::Video(Choix::LectureAutomatique),
            MenuAction::MettreDansLeDocument => Commande::Video(Choix::DansLeDocument),
            MenuAction::Detourer => Commande::Detourer,
            MenuAction::RetirerLeFondUni => Commande::RetirerLeFondUni,
            MenuAction::StoryboardDeLaSelection => Commande::StoryboardDeLaSelection,
            MenuAction::LireLeStoryboard => Commande::LireLeStoryboard,
            MenuAction::ExporterLesPlanches => Commande::ExporterLesPlanches,
            MenuAction::ToFront => Commande::PremierPlan,
            MenuAction::ToBack => Commande::ArrierePlan,
            MenuAction::Delete => Commande::Supprimer,
            MenuAction::Paste => Commande::Coller,
            MenuAction::SelectAll => Commande::ToutChoisir,
            MenuAction::ChoisirLesRelies => Commande::ChoisirLesRelies,
            MenuAction::NouvelOnglet => Commande::NouvelOnglet,
            MenuAction::AjouterUnDocument => Commande::ImporterUnDocument,
            MenuAction::JournalTechnique => Commande::JournalTechnique,
            MenuAction::VoirCeQuiPart => Commande::VoirCeQuiPart,
            MenuAction::Annuler => Commande::Annuler,
            MenuAction::Retablir => Commande::Retablir,
            MenuAction::ToutCadrer => Commande::ToutCadrer,
            MenuAction::VuePrecedente => Commande::VuePrecedente,
            MenuAction::CadrerLaSelection => Commande::CadrerLaSelection,
            MenuAction::SuivreLeLien => Commande::SuivreLeLien,
            MenuAction::RedresserLaFleche => Commande::RedresserLaFleche,
            MenuAction::MontrerLesLiens => Commande::MontrerLesLiens,
            MenuAction::AllerAuNoeud => Commande::AllerAuNoeud,
            MenuAction::FermerLaFenetre => Commande::Echap,
            MenuAction::DisposerEnColonnes => Commande::DisposerEnColonnes,
            MenuAction::Grouper => Commande::Grouper,
            MenuAction::EntrerDansLaMembrane => Commande::EntrerDansLaMembrane,
            MenuAction::Operateur(voulu) => Commande::Operateur(voulu),
            MenuAction::Signets => Commande::Signets,
            MenuAction::Enregistrer => Commande::Enregistrer,
            MenuAction::EnregistrerSous => Commande::EnregistrerSous,
            MenuAction::Exporter => Commande::Exporter,
            MenuAction::Palette => Commande::Palette,
            MenuAction::Chercher => Commande::Chercher,
            MenuAction::RenommerOnglet
            | MenuAction::SupprimerOnglet
            | MenuAction::AllerALOnglet(_)
            | MenuAction::RetirerLeCoude => return None,
        })
    }
}
use glucose_core::store::Store;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Transform};

mod colonnes;
mod entrees;

/// Marges intérieures du menu.
const PAD: f32 = 4.0;
/// Hauteur d'une entrée.
const ROW: f32 = 24.0;
/// Marge horizontale d'une entrée.
const ROW_PAD_X: f32 = 10.0;
/// Espace minimal entre le libellé et son raccourci.
const SHORTCUT_GAP: f32 = 24.0;
/// Corps du texte.
const FONT: f32 = 12.0;
/// Rayon des coins, celui de la barre d'action.
const RADIUS: f32 = 6.0;
/// **Au doigt** (fiche 56), une entrée fait 48 points de haut — la cible tactile d'Android
/// et de Material, 44 sur iPad — et son texte 16, le corps des listes d'Android.
const ROW_AU_DOIGT: f32 = crate::theme::CIBLE_DU_DOIGT;
const FONT_AU_DOIGT: f32 = 16.0;
/// Hauteur de la bande d'un séparateur, filet compris.
const SEPARATOR: f32 = 7.0;

/// Ce qu'une entrée du menu déclenche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Des images de l'appareil : le sélecteur de fichiers du bureau, celui des photos du
    /// téléphone (fiche 56).
    /// Un texte, là où le menu s'est ouvert, prêt à recevoir ses mots.
    Ecrire,
    /// L'outil Flèche, puis l'outil Membrane : le geste suivant les pose.
    Relier,
    Entourer,
    AjouterDesImages,
    /// Un dossier d'un PC, en miroir (DISQUE-1).
    DossierDuDisque,
    /// La sélection entière vers le presse-papiers (fiche 51 § 2).
    Copier,
    /// Un document vierge, à la place de celui-ci (fiche 51 § 4).
    NouveauDocument,
    /// Un autre document : le sélecteur de fichiers, ou la liste du téléphone (fiche 56).
    OuvrirUnDocument,
    /// Entrer dans le mode référence, ou en sortir (fiche 51 § 5).
    ModeReference,
    /// Passer en plein écran, ou en sortir (FENETRE-1, fiche 120).
    PleinEcran,
    /// La barre de Windows à la place de la bande, ou la bande de nouveau (BARRE-3).
    BarreDuSysteme,
    /// Le nouveau nom du dossier choisi (RENOMMER-1, fiche 120).
    RenommerLeDossier,
    GarderLesPhotos,
    /// Entrer dans le mode zen, ou en sortir (ZEN-1, fiche 115).
    ModeZen,
    /// L'interface d'un cran plus grande, ou plus petite (ECHELLE-1, fiche 121).
    AgrandirLInterface,
    ReduireLInterface,
    /// La même, puis retirée une fois copiée.
    Couper,
    Duplicate,
    /// Ses octets d'origine, dans un fichier.
    EnregistrerLImage,
    RetrouverLeFichier,
    EnregistrerLeScript,
    EnregistrerLeScriptSous,
    MontrerLAncienScript,
    /// Les liens choisis repartent chercher leur image, et lui laissent leur place (DEPOT-WEB-6).
    RemplacerParLImage,
    /// Une année, une plage, une ère pour ce qui est choisi (DATE-1, fiche 113).
    Dater,
    /// Un texte à côté du nœud, et la flèche « réponse », en un geste (fiche 201).
    Repondre,
    ToggleLock,
    /// Retirer les bandes unies des images sélectionnées (BORDURES-1).
    TrimBorders,
    /// Retourner les images choisies, chacune sur elle-même (MIROIR-1).
    RetournerH,
    RetournerV,
    /// Leur taille et leur angle d'origine, leur cadre d'origine (fiche 213).
    Origine,
    CadreDOrigine,
    /// Opaques (fiche 216), quand l'une ne l'est pas.
    RendreOpaque,
    /// Les images choisies en pixels nets, ou lissées (fiche 214) ; en gris, ou en couleurs (215).
    PixelsNets,
    Gris,
    LectureAutomatique,
    MettreDansLeDocument,
    /// Détourer les images choisies, ou retirer leur fond uni (DETOURER-1, fiche 121).
    Detourer,
    RetirerLeFondUni,
    /// Une case par image choisie, dans l'ordre de lecture (P2, proposition 2, fiche 66).
    StoryboardDeLaSelection,
    /// Lire le storyboard en plein écran, depuis la case choisie (fiche 67).
    LireLeStoryboard,
    /// Exporter le storyboard courant en planches, PDF ou images (P2.7, fiche 68).
    ExporterLesPlanches,
    ToFront,
    ToBack,
    Delete,
    Paste,
    SelectAll,
    /// Sur un onglet : l'ouvrir au renommage (BOARDS-1).
    RenommerOnglet,
    /// Retirer le coude sous le clic droit (COUDE-1) : un geste de la flèche, pas de la table.
    RetirerLeCoude,
    /// Dans la liste des onglets (🐞 190) : ouvrir celui de ce rang.
    AllerALOnglet(usize),
    /// Sur un onglet : le supprimer, avec ses dossiers.
    SupprimerOnglet,
    /// Sur un onglet : un board de plus.
    NouvelOnglet,
    /// Sur un onglet : un autre document, dans des onglets neufs (BOARDS-2).
    AjouterUnDocument,
    /// Envoyer le journal technique, ou cesser de l'envoyer (fiche 54).
    JournalTechnique,
    /// Ouvrir le dossier de la boîte noire : exactement ce qui part (fiche 49 § 2.2).
    VoirCeQuiPart,
    /// Le dernier geste défait, puis refait — `Ctrl+Z`, `Ctrl+Y` (ACCES-1).
    Annuler,
    Retablir,
    /// Le vol qui montre tout le tableau, ou la sélection (`Alt+F`, `F`).
    ToutCadrer,
    ChoisirLesRelies,
    /// Revenir au lieu d'où la caméra est partie (`Alt+Z`, RETOUR-1).
    VuePrecedente,
    CadrerLaSelection,
    /// Suivre la flèche choisie jusqu'à son autre bout (LIEN-2, fiche 102).
    SuivreLeLien,
    /// Retirer tous les coudes des flèches choisies.
    RedresserLaFleche,
    /// La fenêtre des liens : l'ouvrir, aller au nœud choisi, la fermer (LIEN-3, fiche 102).
    MontrerLesLiens,
    AllerAuNoeud,
    FermerLaFenetre,
    /// Ranger en colonnes ce que porte une membrane choisie (COLONNES-1, fiche 92).
    DisposerEnColonnes,
    /// Entourer la sélection d'une membrane neuve (GROUPER-1, fiche 98).
    Grouper,
    /// N'avoir plus que la membrane choisie (FOCUS-1, fiche 95).
    EntrerDansLaMembrane,
    /// Un opérateur sur les post-it choisis, ou plus aucun (OPERATEUR-1, fiche 98).
    Operateur(Option<glucose_core::types::StickyOperator>),
    /// Les signets de vue : y voler, en poser un (fiche 53 ; ACCES-1).
    Signets,
    /// Le document : un jalon, ou un autre nom (`Ctrl+S`, `Ctrl+Maj+S`).
    Enregistrer,
    EnregistrerSous,
    /// Le tableau dans un autre format (`Ctrl+E`).
    Exporter,
    /// Chaque commande, cherchée par son nom (P4, fiche 72).
    Palette,
    /// Chercher dans le document (`Ctrl+F`, fiche 89).
    Chercher,
}

/// Une ligne du menu : soit une entrée, soit un filet.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuRow {
    Item {
        action: MenuAction,
        /// Le libellé : le plus souvent écrit ici, le nom d'un onglet dans leur liste (🐞 190).
        label: Cow<'static, str>,
        /// Le raccourci dit à côté : celui que le clavier lie à sa commande (P4, fiche 72), ou
        /// l'indication d'un geste (« Double-clic »).
        shortcut: String,
        rect: (f32, f32, f32, f32),
    },
    /// Un filet de séparation, à cette ordonnée, sur la largeur de sa colonne.
    Separator { y: f32, x: f32, largeur: f32 },
}

/// Le menu, une fois placé.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenu {
    pub rect: (f32, f32, f32, f32),
    pub rows: Vec<MenuRow>,
    /// Le corps du texte, en pixels : celui de la souris, ou celui du doigt.
    pub font: f32,
}

/// Ce qu'un menu proposerait à cet endroit, ouvert en `(ax, ay)` — sur le canevas, ou sur
/// l'onglet qu'on nomme.
///
/// Fonction pure : elle ne lit que le store et la typographie, et ne dessine rien. Rend `None`
/// quand il n'y aurait rien à proposer.
///
/// **Ouvert au doigt**, ses entrées prennent la taille d'un doigt et taisent leurs raccourcis :
/// il n'y a pas de clavier sous la main. La mesure vient de la main qui l'ouvre, jamais d'un
/// « mode téléphone » — une tablette Windows au doigt reçoit la même.
pub fn layout_context_menu(
    store: &Store,
    (typography, ui): (&Typography, &crate::ui::UiState),
    (at, onglet): ((f32, f32), Option<&crate::ui::onglets::MenuDesOnglets>),
    screen: (f32, f32),
    scale: f32,
    doigt: bool,
) -> Option<ContextMenu> {
    let s = crate::theme::clamp_ui_scale(scale);
    let (rangee, corps) = if doigt {
        (ROW_AU_DOIGT, FONT_AU_DOIGT)
    } else {
        (ROW, FONT)
    };
    let (rangee, font) = (rangee * s, corps * s);
    let defs: Vec<Ligne> = entrees(store, ui, onglet)?
        .into_iter()
        .map(|d| d.map(|(a, l, k)| (a, l, raccourci((a, k), &ui.clavier, doigt))))
        .collect();

    let (pad, filet) = (PAD * s, SEPARATOR * s);
    // **L'écran que le système laisse au doigt** (BORD-1) : la barre d'état prend le toucher en
    // haut, la navigation ou le clavier en bas. Le menu se rangeait dans la fenêtre entière : au
    // téléphone, sa première entrée passait sous la barre d'état et ne se touchait plus (fiche
    // 172 § 6). Sur un bureau, les marges sont nulles.
    let m = &ui.marges;
    let (gauche, haut) = (m.gauche, m.haut);
    let (droite, bas) = (
        (screen.0 - m.droite).max(gauche),
        (screen.1 - m.sous()).max(haut),
    );
    let mut colonnes = en_colonnes(defs, bas - haut - pad * 2.0, (rangee, filet));
    let largeurs = largeurs_des_colonnes(&mut colonnes, typography, (font, s), droite - gauche);
    let largeur = largeurs.iter().sum::<f32>();
    let hauteur = pad * 2.0
        + colonnes
            .iter()
            .map(|c| hauteur_de(c, (rangee, filet)))
            .fold(0.0f32, f32::max);

    // Le menu reste dans la fenêtre : s'il déborde, il bascule de l'autre côté du curseur,
    // comme n'importe quel menu système. Sans cela, un clic droit près du bord ouvrirait un
    // menu dont la moitié est hors de l'écran.
    let (ax, ay) = (at.0.clamp(gauche, droite), at.1.clamp(haut, bas));
    let x = if ax + largeur <= droite {
        ax
    } else {
        (ax - largeur).max(gauche)
    };
    let y = if ay + hauteur <= bas {
        ay
    } else {
        (ay - hauteur).max(haut)
    };

    Some(ContextMenu {
        rect: (x, y, largeur, hauteur),
        rows: poser(colonnes, &largeurs, (x, y), (pad, rangee, filet)),
        font,
    })
}

/// **La largeur de chaque colonne** : celle de sa plus longue entrée, libellé, raccourci et marges
/// compris ; puis, si elles passent `dispo`, les plus larges se resserrent (🐞 190).
fn largeurs_des_colonnes(
    colonnes: &mut [Vec<Ligne>],
    typography: &Typography,
    (font, s): (f32, f32),
    dispo: f32,
) -> Vec<f32> {
    // Ce qu'une entrée prend hors de son libellé : le retrait de sa rangée et la marge où le
    // dessin pose son libellé (`marge_de_rangee`), de chaque côté, et son raccourci s'il en a un —
    // au doigt, il n'en a jamais, et l'écart qui l'annonçait élargissait le menu pour rien.
    let hors_libelle = |shortcut: &str| {
        let raccourci = if shortcut.is_empty() {
            0.0
        } else {
            SHORTCUT_GAP * s + typography.measure_text(shortcut, font, Face::Regular).0
        };
        raccourci + (PAD * s + marge_de_rangee(font)) * 2.0
    };
    let largeur_ligne = |label: &str, shortcut: &str| {
        typography.measure_text(label, font, Face::Regular).0 + hors_libelle(shortcut)
    };
    let mut largeurs: Vec<f32> = colonnes
        .iter()
        .map(|c| {
            c.iter()
                .flatten()
                .map(|(_, l, k)| largeur_ligne(l, k))
                .fold(0.0f32, f32::max)
        })
        .collect();
    let avance = |c| typography.advance(c, font, Face::Regular);
    tenir_en_largeur((colonnes, &mut largeurs), dispo, (avance, hors_libelle));
    largeurs
}

/// L'entrée visée en `(px, py)`, s'il y en a une.
pub fn hit_context_menu(menu: &ContextMenu, px: f32, py: f32) -> Option<MenuAction> {
    menu.rows.iter().find_map(|row| match row {
        MenuRow::Item { action, rect, .. } if dans(*rect, px, py) => Some(*action),
        _ => None,
    })
}

/// Le point tombe-t-il sur le menu ? Ce qui tombe dessus ne descend jamais au canevas.
pub fn covers(menu: &ContextMenu, px: f32, py: f32) -> bool {
    dans(menu.rect, px, py)
}

fn dans((x, y, w, h): (f32, f32, f32, f32), px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Dessine le menu, avec l'entrée survolée en surbrillance.
pub fn draw_context_menu(
    pixmap: &mut PixmapMut,
    menu: &ContextMenu,
    typography: &Typography,
    theme: &Theme,
    pointer: (f32, f32),
    scale: f32,
) {
    let s = crate::theme::clamp_ui_scale(scale);
    let font = menu.font;

    let mut pb = PathBuilder::new();
    let (x, y, w, h) = menu.rect;
    crate::renderer::push_rounded_rect(&mut pb, x, y, w, h, RADIUS * s);
    if let Some(path) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(theme.btn_bg);
        pixmap.remplir(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
        );
        paint.set_color(theme.btn_border);
        pixmap.tracer(
            &path,
            &paint,
            &tiny_skia::Stroke {
                width: 1.0,
                ..Default::default()
            },
            Transform::identity(),
        );
    }

    for row in &menu.rows {
        match row {
            MenuRow::Separator { y, x, largeur } => filet(pixmap, *x, *y, *largeur, theme),
            MenuRow::Item { .. } => draw_row(pixmap, row, typography, theme, pointer, font),
        }
    }
}

/// Une entrée : sa surbrillance si le curseur est dessus, son libellé, son raccourci.
///
/// Le rouge de la suppression n'apparaît qu'au survol, comme dans la barre d'action : au
/// repos, une liste d'entrées se lit d'un seul ton.
fn draw_row(
    pixmap: &mut PixmapMut,
    row: &MenuRow,
    typography: &Typography,
    theme: &Theme,
    pointer: (f32, f32),
    font: f32,
) {
    let MenuRow::Item {
        action,
        label,
        shortcut,
        rect,
    } = row
    else {
        return;
    };
    let survol = dans(*rect, pointer.0, pointer.1);
    if survol {
        remplir_arrondi(pixmap, *rect, RADIUS / 2.0, theme.bg_hover);
    }
    let ink = match (survol, action) {
        (true, MenuAction::Delete) => theme.alert,
        (true, _) => theme.text_primary,
        (false, _) => theme.text_secondary,
    };
    let base = rect.1 + (rect.3 - font) / 2.0;
    let pad = marge_de_rangee(font);
    typography.draw_text(
        pixmap,
        label,
        rect.0 + pad,
        base,
        TextStyle {
            size: font,
            color: ink,
            face: Face::Regular,
        },
    );
    let (kw, _) = typography.measure_text(shortcut, font, Face::Regular);
    typography.draw_text(
        pixmap,
        shortcut,
        rect.0 + rect.2 - pad - kw,
        base,
        TextStyle {
            size: font,
            color: theme.text_muted,
            face: Face::Regular,
        },
    );
}

/// **La marge d'une rangée**, entre son bord et son libellé ou son raccourci : elle suit le corps
/// du texte. La mise en page la compte comme le dessin la pose (🐞 190 : au doigt, le libellé le
/// plus long débordait de sa rangée dès que l'écart d'un raccourci absent ne la cachait plus).
fn marge_de_rangee(font: f32) -> f32 {
    ROW_PAD_X * font / FONT
}

/// Un filet horizontal d'un pixel, posé sur la grille de pixels et sans anti-aliasage.
fn filet(pixmap: &mut PixmapMut, x: f32, y: f32, largeur: f32, theme: &Theme) {
    let Some(rect) = Rect::from_xywh(x.round(), y.round(), largeur.round().max(1.0), 1.0) else {
        return;
    };
    let mut paint = Paint {
        anti_alias: false,
        ..Default::default()
    };
    paint.set_color(theme.border_medium);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

fn remplir_arrondi(pixmap: &mut PixmapMut, (x, y, w, h): (f32, f32, f32, f32), r: f32, c: Color) {
    let mut pb = PathBuilder::new();
    crate::renderer::push_rounded_rect(&mut pb, x, y, w, h, r);
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(c);
    pixmap.remplir(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
    );
}

#[cfg(test)]
mod tests;
