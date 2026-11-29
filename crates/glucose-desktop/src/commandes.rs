//! **La table des commandes** (P4, fiche 72) : chaque action de Glucose nommée une fois.
//!
//! Un raccourci, une entrée du menu, une ligne de la palette désignent une **commande** — jamais
//! le code d'un geste. La commande a un identifiant stable (ce qu'écrit une couche de
//! raccourcis, [`glucose_core::raccourcis`]), un nom dit à l'écran, et sait si sa répétition au
//! maintien d'une touche rend un service (KEY-2). Ce qu'elle fait est dans [`executer`] : une
//! commande rend `false` quand elle ne s'applique pas — les flèches à qualifier quand aucune
//! n'est choisie —, et l'accord passe alors à la suivante de sa liste.
//!
//! **Les raccourcis de Glucose** sont la couche de base, un texte embarqué
//! (`assets/raccourcis/glucose.txt`) : exactement ceux du code d'avant la fiche 72, lus dans leur
//! table au lieu d'être écrits dans cinq `match`. Rien n'a changé à l'écran.

use crate::interactions::echelle::Vers;
use crate::interactions::video::Choix;
use crate::ui::couleurs::NOMS;
use crate::ui::ActiveTool;
use glucose_core::raccourcis::{Clavier, Couche, ErreurDeLigne};
use glucose_core::types::{Affichage, Remise, Retournement, StickyOperator};

pub(crate) mod applique;
mod executer;
pub(crate) mod palette;
pub(crate) mod utilisateur;

/// Un sens de déplacement au clavier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sens {
    Gauche,
    Droite,
    Haut,
    Bas,
}

impl Sens {
    const TOUS: [Sens; 4] = [Sens::Gauche, Sens::Droite, Sens::Haut, Sens::Bas];

    fn nom(self) -> &'static str {
        match self {
            Sens::Gauche => "gauche",
            Sens::Droite => "droite",
            Sens::Haut => "haut",
            Sens::Bas => "bas",
        }
    }

    /// Le pas d'un cran dans ce sens, en unités du monde.
    pub fn pas(self) -> (f64, f64) {
        match self {
            Sens::Gauche => (-1.0, 0.0),
            Sens::Droite => (1.0, 0.0),
            Sens::Haut => (0.0, -1.0),
            Sens::Bas => (0.0, 1.0),
        }
    }
}

