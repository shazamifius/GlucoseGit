//! **Dire avant le clic ce que restaurer retirerait aux autres** (🐞 420, fiche 618), une IA comprise, même quand on est seul (🐞 516).
//!
//! Il faut relire tous les gestes qui ont suivi : un fil le fait, et réveille la boucle. Les autres écrivent pendant qu'on
//! regarde : la ligne se relit seule. Au clic, si un geste est arrivé depuis, tout se relit une dernière fois : il ne s'arrête que
//! si quelqu'un, ou quelque chose, n'était pas annoncé — ou si l'on n'a pas pu lire, une fois.

use crate::app::GlucoseApp;
use crate::dock::temps::{BlocSeul, NoeudVu, PerteVue, Reponse};
use crate::dock::TabId;
use glucose_core::persist::histoire::{self, Ouvert, Perdus};
use glucose_core::store::journal::par_propriete::du_noeud;
use glucose_core::store::{le_seul_disparu, Alors, Touches};
use glucose_core::types::Project;
use std::path::Path;
use std::sync::{mpsc, Arc};

/// Le clic aurait retiré ce que l'écran ne disait pas : il le dit maintenant.
pub(super) const PAS_ANNONCE: &str =
    "Rien n'est restauré : le travail d'autres serait parti aussi. \
     La ligne rouge de la Time Machine dit lequel ; restaure encore si c'est voulu.";

/// On n'a pas pu lire ce que le clic retirerait aux autres.
pub(super) const PAS_LU: &str =
    "Rien n'est restauré : je n'ai pas pu lire ce que les autres y perdraient. \
     Restaure encore si c'est voulu.";

/// Ce qu'on a lu, et sur combien de gestes. `None` : cela ne se lit pas.
type Lu = Option<(Perdus, usize)>;

/// Ce qu'est devenue la demande.
enum Demande {
    /// Personne d'autre n'est là : rien à lire.
    Personne,
    Partie,
    Impossible,
}

/// Un compte en route : de quel état, sur combien de gestes.
pub struct CompteDeLaPerte {
    pour: (usize, usize),
    recu: mpsc::Receiver<Lu>,
}

fn compter(o: &Ouvert, chemin: &Path, k: usize, change: &Touches) -> Lu {
    let mut fichier = std::fs::File::open(chemin).ok()?;
    let perdus = histoire::perdus_depuis(&mut fichier, o, k, change)?;
    Some((perdus, o.gestes.len()))
}

/// « Rendre « Les courses » seulement ».
fn rendre_seulement(passe: &Project, id: &str) -> String {
    let nom = du_noeud(passe, id);
    let mots = nom.find('«').map(|debut| &nom[debut..]);
    match mots {
        Some(mots) => format!("Rendre {mots} seulement"),
        None => "Rendre le nœud effacé seulement".to_string(),
    }
}

impl GlucoseApp {
    /// **Tient la ligne à jour**, à chaque tour de boucle : l'état regardé, ce que le fil a lu, les gestes neufs. Vrai si l'écran a changé.
    pub(super) fn suivre_la_perte(&mut self) -> bool {
        let t = &self.dock_manager.temps;
        let regarde = t
            .regarde
            .filter(|_| self.dock_manager.is_open(TabId::Temps));
        let Some(k) = regarde else {
            self.attentes.perte = None;
            return self.dock_manager.temps.perte.take().is_some();
        };
        let change = self.relever_la_perte(k);
        let pour = (k, self.dock_manager.temps.gestes.len());
        let vue = self.dock_manager.temps.perte.as_ref();
        if vue.is_some_and(|p| p.pour == pour) || self.attentes.perte.is_some() {
            return change;
        }
        // Le même état, des gestes en plus : la ligne d'avant reste lisible pendant qu'on relit.
        let garder = vue.is_some_and(|p| p.pour.0 == k && matches!(p.reponse, Reponse::Sait(..)));
        let demande = self.lire_la_perte(pour);
        let partage = self.salle_du_document().is_some();
        let typo = &self.renderer.typography;
        let t = &mut self.dock_manager.temps;
        match (&mut t.perte, demande) {
            (_, Demande::Personne) => t.perte = Some(PerteVue::sans_personne(pour)),
            (_, Demande::Impossible) => t.perte = Some(PerteVue::illisible(pour, partage, typo)),
            (Some(p), Demande::Partie) if garder => {
                p.pour = pour;
                return change;
            }
            _ => t.perte = Some(PerteVue::a_lire(pour, typo)),
        }
        true
    }

