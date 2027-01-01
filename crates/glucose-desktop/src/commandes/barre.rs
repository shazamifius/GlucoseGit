//! **Ce que seul un bouton savait faire** (fiche 689) : les tiroirs, l'aimant, les onglets, les rideaux, l'origine d'un
//! groupe, les réglages d'une flèche. Chacun a maintenant sa commande : la palette le trouve, une touche peut le prendre, et une
//! interface sans cette barre ne perd rien.
//!
//! [`du_bouton`] dit la commande de chaque bouton de la barre, des onglets et des rideaux, sans joker : un bouton de plus choisit
//! sa commande, ou dit pourquoi il n'en a pas, pour compiler. Les barres d'un choix ont la même table dans les épreuves.

use super::Commande;
use crate::app::GlucoseApp;
use crate::dock::{reglage, Reglage, TabId};
use crate::ui::onglets::Bouton;
use crate::ui::options_de_fleche::{action_du_trait, Trait};
use crate::ui::UiAction;
use glucose_core::types::MembraneMode;

/// **Une commande née d'un bouton.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barre {
    /// Ouvrir ou fermer ce tiroir. La Time Machine et l'arbre ont leur commande à eux ; la discussion s'ouvre depuis Collaborer.
    Tiroir(TabId),
    Aimant,
    /// La liste de tous les onglets, quand la rangée en cache.
    ListeDesOnglets,
    /// Supprimer l'onglet qu'on regarde.
    SupprimerLOnglet,
    /// Le groupe choisi tourne et grandit autour de son centre, ou chacun autour du sien.
    Origine,
    /// Un rideau neuf à la membrane où l'on est entré.
    CreerUnRideau,
    /// Qui voit le rideau qu'on regarde.
    AQuiEstLeRideau,
    RevenirALaMembrane,
    /// La membrane où l'on est entré, minimisée ou étirée.
    Mode(MembraneMode),
    /// Un réglage des flèches choisies.
    Fleche(Trait),
    /// Un bouton de Trier, du Timer ou de la planche d'images (fiche 744).
    Reglage(Reglage),
}

/// Chacune, son identifiant et son nom, dans l'ordre de la palette.
static TOUTES: [(Barre, &str, &str); 22] = [
    (
        Barre::Tiroir(TabId::Organize),
        "tiroir.trier",
        "Trier les photos",
    ),
    (Barre::Tiroir(TabId::Domains), "tiroir.domaines", "Domaines"),
    (
        Barre::Tiroir(TabId::Storyboard),
        "tiroir.storyboard",
        "Storyboard",
    ),
    (
        Barre::Tiroir(TabId::Preset),
        "tiroir.mood-board",
        "Planche d'images",
    ),
    (
        Barre::Tiroir(TabId::Pomodoro),
        "tiroir.timer",
        "Timer (Pomodoro)",
    ),
    (Barre::Tiroir(TabId::Plugins), "tiroir.plugins", "Plugins"),
    (Barre::Aimant, "aimant", "Aimant"),
    (Barre::ListeDesOnglets, "onglets.liste", "Liste des onglets"),
    (
        Barre::SupprimerLOnglet,
        "onglets.supprimer",
        "Supprimer cet onglet",
    ),
    (
        Barre::Origine,
        "groupe.origine",
        "Groupe : tourner ensemble, ou chacun sur soi",
    ),
    (Barre::CreerUnRideau, "rideau.creer", "Nouveau rideau"),
    (
        Barre::AQuiEstLeRideau,
        "rideau.qui-le-voit",
        "Qui voit ce rideau",
    ),
    (
        Barre::RevenirALaMembrane,
        "rideau.revenir",
        "Revenir à la membrane",
    ),
    (
        Barre::Mode(MembraneMode::Minimized),
        "membrane.minimiser",
        "Minimiser la membrane",
    ),
    (
        Barre::Mode(MembraneMode::Stretched),
        "membrane.etirer",
        "Étirer la membrane",
    ),
    (
        Barre::Fleche(Trait::Droite),
        "fleche.droite",
        "Flèche : droite",
    ),
    (
        Barre::Fleche(Trait::Courbe),
        "fleche.courbe",
        "Flèche : courbe",
    ),
    (
        Barre::Fleche(Trait::DoubleSens),
        "fleche.double-sens",
        "Flèche : double sens",
    ),
    (
        Barre::Fleche(Trait::Plus),
        "fleche.plus-epaisse",
        "Flèche : plus épaisse",
    ),
    (
        Barre::Fleche(Trait::Moins),
        "fleche.moins-epaisse",
        "Flèche : plus fine",
    ),
    (
        Barre::Fleche(Trait::Ecrire),
        "fleche.ecrire",
        "Écrire sur la flèche",
    ),
    (
        Barre::Fleche(Trait::TexteLie),
        "fleche.texte-lie",
        "Flèche : éditer le texte lié",
    ),
];

