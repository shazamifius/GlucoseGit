//! **« Ranger »** (ORDRE-2, fiche 587) : les discussions en colonnes, les membranes resserrées sans perdre leur ordre, et rien
//! d'autre. Aucun texte ne se lit, aucune taille de texte ne change, aucun nœud ne change de membrane.
//!
//! **Deux temps.** [`calculer`] est pur : il lit un tableau et rend des places, hors du fil qui dessine
//! (dix mille notes d'un même niveau : près d'une seconde, fiche 592). [`Store::appliquer_l_ordre`] les pose en un
//! geste, si le tableau n'a pas changé entre-temps : sinon il refuse, et l'appelant recalcule.
//!
//! **Ce qui ne bouge pas** : ce qui est déjà rangé, une membrane qui ne porte que des notes, une photo verrouillée et ce qui la
//! touche, un fil à cheval sur deux membranes, le dedans d'un rideau (il vit sur un autre tableau).

use super::colonnes::ADisposer;
use super::journal::{Bouts, Edit, Etiquette, Placeur, Slot, Transaction, HUMAIN};
use super::Store;
use crate::geometry::Rect;
use crate::persist::histoire::L_IA_DE_GLUCOSE;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};
use std::mem::swap;

mod arbre;
mod depuis;
mod fils;
mod murs;
mod plan;
mod retour;
mod sortis;
pub use fils::{les_discussions, REPONSE};
pub use plan::{calculer, Savoir};
pub use retour::{Fait, Retour};
pub use sortis::{
    dit_le_rangement, est_un_rangement, hors_de_leur_fil, sortis, RANGEMENT_DEFAIT, RANGEMENT_REMIS,
};

/// Le rangement d'un tableau, calculé : rien n'a encore bougé.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnOrdre {
    /// Chaque nœud qui change : sa boîte d'aujourd'hui, et la neuve.
    pub places: Vec<(String, Rect, Rect)>,
    /// Les flèches qui remonteraient leur fil.
    pub retournees: Vec<String>,
    pub fils: usize,
    /// Les nœuds de ces fils : ce qu'un écrit retient, pour savoir plus tard ce qu'une main en a sorti.
    pub en_fil: Vec<String>,
    /// Les fils laissés en place : leurs nœuds sont dans deux membranes.
    pub a_cheval: usize,
    /// Les fils laissés en place, et qui ne sont pas en colonne : une photo verrouillée les tient.
    pub tenus: usize,
    /// Les membranes rangées seules, et leur boîte d'avant : si elles grandissent, leurs voisines s'écartent.
    pub membranes: Vec<(String, Rect)>,
}

impl EnOrdre {
    /// **Ce tableau est-il encore celui qu'on a lu ?** Chaque nœud qui bouge y est, à la place d'où il part.
    pub fn vaut_pour(&self, board: &Board) -> bool {
        edits(board, self).is_some()
    }
}

/// Un pas, et tout ce qui le fait : les rangs des photos, des annotations, des dossiers, et les bouts de flèche.
#[derive(Default)]
struct Pas {
    delta: (f64, f64),
    images: Vec<u32>,
    annotations: Vec<u32>,
    dossiers: Vec<u32>,
    bouts: Vec<(u32, Bouts)>,
}

/// Les pas d'un rangement, dans l'ordre où ils se rencontrent.
#[derive(Default)]
struct LesPas {
    pas: Vec<Pas>,
    rangs: HashMap<(u64, u64), usize>,
}

impl LesPas {
    fn de(&mut self, delta: (f64, f64)) -> &mut Pas {
        let cle = (delta.0.to_bits(), delta.1.to_bits());
        let k = *self.rangs.entry(cle).or_insert_with(|| {
            self.pas.push(Pas {
                delta,
                ..Pas::default()
            });
            self.pas.len() - 1
        });
        &mut self.pas[k]
    }
}

const SUR_PLACE: (f64, f64) = (0.0, 0.0);

impl Store {
    /// **Qui a écrit chaque texte de ce tableau**, pour reconnaître les fils. Toutes les IA sont une même main : celle qui
    /// répond change de nom d'une session à l'autre.
    pub fn savoir_ranger(&self, board_id: &str) -> Savoir {
        let une_main = |nom: &str| match nom.starts_with("agent ") || nom == L_IA_DE_GLUCOSE {
            true => "agent".to_string(),
            false => nom.to_string(),
        };
        let ecrits = self.journal.provenances.get(board_id);
        let mains = (ecrits.into_iter().flatten())
            .filter_map(|(id, p)| Some((id, p.par.first()?)))
            .filter(|(_, nom)| *nom != HUMAIN)
            .map(|(id, nom)| (id.clone(), une_main(nom)))
            .collect();
        let naissances = (ecrits.into_iter().flatten())
            .filter_map(|(id, p)| Some((id.clone(), p.ne?)))
            .collect();
        Savoir {
            mains,
            naissances,
            dehors: HashSet::new(),
        }
    }