    /// Ce que le fil a trouvé se dit, si l'on regarde toujours cet état.
    fn relever_la_perte(&mut self, k: usize) -> bool {
        let Some(compte) = &self.attentes.perte else {
            return false;
        };
        let trouve = match compte.recu.try_recv() {
            Ok(trouve) => trouve,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let pour = compte.pour;
        self.attentes.perte = None;
        if pour.0 != k {
            return false;
        }
        self.dire_la_perte(pour, trouve);
        true
    }

    fn dire_la_perte(&mut self, pour: (usize, usize), lu: Lu) {
        let partage = self.salle_du_document().is_some();
        let typo = &self.renderer.typography;
        let vue = match lu {
            Some((perdus, sur)) => {
                let bloc = (!perdus.aucun()).then(|| self.un_bloc_a_rendre());
                PerteVue::lue(pour, (perdus, sur, partage), bloc.flatten(), typo)
            }
            None => PerteVue::illisible(pour, partage, typo),
        };
        self.dock_manager.temps.perte = Some(vue);
    }

    /// **Le bloc à proposer** : celui qu'on a choisi, sinon le seul qui a disparu depuis — s'il y a quelque chose à en rendre.
    fn un_bloc_a_rendre(&self) -> Option<BlocSeul> {
        let voyage = self.disque.voyage.as_ref()?;
        let passe = &voyage.passe.project;
        let bloc = match &self.dock_manager.temps.noeud {
            Some(n) => BlocSeul {
                id: n.id.clone(),
                libelle: "Ce nœud seulement".to_string(),
            },
            None => {
                let id = le_seul_disparu(passe, &self.store.project)?;
                BlocSeul {
                    id: id.to_string(),
                    libelle: rendre_seulement(passe, id),
                }
            }
        };
        let alors = Alors {
            projet: passe,
            histoire: &voyage.ouvert.gestes,
            rang: self.dock_manager.temps.regarde?,
            salle: true,
        };
        let rendu = self.store.ce_que_rendrait(alors, &bloc.id);
        rendu.is_ok().then_some(bloc)
    }

    /// **Personne d'autre n'a rien écrit ici** : ni salle, même quand on n'y est pas rentré, ni la main d'une IA (🐞 516).
    fn seul_a_ecrire(&mut self) -> bool {
        if self.salle_du_document().is_some() {
            return false;
        }
        self.consigner();
        let histoire = self.disque.ecriture.as_mut().and_then(|e| e.histoire());
        histoire.is_none_or(|o| o.auteurs.is_empty())
    }

    /// Lance le fil.
    fn lire_la_perte(&mut self, pour: (usize, usize)) -> Demande {
        if self.seul_a_ecrire() {
            return Demande::Personne;
        }
        let Some((o, chemin, change)) = self.de_quoi_compter(None) else {
            return Demande::Impossible;
        };
        let (envoi, recu) = mpsc::channel();
        self.attentes.perte = Some(CompteDeLaPerte { pour, recu });
        let reveil = self.lancement.reveil.clone();
        let fil = std::thread::Builder::new()
            .name("glucose-ce-qui-part".into())
            .spawn(move || {
                let perdus = compter(&o, &chemin, pour.0, &change);
                // Rendue avant de répondre : qui prolonge l'histoire pendant qu'on la tient doit la recopier.
                drop::<Arc<Ouvert>>(o);
                let _ = envoi.send(perdus);
                if let Some(proxy) = &reveil {
                    let _ = proxy.send_event(());
                }
            });
        match fil {
            Ok(_) => Demande::Partie,
            Err(_) => {
                self.attentes.perte = None;
                Demande::Impossible
            }
        }
    }

    /// L'histoire, son fichier, et ce que revenir changerait : à l'état regardé, ou à celui qu'on donne.
    fn de_quoi_compter(
        &mut self,
        passe: Option<usize>,
    ) -> Option<(Arc<Ouvert>, std::path::PathBuf, Touches)> {
        self.consigner();
        let ecriture = self.disque.ecriture.as_mut()?;
        let (o, chemin) = (ecriture.histoire()?, ecriture.chemin.clone());
        let change = match passe {
            Some(k) => self.store.ce_que_changerait(&self.etat_au(&o, k)?)?,
            None => {
                let regarde = &self.disque.voyage.as_ref()?.passe.project;
                self.store.ce_que_changerait(regarde)?
            }
        };
        Some((o, chemin, change))
    }

    /// **L'écran disait-il tout ce que les autres perdraient à revenir à l'état `k` ?** Sinon il s'y rend, et le dit : un jalon, ou
    /// « Tout le document », se restaurent sans avoir montré la ligne.
    pub(super) fn la_perte_est_annoncee(&mut self, k: usize) -> bool {
        if self.seul_a_ecrire() || self.la_ligne_est_a_jour(k) {
            return true;
        }
        let compte = self.de_quoi_compter(Some(k));
        let lu = compte.and_then(|(o, chemin, change)| compter(&o, &chemin, k, &change));
        let deja_prevenu = self.attentes.perte_illisible.take() == Some(k);
        let dit = self.dock_manager.temps.annonce(k);
        let (passe, message) = match &lu {
            Some((p, _)) => {
                let annonces = dit.is_some_and(|(dit, _)| p.annonces_par(dit));
                (p.aucun() || annonces, PAS_ANNONCE)
            }
            None => (deja_prevenu, PAS_LU),
        };
        if passe {
            return true;
        }
        self.attentes.perte_illisible = lu.is_none().then_some(k);
        self.montrer_la_perte(k, lu);
        self.ui.show_toast_a_lire(message);
        self.sonder();
        false
    }

    /// Aucun geste n'est arrivé depuis que la ligne a été lue : rien à relire. C'est le compte de l'histoire qui le dit, pas celui
    /// de la vue : elle avance dès que sa relecture part.
    fn la_ligne_est_a_jour(&mut self, k: usize) -> bool {
        let Some(sur) = self.dock_manager.temps.annonce(k).map(|(_, sur)| sur) else {
            return false;
        };
        self.consigner();
        let histoire = self.disque.ecriture.as_mut().and_then(|e| e.histoire());
        histoire.is_some_and(|o| o.gestes.len() == sur)
    }

    /// L'écran va à l'état `k`, tout le document, et dit ce qu'on vient d'en lire.
    fn montrer_la_perte(&mut self, k: usize, lu: Lu) {
        if let Some(n) = self.dock_manager.temps.noeud.as_mut() {
            n.seul = false;
        }
        if self.dock_manager.temps.regarde != Some(k) {
            self.voir_le_geste(k);
        }
        self.attentes.perte = None;
        let pour = (k, self.dock_manager.temps.gestes.len());
        self.dire_la_perte(pour, lu);
    }

    /// La réglette passe au bloc proposé, au même instant : on y retrouve « Restaurer ce nœud ».
    pub(super) fn ne_regarder_que_ce_bloc(&mut self) {
        let t = &mut self.dock_manager.temps;
        let Some(bloc) = t.perte.as_ref().and_then(|p| p.bloc.clone()) else {
            return;
        };
        match t.noeud.as_mut().filter(|n| n.id == bloc.id) {
            Some(n) => n.seul = true,
            None => {
                t.noeud = Some(NoeudVu {
                    id: bloc.id,
                    seul: true,
                    ..NoeudVu::default()
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "perte_tests.rs"]
mod tests;
