//! **Un nom de tableau dit où il est** : d'ici, ou à tous.
//!
//! ```text
//! ici-<racine>                  un rideau personnel
//! ici-<racine>~<numéro>         le même, quand son premier nom ne le disait pas
//! <rideau>/<numéro>             ce qu'on ouvre depuis lui, à tous les étages
//! board-<numéro>                à tous
//! ```
//!
//! **Un nom d'ici ne part jamais**, et rien n'est à déduire pour le savoir : une fiche perdue, une membrane retirée, un geste
//! défait n'y changent rien.
//!
//! La garde n'est pas aux endroits où un tableau naît, mais **à la fin de chaque geste** ([`Store::nommer_selon_le_lieu`]) :
//! un document ajouté, un état restauré, un fichier d'avant cette règle portent des noms qui ne disent rien.

use super::journal::reste_ici::rideaux_personnels;
use super::journal::{difference, Edit, Transaction};
use super::rideaux::rideaux_du_tableau;
use super::Store;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

const ICI: &str = "ici-";

/// Un nom d'avant, et le neuf.
type Neufs = HashMap<String, String>;

/// **Ce nom est d'ici** : il ne part jamais, et rien de ce qui arrive ne le touche.
pub fn est_d_ici(nom: &str) -> bool {
    nom.starts_with(ICI)
}

/// Le rideau personnel que dit ce nom : le sien, ou celui d'où l'on ouvre ce tableau.
fn rideau_dit(nom: &str) -> Option<&str> {
    est_d_ici(nom).then(|| nom.split_once('/').map_or(nom, |(rideau, _)| rideau))
}

/// Ce qu'un tableau garde de son nom quand son rideau en change.
fn queue(nom: &str) -> &str {
    nom.split_once('/').map_or(nom, |(_, queue)| queue)
}

/// Le nom que ce tableau d'ici portait avant de l'être, s'il en a eu un.
pub(super) fn nom_d_avant(nom: &str) -> Option<String> {
    let (rideau, dedans) = match nom.strip_prefix(ICI)?.split_once('/') {
        Some((_, queue)) => (queue, true),
        None => (nom.strip_prefix(ICI)?, false),
    };
    let avant = match dedans {
        true => rideau,
        false => rideau.split_once('~')?.0,
    };
    Some(avant.to_string())
}

impl Store {
    /// Un numéro que personne d'autre ne donne : la marque de qui le fait, et son compteur.
    fn numero(&mut self) -> String {
        self.generate_id("").trim_start_matches('-').to_string()
    }

    /// Le nom d'un rideau personnel qui naît.
    pub(super) fn nommer_un_rideau(&mut self) -> String {
        format!("{ICI}{}", self.numero())
    }

    /// Le nom d'un tableau qu'un dossier de `parent` ouvre : il dit le rideau où il naît.
    pub(super) fn nommer_depuis(&mut self, parent: &str) -> String {
        match rideau_dit(parent).map(str::to_string) {
            Some(rideau) => format!("{rideau}/{}", self.numero()),
            None => self.generate_id("board"),
        }
    }

    /// **À la fin d'un geste, dans un canevas partagé** : ce qu'il a mis dans un rideau personnel, ou en a sorti, prend le nom
    /// de l'endroit où il est — dans ce même geste.
    pub(super) fn nommer_ce_que_le_geste_deplace(&mut self) {
        let touche = |(_, edits): (u64, &[Edit])| edits.iter().any(change_ou_l_on_est);
        if self.partage.is_some() && self.journal.en_cours().is_some_and(touche) {
            self.nommer_selon_le_lieu(&HashSet::new());
        }
    }

    /// **Chaque tableau porte le nom de l'endroit où il est** : d'ici, tout ce qu'on atteint depuis un de mes rideaux
    /// personnels ; à tous, ce qui en est sorti. Dans le geste ouvert, sinon dans un geste à lui. `sauf` : les noms que la
    /// salle connaît, et que [`Store::rapatrier_mes_rideaux`] retire de chez les autres.
    ///
    /// Le geste ne dit que l'arrivée : un tableau né sous un autre nom, puis renommé ici, n'a jamais porté que le second —
    /// le premier partirait avec tout ce qu'il contient.
    pub(super) fn nommer_selon_le_lieu(&mut self, sauf: &HashSet<String>) {
        let mut neufs = self.noms_a_changer();
        neufs.retain(|ancien, _| !sauf.contains(ancien));
        self.changer_les_noms(&neufs, &HashMap::new());
    }

