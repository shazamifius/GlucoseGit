//! **Les commandes sans paramètre** (P4, fiche 72) : leur identifiant et leur nom, dans l'ordre
//! où la palette les montre. Sortie de `commandes.rs` à 600 lignes (le cliquet des 600 lignes).

use super::Commande;
use crate::interactions::geste_de_photo::GesteDePhoto;
use glucose_core::store::Voisine;
use glucose_core::types::{Affichage, Mesure, Remise, Retournement};

/// Les commandes sans paramètre : leur identifiant et leur nom.
pub(super) const SIMPLES: &[(Commande, &str, &str)] = &[
    (
        Commande::NouveauDocument,
        "nouveau-document",
        "Nouveau document",
    ),
    (Commande::OuvrirUnDocument, "ouvrir", "Ouvrir un document…"),
    (
        Commande::JeterLeDocument,
        "jeter-le-document",
        "Jeter ce document",
    ),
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
    (
        Commande::ImporterDesFichiers,
        "importer-des-fichiers",
        "Ajouter des fichiers…",
    ),
    (Commande::TimeMachine, "time-machine", "Time Machine"),
    (Commande::Arbre, "arbre", "Arbre des membranes"),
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
    (
        Commande::ChoisirLesRelies,
        "choisir-les-relies",
        "Choisir tout ce qui est relié",
    ),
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
        Commande::TournerDUnQuart,
        "image.quart-de-tour",
        "Tourner de 90°",
    ),
    (
        Commande::ArmerLaPhoto(GesteDePhoto::Recadrer),
        "image.recadrer",
        "Recadrer : tire un côté",
    ),
    (
        Commande::ArmerLaPhoto(GesteDePhoto::Opacite),
        "image.opacite",
        "Régler l'opacité : glisse sur la photo",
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
    (Commande::Empiler, "empiler", "Empiler en éventail"),
    (
        Commande::Normaliser(Mesure::Hauteur),
        "normaliser.hauteur",
        "Normaliser la hauteur",
    ),
    (
        Commande::Normaliser(Mesure::Largeur),
        "normaliser.largeur",
        "Normaliser la largeur",
    ),
    (
        Commande::Normaliser(Mesure::Taille),
        "normaliser.taille",
        "Normaliser la taille (le plus grand côté)",
    ),
    (
        Commande::Normaliser(Mesure::Aire),
        "normaliser.aire",
        "Normaliser l'aire",
    ),
    (
        Commande::Normaliser(Mesure::Echelle),
        "normaliser.echelle",
        "Normaliser l'échelle",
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
    (Commande::ImageSuivante, "image.suivante", "Image suivante"),
    (
        Commande::ImagePrecedente,
        "image.precedente",
        "Image précédente",
    ),
    (
        Commande::NoeudVoisin(Voisine::Suivante),
        "noeud.suivant",
        "Bloc suivant",
    ),
    (
        Commande::NoeudVoisin(Voisine::Precedente),
        "noeud.precedent",
        "Bloc précédent",
    ),
    (Commande::Zoomer, "zoom.plus", "Zoomer"),
    (Commande::Dezoomer, "zoom.moins", "Dézoomer"),
    (Commande::ZoomCent, "zoom.cent", "Zoom à 100 %"),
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
    (Commande::AllerAuNoeud, "liens.aller", "Aller à ce bloc"),
    (
        Commande::DisposerEnColonnes,
        "disposer-en-colonnes",
        "Disposer en colonnes",
    ),
    (Commande::Ranger, "ranger", "Ranger"),
    (
        Commande::DefaireLeRangement,
        "defaire-le-rangement",
        "Défaire le rangement",
    ),
    (
        Commande::OuvrirLeChoisi,
        "ouvrir-le-choisi",
        "Écrire ou entrer",
    ),
    (
        Commande::NommerLaMembrane,
        "nommer-la-membrane",
        "Nommer la membrane",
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
    (
        Commande::GarderLesPhotos,
        "garder-les-photos",
        "Garder ses photos dans le document",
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
        Commande::EnregistrerLeScript,
        "enregistrer-le-script",
        "Enregistrer le script…",
    ),
    (
        Commande::EnregistrerLeScriptSous,
        "enregistrer-le-script-sous",
        "Enregistrer le script sous…",
    ),
    (
        Commande::MontrerLAncienScript,
        "montrer-l-ancien-script",
        "Montrer l'ancien script",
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
        Commande::ReponseSuivante,
        "reponse-suivante",
        "Aller à la réponse suivante",
    ),
    (
        Commande::OuvrirLEmplacement,
        "emplacement",
        "Ouvrir l'emplacement du document",
    ),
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
    (Commande::NouvelOnglet, "nouvel-onglet", "Nouveau tableau"),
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
        Commande::InstallerUnPlugin,
        "plugin.installer",
        "Installer un plugin…",
    ),
    (
        Commande::GererLesPlugins,
        "plugin.gerer",
        "Plugins installés…",
    ),
    (
        Commande::EnregistrerUnPreset,
        "preset.enregistrer",
        "Enregistrer comme preset…",
    ),
    (
        Commande::CouleurDeLInterface,
        "theme.couleur",
        "Couleur de l'interface…",
    ),
    (
        Commande::OublierLesAgents,
        "agents.oublier",
        "Retirer l'accord des agents…",
    ),
    (Commande::CopieMd, "copie.md", "Copie de secours en .md…"),
    (
        Commande::MisesAJour,
        "mises.a.jour",
        "Version et mises à jour…",
    ),
    (
        Commande::Minicarte,
        "minicarte",
        "Minicarte : sa taille, quand elle se montre…",
    ),
    (
        Commande::TexteNu,
        "texte-nu",
        "Texte nu : les textes sans papier, ou avec",
    ),
    (
        Commande::InterfaceNeuve,
        "interface-neuve",
        "Interface neuve",
    ),
    (Commande::Reglages, "reglages", "Réglages…"),
    (
        Commande::Collaborer,
        "collaborer",
        "Collaborer : partager, rejoindre, IA…",
    ),
];
