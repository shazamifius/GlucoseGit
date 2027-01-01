//! **Ce que le menu propose**, selon l'endroit où il s'ouvre : un onglet, une sélection, le
//! vide. Sorti de [`super`] quand la mise en page en colonnes (ACCES-1) l'a fait passer les
//! six cents lignes : ce que le menu **offre** et la façon dont il **se pose** ne changent
//! pas pour les mêmes raisons.
//!
//! **Ce qui est sans objet, la loi le dit** (APPLIQUE-1, fiche 113) : chaque endroit range ses
//! entrées par groupes, et une seule loi — celle que la palette et l'exécution lisent aussi —
//! retire celles qui ne feraient rien. Le menu avait ses propres conditions, écrites à part de
//! celles des gestes ; elles ne pouvaient que diverger.

use super::MenuAction;
use crate::commandes::applique::s_applique;
use crate::interactions::geste_de_photo::{arme, GesteDePhoto};
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::UiState;
use glucose_core::store::Store;
use glucose_core::types::Affichage;
use std::borrow::Cow;

/// Les entrées que l'état courant justifie, `None` entre deux groupes. Le troisième champ
/// n'est que l'indication d'un geste (« Double-clic », « déposer ici ») : le raccourci d'une
/// commande, le clavier le dit (P4, fiche 72).
///
/// Rien n'est grisé : une entrée sans objet **disparaît**. Griser, c'est montrer une porte
/// fermée ; retirer, c'est ne pas parler de porte du tout.
pub(super) type Def = Option<(MenuAction, &'static str, &'static str)>;

/// **Une entrée telle que le menu la pose** : son libellé peut aussi être un nom — celui d'un
/// onglet, dans leur liste (🐞 190).
pub(super) type Entree = Option<(MenuAction, Cow<'static, str>, &'static str)>;

/// **La liste de tous les onglets** (🐞 190), ouverte par « … N » : chacun par son nom, l'ouvert
/// marqué d'un ✓ — au doigt, il n'y a pas de raccourci où le dire ; devant son nom, que la
/// largeur de l'écran peut couper en « … » sans emporter la marque.
fn entrees_de_la_liste(store: &Store) -> Vec<Entree> {
    store
        .onglets()
        .enumerate()
        .map(|(rang, (_, nom, actif))| {
            let nom = if actif {
                format!("✓ {nom}")
            } else {
                nom.to_string()
            };
            Some((MenuAction::AllerALOnglet(rang), Cow::Owned(nom), ""))
        })
        .collect()
}

/// Les entrées d'un menu ouvert sur un onglet — celles du menu des feuilles d'un classeur.
fn entrees_d_onglet(store: &Store) -> Vec<Def> {
    let mut defs = vec![Some((
        MenuAction::RenommerOnglet,
        "Renommer",
        "Double-clic",
    ))];
    if store.onglets().nth(1).is_some() {
        defs.push(Some((MenuAction::SupprimerOnglet, "Supprimer", "×")));
    }
    defs.push(None);
    defs.push(Some((MenuAction::NouvelOnglet, "Nouveau tableau", "+")));
    defs.push(Some((
        MenuAction::AjouterUnDocument,
        "Importer un document…",
        "déposer ici",
    )));
    defs
}

pub(super) fn entrees(
    store: &Store,
    ui: &UiState,
    menu: Option<&MenuDesOnglets>,
) -> Option<Vec<Entree>> {
    match menu {
        Some(MenuDesOnglets::Liste) => return Some(entrees_de_la_liste(store)),
        Some(MenuDesOnglets::Champ) => {
            return Some(vec![Some((MenuAction::Paste, Cow::Borrowed("Coller"), ""))]);
        }
        // Ceux-là s'ouvrent en panneau ([`crate::ui::neuve::panneau`]).
        m if crate::ui::neuve::panneau::est_un_panneau(m) => return None,
        _ => {}
    }
    let mut defs = if menu.is_some() {
        entrees_d_onglet(store)
    } else if store.fenetre_des_liens().is_some() {
        entrees_de_la_fenetre()
    } else {
        let mut defs = match store.compte_de_la_selection() {
            0 => entrees_pour_commencer(),
            _ => Vec::new(),
        };
        defs.extend(entrees_de_l_historique());
        if store.compte_de_la_selection() > 0 {
            // Le coude sous le clic droit passe avant tout (COUDE-1).
            if ui.coude_vise.is_some() {
                defs.push(Some((
                    MenuAction::RetirerLeCoude,
                    "Retirer ce coude",
                    "Double-clic",
                )));
                defs.push(None);
            }
            defs.extend(entrees_de_selection(store, ui)?);
        } else {
            defs.extend(entrees_du_vide());
        }
        defs
    };
    // En tête, ou nulle part ([`super::coller`]).
    if super::coller::en_tete(store, ui, menu).is_some() {
        defs.retain(|def| def.is_none_or(|(action, ..)| action != MenuAction::Paste));
    }
    // Ce que la loi dit sans objet se retire (APPLIQUE-1) ; les gestes d'un onglet, qui portent
    // son nom et non une commande, restent. Les filets qui ne séparent plus rien, la mise en page
    // les tait d'elle-même : elle ne pose un filet qu'entre deux groupes non vides (`en_colonnes`).
    defs.retain(|def| def.is_none_or(|(action, ..)| garde(store, ui, action)));
    Some(
        defs.into_iter()
            .map(|d| d.map(|(a, l, k)| (a, Cow::Borrowed(l), k)))
            .collect(),
    )
}