    /// Mes rideaux personnels, et ce qu'on ouvre depuis eux, sans un nom d'ici ; ce qui en est sorti, avec un.
    pub(super) fn noms_a_changer(&mut self) -> Neufs {
        let moi = self.proprietaire.clone();
        let mut neufs = Neufs::new();
        let mut chez_moi = HashSet::new();
        for rideau in mes_tableaux_personnels(&self.project, moi.as_deref()) {
            let nom = match rideau_dit(&rideau) == Some(rideau.as_str()) {
                true => rideau.clone(),
                false => self.renommer_un_rideau(&rideau),
            };
            if nom != rideau {
                neufs.insert(rideau.clone(), nom.clone());
            }
            for dedans in ouverts_depuis(&self.project, &rideau) {
                if chez_moi.insert(dedans.clone()) && !est_d_ici(&dedans) && dedans != rideau {
                    neufs.insert(dedans.clone(), format!("{nom}/{}", queue(&dedans)));
                }
            }
        }
        for sorti in sortis(&self.project, &chez_moi) {
            let neuf = self.generate_id("board");
            neufs.insert(sorti, neuf);
        }
        neufs
    }

    /// Le nom d'ici d'un rideau qui en portait un autre : on y lit encore l'ancien.
    fn renommer_un_rideau(&mut self, ancien: &str) -> String {
        let numero = self.numero();
        match ancien.contains(['~', '/']) {
            true => format!("{ICI}{numero}"),
            false => format!("{ICI}{ancien}~{numero}"),
        }
    }

    /// **Ces tableaux et ces fiches de rideaux prennent un nom neuf**, et tout ce qui les nomme avec eux : dossiers, portails,
    /// fiches, tableau regardé. Dans le geste ouvert, sinon dans un geste à lui.
    pub(super) fn changer_les_noms(&mut self, tableaux: &Neufs, fiches: &Neufs) {
        if tableaux.is_empty() && fiches.is_empty() {
            return;
        }
        let seul = !self.journal.is_open();
        let faites = (self.journal.en_cours()).map_or_else(Vec::new, |(_, e)| e.to_vec());
        let mut avant = self.project.clone();
        if !(Transaction { edits: faites }).inverse().apply(&mut avant) {
            return;
        }
        let mut apres = self.project.clone();
        renommer_partout(&mut apres, tableaux, fiches);
        // Un document abîmé, où deux nœuds portent le même nom : ses rideaux gardent le leur, et leur fiche les retient ici.
        let Some(difference) = difference(&avant, &apres) else {
            return;
        };
        self.project = apres;
        if seul {
            self.journal.begin();
        }
        self.journal.remplacer_en_cours(difference);
        if seul && self.journal.end() {
            self.geste_ecrit();
        }
        self.settle_navigation();
    }
}

/// Cette édition peut mettre un tableau derrière un rideau, ou l'en sortir.
fn change_ou_l_on_est(edit: &Edit) -> bool {
    let porte =
        |a: &Annotation| matches!(a, Annotation::Membrane { curtains, .. } if !curtains.is_empty());
    match edit {
        Edit::Board { slot } => slot.after.is_some(),
        Edit::Folder { slot, .. } => slot.after.is_some(),
        Edit::Annotation { slot, .. } => slot.after.as_deref().is_some_and(porte),
        _ => false,
    }
}

/// Les tableaux de mes rideaux personnels qui sont là, chacun une fois.
fn mes_tableaux_personnels(projet: &Project, moi: Option<&str>) -> Vec<String> {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let mut la: Vec<String> = Vec::new();
    for t in rideaux_personnels(notes, moi).filter_map(|c| c.board_id.as_ref()) {
        if !la.contains(t) && projet.boards.iter().any(|b| b.id == *t) {
            la.push(t.clone());
        }
    }
    la
}

