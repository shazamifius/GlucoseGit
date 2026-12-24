//! **Ce que l'ouverture a ajusté** (🐞 239), du côté du document qui s'écrit.
//!
//! Ouvrir remesure les textes, allonge leurs membranes et ramène au monde ce qui en sort : l'état affiché
//! n'est plus celui que le fichier rejoue. Un geste écrit par-dessus partait donc d'un état que l'histoire
//! ne connaît pas : le texte sorti d'une membrane allongée, elle revenait courte à la relecture.
//!
//! L'état affiché s'écrit juste avant le premier geste, et seulement là : regarder un document ne l'écrit
//! pas, et l'ouverture suivante n'a plus rien à ajuster.

use super::Ecriture;
use crate::persist::scribe::Ordre;
use glucose_core::persist::histoire;
use glucose_core::types::Project;

impl Ecriture {
    /// **Le fichier dit `lu`, l'écran montre `affiche`** : s'ils diffèrent, le second attend le premier
    /// geste. Encodé ici, parce que le geste l'aura déjà changé.
    pub fn partir_de(&mut self, lu: &Project, affiche: &Project) {
        self.ajuste = (lu != affiche).then(|| histoire::contenu_instantane(affiche));
    }

    /// Écrit l'état affiché à l'ouverture, s'il attend encore.
    pub(crate) fn ecrire_l_ajuste(&mut self) {
        if let Some(contenu) = self.ajuste.take() {
            self.scribe.envoyer(Ordre::Ajuste(contenu));
        }
    }
}