/// **Une commande de Glucose.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commande {
    // Le document.
    NouveauDocument,
    OuvrirUnDocument,
    Enregistrer,
    EnregistrerSous,
    Exporter,
    ImporterDesImages,
    /// **Un dossier de son PC en miroir** (DISQUE-1, fiche 164) : le choisir revient à le lâcher.
    DossierDuDisque,
    TimeMachine,
    /// **La frise chronologique** (`Maj+R`) : une période gardée, le reste daté s'estompe (FRISE-1).
    Frise,
    /// **Ne plus regarder le domaine** : retirer la lentille du panneau Domaines (DOMAINE-1).
    NePlusRegarder,
    // L'édition.
    Annuler,
    Retablir,
    Copier,
    Couper,
    Coller,
    Dupliquer,
    Grouper,
    ToutChoisir,
    Supprimer,
    PremierPlan,
    ArrierePlan,
    RetirerLesBordures,
    /// Retourner les images choisies, chacune sur elle-même (MIROIR-1, fiche 118) : de gauche à
    /// droite, ou de haut en bas.
    Retourner(Retournement),
    /// Les images choisies remises à leur origine (fiche 213) : leur taille et leur angle, ou
    /// leur cadre.
    Remettre(Remise),
    /// **Les images choisies montrées ainsi, ou non** : en pixels nets (fiche 214 ; le « nearest
    /// neighbor » de PureRef), en niveaux de gris (fiche 215).
    Affichage(Affichage),
    /// **Les choix d'une vidéo** (VIDEO-2, fiche 170) : qu'elle joue seule, ou à son ▶ ; faire
    /// entrer dans le document une vidéo gardée à côté.
    Video(Choix),
    /// **Détourer les images choisies** : la forme principale seule, par l'IA (DETOURER-1, fiche
    /// 121) ; ou **retirer leur fond uni**, exactement (DETOURER-3).
    Detourer,
    RetirerLeFondUni,
    Verrouiller,
    /// Pousser la sélection d'un cran, ou de dix.
    Pousser(Sens, bool),
    // Naviguer.
    ToutCadrer,
    /// Revenir au lieu d'où la caméra est partie, ou y repartir (RETOUR-1, fiche 99).
    VuePrecedente,
    VueSuivante,
    CadrerLaSelection,
    /// Suivre la flèche choisie jusqu'à son autre bout (LIEN-2, fiche 102) — `Ctrl`+clic à la
    /// souris.
    SuivreLeLien,
    /// Retirer tous les coudes des flèches choisies : chacune reprend le chemin que Glucose lui
    /// trace (sa capture du 17/11).
    RedresserLaFleche,
    /// La fenêtre des liens du nœud choisi (LIEN-3, fiche 102), et aller au nœud qu'on y a
    /// choisi.
    MontrerLesLiens,
    AllerAuNoeud,
    /// Ranger en colonnes ce que portent les membranes choisies (COLONNES-1, fiche 92).
    DisposerEnColonnes,
    /// N'avoir plus que la membrane choisie, et la quitter (FOCUS-1, fiche 95) : un geste
    /// choisi, plus un effet du zoom.
    EntrerDansLaMembrane,
    SortirDeLaMembrane,
    ModeReference,
    /// **Renommer le dossier choisi** (`F2`, RENOMMER-1, fiche 120).
    RenommerLeDossier,
    /// **La barre de Windows** à la place de la bande, ou la bande de nouveau (BARRE-3, fiche 120).
    BarreDuSysteme,
    /// **Le plein écran** (`F11`, FENETRE-1, fiche 120) : la fenêtre couvre l'écran, l'interface
    /// reste.
    PleinEcran,
    /// **L'échelle de l'interface** (ECHELLE-1, fiche 121) : un cran de plus, un de moins, 100 %.
    Echelle(Vers),
    /// **Le mode zen** (`Maj+F11`) : plus aucune interface, la fenêtre telle qu'elle est (ZEN-1).
    ModeZen,
    /// `Espace` : la navigation, qui lâche ce qu'on tenait — pas l'outil Main seul.
    Naviguer,
    Echap,
    /// Un signet de vue (1 à 9) : le poser, ou y voler.
    PoserLeSignet(u8),
    AllerAuSignet(u8),
    // Les outils.
    Outil(ActiveTool),
    // Les flèches : la relation (1 à 6), ou aucune.
    Relation(Option<u8>),
    // Les post-it : un opérateur (ET, OU, MAIS, PARCE QUE), ou aucun (OPERATEUR-1, fiche 98).
    Operateur(Option<StickyOperator>),
    // La couleur de ce qui est choisi : une teinte du nuancier, ou par défaut (COULEUR-1).
    Couleur(Option<u8>),
    /// **Dater ce qui est choisi** : une année, une plage, une ère (DATE-1, fiche 113).
    Dater,
    /// **Répondre au nœud choisi**, en un geste : un texte à côté, et la flèche « réponse » (fiche 201).
    Repondre,
    /// **Ce que les autres ont changé depuis son dernier geste**, choisi et cadré (fiche 203).
    QuoiDeNeuf,
    /// La roue de couleur, pour une couleur hors du nuancier (ROUE-1, fiche 99).
    RoueDeCouleur,
    // Ce que le menu porte aussi (ACCES-1) : chaque action du menu qui ne dépend pas d'un
    // onglet est une commande — la palette les porte toutes.
    EnregistrerLImage,
    /// Relier un nœud au fichier qu'il montrait, introuvable (ABSENT-1, fiche 176).
    RetrouverLeFichier,
    RemplacerParLImage,
    StoryboardDeLaSelection,
    LireLeStoryboard,
    ExporterLesPlanches,
    Signets,
    NouvelOnglet,
    ImporterUnDocument,
    JournalTechnique,
    VoirCeQuiPart,
    // Chercher (fiche 89).
    Chercher,
    ResultatSuivant,
    ResultatPrecedent,
    // L'interface.
    Palette,
    /// Changer le raccourci d'une commande (P4, fiche 74).
    ChangerUnRaccourci,
    /// Rendre tous les raccourcis de Glucose : la couche de l'utilisateur s'oublie.
    RetablirLesRaccourcis,
    /// Remettre chaque tiroir du côté de son bouton (DISPOSITION-1, fiche 219).
    RemettreLesTiroirs,
    /// Choisir l'interface entière (PRESET-2, fiche 219), ou enregistrer celle d'aujourd'hui (220).
    ChoisirUnPreset,
    EnregistrerUnPreset,
    /// Retirer l'accord donné aux agents : leur prochaine demande sera reposée (fiche 75).
    OublierLesAgents,
    /// **Collaborer** : la porte aux IA publiques, puis le co-working (fiche 116).
    Collaborer,
}