/// **Ce qu'on n'atteint que par un rideau personnel de quiconque**, et ce qu'un nom dit d'ici : un document qu'on ajoute n'en
/// montre rien.
pub(super) fn derriere_un_rideau_personnel(projet: &Project) -> HashSet<String> {
    let noms = projet.boards.iter().map(|b| b.id.clone());
    let mut derriere: HashSet<String> = noms.filter(|id| est_d_ici(id)).collect();
    for rideau in mes_tableaux_personnels(projet, None) {
        derriere.extend(ouverts_depuis(projet, &rideau));
    }
    derriere
}

/// Ce tableau, puis ceux qu'on ouvre depuis lui, à tous les étages, dans un ordre qui ne change pas : ses dossiers, et les
/// rideaux de ses membranes.
fn ouverts_depuis(projet: &Project, depuis: &str) -> Vec<String> {
    let mut vus = vec![depuis.to_string()];
    let mut i = 0;
    while i < vus.len() {
        for enfant in enfants(projet, &vus[i]) {
            if !vus.contains(&enfant) {
                vus.push(enfant);
            }
        }
        i += 1;
    }
    vus
}

/// Les tableaux qu'on ouvre directement depuis celui-ci, et qui sont là.
fn enfants(projet: &Project, tableau: &str) -> Vec<String> {
    let Some(b) = projet.boards.iter().find(|b| b.id == tableau) else {
        return Vec::new();
    };
    let dossiers = b.folders.iter().map(|d| d.child_board_id.as_str());
    (dossiers.chain(rideaux_du_tableau(b)))
        .filter(|id| projet.boards.iter().any(|b| b.id == *id))
        .map(str::to_string)
        .collect()
}

/// **Ce qui est sorti d'un rideau personnel** : un nom d'ici qu'un dossier d'un tableau à tous ouvre, et qu'aucun de mes
/// rideaux n'ouvre plus. Un tableau d'ici que rien n'ouvre n'est pas sorti : il reste d'ici.
fn sortis(projet: &Project, chez_moi: &HashSet<String>) -> Vec<String> {
    let mut a_tous: Vec<String> = (projet.boards.iter())
        .map(|b| b.id.clone())
        .filter(|id| !est_d_ici(id) && !chez_moi.contains(id))
        .collect();
    let mut sortis = Vec::new();
    while let Some(tableau) = a_tous.pop() {
        let Some(b) = projet.boards.iter().find(|b| b.id == tableau) else {
            continue;
        };
        for id in b.folders.iter().map(|d| &d.child_board_id) {
            let la = || projet.boards.iter().any(|b| b.id == *id);
            if est_d_ici(id) && !chez_moi.contains(id) && !sortis.contains(id) && la() {
                sortis.push(id.clone());
                a_tous.push(id.clone());
            }
        }
    }
    sortis
}

fn renommer_partout(projet: &mut Project, tableaux: &Neufs, fiches: &Neufs) {
    changer(&mut projet.active_board_id, tableaux);
    for b in &mut projet.boards {
        changer(&mut b.id, tableaux);
        renommer_dedans(b, tableaux, fiches);
    }
}

fn renommer_dedans(b: &mut Board, tableaux: &Neufs, fiches: &Neufs) {
    for d in &mut b.folders {
        changer(&mut d.child_board_id, tableaux);
    }
    for a in &mut b.annotations {
        match a {
            Annotation::Arrow {
                target_board_id: Some(t),
                ..
            } => changer(t, tableaux),
            Annotation::Membrane { curtains, .. } => {
                for c in curtains {
                    changer(&mut c.id, fiches);
                    if let Some(t) = &mut c.board_id {
                        changer(t, tableaux);
                    }
                }
            }
            _ => {}
        }
    }
}

fn changer(nom: &mut String, neufs: &Neufs) {
    if let Some(neuf) = neufs.get(nom) {
        nom.clone_from(neuf);
    }
}

#[cfg(test)]
#[path = "noms_de_tableaux_tests.rs"]
mod tests;
