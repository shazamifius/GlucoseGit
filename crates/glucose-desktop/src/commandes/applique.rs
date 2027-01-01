//! **APPLIQUE-1 — une commande s'applique-t-elle ?** (fiche 113) Une seule loi, que trois chemins
//! lisent : la palette (`Ctrl+Maj+P`) n'offre, le menu du clic droit ne montre, et l'exécution ne
//! fait que ce qu'elle dit. Avant elle, chacun avait sa règle — le menu la sienne, écrite à part ;
//! les gestes la leur, qui rendait `false` en silence ; la palette aucune —, et la palette
//! proposait « Couleur » sur une flèche, qui ne fait rien (fiche 111 § 4) : un bouton qui ment.
//!
//! * **Absente, pas grisée** : la loi du menu (« griser, c'est montrer une porte fermée ; retirer,
//!   c'est ne pas parler de porte du tout ») vaut pour la palette — celle de VS Code tait de même
//!   une commande dont la condition est fausse. Pour **changer un raccourci**, la palette montre
//!   tout : on règle le clavier d'une commande qui ne s'applique pas encore.
//! * **Sans joker** : chaque commande est rangée — toujours, selon le document, selon le choix ;
//!   une commande ajoutée sans son rang ne compile pas.
//! * **La fenêtre des liens se ferme d'abord** (LIEN-3) : une commande qui ne la regarde pas la
//!   ferme avant d'agir, et ce qu'on y avait choisi avec elle ; ce qui dépend du choix ne s'y
//!   applique donc pas.
//! * **Le clavier n'y perd rien** : un accord essaie ses commandes dans l'ordre, la première qui
//!   s'applique l'emporte — la loi des chiffres (une relation, sinon un signet) reste la même.

use super::Commande;
use super::Commande as C;
use crate::app::GlucoseApp;
use crate::interactions::depot_web::liens_choisis;
use crate::interactions::echelle::cran_vers;
use crate::interactions::fenetre::{candidats_a_montrer, noeud_montre_choisi};
use crate::interactions::miroir_disque::garder::peut_garder;
use crate::interactions::suivre::une_fleche_seule;
use crate::interactions::video::Choix;
use crate::interactions::zoom_clavier::Zoom;
use crate::ui::UiState;
use glucose_core::store::colonnes::ADisposer;
use glucose_core::store::{StackMove, Store, Voisine};
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// **APPLIQUE-1** : ce que la palette offre, ce que l'exécution fait. La loi du document
    /// ([`s_applique`]), et ce que Glucose seul sait : le texte qu'on écrit — son `Ctrl+Z` défait
    /// la dernière frappe —, et le focus d'une membrane.
    pub(crate) fn s_applique(&self, commande: Commande) -> bool {
        match commande {
            Commande::SortirDeLaMembrane => self.focus.membrane().is_some(),
            Commande::Barre(b) => self.la_barre_s_applique(b),
            // Une histoire se lit dans le fichier du document (fiche 203).
            Commande::QuoiDeNeuf => self.disque.ecriture.is_some(),
            Commande::ReponseSuivante => self.non_lus.reponses() > 0,
            // Un brouillon n'a pas d'emplacement à lui : « Enregistrer » lui en donnera un (233).
            Commande::JeterLeDocument => self.se_jette(),
            Commande::OuvrirLEmplacement => self.emplacement_du_document().is_some(),
            // Au bout de l'échelle, ou déjà à 100 %, le zoom ne ferait rien (fiche 222).
            Commande::Zoomer => self.le_zoom_changerait(Zoom::Plus),
            Commande::Dezoomer => self.le_zoom_changerait(Zoom::Moins),
            Commande::ZoomCent => self.le_zoom_changerait(Zoom::Cent),
            // Où l'on irait dépend de ce que l'écran montre (fiche 538).
            Commande::NoeudVoisin(vers) => self.peut_aller_au_voisin(vers),
            // L'écart est celui du tiroir Trier (fiche 224).
            Commande::Distribuer(r) => self.store.peut_distribuer_la_selection(
                &self.store.project.active_board_id,
                r,
                self.dock_manager.organize.gap,
            ),
            // L'ancien se garde sur ce poste, pas dans le document (fiche 486).
            Commande::EnregistrerLeScriptSous => self.le_script_a_son_fichier(),
            Commande::MontrerLAncienScript => self.l_ancien_du_script().is_some(),
            Commande::Annuler | Commande::Retablir if self.editing_session.is_some() => true,
            // Une réparation du fichier se défait par `Ctrl+Z`, hors de la pile (fiche 334).
            Commande::Annuler if self.la_reparation_se_remet(true) => true,
            Commande::Retablir if self.la_reparation_se_remet(false) => true,
            _ => s_applique(&self.store, &self.ui, commande),
        }
    }
}