/// Les outils que le clavier choisit, et le nom de chacun.
const OUTILS: [(ActiveTool, &str, &str); 7] = [
    (ActiveTool::Pan, "main", "Outil Main"),
    (ActiveTool::Select, "selection", "Outil Sélection"),
    (ActiveTool::Arrow, "fleche", "Outil Flèche"),
    (ActiveTool::Sticky, "post-it", "Outil Post-it"),
    (ActiveTool::Membrane, "membrane", "Outil Membrane"),
    (ActiveTool::Text, "texte", "Outil Texte"),
    (ActiveTool::Folder, "dossier", "Outil Dossier"),
];

/// Les commandes sans paramètre : leur identifiant et leur nom.
/// Les opérateurs des post-it, et « aucun » (OPERATEUR-1, fiche 98) : leurs noms viennent du
/// noyau (`StickyOperator::id`, `label`), un seul nom pour le clavier et pour une IA.
const OPERATEURS: [Option<StickyOperator>; 5] = [
    Some(StickyOperator::And),
    Some(StickyOperator::Or),
    Some(StickyOperator::But),
    Some(StickyOperator::Because),
    None,
];

const SIMPLES: [(Commande, &str, &str); 76] = [
    (
        Commande::NouveauDocument,
        "nouveau-document",
        "Nouveau document",
    ),
    (Commande::OuvrirUnDocument, "ouvrir", "Ouvrir un document…"),
    (Commande::Enregistrer, "enregistrer", "Enregistrer"),
    (
        Commande::EnregistrerSous,
        "enregistrer-sous",
        "Enregistrer sous…",
    ),
    (Commande::Exporter, "exporter", "Exporter…"),
    (
        Commande::DossierDuDisque,
        "dossier-du-disque",
        "Dossier du disque…",
    ),
    (
        Commande::ImporterDesImages,
        "importer-des-images",
        crate::interactions::clipboard::NOM_DE_L_IMPORT,
    ),
    (Commande::TimeMachine, "time-machine", "Time Machine"),
    (
        Commande::Frise,
        "frise-chronologique",
        "Frise chronologique",
    ),
    (
        Commande::NePlusRegarder,
        "ne-plus-regarder-le-domaine",
        "Ne plus regarder le domaine",
    ),
    (Commande::Annuler, "annuler", "Annuler"),
    (Commande::Retablir, "retablir", "Rétablir"),
    (Commande::Copier, "copier", "Copier"),
    (Commande::Couper, "couper", "Couper"),
    (Commande::Coller, "coller", "Coller"),
    (Commande::Dupliquer, "dupliquer", "Dupliquer"),
    (Commande::Grouper, "grouper", "Grouper dans une membrane"),
    (Commande::ToutChoisir, "tout-choisir", "Tout choisir"),
    (Commande::Supprimer, "supprimer", "Supprimer"),
    (Commande::PremierPlan, "premier-plan", "Premier plan"),
    (Commande::ArrierePlan, "arriere-plan", "Arrière-plan"),
    (
        Commande::RetirerLesBordures,
        "retirer-les-bordures",
        "Retirer les bordures",
    ),
    (
        Commande::Retourner(Retournement::Horizontal),
        "image.retourner-h",
        "Retourner horizontalement",
    ),
    (
        Commande::Retourner(Retournement::Vertical),
        "image.retourner-v",
        "Retourner verticalement",
    ),
    (
        Commande::Remettre(Remise::TailleEtAngle),
        "image.origine",
        "Taille et angle d'origine",
    ),
    (
        Commande::Remettre(Remise::Cadre),
        "image.cadre-d-origine",
        "Cadre d'origine",
    ),
    (
        Commande::Remettre(Remise::Opacite),
        "image.opaque",
        "Rendre opaque",
    ),
    (
        Commande::Affichage(Affichage::PixelsNets),
        "image.pixels-nets",
        "Pixels nets ou lissés",
    ),
    (
        Commande::Affichage(Affichage::Gris),
        "image.gris",
        "Niveaux de gris ou couleurs",
    ),
    (
        Commande::Detourer,
        "image.detourer",
        "Détourer : la forme principale",
    ),
    (
        Commande::RetirerLeFondUni,
        "image.retirer-le-fond",
        "Retirer le fond uni",
    ),
    (
        Commande::Verrouiller,
        "verrouiller",
        "Verrouiller ou déverrouiller",
    ),
    (Commande::ToutCadrer, "tout-cadrer", "Tout cadrer"),
    (Commande::VuePrecedente, "vue.precedente", "Vue précédente"),
    (Commande::VueSuivante, "vue.suivante", "Vue suivante"),
    (
        Commande::RoueDeCouleur,
        "couleur.roue",
        "Couleur : la roue…",
    ),
    (
        Commande::CadrerLaSelection,
        "cadrer-la-selection",
        "Cadrer la sélection",
    ),
    (Commande::SuivreLeLien, "lien.suivre", "Suivre le lien"),
    (
        Commande::RedresserLaFleche,
        "fleche.redresser",
        "Redresser la flèche",
    ),
    (
        Commande::MontrerLesLiens,
        "liens.montrer",
        "Montrer ses liens",
    ),
    (Commande::AllerAuNoeud, "liens.aller", "Aller à ce nœud"),
    (
        Commande::DisposerEnColonnes,
        "disposer-en-colonnes",
        "Disposer en colonnes",
    ),
    (
        Commande::EntrerDansLaMembrane,
        "entrer-dans-la-membrane",
        "Entrer dans la membrane",
    ),
    (
        Commande::SortirDeLaMembrane,
        "sortir-de-la-membrane",
        "Sortir de la membrane",
    ),
    (Commande::ModeReference, "mode-reference", "Mode référence"),
    (Commande::PleinEcran, "plein-ecran", "Plein écran"),
    (
        Commande::BarreDuSysteme,
        "barre-du-systeme",
        "Barre de Windows",
    ),
    (
        Commande::RenommerLeDossier,
        "renommer-le-dossier",
        "Renommer le dossier…",
    ),
    (Commande::ModeZen, "mode-zen", "Mode zen"),
    (
        Commande::Naviguer,
        "naviguer",
        "Naviguer (lâcher la sélection)",
    ),
    (Commande::Echap, "echap", "Annuler le geste en cours"),
    (
        Commande::EnregistrerLImage,
        "enregistrer-l-image",
        "Enregistrer l'image sous…",
    ),
    (
        Commande::RetrouverLeFichier,
        "retrouver-le-fichier",
        "Retrouver le fichier…",
    ),
    (
        Commande::RemplacerParLImage,
        "remplacer-par-l-image",
        "Remplacer par l'image",
    ),
    (Commande::Dater, "dater", "Dater…"),
    (Commande::Repondre, "repondre", "Répondre"),
    (Commande::QuoiDeNeuf, "quoi-de-neuf", "Quoi de neuf"),
    (
        Commande::StoryboardDeLaSelection,
        "storyboard-de-la-selection",
        "Storyboard de la sélection",
    ),
    (
        Commande::LireLeStoryboard,
        "lire-le-storyboard",
        "Lire le storyboard",
    ),
    (
        Commande::ExporterLesPlanches,
        "exporter-les-planches",
        "Exporter en planches…",
    ),
    (Commande::Signets, "signets", "Signets…"),
    (Commande::NouvelOnglet, "nouvel-onglet", "Nouveau board"),
    (
        Commande::ImporterUnDocument,
        "importer-un-document",
        "Importer un document…",
    ),
    (
        Commande::JournalTechnique,
        "journal-technique",
        "Journal technique…",
    ),
    (
        Commande::VoirCeQuiPart,
        "voir-ce-qui-part",
        "Voir ce qui part",
    ),
    (Commande::Chercher, "chercher", "Chercher…"),
    (
        Commande::ResultatSuivant,
        "chercher.suivant",
        "Résultat suivant",
    ),
    (
        Commande::ResultatPrecedent,
        "chercher.precedent",
        "Résultat précédent",
    ),
    (Commande::Palette, "palette", "Palette de commandes"),
    (
        Commande::ChangerUnRaccourci,
        "raccourci.changer",
        "Changer un raccourci…",
    ),
    (
        Commande::RetablirLesRaccourcis,
        "raccourcis.retablir",
        "Rétablir tous les raccourcis de Glucose…",
    ),
    (
        Commande::RemettreLesTiroirs,
        "tiroirs.remettre",
        "Remettre les tiroirs à leur place",
    ),
    (Commande::ChoisirUnPreset, "preset.choisir", "Preset…"),
    (
        Commande::EnregistrerUnPreset,
        "preset.enregistrer",
        "Enregistrer comme preset…",
    ),
    (
        Commande::OublierLesAgents,
        "agents.oublier",
        "Retirer l'accord des agents…",
    ),
    (
        Commande::Collaborer,
        "collaborer",
        "Collaborer — la porte aux IA publiques…",
    ),
];

