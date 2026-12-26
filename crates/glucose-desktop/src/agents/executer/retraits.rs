//! **Une IA apprend que son déplacement s'est retiré** (🐞 382). Sa réponse part avant que la salle ait numéroté son geste : croisé
//! par un autre déplacement, il se retire après, et elle croirait ses nœuds où elle les a mis. Son appel suivant le lui dit, une
//! fois, quel qu'il soit : lesquels, et où ils sont.
//!
//! Il ne se refait pas tout seul : elle avait calculé ces places sur un tableau qui a changé.

use super::decrit::coordonnee;
use crate::agents::json::Json;
use crate::agents::protocole::Appel;
use crate::app::GlucoseApp;
use std::collections::BTreeSet;

const POURQUOI: &str = "quelqu'un a déplacé un de ces nœuds en même temps que toi : ton geste s'est retiré en entier, et ils \
                        sont là. Relis autour avant de recommencer";

impl GlucoseApp {
    /// Ce qu'on répond à cet appel, avec ce que cette IA ne sait pas encore. Un refus n'en dit rien, et l'appel d'après le dira.
    pub(crate) fn avec_ses_retraits(
        &mut self,
        appel: &Appel,
        issue: Result<Json, String>,
    ) -> Result<Json, String> {
        // Une IA branchée sur une membrane écrit des places, pas des pas : rien d'elle ne se retire.
        if appel.portee.membrane {
            return issue;
        }
        let mut champs = match issue {
            Ok(Json::Objet(champs)) => champs,
            autre => return autre,
        };
        if let Some(retires) = self.lancement.agents.retraits.remove(&appel.client) {
            let dit = self.ou_ils_sont(retires.into_iter().collect());
            champs.push(("retires".to_string(), dit));
        }
        Ok(Json::Objet(champs))
    }

    /// Ceux qui sont encore là, chacun avec sa place, tableau par tableau.
    fn ou_ils_sont(&self, retires: BTreeSet<(String, String)>) -> Json {
        let tableaux: BTreeSet<&String> = retires.iter().map(|(t, _)| t).collect();
        let mut noeuds = Vec::with_capacity(retires.len());
        for t in tableaux {
            for d in self.store.decrire_pour_un_agent(t).unwrap_or_default() {
                if retires.contains(&(t.clone(), d.id.clone())) {
                    noeuds.push(Json::objet([
                        ("id", Json::texte(d.id)),
                        ("tableau", Json::from(t.as_str())),
                        ("x", coordonnee(d.boite.left)),
                        ("y", coordonnee(d.boite.top)),
                    ]));
                }
            }
        }
        Json::objet([
            ("pourquoi", Json::from(POURQUOI)),
            ("noeuds", Json::Liste(noeuds)),
        ])
    }
}