/// **La loi garde-t-elle cette entrée ?** Une commande sans objet se retire ; le passé regardé ne se change pas.
pub(in crate::ui) fn garde(store: &Store, ui: &UiState, action: MenuAction) -> bool {
    match action.commande() {
        Some(c) => {
            let au_passe = c.se_fait_dans_le_passe() || c.choisit_ou_copie();
            (!ui.au_passe || au_passe) && s_applique(store, ui, c)
        }
        None => !ui.au_passe || !action.change_le_document(),
    }
}

/// **Dans la fenêtre des liens** (LIEN-3, fiche 102) : aller au nœud choisi, en montrer les liens,
/// fermer — elle ne change rien au document, et le menu n'offre rien qui le change.
fn entrees_de_la_fenetre() -> Vec<Def> {
    vec![
        Some((MenuAction::AllerAuNoeud, "Aller à ce bloc", "Clic")),
        Some((
            MenuAction::MontrerLesLiens,
            "Montrer ses liens",
            "Clic du milieu",
        )),
        None,
        Some((
            MenuAction::FermerLaFenetre,
            "Fermer la fenêtre des liens",
            "",
        )),
    ]
}

/// **Annuler et rétablir**, en tête de tout menu du canevas (ACCES-1) : au clavier, `Ctrl+Z`
/// et `Ctrl+Y` ; au doigt, deux et trois doigts touchés (GESTES-1) — rien ne se devinait, ni à
/// la souris sans clavier. Chacun n'existe que s'il y a quelque chose à défaire ou à refaire.
fn entrees_de_l_historique() -> Vec<Def> {
    vec![
        Some((MenuAction::Annuler, "Annuler", "")),
        Some((MenuAction::Retablir, "Rétablir", "")),
        None,
    ]
}

