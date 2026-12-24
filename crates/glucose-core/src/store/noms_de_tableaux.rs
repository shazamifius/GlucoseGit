//! **Un nom de tableau dit où il est, et à qui** : d'ici, dans tel rideau ouvert aux autres, ou à tous.
//!
//! ```text
//! ici-<racine>                         un rideau personnel, jamais ouvert
//! rideau-<racine>~<appareil>-<numéro>  le même, ouvert aux autres : seul cet appareil y écrit
//! ici-<racine>~<appareil>-<numéro>     le même, repris : ce qu'il ferme est dans son nom
//! <rideau>/<numéro>                    ce qu'on ouvre depuis lui, à tous les étages
//! board-<numéro>                       à tous
//! ```
//!
//! **Un nom d'ici ne part jamais**, et rien n'est à déduire pour le savoir : une fiche perdue, une membrane retirée, un geste
//! défait n'y changent rien. Un nom ouvert ne sert qu'une fois ; la racine reste, et retrouve le rideau vivant
//! ([`au_present`]).
//!
//! La garde n'est pas aux endroits où un tableau naît, mais **à la fin de chaque geste** ([`Store::nommer_selon_le_lieu`]) :
//! un document ajouté, un état restauré, un fichier d'avant cette règle portent des noms qui ne disent rien.

use super::journal::partage::EditionPartagee;
use super::journal::reste_ici::{rideaux_personnels, tableau_sans_ces_noms};
use super::journal::{difference, Edit, Transaction};
use super::rideau_ouvert::{fiches_de, Ouverture};
use super::rideaux::rideaux_du_tableau;
use super::Store;
use crate::persist::bytes::Writer;
use crate::types::{Annotation, Board, MembraneCurtain, Project};
use std::collections::{HashMap, HashSet, VecDeque};

const ICI: &str = "ici-";
const OUVERT: &str = "rideau-";

/// Un nom d'avant, et le neuf.
pub(super) type Neufs = HashMap<String, String>;

/// **Ce nom est d'ici** : il ne part jamais, et rien de ce qui arrive ne le touche.
pub fn est_d_ici(nom: &str) -> bool {
    nom.starts_with(ICI)
}

/// **Ces octets nomment un tableau d'ici** : la dernière garde, à la porte du fil. Elle ne sait rien des lettres ni de ce qui les
/// filtre, et voit donc ce qu'un filtre aurait oublié. Un nom s'écrit précédé de sa longueur : le même mot, au milieu d'un texte,
/// n'en est pas un.
pub fn nomme_un_tableau_d_ici(octets: &[u8], projet: &Project) -> bool {
    let dit = |mot: &[u8]| octets.windows(mot.len()).any(|la| la == mot);
    let champ = |nom: &str| {
        let mut w = Writer::new();
        w.text(nom);
        w.into_bytes()
    };
    // Presque aucune lettre ne va plus loin que ce premier passage.
    dit(ICI.as_bytes())
        && (projet.boards.iter())
            .filter(|b| est_d_ici(&b.id))
            .any(|b| dit(&champ(&b.id)))
}

/// Le rideau que dit ce nom : le sien, ou celui d'où l'on ouvre ce tableau. Aucun s'il est à tous.
pub(super) fn rideau_dit(nom: &str) -> Option<&str> {
    (est_d_ici(nom) || nom.starts_with(OUVERT))
        .then(|| nom.split_once('/').map_or(nom, |(rideau, _)| rideau))
}

/// Ce nom est celui d'un rideau, et non d'un tableau qu'on ouvre depuis lui.
pub(super) fn est_un_rideau(nom: &str) -> bool {
    rideau_dit(nom) == Some(nom)
}

/// Le rideau ouvert aux autres que dit ce nom.
pub(super) fn ouvert_dit(nom: &str) -> Option<&str> {
    rideau_dit(nom).filter(|r| !est_d_ici(r))
}

/// **Le rideau ouvert que dit ce nom l'a été par cet appareil** : lui seul y écrit.
pub(super) fn ouvert_par(nom: &str, appareil: &str) -> bool {
    let ouverture = ouvert_dit(nom).and_then(|r| r.split_once('~'));
    let par = ouverture.and_then(|(_, o)| o.split_once('-'));
    !appareil.is_empty() && par.is_some_and(|(a, _)| a == appareil)
}

/// Le nom d'ici de ce rideau ouvert, une fois repris.
pub(super) fn ferme_de(ouvert: &str) -> Option<String> {
    ouvert.strip_prefix(OUVERT).map(|r| format!("{ICI}{r}"))
}