impl Barre {
    /// Toutes celles que la palette offre. Le mode classique n'en est pas : une membrane minimisée ou étirée ne le redevient pas.
    pub(super) fn toutes() -> impl Iterator<Item = Commande> {
        let des_tiroirs = reglage::TOUS.iter().map(|(r, ..)| Barre::Reglage(*r));
        (TOUTES.iter().map(|(b, _, _)| *b).chain(des_tiroirs)).map(Commande::Barre)
    }

    fn ligne(self) -> (&'static str, &'static str) {
        if let Barre::Reglage(r) = self {
            return r.ligne();
        }
        (TOUTES.iter().find(|(b, _, _)| *b == self)).map_or(("", ""), |(_, id, nom)| (id, nom))
    }

    pub(super) fn id(self) -> &'static str {
        self.ligne().0
    }

    pub(super) fn nom(self) -> &'static str {
        self.ligne().1
    }

    /// Les mêmes camps que les boutons (`interactions/chrome.rs`) : ouvrir un tiroir, oui ; changer le document, non.
    pub(super) fn se_fait_dans_le_passe(self) -> bool {
        match self {
            Barre::Tiroir(_) | Barre::Aimant | Barre::ListeDesOnglets => true,
            Barre::RevenirALaMembrane => true,
            Barre::Reglage(r) => !r.ecrit(),
            Barre::SupprimerLOnglet | Barre::Origine | Barre::CreerUnRideau => false,
            Barre::AQuiEstLeRideau | Barre::Mode(_) | Barre::Fleche(_) => false,
        }
    }
}

impl GlucoseApp {
    /// **APPLIQUE-1** pour elles : offerte seulement là où le bouton ferait quelque chose.
    pub(super) fn la_barre_s_applique(&self, barre: Barre) -> bool {
        let ecrit = !self.store.lecteur_de(&self.store.project.active_board_id);
        match barre {
            Barre::Tiroir(_) | Barre::Aimant => true,
            Barre::ListeDesOnglets => {
                (self.rangee_des_onglets().iter()).any(|b| matches!(b.bouton, Bouton::Caches(_)))
            }
            Barre::SupprimerLOnglet => ecrit && self.store.onglets().count() > 1,
            Barre::Origine => self.store.compte_de_la_selection() > 1,
            Barre::CreerUnRideau => ecrit && self.focus.membrane().is_some(),
            Barre::AQuiEstLeRideau => {
                let tableau = &self.store.project.active_board_id;
                self.store.mon_rideau(tableau).is_some()
            }
            Barre::RevenirALaMembrane => self.rideau_regarde().is_some(),
            Barre::Mode(vers) => {
                let mode = self.focus.membrane().and_then(|m| self.store.mode_de(m));
                ecrit && vers != MembraneMode::Classic && mode.is_some_and(|de| de != vers)
            }
            Barre::Fleche(reglage) => ecrit && action_du_trait(&self.store, reglage).is_some(),
            Barre::Reglage(r) => !r.ecrit() || ecrit && self.le_reglage_changerait(r),
        }
    }

    /// Le geste du bouton, le même.
    pub(super) fn faire_la_barre(&mut self, barre: Barre) {
        match barre {
            Barre::Tiroir(tiroir) => self.dock_manager.toggle_tab(tiroir),
            Barre::Aimant => self.basculer_l_aimant(),
            Barre::ListeDesOnglets => self.ouvrir_la_liste_des_onglets(),
            Barre::SupprimerLOnglet => self.supprimer_l_onglet_regarde(),
            Barre::Origine => self.basculer_l_origine_du_groupe(),
            Barre::CreerUnRideau => self.creer_un_rideau(),
            Barre::AQuiEstLeRideau => self.demander_a_qui_est_le_rideau(),
            Barre::RevenirALaMembrane => _ = self.revenir_a_la_membrane(),
            Barre::Mode(vers) => self.changer_le_mode_du_focus(vers),
            Barre::Reglage(r) => self.faire_le_reglage(r),
            Barre::Fleche(reglage) => {
                if let Some(action) = action_du_trait(&self.store, reglage) {
                    self.agir_sur_la_fleche(action);
                }
            }
        }
    }