/// Les entrées d'un menu ouvert sur une sélection : ce qu'on fait de ce qu'on a choisi.
fn entrees_de_selection(store: &Store, ui: &UiState) -> Option<Vec<Def>> {
    // **Un dossier seul** (DOSSIER-1) : copier, dupliquer et l'ordre ne portent pas encore les
    // dossiers — les proposer mentirait. Le renommer (RENOMMER-1) et le supprimer, si.
    if store.selected_image_ids.is_empty() && store.selected_annotation_ids.is_empty() {
        return Some(vec![
            Some((MenuAction::OuvrirLeChoisi, "Entrer", "")),
            Some((MenuAction::RenommerLeDossier, "Renommer…", "")),
            Some((
                MenuAction::GarderLesPhotos,
                "Garder ses photos dans le document",
                "",
            )),
            Some((MenuAction::Delete, "Supprimer", "")),
        ]);
    }
    // « Copier » emporte tout : le lot, le texte, les images elles-mêmes — « Copier l'image »
    // n'avait plus de raison d'être un geste à part (COPIER-1, fiche 59).
    let mut defs: Vec<Def> = Vec::new();
    // Une membrane a déjà « Entrer dans la membrane », plus bas.
    if store.membranes_de_la_selection().is_empty() {
        defs.push(Some((MenuAction::OuvrirLeChoisi, "Écrire", "")));
    }
    defs.extend([
        Some((MenuAction::Copier, "Copier", "")),
        Some((MenuAction::Couper, "Couper", "")),
        Some((MenuAction::Duplicate, "Dupliquer", "")),
        Some((MenuAction::CadrerLaSelection, "Cadrer la sélection", "")),
        // Une date, une plage, une ère : la temporalité de Tauri (DATE-1, fiche 113).
        Some((MenuAction::Dater, "Dater…", "")),
        // Le geste de `glucose_repondre`, à sa main : *« le truc réponse existe pas »* (fiche 201).
        Some((MenuAction::Repondre, "Répondre", "")),
        // Ce qui a des liens les montre, amenés près de lui (LIEN-3).
        Some((MenuAction::MontrerLesLiens, "Montrer ses liens", "")),
        Some((
            MenuAction::ChoisirLesRelies,
            "Choisir tout ce qui est relié",
            "",
        )),
        // Une flèche seule se suit jusqu'à son autre bout : au doigt, c'est le seul chemin
        // (LIEN-2).
        Some((MenuAction::SuivreLeLien, "Suivre le lien", "")),
        // Ses coudes partent tous d'un geste ; un double-clic sur l'un le retire seul.
        Some((MenuAction::RedresserLaFleche, "Redresser la flèche", "")),
        None,
        Some((
            MenuAction::EnregistrerLImage,
            "Enregistrer l'image sous…",
            "",
        )),
        // Un script s'écrit dans son fichier (fiche 486).
        Some((
            MenuAction::EnregistrerLeScript,
            "Enregistrer le script…",
            "",
        )),
        Some((
            MenuAction::EnregistrerLeScriptSous,
            "Enregistrer le script sous…",
            "",
        )),
        Some((MenuAction::MontrerLAncienScript, "Montrer l'ancien", "")),
        // Un nœud dont le fichier a bougé le retrouve (ABSENT-1).
        Some((MenuAction::RetrouverLeFichier, "Retrouver le fichier…", "")),
        // Un dépôt replié en lien se rattrape là où il est (DEPOT-WEB-6).
        Some((MenuAction::RemplacerParLImage, "Remplacer par l'image", "")),
    ]);
    defs.extend(entrees_des_regions());
    defs.extend(entrees_des_operateurs());
    defs.push(None);
    defs.extend(entrees_sans_clavier(store, ui));
    defs.extend(entrees_des_images(store)?);
    defs.extend([
        None,
        Some((MenuAction::ToFront, "Au premier plan", "")),
        Some((MenuAction::ToBack, "À l'arrière-plan", "")),
        None,
        Some((MenuAction::Delete, "Supprimer", "")),
    ]);
    Some(defs)
}

/// **Ce qu'une photo ne savait faire qu'avec `Alt`** (fiche 654) : tourner, se recadrer, s'effacer. Un
/// geste armé dit comment en sortir.
fn entrees_sans_clavier(store: &Store, ui: &UiState) -> [Def; 3] {
    let arme = arme(store, ui);
    let dit = |geste, sinon, fini| if arme == Some(geste) { fini } else { sinon };
    [
        Some((MenuAction::TournerDUnQuart, "Tourner de 90°", "")),
        Some((
            MenuAction::ArmerLaPhoto(GesteDePhoto::Recadrer),
            dit(
                GesteDePhoto::Recadrer,
                "Recadrer : tire un côté",
                "Finir de recadrer",
            ),
            "",
        )),
        Some((
            MenuAction::ArmerLaPhoto(GesteDePhoto::Opacite),
            dit(
                GesteDePhoto::Opacite,
                "Régler l'opacité : glisse sur la photo",
                "Finir de régler l'opacité",
            ),
            "",
        )),
    ]
}

