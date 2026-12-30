//! **Compter les gestes du nœud choisi** (fiche 566), pour l'onglet « CE NŒUD » de la Time Machine.
//!
//! Il faut relire l'histoire entière, bien plus longtemps qu'une image : un fil le fait, et réveille la boucle. Quand le
//! document avance, les gestes neufs seuls se relisent.

use crate::app::GlucoseApp;
use crate::dock::temps::NoeudVu;
use crate::dock::TabId;
use glucose_core::persist::histoire::Ouvert;
use glucose_core::store::journal::Suivi;
use glucose_core::store::Store;
use std::path::Path;
use std::sync::{mpsc, Arc};

/// Un compte en route : pour quel nœud, et jusqu'où il lit.
pub struct CompteDuNoeud {
    id: String,
    lus: usize,
    recu: mpsc::Receiver<Option<Vec<usize>>>,
}

/// Le seul nœud choisi. Deux, ou aucun : rien.
fn le_choisi(store: &Store) -> Option<&String> {
    let choisis = (store.selected_annotation_ids.iter())
        .chain(store.selected_image_ids.iter())
        .chain(store.selected_folder_ids.iter());
    let mut un = choisis.take(2);
    un.next().filter(|_| un.next().is_none())
}

/// Les points où ce nœud change, parmi les gestes à partir de `depuis`. Lue depuis son début, l'histoire dit aussi s'il y était
/// déjà : un canevas rejoint, un document importé commencent pleins, et le point zéro est alors le premier des siens. `None` : un geste ne se relit pas, et le rang du nœud
/// serait faux dans tous ceux d'avant.
fn compter(o: &Ouvert, chemin: &Path, id: &str, depuis: usize) -> Option<Vec<usize>> {
    let mut fichier = std::fs::File::open(chemin).ok()?;
    let mut suivi = Suivi::de(&o.projet, id);
    let mut points = Vec::new();
    for rang in (depuis..o.gestes.len()).rev() {
        let geste = crate::agents::executer::temps::relire(&mut fichier, o.gestes[rang])?;
        if suivi.remonter(&geste.transaction) {
            points.push(rang + 1);
        }
    }
    if depuis == 0 && suivi.existe() {
        points.push(0);
    }
    points.reverse();
    Some(points)
}

impl GlucoseApp {
    /// **Tient l'onglet du nœud à jour**, à chaque tour de boucle : le nœud choisi, son compte arrivé, les gestes neufs.
    pub(crate) fn suivre_le_noeud(&mut self) {
        if !self.dock_manager.is_open(TabId::Temps) {
            self.attentes.noeud = None;
            self.dock_manager.temps.noeud = None;
            self.suivre_la_perte();
            return;
        }
        let arrive = self.relever_le_compte();
        let accorde = self.accorder_le_noeud();
        let perte = self.suivre_la_perte();
        if self.dire_ce_qui_reviendrait() || accorde || arrive || perte {
            self.sonder();
        }
        self.compter_la_suite();
    }

    /// L'onglet montre le nœud choisi, au présent comme dans le passé. Rien de choisi : il reste tant que la réglette est à
    /// lui, ou qu'on regarde le passé, où entrer vide la sélection. Vrai si quelque chose a changé.
    fn accorder_le_noeud(&mut self) -> bool {
        let choisi = le_choisi(self.vu()).cloned();
        let t = &mut self.dock_manager.temps;
        let seul = t.noeud.as_ref().is_some_and(|n| n.seul);
        match choisi {
            Some(id) if t.noeud.as_ref().is_none_or(|n| n.id != id) => {
                t.noeud = Some(NoeudVu {
                    id,
                    seul,
                    ..NoeudVu::default()
                });
                true
            }
            None if !seul && t.regarde.is_none() => t.noeud.take().is_some(),
            _ => false,
        }
    }

    /// Ce que le fil a trouvé s'ajoute à ce qu'on savait. Vrai si l'onglet a changé.
    fn relever_le_compte(&mut self) -> bool {
        let Some(compte) = &self.attentes.noeud else {
            return false;
        };
        let trouve = match compte.recu.try_recv() {
            Ok(trouve) => trouve,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let Some(CompteDuNoeud { id, lus, .. }) = self.attentes.noeud.take() else {
            return false;
        };
        let noeud = self.dock_manager.temps.noeud.as_mut();
        let (Some(n), Some(points)) = (noeud.filter(|n| n.id == id), trouve) else {
            return false;
        };
        n.points.extend(points);
        n.lus = lus;
        true
    }

    /// Lance le fil, s'il reste des gestes à lire et qu'aucun ne court.
    fn compter_la_suite(&mut self) {
        let longueur = self.dock_manager.temps.gestes.len();
        let Some(n) = self.dock_manager.temps.noeud.as_mut() else {
            return;
        };
        if self.attentes.noeud.is_some() || n.pour == Some(longueur) {
            return;
        }
        n.pour = Some(longueur);
        let (id, depuis) = (n.id.clone(), n.lus);
        let Some(ecriture) = self.disque.ecriture.as_mut() else {
            return;
        };
        let (Some(o), chemin) = (ecriture.histoire(), ecriture.chemin.clone()) else {
            return;
        };
        let (envoi, recu) = mpsc::channel();
        self.attentes.noeud = Some(CompteDuNoeud {
            id: id.clone(),
            lus: o.gestes.len(),
            recu,
        });
        let reveil = self.lancement.reveil.clone();
        std::thread::Builder::new()
            .name("glucose-ce-noeud".into())
            .spawn(move || {
                let points = compter(&o, &chemin, &id, depuis);
                // Rendue avant de répondre : qui prolonge l'histoire pendant qu'on la tient doit la recopier.
                drop::<Arc<Ouvert>>(o);
                let _ = envoi.send(points);
                if let Some(proxy) = &reveil {
                    let _ = proxy.send_event(());
                }
            })
            .ok();
    }
}

#[cfg(test)]
#[path = "noeud_tests.rs"]
mod tests;