/// **APPLIQUE-1, vue du document et de l'interface** : ce que le menu montre. Le focus d'une
/// membrane, le fichier du document (« Quoi de neuf », fiche 203) et le texte qu'on écrit n'y
/// sont pas — le menu n'offre rien de cela ; [`GlucoseApp::s_applique`] les ajoute.
pub(crate) fn s_applique(store: &Store, ui: &UiState, commande: Commande) -> bool {
    match commande {
        C::Copier
        | C::Couper
        | C::Dupliquer
        | C::PremierPlan
        | C::ArrierePlan
        | C::Supprimer
        | C::Pousser(..)
        | C::Aligner(_)
        | C::Empiler
        | C::Grouper
        | C::ChoisirLesRelies
        | C::RetirerLesBordures
        | C::Retourner(_)
        | C::Remettre(_)
        | C::Normaliser(_)
        | C::Affichage(_)
        | C::Video(_)
        | C::Detourer
        | C::RetirerLeFondUni
        | C::Verrouiller
        | C::StoryboardDeLaSelection
        | C::EnregistrerLImage
        | C::RetrouverLeFichier
        | C::EnregistrerLeScript
        | C::EnregistrerLeScriptSous
        | C::MontrerLAncienScript
        | C::RemplacerParLImage
        | C::Dater
        | C::Repondre
        | C::SuivreLeLien
        | C::RedresserLaFleche
        | C::MontrerLesLiens
        | C::AllerAuNoeud
        | C::EntrerDansLaMembrane
        | C::OuvrirLeChoisi
        | C::NommerLaMembrane
        | C::TournerDUnQuart
        | C::ArmerLaPhoto(_)
        | C::Relation(_)
        | C::Operateur(_)
        | C::Couleur(_)
        | C::Entourer(_)
        | C::RoueDeCouleur => selon_le_choix(store, ui, commande),
        C::Annuler
        | C::Retablir
        | C::VuePrecedente
        | C::VueSuivante
        | C::ImageSuivante
        | C::ImagePrecedente
        | C::LireLeStoryboard
        | C::ExporterLesPlanches
        | C::ModeReference
        | C::PleinEcran
        | C::BarreDuSysteme
        | C::DossierDuDisque
        | C::RenommerLeDossier
        | C::GarderLesPhotos
        | C::JournalTechnique
        | C::VoirCeQuiPart
        | C::NePlusRegarder => selon_le_document(store, ui, commande),
        C::Echelle(vers) => cran_vers(ui, vers).is_some(),
        // Rien de choisi, elle range le tableau : elle ne dépend pas du choix seul (fiche 488).
        C::DisposerEnColonnes => store.a_disposer() != ADisposer::Rien,
        C::Ranger => store.a_mettre_en_ordre().is_some(),
        C::DefaireLeRangement => {
            (ui.rangement.as_ref()).is_some_and(|r| r.fait.tableau() == store.active_board_id())
        }
        C::JeterLeDocument => ui.se_jette,
        C::SortirDeLaMembrane | C::QuoiDeNeuf | C::OuvrirLEmplacement => false,
        C::Distribuer(_) | C::NoeudVoisin(_) | C::ReponseSuivante | C::Barre(_) => false,
        // Tout le reste s'offre toujours. Une commande qu'on oublierait de ranger ci-dessus
        // s'offrirait sans rien faire : l'épreuve « la loi dit vrai » la joue dans chaque scène,
        // et sa liste des commandes toujours offertes est écrite à part (`tests::toujours`).
        _ => true,
    }
}

/// **« Mettre dans le document » s'offre-t-il ?** Introuvable ici, la vidéo n'a pas d'octets à y
/// faire entrer (ABSENT-1) — sauf dans une salle, où celui qui l'a posée la sert, à qui écrit
/// (fiche 239) : un lecteur n'en reçoit pas.
fn la_video_peut_entrer(store: &Store, ui: &UiState) -> bool {
    videos_choisies(store).any(|i| {
        let ici = (i.src.as_deref()).is_some_and(|s| !ui.objets.introuvable(s));
        i.video.a_cote && (ici || (store.partage.is_some() && !store.lecteur()))
    })
}

/// **Ce que le choix décide seul**, sans rien de l'interface : la barre d'action, qui ne connaît que
/// le document, lit la même loi que le menu et la palette (fiche 666).
pub(crate) fn au_seul_choix(store: &Store, commande: Commande) -> bool {
    if store.fenetre_des_liens().is_some() {
        return false;
    }
    match commande {
        C::Grouper => store.peut_grouper_la_selection(),
        C::Repondre => {
            !store.lecteur()
                && crate::interactions::repondre::le_noeud_a_qui_repondre(store).is_some()
        }
        C::OuvrirLeChoisi => crate::interactions::ouvrir_le_choisi::a_ouvrir(store).is_some(),
        C::NommerLaMembrane => crate::interactions::ouvrir_le_choisi::a_nommer(store).is_some(),
        // Une photo verrouillée refuse qu'on la change : le proposer mentirait.
        C::TournerDUnQuart | C::ArmerLaPhoto(_) => (store.selected_image_ids.iter())
            .filter_map(|id| store.image(&store.project.active_board_id, id))
            .any(|i| !i.locked),
        _ => false,
    }
}