/// **Le nom ouvert que ce nom d'ici ferme** ; aucun s'il n'a jamais été ouvert.
pub(super) fn ouvert_de(ici: &str) -> Option<String> {
    rideau_dit(ici).filter(|r| r.contains('~'))?;
    ici.strip_prefix(ICI).map(|r| format!("{OUVERT}{r}"))
}

/// Ce qu'un rideau garde quand on l'ouvre et quand on le reprend.
pub(super) fn racine(nom: &str) -> Option<&str> {
    let rideau = rideau_dit(nom)?;
    let nom = rideau.strip_prefix(ICI).or(rideau.strip_prefix(OUVERT))?;
    Some(nom.split_once('~').map_or(nom, |(racine, _)| racine))
}

/// Les rideaux de ce document, par le nom de leur tableau.
pub(super) fn rideaux_dits(projet: &Project) -> impl Iterator<Item = &str> {
    (projet.boards.iter().map(|b| b.id.as_str())).filter(|id| est_un_rideau(id))
}

/// Ce rideau est ici, ou ouvert par cet appareil.
fn est_a(nom: &str, appareil: &str) -> bool {
    est_d_ici(nom) || ouvert_par(nom, appareil)
}

/// **Mon rideau de cette racine**, sous le nom qu'il porte aujourd'hui ; `None` s'il n'est pas à moi, ou n'est plus là.
pub(super) fn vivant<'a>(projet: &'a Project, nom: &str, appareil: &str) -> Option<&'a str> {
    let rideau = rideau_dit(nom).filter(|r| est_a(r, appareil))?;
    let miens = || rideaux_dits(projet).filter(|id| est_a(id, appareil));
    (miens().find(|id| *id == rideau)).or_else(|| miens().find(|id| racine(id) == racine(rideau)))
}

