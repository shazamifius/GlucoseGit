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
        self.sonder();
    }

    /// **À chaque tour de la boucle** : la liste relue quand le document a changé — et seulement
    /// tiroir ouvert, pour que l'arbre ne coûte rien à qui ne le regarde pas.
    pub(crate) fn suivre_l_arbre(&mut self) {
        if !self.dock_manager.is_open(TabId::Arbre) {
            return;
        }
        let noms = self.disque.objets.noms();
        if self.dock_manager.arbre.lire(&self.store, &noms) {
            self.sonder();
        }
    }

    /// Un clic sur une ligne : son nœud, seul choisi, et la vue qui le cadre.
    pub(crate) fn agir_dans_l_arbre(&mut self, intent: ArbreIntent) {
        let ligne = match intent {
            ArbreIntent::Voir(ligne) => ligne,
            ArbreIntent::Plier(id) => {
                self.dock_manager.arbre.basculer(&id);
                self.sonder();
                return;
            }
        };
        self.choisir_la_ligne(ligne.id, ligne.sorte);
        self.cadrer(true);
        self.sonder();
    }

    /// **Ce nœud devient le seul choisi.** Une zone de gabarit ou une case de storyboard choisie ne
    /// l'est plus : `Suppr` la retirerait à sa place.
    pub(crate) fn choisir_la_ligne(&mut self, id: String, sorte: SorteDeLigne) {
        self.ui.zones.choisie = None;
        self.ui.storyboard.choisie = None;
        match sorte {
            SorteDeLigne::Image => self.store.select_image(id, false),
            SorteDeLigne::Dossier => self.store.select_folder(id, false),
            SorteDeLigne::Membrane | SorteDeLigne::Texte => self.store.select_annotation(id, false),
        }
    }
}
