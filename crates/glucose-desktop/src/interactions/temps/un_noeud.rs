//! **Restaurer un seul nœud** (fiche 571) : dire avant le clic ce qui reviendra, puis le faire en un geste.

use crate::app::GlucoseApp;
use glucose_core::store::{Quoi, Rendu, RienARendre};
use glucose_core::types::Project;

/// Le nœud n'a pas pu revenir, alors qu'on l'avait dit : quelqu'un d'autre vient d'y toucher.
const IL_A_CHANGE: &str = "Ce nœud vient de changer — rien n'est restauré";

impl GlucoseApp {
    /// **Ce que « Restaurer ce nœud » ferait**, tenu à jour : il ne se recalcule que si l'état regardé ou le document ont changé. Vrai
    /// si la réponse n'est plus la même.
    pub(super) fn dire_ce_qui_reviendrait(&mut self) -> bool {
        let t = &self.dock_manager.temps;
        let Some(n) = t.noeud.as_ref() else {
            return false;
        };
        let pour = (t.regarde.filter(|_| n.seul)).map(|k| (k, self.store.version));
        if n.rendu_pour == pour {
            return false;
        }
        let rendu = match &self.disque.voyage {
            Some(v) if pour.is_some() => Some(self.ce_qui_reviendrait(&v.passe.project, &n.id)),
            _ => None,
        };
        let Some(n) = self.dock_manager.temps.noeud.as_mut() else {
            return false;
        };
        n.rendu_pour = pour;
        std::mem::replace(&mut n.rendu, rendu) != rendu
    }

    /// Une salle compte même quand on n'y est pas rentré : ce qu'on fait partira dès que le réseau revient.
    fn ce_qui_reviendrait(&self, passe: &Project, id: &str) -> Result<Rendu, RienARendre> {
        let salle = self.salle_du_document().is_some();
        self.store.ce_que_rendrait(passe, id, salle)
    }

    /// **Rend au nœud de la réglette ce qu'il disait dans l'état regardé**, et à lui seul. On revient au présent, le nœud choisi, sous
    /// les yeux.
    pub(super) fn restaurer_le_noeud(&mut self) {
        let t = &self.dock_manager.temps;
        let (Some(k), Some(n)) = (t.regarde, t.noeud.as_ref()) else {
            return;
        };
        let (id, dit) = (n.id.clone(), n.rendu);
        let Some(voyage) = self.disque.voyage.as_mut() else {
            return;
        };
        let passe = std::mem::replace(&mut voyage.passe.project, Project::new(""));
        self.revenir_au_present();
        let message = match self.ce_qui_reviendrait(&passe, &id) {
            Ok(rendu) if dit == Some(Ok(rendu)) => {
                match self.rendre_au_present(&passe, &id, rendu) {
                    true => ce_qui_est_revenu(rendu.quoi, k, &self.dire_annuler()),
                    false => self.pourquoi_pas_restaure(),
                }
            }
            // Le bouton disait autre chose : on ne fait que ce qu'il a dit.
            _ => IL_A_CHANGE.to_string(),
        };
        self.dire_et_relire(message);
    }

    /// Le geste : le nœud, puis la hauteur que son texte demande. Faux si rien ne s'est écrit.
    fn rendre_au_present(&mut self, passe: &Project, id: &str, rendu: Rendu) -> bool {
        let salle = self.salle_du_document().is_some();
        let avant = self.store.version;
        self.store.begin_live_edit();
        let fait = self.store.rendre_un_noeud(passe, id, salle);
        if let (Some((tableau, nom)), Quoi::Contenu) = (&fait, rendu.quoi) {
            self.tenir_son_texte(tableau, nom);
        }
        self.store.end_live_edit();
        let Some((tableau, nom)) = fait.filter(|_| self.store.version != avant) else {
            return false;
        };
        if self.store.project.active_board_id != tableau {
            // Rangé ailleurs depuis : on y va, et changer de tableau vide la sélection.
            self.store.set_active_board_id(&tableau);
            self.store.choisir_ce_noeud(&nom);
        }
        self.montrer_ce_noeud(&nom);
        true
    }
}

fn ce_qui_est_revenu(quoi: Quoi, k: usize, annuler: &str) -> String {
    let fait = match quoi {
        Quoi::Contenu => format!("Ce nœud dit à nouveau ce qu'il disait au geste {k}"),
        Quoi::Place => format!("Ce nœud est à nouveau à sa place du geste {k}"),
        Quoi::Retour { copie: false } => "Ce nœud est revenu".to_string(),
        Quoi::Retour { copie: true } => "Ce nœud est revenu, en copie".to_string(),
    };
    format!("{fait} — {annuler} pour revenir à celui d'avant")
}