impl Commande {
    /// **Toutes les commandes**, dans l'ordre où la palette les montre.
    pub fn toutes() -> Vec<Commande> {
        let mut v: Vec<Commande> = SIMPLES.iter().map(|(c, _, _)| *c).collect();
        v.extend(
            Sens::TOUS
                .iter()
                .flat_map(|&s| [Commande::Pousser(s, false), Commande::Pousser(s, true)]),
        );
        v.extend(Vers::TOUS.map(Commande::Echelle));
        v.extend(Choix::TOUS.map(Commande::Video));
        v.extend(OUTILS.iter().map(|(o, _, _)| Commande::Outil(*o)));
        v.extend((1..=9).map(Commande::AllerAuSignet));
        v.extend((1..=9).map(Commande::PoserLeSignet));
        v.extend((1..=6).map(|r| Commande::Relation(Some(r))));
        v.push(Commande::Relation(None));
        v.extend(OPERATEURS.map(Commande::Operateur));
        v.extend((0..NOMS.len() as u8).map(|r| Commande::Couleur(Some(r))));
        v.push(Commande::Couleur(None));
        v
    }

    /// **Son identifiant** : ce qu'une couche de raccourcis écrit. Stable — un fork, un preset,
    /// un fichier de l'utilisateur le nomment.
    pub fn id(self) -> String {
        match self {
            Commande::Pousser(s, dix) => {
                format!("pousser.{}{}", s.nom(), if dix { ".dix" } else { "" })
            }
            Commande::Echelle(vers) => format!("interface.{}", vers.id()),
            Commande::Video(choix) => format!("video.{}", choix.id()),
            Commande::Outil(o) => format!("outil.{}", Self::outil(o).1),
            Commande::AllerAuSignet(n) => format!("signet.aller.{n}"),
            Commande::PoserLeSignet(n) => format!("signet.poser.{n}"),
            Commande::Relation(Some(r)) => format!("relation.{r}"),
            Commande::Relation(None) => "relation.aucune".to_string(),
            Commande::Operateur(o) => {
                format!("operateur.{}", o.map_or("aucun", StickyOperator::id))
            }
            Commande::Couleur(Some(r)) => format!("couleur.{}", nom_de_teinte(r).0),
            Commande::Couleur(None) => "couleur.par-defaut".to_string(),
            simple => Self::simple(simple).1.to_string(),
        }
    }