/// **Ce que le choix décide**, pour les commandes qui portent sur lui. La fenêtre des liens
/// ouverte, seules celles qui la regardent s'offrent : les autres la fermeraient d'abord.
fn selon_le_choix(store: &Store, ui: &UiState, commande: Commande) -> bool {
    if store.fenetre_des_liens().is_some() && !commande.regarde_la_fenetre() {
        return false;
    }
    let noeuds = !store.selected_image_ids.is_empty() || !store.selected_annotation_ids.is_empty();
    match commande {
        // Un dossier seul ne se copie, ne se duplique ni ne s'empile encore (DOSSIER-1).
        C::Copier | C::Couper | C::Dupliquer => noeuds,
        C::PremierPlan => change_l_ordre(store, StackMove::Front),
        C::ArrierePlan => change_l_ordre(store, StackMove::Back),
        // Une zone de gabarit ou une case choisie se retire seule.
        C::Supprimer => {
            store.compte_de_la_selection() > 0
                || ui.zones.choisie.is_some()
                || ui.storyboard.choisie.is_some()
        }
        C::Pousser(..) => store.compte_de_la_selection() > 0,
        // Deux nœuds au moins, l'un pas encore sur le bord (fiche 223).
        C::Aligner(s) => store.peut_aligner_la_selection(&store.project.active_board_id, s.bord()),
        C::Empiler => store.peut_empiler_la_selection(&store.project.active_board_id),
        C::ChoisirLesRelies => store.peut_choisir_les_relies(),
        C::Normaliser(m) => store.peut_normaliser_la_selection(&store.project.active_board_id, m),
        C::RemplacerParLImage => !liens_choisis(store).is_empty(),
        // Seulement là où il y a quelque chose à retrouver : le proposer ailleurs mentirait.
        C::RetrouverLeFichier => crate::interactions::retrouver::a_retrouver(store, &ui.objets).is_some(),
        C::EnregistrerLeScript => crate::interactions::script_disque::le_script_choisi(store).is_some(),
        C::EnregistrerLeScriptSous => ui.script_a_son_fichier,
        C::MontrerLAncienScript => ui.ancien_du_script,
        C::Dater => noeuds,
        C::SuivreLeLien => une_fleche_seule(store),
        // Une flèche sans coude n'a rien à redresser : la proposer mentirait.
        C::RedresserLaFleche => store.selected_arrows().iter().any(|a| {
            matches!(a, glucose_core::types::Annotation::Arrow { waypoints, .. } if !waypoints.is_empty())
        }),
        C::MontrerLesLiens => candidats_a_montrer(store)
            .iter()
            .any(|id| store.peut_montrer_les_liens(id)),
        C::AllerAuNoeud => noeud_montre_choisi(store).is_some(),
        C::EntrerDansLaMembrane => !store.membranes_de_la_selection().is_empty(),
        // Même déjà portée, une relation reste offerte : sinon le chiffre qui la pose volerait au
        // signet du même chiffre, la commande suivante de son accord.
        C::Relation(_) => !store.selected_arrows().is_empty(),
        // Un opérateur que tous les post-it choisis portent déjà est sans objet.
        C::Operateur(voulu) => store
            .selected_stickies()
            .iter()
            .any(|a| matches!(a, Annotation::Sticky { operator, .. } if *operator != voulu)),
        // Une couleur que tout ce qui est choisi porte déjà est sans objet, comme un opérateur.
        C::Couleur(rang) => change_la_couleur(store, rang),
        C::RoueDeCouleur => !store.couleurs_choisies().is_empty(),
        C::Entourer(voulu) => store.peut_entourer(voulu),
        _ => selon_les_photos(store, ui, commande),
    }
}

/// **Ce que les photos choisies décident** : les commandes qui ne s'adressent qu'à elles.
fn selon_les_photos(store: &Store, ui: &UiState, commande: Commande) -> bool {
    match commande {
        C::RetirerLesBordures
        | C::Retourner(_)
        | C::Affichage(_)
        | C::Verrouiller
        | C::StoryboardDeLaSelection => !store.selected_image_ids.is_empty(),
        // Déjà à son origine, rien ne changerait (fiche 213).
        C::Remettre(remise) => images_a_remettre(store, remise),
        // Une image sans octets n'a rien à détourer, une image verrouillée refuse qu'on la change :
        // les proposer mentirait (DETOURER-1, fiche 121).
        C::Detourer | C::RetirerLeFondUni => images_a_detourer(store),
        // Une photo n'a pas de lecture ; une vidéo déjà dans le document n'a pas à y entrer.
        C::Video(Choix::LectureAutomatique) => videos_choisies(store).next().is_some(),
        C::Video(Choix::DansLeDocument) => la_video_peut_entrer(store, ui),
        C::EnregistrerLImage => {
            store.selected_image_ids.len() == 1 && store.selected_annotation_ids.is_empty()
        }
        // « Grouper », « Répondre », « Écrire », tourner, recadrer ; le reste est rangé ailleurs par [`s_applique`].
        _ => au_seul_choix(store, commande),
    }
}

