//! **« Choisir tout ce qui est relié »** (fiche 504) : depuis ce qui est choisi, tout ce que les
//! flèches de ce tableau relient, de proche en proche, et ces flèches. La mesure du 23/12 (fiche 503
//! § 3) dit pourquoi c'est un geste qu'on demande : ses groupes tiennent déjà par leurs flèches, mais
//! rien ne dit lequel on voudra.
//!
//! Le sens d'une flèche ne compte pas : une réponse est reliée à sa question comme la question à sa
//! réponse. Une flèche dont un bout est libre, ou n'existe plus, ne relie rien.

use super::Store;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

/// Ce qu'une flèche relie sur ce tableau : son nom, et ses deux bouts s'ils y sont.
struct Lien<'a> {
    fleche: &'a str,
    bouts: [&'a str; 2],
}

fn liens<'a>(b: &'a Board) -> Vec<Lien<'a>> {
    let images = b.images.iter().map(|i| i.id.as_str());
    let dossiers = b.folders.iter().map(|f| f.id.as_str());
    let cartes = b.annotations.iter().map(Annotation::id);
    let ici: HashSet<&str> = images.chain(dossiers).chain(cartes).collect();
    let lien = |a: &'a Annotation| match a {
        Annotation::Arrow {
            id,
            source_id: Some(s),
            target_id: Some(c),
            ..
        } if ici.contains(s.as_str()) && ici.contains(c.as_str()) => Some(Lien {
            fleche: id,
            bouts: [s, c],
        }),
        _ => None,
    };
    b.annotations.iter().filter_map(lien).collect()
}

/// **Tout ce que ces flèches atteignent depuis ces nœuds**, de proche en proche : les nœuds, ceux du départ compris, et les flèches.
fn atteints<'a>(liens: &[Lien<'a>], mut a_voir: Vec<&'a str>) -> HashSet<&'a str> {
    let mut par_bout: HashMap<&str, Vec<&Lien<'a>>> = HashMap::new();
    for l in liens {
        for bout in l.bouts {
            par_bout.entry(bout).or_default().push(l);
        }
    }
    let mut relies: HashSet<&'a str> = HashSet::new();
    while let Some(id) = a_voir.pop() {
        if !relies.insert(id) {
            continue;
        }
        for l in par_bout.get(id).into_iter().flatten() {
            relies.insert(l.fleche);
            a_voir.extend(l.bouts);
        }
    }
    relies
}

impl Store {
    /// **Le seul élément choisi**, s'il n'y en a qu'un.
    pub fn seul_choisi(&self) -> Option<&str> {
        let mut choisis = (self.selected_annotation_ids.iter())
            .chain(self.selected_image_ids.iter())
            .chain(self.selected_folder_ids.iter());
        let seul = choisis.next()?;
        choisis.next().is_none().then_some(seul.as_str())
    }

    /// **Les textes du fil où est le seul nœud choisi** (fiche 681), le sien compris, dans l'ordre du tableau : ce que
    /// [`Self::choisir_les_relies`] prendrait. Rien s'il n'est relié à rien ; rien non plus pour plusieurs — on range, on ne suit
    /// pas une conversation —, ni pour une flèche, qu'on choisit pour la régler.
    pub fn textes_du_fil(&self) -> Vec<String> {
        let (Some(b), Some(seul)) = (self.active_board(), self.seul_choisi()) else {
            return Vec::new();
        };
        let relies = atteints(&liens(b), vec![seul]);
        if relies.len() < 2 {
            return Vec::new();
        }
        (b.annotations.iter())
            .filter(|a| matches!(a, Annotation::Text { .. }) && relies.contains(a.id()))
            .map(|a| a.id().to_string())
            .collect()
    }

    /// Ce nœud, ou cette flèche, est-il choisi ?
    pub fn est_choisi(&self, id: &str) -> bool {
        self.selected_annotation_ids.contains(id)
            || self.selected_image_ids.contains(id)
            || self.selected_folder_ids.contains(id)
    }

    /// **APPLIQUE-1 : reste-t-il quelque chose de relié à choisir ?** Une flèche dont une partie est
    /// choisie, et pas le reste.
    pub fn peut_choisir_les_relies(&self) -> bool {
        self.active_board().is_some_and(|b| {
            liens(b).iter().any(|l| {
                let choisis = [l.fleche, l.bouts[0], l.bouts[1]].map(|id| self.est_choisi(id));
                choisis.contains(&true) && choisis.contains(&false)
            })
        })
    }

    /// **Ajoute au choix tout ce qui lui est relié**, de proche en proche. Rend le nombre de nœuds et
    /// de flèches ajoutés.
    pub fn choisir_les_relies(&mut self) -> usize {
        let Some(b) = self.active_board() else {
            return 0;
        };
        let liens = liens(b);
        let mut depart: Vec<&str> = Vec::new();
        for l in &liens {
            let entiere = self.est_choisi(l.fleche);
            let choisis = |id: &&str| entiere || self.est_choisi(id);
            depart.extend(l.bouts.into_iter().filter(choisis));
        }
        let relies = atteints(&liens, depart);
        // Dans l'ordre du tableau : le même geste choisit toujours pareil.
        let neufs = |ids: &mut dyn Iterator<Item = &String>| -> Vec<String> {
            ids.filter(|id| relies.contains(id.as_str()) && !self.est_choisi(id))
                .cloned()
                .collect()
        };
        let images = neufs(&mut b.images.iter().map(|i| &i.id));
        let dossiers = neufs(&mut b.folders.iter().map(|f| &f.id));
        let cartes: Vec<String> = (b.annotations.iter().map(Annotation::id))
            .filter(|id| relies.contains(id) && !self.est_choisi(id))
            .map(str::to_string)
            .collect();
        let n = images.len() + dossiers.len() + cartes.len();
        images
            .into_iter()
            .for_each(|id| self.selected_image_ids.push(id));
        dossiers
            .into_iter()
            .for_each(|id| self.selected_folder_ids.push(id));
        cartes
            .into_iter()
            .for_each(|id| self.selected_annotation_ids.push(id));
        n
    }
}

#[cfg(test)]
mod tests;
