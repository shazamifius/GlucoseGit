//! **Un nom de tableau dit où il est** : d'ici, dans tel rideau ouvert aux autres, ou à tous.
//!
//! ```text
//! ici-<racine>                  un rideau personnel, jamais ouvert
//! ici-<racine>~<numéro>         le même, repris
//! rideau-<racine>~<numéro>      le même, ouvert aux autres
//! <rideau>/<numéro>             ce qu'on ouvre depuis lui, à tous les étages
//! board-<numéro>                à tous
//! ```
//!
//! **Un nom d'ici ne part jamais**, et rien n'est à déduire pour le savoir : une fiche perdue, une membrane retirée, un geste
//! défait n'y changent rien. Ouvrir ou reprendre un rideau change son nom : chacun ne sert qu'une fois, dans un seul sens. La
//! racine reste, et retrouve le rideau vivant ([`vivant`]).
//!
//! La garde n'est pas aux endroits où un tableau naît, mais **à la fin de chaque geste** ([`Store::nommer_selon_le_lieu`]) :
//! un document ajouté, un état restauré, un fichier d'avant cette règle portent des noms qui ne disent rien.

use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::reste_ici::{rideaux_personnels, tableau_sans_ces_noms};
use super::journal::{difference, Edit, Transaction};
use super::rideaux::rideaux_du_tableau;
use super::Store;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

const ICI: &str = "ici-";
const OUVERT: &str = "rideau-";

/// Un nom d'avant, et le neuf.
pub(super) type Neufs = HashMap<String, String>;

/// **Ce nom est d'ici** : il ne part jamais, et rien de ce qui arrive ne le touche.
pub fn est_d_ici(nom: &str) -> bool {
    nom.starts_with(ICI)
}

/// Le rideau que dit ce nom : le sien, ou celui d'où l'on ouvre ce tableau. Aucun s'il est à tous.
pub(super) fn rideau_dit(nom: &str) -> Option<&str> {
    (est_d_ici(nom) || nom.starts_with(OUVERT))
        .then(|| nom.split_once('/').map_or(nom, |(rideau, _)| rideau))
}

/// Le rideau ouvert aux autres que dit ce nom.
pub(super) fn ouvert_dit(nom: &str) -> Option<&str> {
    rideau_dit(nom).filter(|r| !est_d_ici(r))
}

/// Ce qu'un rideau garde quand on l'ouvre et quand on le reprend.
pub(super) fn racine(nom: &str) -> Option<&str> {
    let rideau = rideau_dit(nom)?;
    let nom = rideau.strip_prefix(ICI).or(rideau.strip_prefix(OUVERT))?;
    Some(nom.split_once('~').map_or(nom, |(racine, _)| racine))
}

/// Ce rideau a été ouvert sous l'une de ces marques : celle de qui l'ouvre est dans son nom.
pub(super) fn est_sous(rideau: &str, marques: &[String]) -> bool {
    let numero = rideau.rsplit_once('~').map_or("", |(_, numero)| numero);
    let marque = numero.rsplit_once('-').map_or("", |(marque, _)| marque);
    ouvert_dit(rideau) == Some(rideau) && marques.iter().any(|m| m == marque)
}

/// **Ce geste ouvre un rideau** sous l'une de ces marques.
pub(super) fn ouvert_sous(geste: &GestePartage, marques: &[String]) -> bool {
    (geste.editions.iter()).any(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => {
            let nait = slot.after.as_ref().filter(|_| slot.before.is_none());
            nait.is_some_and(|b| est_sous(&b.id, marques))
        }
        _ => false,
    })
}

/// Les rideaux de ce document, par le nom de leur tableau.
pub(super) fn rideaux_dits(projet: &Project) -> impl Iterator<Item = &str> {
    (projet.boards.iter().map(|b| b.id.as_str())).filter(|id| rideau_dit(id) == Some(id))
}

/// **Le rideau de cette racine, tel qu'il s'appelle dans ce document** : une racine n'y vit que sous un nom.
pub(super) fn vivant<'a>(projet: &'a Project, racine_dite: &str) -> Option<&'a str> {
    rideaux_dits(projet).find(|id| racine(id) == Some(racine_dite))
}

/// Ce nom, tel que le rideau s'appelle aujourd'hui dans ce document ; `None` s'il n'y est plus, ou n'a pas changé.
pub(super) fn au_present(projet: &Project, nom: &str) -> Option<String> {
    au_present_sans(projet, nom, &|_| false)
}