/// **Ce que le document décide**, pour les commandes qui ne regardent pas le choix.
fn selon_le_document(store: &Store, ui: &UiState, commande: Commande) -> bool {
    match commande {
        // Un choix se défait aussi : il n'est pas dans la pile du document (CHOIX-2, 🐞 105).
        C::Annuler => store.can_undo() || store.peut_passer_par_les_choix(true),
        C::Retablir => store.can_redo() || store.peut_passer_par_les_choix(false),
        C::VuePrecedente => store.histoire_de_la_vue.peut_reculer(),
        C::VueSuivante => store.histoire_de_la_vue.peut_avancer(),
        C::ImageSuivante => store
            .image_voisine(&store.project.active_board_id, Voisine::Suivante)
            .is_some(),
        C::ImagePrecedente => store
            .image_voisine(&store.project.active_board_id, Voisine::Precedente)
            .is_some(),
        C::LireLeStoryboard | C::ExporterLesPlanches => !store
            .toutes_les_cases(&store.project.active_board_id)
            .is_empty(),
        // Une fenêtre sans cadre, au-dessus des autres : un téléphone n'en a pas (fiche 56).
        // Le plein écran non plus : l'application y est déjà (FENETRE-1).
        C::ModeReference | C::PleinEcran => !cfg!(target_os = "android"),
        C::RenommerLeDossier => store.dossier_choisi_et_son_nom().is_some(),
        C::GarderLesPhotos => peut_garder(store, &ui.objets),
        // La barre blanche n'existe que sous Windows, où la bande la remplace (BARRE-1).
        C::BarreDuSysteme => cfg!(windows),
        // Le téléphone choisira un dossier par le sien (le SAF), plus tard (fiche 164 § 4).
        C::DossierDuDisque => !cfg!(target_os = "android"),
        // Sans serveur, rien ne part, et il n'y a rien à voir partir ; le téléphone n'a pas
        // d'explorateur où ouvrir le dossier (fiche 56).
        C::JournalTechnique => crate::telemetrie::serveur().is_some(),
        C::VoirCeQuiPart => crate::telemetrie::serveur().is_some() && !cfg!(target_os = "android"),
        C::NePlusRegarder => store.domaine_regarde.is_some(),
        // Le focus d'une membrane n'est pas au document : seul [`GlucoseApp::s_applique`] le
        // voit. Les autres sont rangées ailleurs par [`s_applique`].
        _ => false,
    }
}

/// Un nœud choisi porte-t-il une autre couleur que celle de ce rang (sans rang, celle par défaut) ?
fn change_la_couleur(store: &Store, rang: Option<u8>) -> bool {
    let voulue = match rang.map(crate::ui::couleurs::teinte) {
        Some(None) => return false,
        Some(teinte) => teinte,
        None => None,
    };
    store.couleurs_choisies().iter().any(|c| *c != voulue)
}

/// Passer devant, ou derrière, changerait-il quelque chose à l'écran ? Une photo sous un texte y
/// reste : le proposer mentirait (536, fiche 706).
fn change_l_ordre(store: &Store, vers: StackMove) -> bool {
    store.l_ordre_se_verrait(&store.project.active_board_id, vers)
}

/// Les vidéos du choix.
fn videos_choisies(store: &Store) -> impl Iterator<Item = &glucose_core::types::BoardImage> {
    let board = &store.project.active_board_id;
    (store.selected_image_ids.iter())
        .filter_map(move |id| store.image(board, id))
        .filter(|i| i.is_video)
}

/// **Une image choisie que le détourage peut changer** : déverrouillée, et qui a des octets.
fn images_a_remettre(store: &Store, remise: glucose_core::types::Remise) -> bool {
    let board = &store.project.active_board_id;
    store
        .selected_image_ids
        .iter()
        .filter_map(|id| store.image(board, id))
        .any(|i| !i.locked && !i.est_remise(remise))
}

fn images_a_detourer(store: &Store) -> bool {
    let board = &store.project.active_board_id;
    store
        .selected_image_ids
        .iter()
        .filter_map(|id| store.image(board, id))
        .any(|i| !i.locked && i.src.is_some())
}

#[cfg(test)]
mod tests;
