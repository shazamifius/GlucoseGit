//! **Les discussions d'un tableau, et où chacune en est** (`glucose_lire`, niveau « fils », fiche 593) : qui a parlé en dernier,
//! et depuis quand. Une IA qui cherchait ce qui l'attend, ou ce qui est fini, devait lire la liste de tous les nœuds.
//!
//! Ce qu'est un fil est la règle de « Ranger » ([`glucose_core::store::mettre_en_ordre::les_discussions`]). **Rien ne dit
//! qu'un fil est clos** : seul son dernier mot se sait, et c'est ce qui est rendu.

use super::decrit::ecrit_en_json;
use super::etabli::Etabli;
use crate::agents::json::Json;
use crate::agents::lecture::premiere_phrase;
use glucose_core::store::agents::Decrit;
use glucose_core::store::mettre_en_ordre::les_discussions;
use std::collections::HashMap;

impl Etabli<'_> {
    /// Chaque fil dont un nœud est dans `dans`, celui qui a parlé le plus récemment d'abord.
    pub(super) fn fils_en_json(&self, board: &str, decrits: &[Decrit], dans: Option<&str>) -> Json {
        let Some(tableau) = self.store.board(board) else {
            return Json::Liste(Vec::new());
        };
        let par_id: HashMap<&str, &Decrit> = decrits.iter().map(|d| (d.id.as_str(), d)).collect();
        let ecrits = self.store.journal.provenances.get(board);
        let le = |d: &Decrit| ecrits.and_then(|e| e.get(&d.id)).map_or(0, |p| p.le);
        let mut fils: Vec<(i64, Json)> = Vec::new();
        for f in les_discussions(tableau, &self.store.savoir_ranger(board)) {
            let noeuds: Vec<&Decrit> = (f.iter())
                .filter_map(|id| par_id.get(id.as_str()).copied())
                .collect();
            let ici = |m: &str| noeuds.iter().any(|d| d.membrane.as_deref() == Some(m));
            // Le dernier à la même date est le plus bas du fil : sans date, l'ordre de lecture décide.
            let dernier = noeuds.iter().max_by_key(|d| le(d));
            let (Some(premier), Some(dernier)) = (noeuds.first(), dernier) else {
                continue;
            };
            if !dans.is_none_or(ici) {
                continue;
            }
            fils.push((le(dernier), self.un_fil(board, &noeuds, (premier, dernier))));
        }
        fils.sort_by_key(|(le, _)| std::cmp::Reverse(*le));
        Json::Liste(fils.into_iter().map(|(_, f)| f).collect())
    }

    fn un_fil(
        &self,
        board: &str,
        noeuds: &[&Decrit],
        (premier, dernier): (&Decrit, &Decrit),
    ) -> Json {
        let ecrits = self.store.journal.provenances.get(board);
        let mut mot = bref(dernier);
        ecrit_en_json(
            ecrits.and_then(|e| e.get(&dernier.id)),
            self.lecteur().as_ref(),
            &mut mot,
        );
        let ids = noeuds.iter().map(|d| Json::from(d.id.as_str())).collect();
        let membrane = premier.membrane.as_deref().map_or(Json::Nul, Json::from);
        Json::objet([
            ("premier", bref(premier)),
            ("dernier", mot),
            ("ids", Json::Liste(ids)),
            ("membrane", membrane),
        ])
    }
}

/// Un nœud du fil : son nom, et sa première phrase.
fn bref(d: &Decrit) -> Json {
    let debut = d.texte.as_deref().and_then(premiere_phrase);
    let mut champs = vec![("id", Json::from(d.id.as_str()))];
    champs.extend(debut.map(|p| ("debut", Json::from(p))));
    Json::objet(champs)
}
