//! **`glucose_chercher`** (fiche 90) : ce que `Ctrl+F` trouve, rendu à un agent.
//!
//! # AGENT-7 — l'agent cherche comme l'humain
//!
//! La règle la plus forte (VISION, 22/10) : *« un Glucose doit pouvoir être lu par un humain ET par
//! une IA, de quasi la même façon »*. Depuis la fiche 89, l'humain cherche dans **tout le document**,
//! sans majuscules ni accents, les débuts de mots d'abord ; l'agent, lui, ne cherchait que dans le
//! tableau qu'on regarde (`glucose_lire`, `cherche`). Cet outil lui donne **la même recherche** : le
//! même index ([`crate::app::GlucoseApp::chercher_dans_le_document`]), donc les mêmes résultats, dans le même
//! ordre, et la même page de dix rangées que la palette — avec `depuis` pour la suite, comme
//! l'humain fait défiler. Seule la phrase n'est pas coupée : la coupe est une affaire d'écran.

use super::decrit::internet_en_json;
use super::etabli::Etabli;
use super::Args;
use crate::agents::json::Json;
use crate::persist::documents::MONTRES;
use glucose_core::recherche::passage_du;

impl Etabli<'_> {
    /// **Cherche dans tout le document**, comme `Ctrl+F`, et rend une page de résultats.
    pub(super) fn agent_chercher(&mut self, a: &Args<'_>) -> Result<Json, String> {
        let requete = a.requis("cherche")?;
        let trouves = self.trouver(requete);
        let entier = |cle: &str, defaut: usize| {
            a.nombre(cle)
                .filter(|n| *n >= 0.0)
                .map_or(defaut, |n| n as usize)
        };
        let depuis = entier("depuis", 0);
        let combien = entier("combien", MONTRES).max(1);
        let lecteur = self.lecteur();
        let resultats = trouves
            .iter()
            .skip(depuis)
            .take(combien)
            .map(|t| {
                let onglet = self.store.nom_de_l_onglet(&t.tableau);
                let phrase = passage_du(&self.store.project, t, requete);
                // Dans une seule membrane, il n'y a ni tableau ni onglet à nommer (ENCLOS-1).
                let ou = [
                    ("tableau", Json::from(t.tableau.as_str())),
                    ("onglet", Json::from(onglet)),
                ];
                let quoi = [
                    ("id", Json::from(t.id.as_deref())),
                    ("sorte", Json::from(t.genre.nom())),
                    ("phrase", Json::from(phrase)),
                ];
                // Dit seulement quand c'est le cas : un résultat exact n'a rien à préciser.
                let proche = (t.a_peu_pres()).then_some(("a_peu_pres", Json::Bool(true)));
                let ou = ou.into_iter().filter(|_| self.chez.is_none());
                let mut dit = Json::objet(ou.chain(quoi).chain(proche));
                let ecrits = self.store.journal.provenances.get(&t.tableau);
                let p = ecrits.and_then(|e| e.get(t.id.as_deref()?));
                if let Json::Objet(champs) = &mut dit {
                    let d_internet = p.is_some_and(|p| p.ecrit_d_internet(lecteur.as_ref()));
                    internet_en_json(d_internet, champs);
                }
                dit
            })
            .collect();
        Ok(Json::objet([
            ("cherche", Json::from(requete)),
            ("total", Json::from(trouves.len() as f64)),
            ("depuis", Json::from(depuis as f64)),
            ("resultats", Json::Liste(resultats)),
        ]))
    }
}

#[cfg(test)]
mod tests;
