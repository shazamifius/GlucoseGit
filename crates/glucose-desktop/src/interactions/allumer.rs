//! **Allumer un mot** (ALLUME-1, fiche 714), sur le tableau qu'on regarde : le présent, ou le passé que la
//! Time Machine montre. Rien ne s'écrit ; `Échap`, la phrase du haut, ou un autre document l'éteignent.

use crate::app::GlucoseApp;
use crate::commandes::palette::chercher::s_allume;
use crate::params::Pointer;
use crate::ui::allumes::{self, Allumage, Cible};

impl GlucoseApp {
    /// **Allume tout ce qui porte ce mot**, à la lettre, dans tout le document.
    pub(crate) fn allumer_le_mot(&mut self, mot: &str) {
        self.ui.allumage = Some(Allumage::nouveau(mot, &self.store.identite));
        self.suivre_l_allumage();
        self.sonder();
    }

    /// **Le mot suit le document**, à chaque image : un texte qu'on écrit s'allume dès qu'il le porte. Un
    /// grand document se relit par morceaux, ce qui luisait reste en attendant.
    pub(crate) fn suivre_l_allumage(&mut self) {
        let Some(a) = &self.ui.allumage else {
            return;
        };
        if a.document != self.store.identite {
            self.eteindre_le_mot();
            return;
        }
        let version = self.vu().version;
        if a.pour == Some(version) {
            return;
        }
        let mot = a.mot.clone();
        // L'image suivante le montre, ou lit la suite.
        self.sonder();
        if !self.lire_un_morceau() {
            return;
        }
        let Some(index) = self.ui.index_de_recherche.lu() else {
            return;
        };
        let portent = (index.chercher_exactement(&mot).into_iter())
            .filter(s_allume)
            .filter_map(|t| t.id)
            .collect();
        match &mut self.disque.voyage {
            Some(v) => v.passe.allumer(Some(portent)),
            None => self.store.allumer(Some(portent)),
        }
        if let Some(a) = &mut self.ui.allumage {
            a.pour = Some(version);
        }
    }

    /// **Éteint le mot**, au présent et dans le passé. Faux : rien n'était allumé.
    pub(crate) fn eteindre_le_mot(&mut self) -> bool {
        if self.ui.allumage.take().is_none() {
            return false;
        }
        self.store.allumer(None);
        if let Some(v) = &mut self.disque.voyage {
            v.passe.allumer(None);
        }
        self.sonder();
        true
    }

    /// Un clic sur la phrase éteint ; sur un rond, il vole vers le plus proche des siens.
    pub(super) fn click_l_allumage(&mut self, p: Pointer) -> bool {
        match self.l_allumage_sous((p.x, p.y)) {
            Some(Cible::Eteindre) => self.eteindre_le_mot(),
            Some(Cible::Vers(id)) => {
                self.voler_vers_le_noeud(&id);
                true
            }
            None => false,
        }
    }

    /// Ce que ce point touche de lui ; un tiroir ouvert passe par-dessus, et garde son clic.
    pub(super) fn l_allumage_sous(&self, ici: (f32, f32)) -> Option<Cible> {
        allumes::sous(&self.ui, ici).filter(|_| !self.un_tiroir_sous(ici))
    }
}

#[cfg(test)]
mod tests;