/// **Ce qu'on fait des images choisies** : le verrou et le choix des vidéos, chacun dit par ce
/// qu'il deviendra ; puis leurs gestes — les pixels nets et le gris dits de même (fiches 214, 215).
fn entrees_des_images(store: &Store) -> Option<Vec<Def>> {
    let mut defs = Vec::new();
    if !store.selected_image_ids.is_empty() {
        let board = store.active_board()?;
        let toutes_fermees = board
            .images
            .iter()
            .filter(|i| store.selected_image_ids.contains(&i.id))
            .all(|i| i.locked);
        let label = if toutes_fermees {
            "Déverrouiller"
        } else {
            "Verrouiller"
        };
        defs.push(Some((MenuAction::ToggleLock, label, "")));
        defs.extend(entrees_des_videos(store));
    }
    let ids = store.selected_image_ids.to_vec();
    let a_poser = |a| store.affichage_a_poser(&store.project.active_board_id, &ids, a);
    let pixels = if a_poser(Affichage::PixelsNets) {
        "Pixels nets"
    } else {
        "Pixels lissés"
    };
    let gris = if a_poser(Affichage::Gris) {
        "Niveaux de gris"
    } else {
        "En couleurs"
    };
    defs.extend([
        Some((MenuAction::TrimBorders, "Retirer les bordures", "")),
        Some((MenuAction::RetournerH, "Retourner horizontalement", "")),
        Some((MenuAction::RetournerV, "Retourner verticalement", "")),
        Some((MenuAction::Origine, "Taille et angle d'origine", "")),
        Some((MenuAction::CadreDOrigine, "Cadre d'origine", "")),
        Some((MenuAction::RendreOpaque, "Rendre opaque", "")),
        Some((MenuAction::PixelsNets, pixels, "")),
        Some((MenuAction::Gris, gris, "")),
        Some((MenuAction::Detourer, "Détourer : la forme principale", "")),
        Some((MenuAction::RetirerLeFondUni, "Retirer le fond uni", "")),
        // Une case par image choisie (P2, proposition 2, fiche 66).
        Some((
            MenuAction::StoryboardDeLaSelection,
            "Storyboard de la sélection",
            "",
        )),
    ]);
    Some(defs)
}

/// **Les choix des vidéos choisies** (VIDEO-2, fiche 170) : leur lecture, dite par ce qu'elle
/// deviendra (comme le verrou) ; et l'entrée dans le document de celles gardées à côté.
fn entrees_des_videos(store: &Store) -> Vec<Def> {
    let board = &store.project.active_board_id;
    let videos: Vec<_> = (store.selected_image_ids.iter())
        .filter_map(|id| store.image(board, id))
        .filter(|i| i.is_video)
        .collect();
    if videos.is_empty() {
        return Vec::new();
    }
    let lecture = if videos.iter().all(|i| i.video.lecture_auto) {
        "Lecture au bouton ▶"
    } else {
        "Lecture automatique"
    };
    let mut defs = vec![Some((MenuAction::LectureAutomatique, lecture, ""))];
    if videos.iter().any(|i| i.video.a_cote) {
        defs.push(Some((
            MenuAction::MettreDansLeDocument,
            "Mettre dans le document",
            "",
        )));
    }
    defs
}

/// Offerte tant qu'il y a de quoi : au doigt, il n'y a pas de `Ctrl+Z`, et le message a pu partir.
const DEFAIRE_LE_RANGEMENT: Def =
    Some((MenuAction::DefaireLeRangement, "Défaire le rangement", ""));

/// **Les régions** : en faire une de ce qu'on a choisi — entourer d'un geste (GROUPER-1, fiche
/// 98) ; ranger celle qu'on a choisie (COLONNES-1, fiche 92) et y entrer, par un geste choisi
/// et plus jamais par le zoom (FOCUS-1, fiche 95).
fn entrees_des_regions() -> [Def; 6] {
    [
        None,
        Some((MenuAction::Grouper, "Grouper dans une membrane", "")),
        Some((MenuAction::Ranger, "Ranger", "")),
        DEFAIRE_LE_RANGEMENT,
        Some((MenuAction::DisposerEnColonnes, "Disposer en colonnes", "")),
        Some((
            MenuAction::EntrerDansLaMembrane,
            "Entrer dans la membrane",
            "",
        )),
    ]
}

/// **Les opérateurs des post-it choisis** (OPERATEUR-1, fiche 98) : au téléphone, sans `Alt`,
/// c'est le seul chemin. Un opérateur que tous les post-it choisis portent déjà est sans objet :
/// la loi le retire — « Post-it ordinaire » aussi, quand aucun n'en porte.
fn entrees_des_operateurs() -> [Def; 6] {
    use glucose_core::types::StickyOperator;
    [
        None,
        Some((
            MenuAction::Operateur(Some(StickyOperator::And)),
            "Opérateur ET",
            "",
        )),
        Some((
            MenuAction::Operateur(Some(StickyOperator::Or)),
            "Opérateur OU",
            "",
        )),
        Some((
            MenuAction::Operateur(Some(StickyOperator::But)),
            "Opérateur MAIS",
            "",
        )),
        Some((
            MenuAction::Operateur(Some(StickyOperator::Because)),
            "Opérateur PARCE QUE",
            "",
        )),
        Some((MenuAction::Operateur(None), "Post-it ordinaire", "")),
    ]
}

