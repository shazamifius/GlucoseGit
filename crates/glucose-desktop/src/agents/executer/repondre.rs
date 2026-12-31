//! **`glucose_repondre`** (MCP-REPONDRE) : répondre à
//! un nœud en un seul geste — le texte posé à la place libre la plus proche
//! ([`glucose_core::store::Store::place_pour_une_reponse`]), dans la membrane de ce nœud, et la
//! flèche « réponse » qui va de lui à ce nœud. Un seul `Ctrl+Z` défait les deux. Le même `id`
//! récrit la réponse là où elle est.

use super::etabli::Etabli;
use super::{partir, pose, Args};
use crate::agents::json::Json;
use crate::interactions::repondre::{poser_un_texte_relie, Ou};
use glucose_core::types::Annotation;

impl Etabli<'_> {
    pub(super) fn agent_repondre(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let (cible, texte) = (a.requis("a")?, a.requis("texte")?);
        let id = self.id_d_agent(a, "reponse");
        let fleche = format!("{id}-fleche");
        let avant = self.boite_existante(board, &id);
        let largeur = match a.taille("largeur")?.or(avant.map(|b| b.width)) {
            Some(l) => l,
            None => self.largeur_lisible(texte)?,
        };
        let hauteur = self.mesurer(texte, largeur)?;
        let boite = self
            .store
            .geste_d_agent(|s| {
                poser_un_texte_relie(
                    s,
                    (board, cible),
                    (&id, &fleche),
                    ((largeur, hauteur), avant.map_or(Ou::Libre, Ou::Ici)),
                    |s, b| {
                        partir::un_texte(s, board, Annotation::text(&id, b.left, b.top, texte), b)
                    },
                )
            })
            .map_err(|r| r.to_string())?;
        let mut dit = pose(&id, boite);
        if let Json::Objet(champs) = &mut dit {
            champs.push(("fleche".to_string(), Json::from(fleche)));
        }
        Ok(dit)
    }
}
