//! **L'appel d'un agent, joué** : sous son nom, dans ce qu'il a le droit d'atteindre, et ce que Glucose lui en répond.

use crate::agents::json::Json;
use crate::agents::protocole;
use crate::app::GlucoseApp;

impl GlucoseApp {
    /// **Exécute un appel** sous le nom de son agent et dans sa portée.
    pub(crate) fn executer_dans_sa_portee(
        &mut self,
        appel: &protocole::Appel,
    ) -> Result<Json, String> {
        self.dans_sa_portee(appel, |app| {
            app.executer_pour_un_agent(&appel.nom, &appel.arguments)
        })
    }

    /// Le geste de cet appel (MAIN-1 : ce qu'il écrit porte le nom de l'agent dans l'histoire), dans sa portée.
    pub(crate) fn dans_sa_portee(
        &mut self,
        appel: &protocole::Appel,
        geste: impl FnOnce(&mut Self) -> Result<Json, String>,
    ) -> Result<Json, String> {
        let portee = std::mem::replace(&mut self.lancement.agents.portee, appel.portee);
        let issue = self.signer_du_nom_de(&appel.client, geste);
        self.lancement.agents.portee = portee;
        // Il se rejouera (🐞 481) : ce que l'IA doit apprendre l'attend.
        if self.renderer.mises_en_page.il_en_manque() {
            return issue;
        }
        // L'IA qui touche au rideau d'un autre l'apprend, au lieu d'un succès dont rien ne resterait.
        if let Some(qui) = self.store.rideau_refuse.take() {
            return Err(format!("rien n'a changé : {}", self.seul_y_ecrit(&qui)));
        }
        if let Some(retenue) = self.store.rideau_retenu.take() {
            return Err(self.pourquoi_retenu(retenue));
        }
        // Une note sur un geste ne change aucun nœud : le document n'a pas de nouvelle version, et
        // la Time Machine ouverte ne la verrait pas (« ÉCRITS · 0 » devant un écrit posé).
        if appel.nom == "glucose_noter" && self.dock_manager.is_open(crate::dock::TabId::Temps) {
            self.lire_l_histoire();
        }
        self.avec_ses_retraits(appel, issue)
    }
}