    /// **Ce que « Ranger » range** : les membranes choisies, sinon celles qui portent ce qu'on a choisi, sinon celle où l'on est
    /// entré ; vide, tout le tableau. Rien s'il est nu, ou si ce qu'on a choisi n'est dans aucune membrane : le menu d'un nœud ne
    /// propose pas de ranger autre chose que lui.
    pub fn a_mettre_en_ordre(&self) -> Option<Vec<String>> {
        if let ADisposer::Membranes(m) = self.a_disposer() {
            return Some(m);
        }
        // La fenêtre des liens se ferme avant tout geste sur le document, et son choix avec elle : il ne compte pas.
        let rien_de_choisi = self.fenetre_des_liens().is_some()
            || (self.selected_annotation_ids.is_empty()
                && self.selected_image_ids.is_empty()
                && self.selected_folder_ids.is_empty());
        let regarde = &self.project.active_board_id;
        let b = self.board(regarde).filter(|_| rien_de_choisi)?;
        let un_noeud = |a: &Annotation| !matches!(a, Annotation::Arrow { .. });
        (b.annotations.iter().any(un_noeud) || !b.images.is_empty()).then(Vec::new)
    }

    /// **Pose ce rangement**, dans le geste ouvert ou en un seul. Faux si un des nœuds n'est plus où le calcul l'a lu : rien
    /// n'a bougé alors.
    #[must_use = "un refus se lit : le tableau a changé pendant le calcul"]
    pub fn appliquer_l_ordre(&mut self, board_id: &str, ordre: &EnOrdre) -> bool {
        let Some(ecrit) = self.ecrire_l_ordre(board_id, ordre) else {
            return false;
        };
        if ecrit {
            for (m, avant) in &ordre.membranes {
                let mut origines = vec![(m.clone(), *avant)];
                self.pousser_en_ecrivant(board_id, &mut origines, m);
            }
            self.end_live_edit_etiquete(Etiquette::Place(Placeur::Ranger));
        }
        true
    }

    /// Les places de cet ordre, écrites dans un geste **qui reste ouvert** : oui. Rien à écrire, donc aucun geste : non. Aucune
    /// réponse : le tableau n'est plus celui que l'ordre a lu.
    fn ecrire_l_ordre(&mut self, board_id: &str, ordre: &EnOrdre) -> Option<bool> {
        let edits = edits(self.board(board_id)?, ordre)?;
        if edits.is_empty() {
            return Some(false);
        }
        let geste = Transaction {
            edits: edits.clone(),
        };
        if !geste.apply(&mut self.project) {
            return None;
        }
        self.begin_live_edit();
        self.record_as_one_gesture(edits);
        Some(true)
    }
}

/// Ce que ce rangement change au tableau : des translations, puis les tailles des membranes et les flèches qui se retournent.
fn edits(b: &Board, ordre: &EnOrdre) -> Option<Vec<Edit>> {
    let mut les_pas = LesPas::default();
    let mut bouge: HashMap<&str, (f64, f64)> = HashMap::new();
    let mut tailles: HashMap<&str, Rect> = HashMap::new();
    let mut attendus: HashMap<&str, (Rect, Rect)> = (ordre.places.iter())
        .map(|(id, de, vers)| (id.as_str(), (*de, *vers)))
        .collect();
    let mut poser = |id: &'_ str, boite: Rect| -> Option<Option<(f64, f64)>> {
        let Some((de, vers)) = attendus.remove(id) else {
            return Some(None);
        };
        (de == boite).then_some(Some((vers.left - de.left, vers.top - de.top)))
    };
    for (rang, i) in b.images.iter().enumerate() {
        if let Some(delta) = poser(&i.id, i.bounds())? {
            bouge.insert(&i.id, delta);
            les_pas.de(delta).images.push(rang as u32);
        }
    }
    let fleche = |a: &&Annotation| matches!(a, Annotation::Arrow { .. });
    for (rang, a) in b.annotations.iter().enumerate().filter(|(_, a)| !fleche(a)) {
        if let Some(delta) = poser(a.id(), a.bounds())? {
            bouge.insert(a.id(), delta);
            les_pas.de(delta).annotations.push(rang as u32);
        }
    }
    for (rang, d) in b.folders.iter().enumerate() {
        if let Some(delta) = poser(&d.id, d.rect())? {
            les_pas.de(delta).dossiers.push(rang as u32);
            bouge.insert(&d.id, delta);
        }
    }
    // Un nœud retiré pendant le calcul.
    if !attendus.is_empty() {
        return None;
    }
    let retaillees = ordre.places.iter().filter(|(_, de, vers)| {
        (de.width - vers.width).abs() >= 0.01 || (de.height - vers.height).abs() >= 0.01
    });
    tailles.extend(retaillees.map(|(id, _, vers)| (id.as_str(), *vers)));
    suivre_les_fleches(b, &bouge, &mut les_pas);
    let mut edits: Vec<Edit> = (les_pas.pas.into_iter())
        .filter(|p| p.delta != SUR_PLACE)
        .map(|p| Edit::Translation {
            board: b.id.clone(),
            delta: p.delta,
            images: p.images,
            annotations: p.annotations,
            folders: p.dossiers,
            bouts: p.bouts,
        })
        .collect();
    edits.extend(retouches(b, ordre, &bouge, &tailles));
    Some(edits)
}

