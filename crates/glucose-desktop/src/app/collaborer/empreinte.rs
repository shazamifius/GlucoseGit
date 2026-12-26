//! **Voit-on tous la même chose ?** (EMPREINTE-1, fiche 594) — muette : rien à l'écran, une ligne dans le journal technique.
//!
//! Immobile et sans rien qui attende, chacun dit son empreinte ([`glucose_core::salle::empreinte`]) avec le curseur qui bat. Elle
//! ne se compare qu'à celle d'un autre **après le même geste de la salle** : deux canevas qui diffèrent le temps qu'une lettre
//! voyage ne diffèrent pas.
//!
//! Le calcul se fait sur un fil, au battement d'avant : dix mille longues notes demandent plus qu'une image.

use super::CanevasPartage;
use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::Travail;
use crate::salle::lien::Ordre;
use glucose_core::salle::empreinte::empreintes;
use glucose_core::salle::lettre::Corps;
use glucose_core::store::journal::Main;
use std::collections::HashMap;
use std::sync::mpsc;

/// Une empreinte : après quel geste de la salle, et un nombre par tableau.
type Vue = (u64, Vec<(u64, u64)>);

/// Ce qu'on a vu ici et chez les autres.
#[derive(Default)]
pub struct Vues {
    ici: Option<Vue>,
    calcul: Option<mpsc::Receiver<Vue>>,
    /// Le dernier geste dont l'empreinte s'est calculée, ou se calcule.
    demande: Option<u64>,
    autres: HashMap<String, Vue>,
    /// Ce qui s'est déjà noté de chacun : une seule ligne tant que rien ne change.
    note: HashMap<String, bool>,
}

impl Vues {
    /// **Compare** ce qu'un autre voit à ce que je vois : `None` tant que ce n'est pas après le même geste, ou quand la réponse
    /// est celle qu'on a déjà notée de lui.
    fn juger(&mut self, marque: &str) -> Option<bool> {
        let (n, la) = self.autres.get(marque)?;
        let (_, ici) = self.ici.as_ref().filter(|(ici, _)| ici == n)?;
        // Un très grand canevas ne dit que ses premiers tableaux, les mêmes chez tous.
        let pareil = la.iter().zip(ici).all(|(a, b)| a == b) && !(la.is_empty() ^ ici.is_empty());
        self.autres.remove(marque);
        (self.note.insert(marque.to_string(), pareil) != Some(pareil)).then_some(pareil)
    }
}

impl GlucoseApp {
    /// **Mon curseur bat, immobile** : mon empreinte part si elle est prête, ou se calcule pour le prochain battement.
    pub(super) fn battre_mon_empreinte(&mut self) {
        let Some(n) = self.store.geste_que_tous_ont() else {
            return;
        };
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if let Some(vue) = cp.vues.calcul.as_ref().and_then(|c| c.try_recv().ok()) {
            cp.vues.calcul = None;
            if vue.0 == n {
                dire(cp, &vue);
                cp.vues.ici = Some(vue);
            }
        }
        if cp.vues.demande == Some(n) {
            return self.juger_les_vues();
        }
        cp.vues.demande = Some(n);
        let (envoi, recu) = mpsc::channel();
        let projet = self.store.project.clone();
        let fil = std::thread::Builder::new().name("glucose-empreinte".into());
        if (fil.spawn(move || drop(envoi.send((n, empreintes(&projet)))))).is_ok() {
            cp.vues.calcul = Some(recu);
        }
    }

    /// L'empreinte d'un autre arrive.
    pub(super) fn une_empreinte(&mut self, marque: String, vue: Vue) {
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.vues.autres.insert(marque, vue);
        }
        self.juger_les_vues();
    }

    fn juger_les_vues(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let marques: Vec<String> = cp.vues.autres.keys().cloned().collect();
        for m in marques {
            if let Some(pareil) = cp.vues.juger(&m) {
                self.chronique.noter_le_travail(match pareil {
                    true => Travail::CanevasPareils,
                    false => Travail::CanevasDifferents,
                });
            }
        }
    }
}

fn dire(cp: &CanevasPartage, (n, tableaux): &Vue) {
    let corps = Corps::Empreinte {
        n: *n,
        tableaux: tableaux.clone(),
    };
    let lettre = cp.qui.lettre(Main::Humain, corps).tenir_dans_un_curseur();
    cp.lien.envoyer(Ordre::Curseur(lettre.ecrire()));
}

#[cfg(test)]
mod tests;
