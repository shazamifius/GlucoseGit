//! Les nœuds qu'une IA demande à « quoi de neuf » : d'un auteur, d'une membrane, ou nommés ; et, si elle attend, ceux
//! qu'un autre qu'elle a touchés.

use super::super::Args;
use super::Neuf;
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::Auteur;
use glucose_core::store::journal::Main;
use std::collections::{HashMap, HashSet};

/// Ce qu'elle garde ; rien de dit, tout.
pub(super) struct Tri {
    par: Option<String>,
    dans: Option<String>,
    ids: Option<HashSet<String>>,
    /// Elle attend les autres : ce qu'elle seule a touché ne la réveille pas.
    sauf: Option<String>,
}

impl Tri {
    pub(super) fn demande(a: &Args<'_>, moi: &Main) -> Result<Self, String> {
        let ids = match a.0.get("ids") {
            None => None,
            Some(Json::Liste(l)) => Some(
                l.iter()
                    .filter_map(Json::as_str)
                    .map(String::from)
                    .collect(),
            ),
            Some(_) => return Err("« ids » est une liste d'identifiants".into()),
        };
        let nom = || Auteur::d_une_main(moi).and_then(|m| m.en_mots());
        Ok(Self {
            par: a.texte("par").map(String::from),
            dans: a.texte("dans").map(String::from),
            ids,
            sauf: a.0.get("attendre").and_then(|_| nom()),
        })
    }

    pub(super) fn choisit(&self) -> bool {
        self.par.is_some() || self.dans.is_some() || self.ids.is_some() || self.sauf.is_some()
    }
}

impl GlucoseApp {
    /// **Ne garde que ce qu'elle demande.** Un nœud retiré n'est plus dans aucune membrane : « dans » ne le rend pas.
    pub(super) fn trier(&self, tri: &Tri, neufs: &mut Vec<Neuf>) {
        let mut dedans: HashMap<String, HashSet<String>> = HashMap::new();
        neufs.retain(|n| {
            let des_autres = (tri.sauf.as_ref()).is_none_or(|moi| n.par.iter().any(|p| p != moi));
            let de_lui = tri.par.as_ref().is_none_or(|p| n.par.contains(p));
            let nomme = tri.ids.as_ref().is_none_or(|ids| ids.contains(&n.id));
            let la = tri.dans.as_ref().is_none_or(|m| {
                let portes = dedans.entry(n.board.clone());
                (portes.or_insert_with(|| self.ce_que_porte(&n.board, m))).contains(&n.id)
            });
            des_autres && de_lui && nomme && la
        });
    }

    /// Ce que cette membrane porte sur ce tableau, ses membranes comprises.
    fn ce_que_porte(&self, board: &str, membrane: &str) -> HashSet<String> {
        let decrits = self.store.decrire_pour_un_agent(board).unwrap_or_default();
        let parents: HashMap<&str, &str> = (decrits.iter())
            .filter_map(|d| Some((d.id.as_str(), d.membrane.as_deref()?)))
            .collect();
        let dedans = |id: &str| {
            let mut vus = HashSet::new();
            std::iter::successors(parents.get(id).copied(), |m| parents.get(m).copied())
                .take_while(|m| vus.insert(*m))
                .any(|m| m == membrane)
        };
        (decrits.iter())
            .filter(|d| dedans(&d.id))
            .map(|d| d.id.clone())
            .collect()
    }
}