    /// **Son nom à l'écran** : ce que la palette montre.
    pub fn nom(self) -> String {
        match self {
            Commande::Pousser(s, dix) => format!(
                "Pousser la sélection vers {} ({})",
                match s {
                    Sens::Gauche => "la gauche",
                    Sens::Droite => "la droite",
                    Sens::Haut => "le haut",
                    Sens::Bas => "le bas",
                },
                if dix { "dix pas" } else { "un pas" }
            ),
            Commande::Echelle(vers) => vers.nom().to_string(),
            Commande::Video(choix) => choix.nom().to_string(),
            Commande::Outil(o) => Self::outil(o).2.to_string(),
            Commande::AllerAuSignet(n) => format!("Aller au signet {n}"),
            Commande::PoserLeSignet(n) => format!("Poser le signet {n}"),
            Commande::Relation(Some(r)) => format!("Flèches : relation {r}"),
            Commande::Relation(None) => "Flèches : sans relation".to_string(),
            Commande::Operateur(None) => "Post-it : sans opérateur".to_string(),
            Commande::Operateur(Some(o)) => format!("Post-it : opérateur {}", o.label()),
            Commande::Couleur(Some(r)) => format!("Couleur : {}", nom_de_teinte(r).1),
            Commande::Couleur(None) => "Couleur par défaut".to_string(),
            simple => Self::simple(simple).2.to_string(),
        }
    }

