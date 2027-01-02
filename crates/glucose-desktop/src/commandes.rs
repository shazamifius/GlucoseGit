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
use crate::interactions::geste_de_photo::GesteDePhoto;
use crate::interactions::video::Choix;
use crate::ui::couleurs::NOMS;
use crate::ui::ActiveTool;
pub use dire::dire_la_commande;
use glucose_core::raccourcis::{Clavier, Couche, ErreurDeLigne};
use glucose_core::store::{Bord, Entourage, Rangee, Voisine};
use glucose_core::types::{Affichage, Mesure, Remise, Retournement, StickyOperator};
use simples::SIMPLES;

pub(crate) mod applique;
pub(crate) mod barre;
mod contours;
pub(crate) mod dire;
mod executer;
pub(crate) mod palette;
mod simples;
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

    /// **Le bord sur lequel ce sens aligne** (ALIGNER, fiche 223).
    pub fn bord(self) -> Bord {
        match self {
            Sens::Gauche => Bord::Gauche,
            Sens::Droite => Bord::Droite,
            Sens::Haut => Bord::Haut,
            Sens::Bas => Bord::Bas,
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
    /// À la corbeille du système ; la liste le rend (fiche 732).
    JeterLeDocument,
    Enregistrer,
    EnregistrerSous,
    Exporter,
    ImporterDesImages,
    /// N'importe quels fichiers, par le sélecteur du système.
    ImporterDesFichiers,
    /// **Un dossier d'un PC en miroir** (DISQUE-1, fiche 164) : le choisir revient à le lâcher.
    DossierDuDisque,
    /// **Montrer où le document est rangé** (fiche 233 ; « Ouvrir l'emplacement de la scène » de
    /// PureRef) : son dossier, dans l'explorateur du système.
    OuvrirLEmplacement,
    TimeMachine,
    /// **L'arbre des membranes** (fiche 235) : le tiroir qui les montre en liste.
    Arbre,
    /// Ce que seul un bouton savait faire (fiche 689).
    Barre(barre::Barre),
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
    /// Tout ce que les flèches relient à ce qui est choisi (fiche 504).
    ChoisirLesRelies,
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
    /// **Les images choisies à la même mesure** (fiche 226 ; le « Normalize » de PureRef) : la
    /// hauteur, la largeur, le plus grand côté, l'aire ou l'échelle, à leur moyenne géométrique.
    Normaliser(Mesure),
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
    /// **Aligner la sélection sur son bord le plus avancé de ce côté** (ALIGNER, fiche 223).
    Aligner(Sens),
    /// **Distribuer la sélection en ligne ou en colonne**, à l'écart du tiroir Ordonner
    /// (DISTRIBUER, fiche 224).
    Distribuer(Rangee),
    /// **Empiler les images choisies en éventail** : chacune dépasse de celle qui la recouvre
    /// (EMPILER) ; « Distribuer » les remet côte à côte.
    Empiler,
    // Naviguer.
    ToutCadrer,
    /// **Regarder l'image suivante, ou la précédente**, dans l'ordre d'ajout (fiche 232) : elle
    /// devient la sélection et la vue la cadre.
    ImageSuivante,
    ImagePrecedente,
    /// **Le nœud suivant, ou le précédent**, dans l'ordre de l'arbre des membranes (fiche 538) : il
    /// devient la sélection, et la vue le suit s'il ne se voyait pas.
    NoeudVoisin(Voisine),
    /// Zoomer, dézoomer d'un cran de molette, ou rendre 100 % (ZOOM-CLAVIER, fiche 222).
    Zoomer,
    Dezoomer,
    ZoomCent,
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
    /// Les discussions en colonnes, le reste resserré dans son ordre (ORDRE-2, fiche 587).
    Ranger,
    /// Revenir du dernier rangement, son message parti (fiche 602).
    DefaireLeRangement,
    /// N'avoir plus que la membrane choisie, et la quitter (FOCUS-1, fiche 95) : un geste
    /// choisi, plus un effet du zoom.
    EntrerDansLaMembrane,
    SortirDeLaMembrane,
    ModeReference,
    /// **Renommer le dossier choisi** (`F2`, RENOMMER-1, fiche 120).
    RenommerLeDossier,
    /// **Écrire dans le nœud choisi, ou y entrer** (`Entrée`, fiche 654) : ce que fait un double-clic.
    OuvrirLeChoisi,
    /// **Nommer la membrane choisie** (fiche 676) : ce que fait le double-clic sur son bord.
    NommerLaMembrane,
    /// Tourner d'un quart de tour les photos choisies (fiche 654).
    TournerDUnQuart,
    /// Armer un geste sur les photos choisies : les recadrer, régler leur opacité (fiche 654).
    ArmerLaPhoto(GesteDePhoto),
    /// Un dossier du disque devient un dossier du document, photos comprises (fiche 504).
    GarderLesPhotos,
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
    /// Le contour des textes choisis, ou leur halo (CONTOUR-1, fiche 709).
    Entourer(Entourage),
    /// **Dater ce qui est choisi** : une année, une plage, une ère (DATE-1, fiche 113).
    Dater,
    /// **La copie de secours en `.md`** (conformité NASA) : tout le texte, recopié en Markdown.
    CopieMd,
    /// **« Mises à jour… »** : couper ou rétablir la recherche d'une version neuve.
    MisesAJour,
    /// La taille de la minicarte (fiche 455).
    Minicarte,
    /// **« Texte nu »** : les textes sans leur papier, ou avec (fiche 670).
    TexteNu,
    /// **« L'interface neuve »**, ou l'ancienne (fiche 708).
    InterfaceNeuve,
    /// **« Réglages… »** : la fenêtre qui regroupe les réglages, avec leur état.
    Reglages,
    /// **Répondre au nœud choisi**, en un geste : un texte à côté, et la flèche « réponse » (fiche 201).
    Repondre,
    /// **Ce que les autres ont changé depuis son dernier geste**, choisi et cadré (fiche 203).
    QuoiDeNeuf,
    /// **Aller à la plus ancienne réponse à ses textes qu'il n'a pas lue** (LU-1, fiche 690) : le clic sur « 2 réponses ».
    ReponseSuivante,
    /// La roue de couleur, pour une couleur hors du nuancier (ROUE-1, fiche 99).
    RoueDeCouleur,
    // Ce que le menu porte aussi (ACCES-1) : chaque action du menu qui ne dépend pas d'un
    // onglet est une commande — la palette les porte toutes.
    EnregistrerLImage,
    /// Relier un nœud au fichier qu'il montrait, introuvable (ABSENT-1, fiche 176).
    RetrouverLeFichier,
    /// Écrire un script dans son fichier, ou dans un autre (fiche 486).
    EnregistrerLeScript,
    /// Le même, ailleurs : son fichier reste offert, et cet autre aussi (fiche 486).
    EnregistrerLeScriptSous,
    /// Montrer ce que ce fichier contenait avant qu'on y écrive (fiche 486).
    MontrerLAncienScript,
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
    /// Un preset posé sur GitHub (fiche 258).
    InstallerUnPlugin,
    /// Les plugins installés : les mettre à jour, les retirer.
    GererLesPlugins,
    EnregistrerUnPreset,
    /// Changer une couleur de l'interface à la roue (THEME-2, fiche 221).
    CouleurDeLInterface,
    /// Retirer l'accord donné aux agents : leur prochaine demande sera reposée (fiche 75).
    OublierLesAgents,
    /// **Collaborer** : la porte aux IA publiques, puis le co-working (fiche 116).
    Collaborer,
}

/// Les outils que le clavier choisit, et le nom de chacun.
const OUTILS: [(ActiveTool, &str, &str); 8] = [
    (ActiveTool::Pan, "main", "Outil Main : déplacer la vue"),
    (
        ActiveTool::Select,
        "selection",
        "Outil Sélection : sélectionner",
    ),
    (ActiveTool::Arrow, "fleche", "Outil Flèche"),
    (ActiveTool::Sticky, "post-it", "Outil Post-it"),
    (ActiveTool::Membrane, "membrane", "Outil Membrane"),
    (ActiveTool::Text, "texte", "Outil Texte"),
    (ActiveTool::Folder, "dossier", "Outil Dossier"),
    (
        ActiveTool::Plusieurs,
        "plusieurs",
        "Choisir plusieurs blocs",
    ),
];

/// Les opérateurs des post-it, et « aucun » (OPERATEUR-1, fiche 98) : leurs noms viennent du
/// noyau (`StickyOperator::id`, `label`), un seul nom pour le clavier et pour une IA.
const OPERATEURS: [Option<StickyOperator>; 5] = [
    Some(StickyOperator::And),
    Some(StickyOperator::Or),
    Some(StickyOperator::But),
    Some(StickyOperator::Because),
    None,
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
        v.extend(Sens::TOUS.map(Commande::Aligner));
        v.extend([Rangee::Ligne, Rangee::Colonne].map(Commande::Distribuer));
        v.extend(Vers::TOUS.map(Commande::Echelle));
        v.extend(Choix::TOUS.map(Commande::Video));
        v.extend(OUTILS.iter().map(|(o, _, _)| Commande::Outil(*o)));
        v.extend(barre::Barre::toutes());
        v.extend((1..=9).map(Commande::AllerAuSignet));
        v.extend((1..=9).map(Commande::PoserLeSignet));
        v.extend((1..=6).map(|r| Commande::Relation(Some(r))));
        v.push(Commande::Relation(None));
        v.extend(OPERATEURS.map(Commande::Operateur));
        v.extend((0..NOMS.len() as u8).map(|r| Commande::Couleur(Some(r))));
        v.push(Commande::Couleur(None));
        v.extend(contours::TOUS.map(Commande::Entourer));
        v
    }

    /// **Son identifiant** : ce qu'une couche de raccourcis écrit. Stable — un fork, un preset,
    /// un fichier de l'utilisateur le nomment.
    pub fn id(self) -> String {
        match self {
            Commande::Pousser(s, dix) => {
                format!("pousser.{}{}", s.nom(), if dix { ".dix" } else { "" })
            }
            Commande::Aligner(s) => format!("aligner.{}", s.nom()),
            Commande::Distribuer(Rangee::Ligne) => "distribuer.ligne".to_string(),
            Commande::Distribuer(Rangee::Colonne) => "distribuer.colonne".to_string(),
            Commande::Echelle(vers) => format!("interface.{}", vers.id()),
            Commande::Video(choix) => format!("video.{}", choix.id()),
            Commande::Outil(o) => format!("outil.{}", Self::outil(o).1),
            Commande::Barre(b) => b.id().to_string(),
            Commande::AllerAuSignet(n) => format!("signet.aller.{n}"),
            Commande::PoserLeSignet(n) => format!("signet.poser.{n}"),
            Commande::Relation(Some(r)) => format!("relation.{r}"),
            Commande::Relation(None) => "relation.aucune".to_string(),
            Commande::Operateur(o) => {
                format!("operateur.{}", o.map_or("aucun", StickyOperator::id))
            }
            Commande::Couleur(Some(r)) => format!("couleur.{}", nom_de_teinte(r).0),
            Commande::Couleur(None) => "couleur.par-defaut".to_string(),
            Commande::Entourer(voulu) => contours::id(voulu).to_string(),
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
            Commande::Aligner(s) => match s {
                Sens::Gauche => "Aligner à gauche",
                Sens::Droite => "Aligner à droite",
                Sens::Haut => "Aligner en haut",
                Sens::Bas => "Aligner en bas",
            }
            .to_string(),
            Commande::Distribuer(Rangee::Ligne) => "Distribuer en ligne".to_string(),
            Commande::Distribuer(Rangee::Colonne) => "Distribuer en colonne".to_string(),
            Commande::Echelle(vers) => vers.nom().to_string(),
            Commande::Video(choix) => choix.nom().to_string(),
            Commande::Outil(o) => Self::outil(o).2.to_string(),
            Commande::Barre(b) => b.nom().to_string(),
            Commande::AllerAuSignet(n) => format!("Aller au signet {n}"),
            Commande::PoserLeSignet(n) => format!("Poser le signet {n}"),
            Commande::Relation(Some(r)) => format!("Flèches : relation {r}"),
            Commande::Relation(None) => "Flèches : sans relation".to_string(),
            Commande::Operateur(None) => "Post-it : sans opérateur".to_string(),
            Commande::Operateur(Some(o)) => format!("Post-it : opérateur {}", o.label()),
            Commande::Couleur(Some(r)) => format!("Couleur : {}", nom_de_teinte(r).1),
            Commande::Couleur(None) => "Couleur par défaut".to_string(),
            Commande::Entourer(voulu) => contours::nom(voulu).to_string(),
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
                | Commande::NoeudVoisin(_)
        )
    }

    /// **Elle retire ou jette** (🐞 657) : la palette ne la conseille pas tant qu'on ne l'a ni nommée, ni choisie soi-même.
    pub fn retire(self) -> bool {
        matches!(
            self,
            Commande::JeterLeDocument
                | Commande::Barre(barre::Barre::SupprimerLOnglet)
                | Commande::Supprimer
                | Commande::Couper
                | Commande::RemplacerParLImage
                | Commande::OublierLesAgents
        )
    }

    /// Ce qui lit le document qu'on voit sans rien y changer : se fait sur le passé regardé comme au présent.
    pub fn choisit_ou_copie(self) -> bool {
        matches!(self, Commande::Copier | Commande::ToutChoisir)
    }

    /// **Se fait-elle pendant qu'on regarde le passé ?** (🐞 31, fiche 399) Le passé ne se
    /// modifie pas : on y regarde, on s'y déplace, on enregistre ou quitte le document, on règle
    /// Glucose. Ce qui changerait un nœud, ou arme un geste sur le canevas, attend le présent. Un
    /// seul `match`, sans joker : une commande ajoutée choisit son camp pour compiler.
    pub fn se_fait_dans_le_passe(self) -> bool {
        use Commande as C;
        match self {
            C::NouveauDocument | C::OuvrirUnDocument | C::Enregistrer | C::EnregistrerSous => true,
            C::DossierDuDisque | C::OuvrirLEmplacement | C::TimeMachine | C::Arbre | C::Frise => {
                true
            }
            C::NePlusRegarder | C::ToutCadrer | C::ImageSuivante | C::ImagePrecedente => true,
            C::Zoomer | C::Dezoomer | C::ZoomCent | C::VuePrecedente | C::VueSuivante => true,
            C::CadrerLaSelection | C::SuivreLeLien | C::AllerAuNoeud | C::ModeReference => true,
            C::BarreDuSysteme | C::PleinEcran | C::Echelle(_) | C::ModeZen | C::Naviguer => true,
            C::Echap | C::PoserLeSignet(_) | C::AllerAuSignet(_) | C::Signets => true,
            C::MisesAJour | C::Minicarte | C::TexteNu | C::Reglages | C::QuoiDeNeuf => true,
            C::JournalTechnique | C::InterfaceNeuve => true,
            C::VoirCeQuiPart | C::Chercher | C::ResultatSuivant | C::ResultatPrecedent => true,
            C::Palette | C::ChangerUnRaccourci | C::RetablirLesRaccourcis => true,
            C::RemettreLesTiroirs | C::CouleurDeLInterface | C::GererLesPlugins => true,
            C::InstallerUnPlugin | C::OublierLesAgents | C::Collaborer => true,
            C::Barre(b) => b.se_fait_dans_le_passe(),
            C::Exporter | C::ImporterDesImages | C::Annuler | C::Retablir | C::Copier => false,
            C::ImporterDesFichiers => false,
            C::Couper | C::Coller | C::Dupliquer | C::Grouper | C::ToutChoisir | C::Supprimer => {
                false
            }
            C::PremierPlan | C::ArrierePlan | C::RetirerLesBordures | C::Retourner(_) => false,
            C::Remettre(_) | C::Normaliser(_) | C::Affichage(_) | C::Video(_) | C::Detourer => {
                false
            }
            C::RetirerLeFondUni | C::Verrouiller | C::Pousser(..) | C::Aligner(_) => false,
            C::Distribuer(_) | C::Empiler | C::RedresserLaFleche | C::MontrerLesLiens => false,
            C::DisposerEnColonnes | C::Ranger | C::DefaireLeRangement => false,
            C::EntrerDansLaMembrane | C::SortirDeLaMembrane => false,
            C::OuvrirLeChoisi | C::NommerLaMembrane => false,
            C::TournerDUnQuart | C::ArmerLaPhoto(_) => false,
            C::RenommerLeDossier | C::Outil(_) | C::Relation(_) | C::Operateur(_) => false,
            C::Entourer(_) => false,
            C::Couleur(_) | C::Dater | C::CopieMd | C::Repondre | C::RoueDeCouleur => false,
            C::EnregistrerLImage | C::RetrouverLeFichier | C::RemplacerParLImage => false,
            C::EnregistrerLeScript | C::EnregistrerLeScriptSous => false,
            C::MontrerLAncienScript | C::ReponseSuivante => false,
            C::StoryboardDeLaSelection | C::LireLeStoryboard | C::ExporterLesPlanches => false,
            C::NouvelOnglet | C::ImporterUnDocument | C::ChoisirUnPreset => false,
            C::EnregistrerUnPreset | C::ChoisirLesRelies | C::GarderLesPhotos => false,
            C::JeterLeDocument => false,
            // Le passé ne montre pas ce qu'on choisit : l'anneau n'y serait pas.
            C::NoeudVoisin(_) => false,
        }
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
mod chemins_tests;
#[cfg(test)]
mod tests;