    /// Y a-t-il de quoi trier, une planche à retirer ?
    fn le_reglage_changerait(&self, reglage: Reglage) -> bool {
        let tableau = &self.store.project.active_board_id;
        match reglage {
            Reglage::Trier => {
                // Le tableau lui-même, et pas la fenêtre des liens : elle se ferme d'abord.
                let photos = (self.store.board(tableau)).is_some_and(|b| !b.images.is_empty());
                photos || self.store.membranes_a_ranger(tableau).len() > 1
            }
            _ => !self.store.zones(tableau).is_empty(),
        }
    }

    fn faire_le_reglage(&mut self, reglage: Reglage) {
        match reglage {
            Reglage::Trier => {
                let etat = self.dock_manager.organize.clone();
                self.apply_dock_layout(&etat);
            }
            Reglage::RetirerLaPlanche => self.retirer_la_planche(),
            _ => self.dock_manager.regler(reglage),
        }
    }

    /// L'aimant, et ce qu'il est devenu : lancé d'ici, aucun bouton ne s'allume pour le dire.
    fn basculer_l_aimant(&mut self) {
        self.ui.smart_align = !self.ui.smart_align;
        let dit = if self.ui.smart_align {
            "Aimant allumé"
        } else {
            "Aimant éteint"
        };
        self.ui.show_toast(dit);
    }

    /// L'onglet regardé, même depuis un de ses dossiers. Le dernier reste (BOARD-1).
    fn supprimer_l_onglet_regarde(&mut self) {
        if self.store.onglets().count() <= 1 {
            return;
        }
        let regarde =
            (self.store.onglets().find(|(_, _, actif)| *actif)).map(|(id, _, _)| id.to_string());
        if let Some(id) = regarde {
            self.fermer_l_onglet(&id);
        }
    }
}

/// **D'où vient la commande d'un bouton.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Chemin {
    Commande(Commande),
    /// Il agit sur la chose même qu'on touche — cet onglet, ce point de la carte : une commande ne saurait pas laquelle.
    SurCeQuOnTouche,
    /// Pas encore fait : le bouton le dit, une commande mentirait.
    PasFait,
}

/// La barre du haut et le rail du téléphone, les onglets, les rideaux, la carte.
pub(crate) fn du_bouton(action: &UiAction) -> Chemin {
    use UiAction as A;
    let tiroir = |t| Commande::Barre(Barre::Tiroir(t));
    Chemin::Commande(match action {
        A::SelectTool(outil) => Commande::Outil(*outil),
        A::AddImages => Commande::ImporterDesImages,
        A::Ranger => Commande::Ranger,
        A::Organize => tiroir(TabId::Organize),
        A::ToggleTimer => tiroir(TabId::Pomodoro),
        A::ToggleStoryboard => tiroir(TabId::Storyboard),
        A::TogglePlugins => tiroir(TabId::Plugins),
        A::TogglePreset => tiroir(TabId::Preset),
        A::ToggleDomains => tiroir(TabId::Domains),
        A::ToggleTimeMachine => Commande::TimeMachine,
        A::ToggleMagnet => Commande::Barre(Barre::Aimant),
        A::ToggleCollab => Commande::Collaborer,
        A::Reglages => Commande::Reglages,
        A::ExportMenu => Commande::Exporter,
        A::AddBoard => Commande::NouvelOnglet,
        A::ListeDesOnglets => Commande::Barre(Barre::ListeDesOnglets),
        A::CloseBoard(_) => Commande::Barre(Barre::SupprimerLOnglet),
        A::CreerUnRideau => Commande::Barre(Barre::CreerUnRideau),
        A::AQuiEstLeRideau => Commande::Barre(Barre::AQuiEstLeRideau),
        A::RevenirALaMembrane => Commande::Barre(Barre::RevenirALaMembrane),
        A::ChangerLeMode(vers) => Commande::Barre(Barre::Mode(*vers)),
        A::MiseAJour => Commande::MisesAJour,
        A::TransDomain => return Chemin::PasFait,
        A::SelectBoard(_) | A::OuvrirLeRideau(_) | A::MontrerLeRideau(_) => {
            return Chemin::SurCeQuOnTouche
        }
        A::VolerVersLeMur(_) | A::PrendreLaBande | A::MinimapPan(..) => {
            return Chemin::SurCeQuOnTouche
        }
        A::DireLeTemoin(_) | A::Rien => return Chemin::SurCeQuOnTouche,
    })
}

#[cfg(test)]
#[path = "barre_tests.rs"]
pub(super) mod tests;