    /// **La commande de cet identifiant**, si elle existe.
    pub fn de_l_id(id: &str) -> Option<Commande> {
        Self::toutes().into_iter().find(|c| c.id() == id)
    }

    /// **Sa répétition au maintien d'une touche rend-elle un service ?** (KEY-2) Pousser d'un
    /// pas de plus, défaire d'un cran de plus : oui. Coller, dupliquer, ouvrir : jamais — un
    /// `Ctrl+V` maintenu collait cinquante images par seconde.
    pub fn repetable(self) -> bool {
        matches!(
            self,
            Commande::Pousser(..)
                | Commande::Annuler
                | Commande::Retablir
                | Commande::VuePrecedente
                | Commande::VueSuivante
        )
    }

    fn simple(c: Commande) -> (Commande, &'static str, &'static str) {
        SIMPLES
            .iter()
            .copied()
            .find(|(s, _, _)| *s == c)
            .unwrap_or((c, "", ""))
    }

    fn outil(o: ActiveTool) -> (ActiveTool, &'static str, &'static str) {
        OUTILS
            .iter()
            .copied()
            .find(|(t, _, _)| *t == o)
            .unwrap_or((o, "", ""))
    }
}

/// Le nom d'une teinte du nuancier : son identifiant, ce que la palette en dit.
fn nom_de_teinte(rang: u8) -> (&'static str, &'static str) {
    NOMS.get(usize::from(rang)).copied().unwrap_or(("", ""))
}

/// **Les raccourcis de Glucose**, la couche de base.
pub const RACCOURCIS_DE_GLUCOSE: &str = include_str!("../assets/raccourcis/glucose.txt");

/// **Le clavier de Glucose** : sa couche de base, la couche de l'utilisateur au-dessus — vide
/// tant qu'il n'a rien changé (P4, fiche 74) —, et les lignes que la base n'a pas pu lire : une
/// épreuve exige qu'il n'y en ait aucune, et que chaque commande nommée existe.
pub fn clavier_de_glucose() -> (Clavier, Vec<ErreurDeLigne>) {
    let (couche, erreurs) = Couche::lire("glucose", RACCOURCIS_DE_GLUCOSE);
    let utilisateur = Couche::nommee(utilisateur::COUCHE);
    (Clavier::de(vec![couche, utilisateur]), erreurs)
}

#[cfg(test)]
mod tests;
