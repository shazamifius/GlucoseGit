//! **`glucose_disposer`** (COLONNES-1, fiche 92) : ranger en colonnes ce que porte une membrane —
//! le geste même du menu « Disposer en colonnes », pour un agent, et donc `glucose disposer …` au
//! terminal (TERMINAL-1). Un agent qui vient de poser un long contenu le rend lisible.

use super::decrit::ce_que_porte;
use super::etabli::Etabli;
use super::{boite_en_json, Args};
use crate::agents::json::Json;
use glucose_core::store::agents::Refus;
use glucose_core::store::journal::{Etiquette, Placeur};
use glucose_core::store::pousser::{hauteur_de_page, LARGEUR_DE_LECTURE};
use glucose_core::types::Annotation;

impl Etabli<'_> {
    /// **Range la membrane `dans`**, en un geste (AGENT-1) ; la proportion de l'écran par défaut.
    pub(super) fn agent_disposer(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let membrane = a.requis("dans")?;
        let proportion = a.nombre("proportion").unwrap_or(self.ecran.proportion);
        if !matches!(
            self.store.project.annotation(board, membrane),
            Some(Annotation::Membrane { .. })
        ) {
            return Err(format!("« {membrane} » n'est pas une membrane ici"));
        }
        let n = self
            .store
            .geste_d_agent(|s| {
                let n = s.disposer_en_colonnes(board, membrane, proportion);
                s.end_live_edit_etiquete(Etiquette::Place(Placeur::Colonnes));
                Ok::<_, Refus>(n)
            })
            .map_err(|r| r.to_string())?;
        let boite = self
            .store
            .project
            .annotation(board, membrane)
            .map(Annotation::bounds)
            .ok_or("la membrane a disparu")?;
        let mut dit = vec![
            ("ranges", Json::Nombre(n as f64)),
            ("boite", boite_en_json(boite)),
        ];
        let etroits = self.trop_etroits(board, membrane);
        if !etroits.is_empty() {
            dit.push(("etroits", Json::Liste(etroits)));
        }
        Ok(Json::objet(dit))
    }

    /// Les textes que leur largeur étire au-delà d'une page, alors qu'ils se liraient plus larges : la main les a peut-être
    /// voulus ainsi, donc ils se disent et ne s'élargissent pas seuls.
    fn trop_etroits(&self, board: &str, membrane: &str) -> Vec<Json> {
        let dedans = ce_que_porte(self.store, board, membrane);
        let etroit = |a: &&Annotation| {
            let b = a.bounds();
            matches!(a, Annotation::Text { .. })
                && b.width < LARGEUR_DE_LECTURE
                && b.height > hauteur_de_page(b.width)
        };
        let ici = dedans
            .iter()
            .filter_map(|id| self.store.board(board)?.annotation(id));
        let mut etroits: Vec<&str> = ici.filter(etroit).map(|a| a.id()).collect();
        etroits.sort_unstable();
        etroits.into_iter().map(Json::from).collect()
    }
}