/// **Ce qu'on vient faire sur une feuille vide**, avant tout le reste : au doigt, il n'y a
/// ni touche ni barre pour le trouver.
fn entrees_pour_commencer() -> Vec<Def> {
    vec![
        Some((MenuAction::Ecrire, "Écrire ici", "")),
        Some((MenuAction::Relier, "Relier deux blocs", "")),
        Some((MenuAction::Entourer, "Entourer des blocs", "")),
        None,
    ]
}

/// Les entrées d'un menu ouvert sur le vide : ce qu'on y apporte, et le document.
pub(super) fn entrees_du_vide() -> Vec<Def> {
    vec![
        Some((
            MenuAction::AjouterDesImages,
            crate::interactions::clipboard::NOM_DE_L_IMPORT,
            "",
        )),
        Some((MenuAction::AjouterDesFichiers, "Ajouter des fichiers…", "")),
        Some((MenuAction::DossierDuDisque, "Dossier du disque…", "")),
        // Dans un dossier du disque : ses photos entrent, et le document peut partir sans lui.
        Some((
            MenuAction::GarderLesPhotos,
            "Garder ses photos dans le document",
            "",
        )),
        None,
        Some((MenuAction::Paste, "Coller", "")),
        Some((MenuAction::SelectAll, "Tout sélectionner", "")),
        Some((MenuAction::ToutCadrer, "Tout cadrer", "")),
        DEFAIRE_LE_RANGEMENT,
        Some((MenuAction::DisposerEnColonnes, "Disposer en colonnes", "")),
        // RETOUR-1 (fiche 99) : au doigt, il n'y a pas d'`Alt+Z` ; l'entrée n'existe que s'il y a
        // où revenir, comme « Annuler ».
        Some((MenuAction::VuePrecedente, "Vue précédente", "Alt+Z")),
        Some((MenuAction::Signets, "Signets…", "1…9")),
        // Chercher (fiche 89) : au doigt, il n'y a pas de `Ctrl+F`.
        Some((MenuAction::Chercher, "Chercher…", "")),
        // La palette (P4, fiche 72) : au doigt, il n'y a pas de `Ctrl+Maj+P`.
        Some((MenuAction::Palette, "Palette de commandes…", "")),
        // L'animatique, quand le tableau a des cases à lire (fiche 67), et ses planches, PDF ou
        // images (P2.7, fiche 68).
        Some((MenuAction::LireLeStoryboard, "Lire le storyboard", "")),
        Some((MenuAction::ExporterLesPlanches, "Exporter en planches…", "")),
        None,
        Some((MenuAction::NouveauDocument, "Nouveau document", "")),
        Some((MenuAction::OuvrirUnDocument, "Ouvrir un document…", "")),
        Some((MenuAction::Enregistrer, "Enregistrer", "")),
        Some((MenuAction::EnregistrerSous, "Enregistrer sous…", "")),
        Some((MenuAction::Exporter, "Exporter…", "")),
        // Les façons de voir, qui ne touchent pas au document (ZEN-1, fiche 115). Une fenêtre sans
        // cadre, au-dessus des autres : un téléphone n'en a pas (fiche 56).
        None,
        Some((MenuAction::PleinEcran, "Plein écran", "F11")),
        Some((MenuAction::ModeReference, "Mode référence", "")),
        Some((MenuAction::ModeZen, "Mode zen", "Maj+F11")),
        // L'échelle de l'interface, à son choix (ECHELLE-1, fiche 121).
        Some((MenuAction::AgrandirLInterface, "Agrandir l'interface", "")),
        Some((MenuAction::ReduireLInterface, "Réduire l'interface", "")),
        Some((MenuAction::BarreDuSysteme, "Barre de Windows", "")),
        // Sans serveur, ces entrées n'ont pas d'objet ; le téléphone n'a pas d'explorateur.
        None,
        Some((MenuAction::JournalTechnique, "Journal technique…", "")),
        Some((MenuAction::VoirCeQuiPart, "Voir ce qui part", "")),
        // Seul, et le dernier : ce qui retire ne voisine pas avec ce qui garde (591).
        None,
        Some((MenuAction::JeterLeDocument, "Jeter ce document", "")),
    ]
}