/// Le même, sans ceux que `sauf` écarte : un rideau repris est encore là tant que mes mots n'en sont pas partis.
pub(super) fn au_present_sans(
    projet: &Project,
    nom: &str,
    sauf: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let (rideau, r) = (rideau_dit(nom)?, racine(nom)?);
    let la = (projet.boards.iter().map(|b| b.id.as_str()))
        .filter(|id| rideau_dit(id) == Some(id) && racine(id) == Some(r))
        .find(|id| *id != rideau && !sauf(id))?;
    Some(format!("{la}{}", &nom[rideau.len()..]))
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
                false => self.nommer_un_rideau(),
            };
            if nom != rideau {
                neufs.insert(rideau.clone(), nom.clone());
            }
            for dedans in ouverts_depuis(&self.project, &rideau) {
                if chez_moi.insert(dedans.clone()) && !est_d_ici(&dedans) && dedans != rideau {
                    let neuf = format!("{nom}/{}", self.numero());
                    neufs.insert(dedans, neuf);
                }
            }
        }
        for sorti in sortis(&self.project, &chez_moi) {
            let neuf = self.generate_id("board");
            neufs.insert(sorti, neuf);
        }
        neufs
    }

    /// **Le rideau de ce nom, et ce qu'on ouvre depuis lui, sous le nom de l'autre côté** : `ouvert`, celui que tous ont ;
    /// sinon, un nom d'ici. Les rideaux personnels posés dedans gardent le leur.
    pub(super) fn noms_de_l_autre_cote(&mut self, tableau: &str, ouvert: bool) -> Neufs {
        let cote = if ouvert { OUVERT } else { ICI };
        let numero = self.numero();
        let neuf = match racine(tableau) {
            Some(racine) => format!("{cote}{racine}~{numero}"),
            None => format!("{cote}{numero}"),
        };
        let mut neufs = Neufs::new();
        for dedans in ouverts_depuis(&self.project, tableau).split_off(1) {
            let queue = match rideau_dit(&dedans) == Some(tableau) {
                true => dedans[tableau.len()..].to_string(),
                false => format!("/{}", self.numero()),
            };
            neufs.insert(dedans, format!("{neuf}{queue}"));
        }
        neufs.insert(tableau.to_string(), neuf);
        neufs
    }

    /// **Ces tableaux et ces fiches de rideaux prennent un nom neuf**, et tout ce qui les nomme avec eux : dossiers, portails,
    /// fiches, tableau regardé. Dans le geste ouvert, sinon dans un geste à lui.
    pub(super) fn changer_les_noms(&mut self, tableaux: &Neufs, fiches: &Neufs) {
        if !(tableaux.is_empty() && fiches.is_empty()) {
            self.changer_d_un_bloc(|p| renommer_partout(p, tableaux, fiches));
        }
    }

    /// **Le document change d'un bloc**, et le geste — l'ouvert, sinon un à lui — n'en dit que les deux bouts.
    pub(super) fn changer_d_un_bloc(&mut self, changer: impl FnOnce(&mut Project)) {
        let seul = !self.journal.is_open();
        let faites = (self.journal.en_cours()).map_or_else(Vec::new, |(_, e)| e.to_vec());
        let mut avant = self.project.clone();
        if !(Transaction { edits: faites }).inverse().apply(&mut avant) {
            return;
        }
        let mut apres = self.project.clone();
        changer(&mut apres);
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
/// rideaux de ses membranes — sauf les personnels, qui sont chacun chez soi.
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
    let personnels: HashSet<&str> = rideaux_personnels(b.annotations.iter(), None)
        .filter_map(|c| c.board_id.as_deref())
        .collect();
    let dossiers = b.folders.iter().map(|d| d.child_board_id.as_str());
    (dossiers.chain(rideaux_du_tableau(b)))
        .filter(|id| !personnels.contains(id))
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

pub(super) fn renommer_partout(projet: &mut Project, tableaux: &Neufs, fiches: &Neufs) {
    changer(&mut projet.active_board_id, tableaux);
    for b in &mut projet.boards {
        changer(&mut b.id, tableaux);
        renommer_dedans(b, tableaux, fiches);
    }
}

/// **Cette édition, chaque tableau qu'elle nomme sous le nom que `vers` lui donne.**
pub(super) fn renommer_l_edition(e: &mut EditionPartagee, vers: &dyn Fn(&str) -> Option<String>) {
    let mut dits = Neufs::new();
    let mut dire = |nom: &str| {
        if let Some(neuf) = vers(nom) {
            dits.insert(nom.to_string(), neuf);
        }
    };
    let edit = match e {
        EditionPartagee::Deplacement(d) => {
            dire(&d.board);
            return changer(&mut d.board, &dits);
        }
        EditionPartagee::Telle(edit) => edit,
    };
    if let Some(b) = edit.board_id() {
        dire(b);
    }
    match edit {
        Edit::Board { slot } => {
            for b in slot.before.iter().chain(&slot.after) {
                dire(&b.id);
                noms_dedans(b, &mut dire);
            }
            for b in slot.before.iter_mut().chain(&mut slot.after) {
                changer(&mut b.id, &dits);
                renommer_dedans(b, &dits, &Neufs::new());
            }
        }
        Edit::Folder { board, slot } => {
            for d in slot.before.iter().chain(&slot.after) {
                dire(&d.child_board_id);
            }
            for d in slot.before.iter_mut().chain(&mut slot.after) {
                changer(&mut d.child_board_id, &dits);
            }
            changer(board, &dits);
        }
        Edit::Annotation { board, slot } => {
            for a in slot.before.iter().chain(&slot.after) {
                noms_d_une_note(a, &mut dire);
            }
            for a in slot.before.iter_mut().chain(&mut slot.after) {
                renommer_une_note(a, &dits, &Neufs::new());
            }
            changer(board, &dits);
        }
        Edit::Image { board, .. }
        | Edit::Panel { board, .. }
        | Edit::Zones { board, .. }
        | Edit::BoardName { board, .. }
        | Edit::Storyboard { board, .. }
        | Edit::Translation { board, .. } => changer(board, &dits),
        Edit::BoardOrder { .. }
        | Edit::Domain { .. }
        | Edit::Preset { .. }
        | Edit::ProjectName { .. }
        | Edit::ActiveBoard { .. } => {}
    }
}

fn noms_dedans(b: &Board, dire: &mut dyn FnMut(&str)) {
    b.folders.iter().for_each(|d| dire(&d.child_board_id));
    b.annotations.iter().for_each(|a| noms_d_une_note(a, dire));
}

fn noms_d_une_note(a: &Annotation, dire: &mut dyn FnMut(&str)) {
    match a {
        Annotation::Arrow {
            target_board_id: Some(t),
            ..
        } => dire(t),
        Annotation::Membrane { curtains, .. } => {
            (curtains.iter().filter_map(|c| c.board_id.as_deref())).for_each(dire);
        }
        _ => {}
    }
}

fn renommer_dedans(b: &mut Board, tableaux: &Neufs, fiches: &Neufs) {
    for d in &mut b.folders {
        changer(&mut d.child_board_id, tableaux);
    }
    for a in &mut b.annotations {
        renommer_une_note(a, tableaux, fiches);
    }
}

fn renommer_une_note(a: &mut Annotation, tableaux: &Neufs, fiches: &Neufs) {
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

fn changer(nom: &mut String, neufs: &Neufs) {
    if let Some(neuf) = neufs.get(nom) {
        nom.clone_from(neuf);
    }
}

/// Ce rideau et ce qu'on ouvre depuis lui, seuls, sous le nom `neuf`.
pub(super) fn rideau_seul(boards: &[Board], nom: &str, neuf: &str) -> Project {
    let mut p = Project::sans_tableau();
    p.boards = (boards.iter())
        .filter(|b| rideau_dit(&b.id) == Some(nom))
        .cloned()
        .collect();
    let neufs = noms_sous(&p, nom, neuf);
    renommer_partout(&mut p, &neufs, &Neufs::new());
    p
}

/// Ce rideau et ce qu'on ouvre depuis lui, sous un autre nom.
pub(super) fn noms_sous(p: &Project, nom: &str, neuf: &str) -> Neufs {
    (p.boards.iter().map(|b| &b.id))
        .filter(|id| rideau_dit(id) == Some(nom))
        .map(|id| (id.clone(), format!("{neuf}{}", &id[nom.len()..])))
        .collect()
}

/// Ce rideau et ce qu'on ouvre depuis lui s'en vont, avec tout ce qui les nomme.
pub(super) fn oter(p: &mut Project, nom: &str) {
    let sien = |id: &str| rideau_dit(id) == Some(nom);
    p.boards.retain(|b| !sien(&b.id));
    for b in &mut p.boards {
        tableau_sans_ces_noms(b, &sien, false);
    }
}

#[cfg(test)]
#[path = "noms_de_tableaux_tests.rs"]
mod tests;