/// **Ce nom, tel que mon rideau s'appelle aujourd'hui** ; `None` s'il n'est pas à moi, n'a pas changé, ou n'est plus là.
pub(super) fn au_present(projet: &Project, nom: &str, appareil: &str) -> Option<String> {
    let rideau = rideau_dit(nom)?;
    let la = vivant(projet, nom, appareil).filter(|la| *la != rideau)?;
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

    /// **À la fin d'un geste, dans un canevas partagé** : ce qu'il a mis dans un rideau, ou en a sorti, prend le nom de
    /// l'endroit où il est — dans ce même geste. S'il emportait ainsi le rideau d'un autre appareil, le geste entier se défait.
    pub(super) fn nommer_ce_que_le_geste_deplace(&mut self) {
        let touche = |(_, edits): (u64, &[Edit])| edits.iter().any(change_ou_l_on_est);
        if self.partage.is_none() || !self.journal.en_cours().is_some_and(touche) {
            return;
        }
        self.nommer_selon_le_lieu(&HashSet::new());
        let edits = (self.journal.en_cours()).map_or_else(Vec::new, |(_, e)| e.to_vec());
        if self.refuser_au_lecteur(&edits) {
            self.journal.remplacer_en_cours(Transaction::default());
        }
    }

    /// **Chaque tableau porte le nom de l'endroit où il est** : celui de mon rideau, tout ce qu'on atteint depuis lui ; à tous,
    /// ce qui en est sorti. Dans le geste ouvert, sinon dans un geste à lui. `sauf` : les noms que la
    /// salle connaît, et que [`Store::rapatrier_mes_rideaux`] retire de chez les autres.
    ///
    /// Le geste ne dit que l'arrivée : un tableau né sous un autre nom, puis renommé ici, n'a jamais porté que le second —
    /// le premier partirait avec tout ce qu'il contient.
    pub(super) fn nommer_selon_le_lieu(&mut self, sauf: &HashSet<String>) {
        let mut neufs = self.noms_a_changer(None);
        neufs.retain(|ancien, _| !sauf.contains(ancien));
        self.changer_les_noms(&neufs);
    }

    /// Ce qui ne porte pas le nom de l'endroit où il est, et celui qu'il prend. `a_fermer` : mon rideau, que je reprends ; ceux
    /// que j'avais ouverts dedans se ferment avec lui.
    pub(super) fn noms_a_changer(&mut self, a_fermer: Option<&str>) -> Neufs {
        let moi = (self.proprietaire.as_deref(), self.appareil.as_str());
        let lieux = lieux(&self.project, moi, a_fermer);
        let sortis = sortis(&self.project, &lieux, moi.1);
        let mut neufs = Neufs::new();
        for l in lieux {
            let nom = match ferme_de(&l.rideau).filter(|_| l.ferme) {
                Some(ferme) => ferme,
                None if est_un_rideau(&l.rideau) => l.rideau.clone(),
                None => self.nommer_un_rideau(),
            };
            for dedans in l.dedans {
                let neuf = match rideau_dit(&dedans) == Some(&l.rideau) {
                    true => format!("{nom}{}", &dedans[l.rideau.len()..]),
                    false => format!("{nom}/{}", self.numero()),
                };
                neufs.insert(dedans, neuf);
            }
            neufs.insert(l.rideau, nom);
        }
        for sorti in sortis {
            let neuf = self.generate_id("board");
            neufs.insert(sorti, neuf);
        }
        neufs.retain(|ancien, neuf| ancien != neuf);
        neufs
    }

    /// Le nom que mon rideau prend en s'ouvrant : celui de cet appareil y est.
    pub(super) fn nom_ouvert(&mut self, tableau: &str) -> Option<String> {
        let numero = self.numero();
        let racine = racine(tableau)?;
        Some(format!("{OUVERT}{racine}~{}-{numero}", self.appareil))
    }

    /// **Ces tableaux prennent un nom neuf**, et tout ce qui les nomme avec eux : dossiers, portails, fiches, tableau regardé.
    /// Dans le geste ouvert, sinon dans un geste à lui.
    pub(super) fn changer_les_noms(&mut self, neufs: &Neufs) {
        if !neufs.is_empty() {
            self.changer_d_un_bloc(|p| renommer_partout(p, neufs));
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
/// rideaux de ses membranes — sauf ceux qui ont leur propre nom, ou sont personnels : chacun est chez soi.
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
        .filter(|id| !personnels.contains(id) && !est_un_rideau(id))
        .filter(|id| projet.boards.iter().any(|b| b.id == *id))
        .map(str::to_string)
        .collect()
}

/// **Un de mes rideaux, et ce qu'on ouvre depuis lui.**
struct Lieu {
    rideau: String,
    /// Il est à moi seule — ou il va l'être.
    ferme: bool,
    dedans: Vec<String>,
}

/// Mes rideaux : les personnels et `a_fermer`, avec ceux que j'ai ouverts dedans — personne d'autre n'en verrait la porte — ;
/// puis ceux que j'ai ouverts.
fn lieux(
    projet: &Project,
    (nom, appareil): (Option<&str>, &str),
    a_fermer: Option<&str>,
) -> Vec<Lieu> {
    let miens = |t: &&str| ouvert_par(t, appareil);
    let mut a_lire: VecDeque<(String, bool)> = (mes_tableaux_personnels(projet, nom).into_iter())
        .chain(
            rideaux_dits(projet)
                .filter(|t| est_d_ici(t))
                .map(str::to_string),
        )
        .chain(a_fermer.map(str::to_string))
        .map(|t| (t, true))
        .chain(
            rideaux_dits(projet)
                .filter(miens)
                .map(|t| (t.to_string(), false)),
        )
        .collect();
    let mut lieux: Vec<Lieu> = Vec::new();
    while let Some((rideau, ferme)) = a_lire.pop_front() {
        if lieux.iter().any(|l| l.rideau == rideau) {
            continue;
        }
        let la = ouverts_depuis(projet, &rideau);
        if ferme {
            for b in projet.boards.iter().filter(|b| la.contains(&b.id)) {
                let ouverts = rideaux_du_tableau(b).filter(miens);
                ouverts.for_each(|t| a_lire.push_front((t.to_string(), true)));
            }
        }
        let dedans = la.into_iter().skip(1).collect();
        lieux.push(Lieu {
            rideau,
            ferme,
            dedans,
        });
    }
    lieux
}

/// **Ce qui est sorti d'un de mes rideaux** : un tableau qui en porte encore le nom, et qu'un dossier d'un tableau à tous ouvre.
/// Un tableau d'ici que rien n'ouvre n'est pas sorti : il reste d'ici.
fn sortis(projet: &Project, lieux: &[Lieu], appareil: &str) -> Vec<String> {
    let range = |id: &str| {
        lieux
            .iter()
            .any(|l| l.rideau == id || l.dedans.iter().any(|d| d == id))
    };
    let mut a_tous: Vec<&Board> = (projet.boards.iter())
        .filter(|b| rideau_dit(&b.id).is_none() && !range(&b.id))
        .collect();
    let mut sortis: Vec<String> = Vec::new();
    while let Some(b) = a_tous.pop() {
        for id in b.folders.iter().map(|d| &d.child_board_id) {
            if !est_a(id, appareil) || range(id) || sortis.contains(id) {
                continue;
            }
            if let Some(la) = projet.boards.iter().find(|b| b.id == *id) {
                sortis.push(id.clone());
                a_tous.push(la);
            }
        }
    }
    sortis
}

pub(super) fn renommer_partout(projet: &mut Project, neufs: &Neufs) {
    changer(&mut projet.active_board_id, neufs);
    for b in &mut projet.boards {
        changer(&mut b.id, neufs);
        renommer_dedans(b, neufs);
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
                renommer_dedans(b, &dits);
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
                renommer_une_note(a, &dits);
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

fn renommer_dedans(b: &mut Board, neufs: &Neufs) {
    for d in &mut b.folders {
        changer(&mut d.child_board_id, neufs);
    }
    for a in &mut b.annotations {
        renommer_une_note(a, neufs);
    }
}

fn renommer_une_note(a: &mut Annotation, neufs: &Neufs) {
    match a {
        Annotation::Arrow {
            target_board_id: Some(t),
            ..
        } => changer(t, neufs),
        Annotation::Membrane { curtains, .. } => {
            curtains
                .iter_mut()
                .for_each(|c| renommer_une_fiche(c, neufs));
        }
        _ => {}
    }
}

/// **Un rideau qui change de nom prend une fiche neuve** : son nom se tire du sien, et elle dit comme lui à qui il est ouvert.
fn renommer_une_fiche(c: &mut MembraneCurtain, neufs: &Neufs) {
    let Some(neuf) = c.board_id.as_ref().and_then(|t| neufs.get(t)) else {
        return;
    };
    if est_un_rideau(neuf) {
        c.id = format!("curtain-{neuf}");
        let a_qui = match est_d_ici(neuf) {
            true => Ouverture::MoiSeul,
            false => Ouverture::Montre,
        };
        (c.visibility, c.editable) = a_qui.en_fiche();
    }
    c.board_id = Some(neuf.clone());
}

fn changer(nom: &mut String, neufs: &Neufs) {
    if let Some(neuf) = neufs.get(nom) {
        nom.clone_from(neuf);
    }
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

/// **Le rideau `nom`, tel qu'il est dans `la`** : son tableau, ce qu'on ouvre depuis lui, sa fiche dans sa membrane — et la
/// membrane, si elle n'est pas là ; rien s'il n'y est pas. D'où l'on regarde ces tableaux ne change pas.
pub(super) fn tel_que(p: &mut Project, la: &Project, nom: &str) {
    let siens = || la.boards.iter().filter(|b| rideau_dit(&b.id) == Some(nom));
    (p.boards).retain(|b| rideau_dit(&b.id) != Some(nom) || siens().any(|l| l.id == b.id));
    for sien in siens() {
        match p.boards.iter_mut().find(|b| b.id == sien.id) {
            Some(b) => {
                let (vue, signets) = (b.viewport, std::mem::take(&mut b.bookmarks));
                b.clone_from(sien);
                (b.viewport, b.bookmarks) = (vue, signets);
            }
            None => p.boards.push(sien.clone()),
        }
    }
    sa_porte_telle_que(p, la, nom);
}

fn sa_porte_telle_que(p: &mut Project, la: &Project, nom: &str) {
    let sienne = |c: &MembraneCurtain| c.board_id.as_deref() == Some(nom);
    let porte = la.boards.iter().find_map(|b| {
        let mut notes = b.annotations.iter();
        notes.find_map(|a| Some((b, a, fiches_de(a).iter().position(sienne)?)))
    });
    let mut posee = false;
    for note in p.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        let Annotation::Membrane { id, curtains, .. } = note else {
            continue;
        };
        match porte.filter(|(_, a, _)| a.id() == id) {
            Some((_, a, j)) => {
                let fiche = fiches_de(a)[j].clone();
                match curtains.iter_mut().find(|c| sienne(c)) {
                    Some(c) => *c = fiche,
                    None => curtains.insert(j.min(curtains.len()), fiche),
                }
                posee = true;
            }
            None => curtains.retain(|c| !sienne(c)),
        }
    }
    let Some((ou, a, _)) = porte.filter(|_| !posee) else {
        return;
    };
    let mut seule = a.clone();
    if let Annotation::Membrane { curtains, .. } = &mut seule {
        curtains.retain(|c| sienne(c));
    }
    if let Some(b) = p.boards.iter_mut().find(|b| b.id == ou.id) {
        b.annotations.push(seule);
    }
}

#[cfg(test)]
#[path = "noms_de_tableaux_tests.rs"]
mod tests;
