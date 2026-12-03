//! **L'arbre, vu de la boucle** (fiche 235) : ouvrir ou fermer le tiroir, le garder à jour, et
//! suivre un clic sur une ligne — le nœud devient le seul choisi et la vue le cadre.

use crate::app::GlucoseApp;
use crate::dock::arbre::ArbreIntent;
use crate::dock::TabId;
use glucose_core::store::arbre::SorteDeLigne;

impl GlucoseApp {
    /// **« Arbre des membranes »** : ouvre le tiroir, ou le ferme.
    pub(crate) fn basculer_l_arbre(&mut self) {
        self.dock_manager.toggle_tab(TabId::Arbre);
        self.suivre_l_arbre();
        self.mark_dirty();
    }

    /// **À chaque tour de la boucle** : la liste relue quand le document a changé — et seulement
    /// tiroir ouvert, pour que l'arbre ne coûte rien à qui ne le regarde pas.
    pub(crate) fn suivre_l_arbre(&mut self) {
        if self.dock_manager.is_open(TabId::Arbre) && self.dock_manager.arbre.lire(&self.store) {
            self.mark_dirty();
        }
    }

    /// Un clic sur une ligne : son nœud, seul choisi, et la vue qui le cadre.
    pub(crate) fn agir_dans_l_arbre(&mut self, intent: ArbreIntent) {
        let ligne = match intent {
            ArbreIntent::Voir(ligne) => ligne,
            ArbreIntent::Plier(id) => {
                self.dock_manager.arbre.basculer(&id);
                self.mark_dirty();
                return;
            }
        };
        match ligne.sorte {
            SorteDeLigne::Image => self.store.select_image(ligne.id, false),
            SorteDeLigne::Dossier => self.store.select_folder(ligne.id, false),
            SorteDeLigne::Membrane | SorteDeLigne::Texte => {
                self.store.select_annotation(ligne.id, false)
            }
        }
        self.cadrer(true);
        self.mark_dirty();
    }
}