/// Le pas de chaque bout d'une flèche : celui du nœud qu'il tient ; un bout libre suit la membrane de la flèche.
fn pas_des_bouts(a: &Annotation, bouge: &HashMap<&str, (f64, f64)>) -> Option<[(f64, f64); 2]> {
    let Annotation::Arrow {
        source_id,
        target_id,
        membrane_id,
        ..
    } = a
    else {
        return None;
    };
    let de = |id: &Option<String>| (id.as_deref()).map(|i| bouge.get(i).copied());
    let libre = de(membrane_id).flatten().unwrap_or(SUR_PLACE);
    Some([source_id, target_id].map(|bout| match de(bout) {
        Some(tenu) => tenu.unwrap_or(SUR_PLACE),
        None => libre,
    }))
}

fn suivre_les_fleches(b: &Board, bouge: &HashMap<&str, (f64, f64)>, les_pas: &mut LesPas) {
    for (rang, a) in b.annotations.iter().enumerate() {
        let Some([de, vers]) = pas_des_bouts(a, bouge) else {
            continue;
        };
        let rang = rang as u32;
        if de == vers {
            les_pas.de(de).annotations.push(rang);
            continue;
        }
        for (delta, origine) in [(de, true), (vers, false)] {
            let bouts = Bouts {
                origine,
                cible: !origine,
            };
            les_pas.de(delta).bouts.push((rang, bouts));
        }
    }
}

/// Ce qui ne se dit pas en translation. Les points de passage d'une flèche dont les deux bouts ne vont pas du même pas suivent
/// le milieu des deux.
fn retouches(
    b: &Board,
    ordre: &EnOrdre,
    bouge: &HashMap<&str, (f64, f64)>,
    tailles: &HashMap<&str, Rect>,
) -> Vec<Edit> {
    let retournees: HashSet<&str> = ordre.retournees.iter().map(String::as_str).collect();
    let mut edits = Vec::new();
    for (rang, a) in b.annotations.iter().enumerate() {
        let mut apres = a.clone();
        if let Some([de, vers]) = pas_des_bouts(a, bouge) {
            // Les translations sont déjà faites quand celle-ci s'applique.
            translater_les_bouts(&mut apres, de, vers);
            let avant = apres.clone();
            if de != vers {
                suivre_le_milieu(&mut apres, (de.0 + vers.0) / 2.0, (de.1 + vers.1) / 2.0);
            }
            if retournees.contains(a.id()) {
                retourner(&mut apres);
            }
            if apres != avant {
                edits.push(changer(b, rang, avant, apres));
            }
            continue;
        }
        let Some(neuve) = tailles.get(a.id()) else {
            continue;
        };
        if let Some((dx, dy)) = bouge.get(a.id()).filter(|d| **d != SUR_PLACE) {
            apres.translate(*dx, *dy);
        }
        let avant = apres.clone();
        if let Annotation::Membrane { width, height, .. } = &mut apres {
            (*width, *height) = (neuve.width, neuve.height);
            edits.push(changer(b, rang, avant, apres));
        }
    }
    edits
}

fn changer(b: &Board, rang: usize, avant: Annotation, apres: Annotation) -> Edit {
    Edit::Annotation {
        board: b.id.clone(),
        slot: Slot::changed(rang, avant, apres),
    }
}

fn translater_les_bouts(a: &mut Annotation, de: (f64, f64), vers: (f64, f64)) {
    if de == vers {
        if de != SUR_PLACE {
            a.translate(de.0, de.1);
        }
        return;
    }
    if let Annotation::Arrow { x, y, x2, y2, .. } = a {
        (*x, *y) = (*x + de.0, *y + de.1);
        (*x2, *y2) = (*x2 + vers.0, *y2 + vers.1);
    }
}

fn suivre_le_milieu(a: &mut Annotation, dx: f64, dy: f64) {
    if let Annotation::Arrow { waypoints, .. } = a {
        for p in waypoints {
            p.x += dx;
            p.y += dy;
        }
    }
}

/// **La même flèche, dans l'autre sens** : ses bouts s'échangent, avec le bloc et la phrase que chacun désigne ; son mot reste.
pub(super) fn retourner(a: &mut Annotation) {
    if let Annotation::Arrow {
        x,
        y,
        x2,
        y2,
        waypoints,
        source_id,
        target_id,
        source_block_id,
        target_block_id,
        source_text_sel,
        target_text_sel,
        ..
    } = a
    {
        swap(x, x2);
        swap(y, y2);
        swap(source_id, target_id);
        swap(source_block_id, target_block_id);
        swap(source_text_sel, target_text_sel);
        waypoints.reverse();
    }
}

#[cfg(test)]
mod tests;
