//! **Ce que ma suppression a emporté sans que je le sache, mon retour le rend** (🐞 397). Je supprime un onglet ; un autre venait
//! d'y écrire un texte que je n'avais pas reçu. `Ctrl+Z` rend l'onglet tel que je le connaissais, et le texte n'est plus chez
//! personne.
//!
//! **Ce que je retire continue de vivre à part**, en double : tel que je le connaissais, et tel que la salle le ferait vivre — les
//! gestes des autres qui le touchent s'y rejouent. Dès que je le repose, d'un `Ctrl+Z` ou de la Time Machine, l'écart entre les deux
//! part à son tour : un geste ordinaire, que toutes les versions jouent pareil. Ce qu'un autre avait lui-même effacé ne revient pas.
//!
//! **Deux fois** : en le reposant, pour ce qui est déjà arrivé ; au retour de la lettre qui le repose, pour ce que la salle a mis
//! avant elle.

use super::mes_mots::{lus_et_ecrits, sont_neufs};
use super::partis::Remis;
use super::portes::portes_de;
use super::EnAttente;
use crate::store::journal::difference;
use crate::store::journal::fusion_projet::fondre_le_document;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Edit, Main, Transaction};
use crate::store::noms_de_tableaux::rideau_dit;
use crate::store::Store;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet, VecDeque};

mod au_passe;
mod encore_ouverts;
pub(in crate::store) use au_passe::UnInstant;
pub use encore_ouverts::OngletRendu;
pub(super) use encore_ouverts::{ouverts_par_les_miens, sans_ce_qui_s_ouvre};

/// Un nœud : son tableau, et son nom.
type Place = (String, String);

/// Ce qu'une de mes lettres a retiré.
#[derive(Debug, Clone)]
pub(super) struct Emporte {
    /// La lettre qui l'a retiré, et celle qui l'a reposé.
    retire: String,
    repose: Option<String>,
    /// Les tableaux partis entiers, et les nœuds partis seuls.
    tableaux: HashSet<String>,
    noeuds: HashSet<Place>,
    /// Tel que je le connaissais, et tel qu'il serait chez tous.
    connu: Project,
    vrai: Project,
    /// Qui l'a retiré, et ce qui remet tout comme avant ce retrait, rideaux compris.
    main: Main,
    defait: GestePartage,
    /// Un autre vient d'y écrire des mots, ou d'y poser un nœud, et mon histoire ne le montre pas encore.
    a_montrer: bool,
    /// Un autre l'a retiré : gardé pour un dossier à moi qui l'ouvre, encore en route (🐞 507).
    adopte: bool,
}

/// Ce que cette édition fait d'un nœud : sa place, et s'il était là avant, s'il l'est après.
fn case(e: &Edit) -> Option<(Place, bool, bool)> {
    let (board, avant, apres) = match e {
        Edit::Image { board, slot } => (
            board,
            slot.before.as_ref().map(|i| i.id.as_str()),
            slot.after.as_ref().map(|i| i.id.as_str()),
        ),
        Edit::Annotation { board, slot } => (
            board,
            slot.before.as_deref().map(Annotation::id),
            slot.after.as_deref().map(Annotation::id),
        ),
        Edit::Folder { board, slot } => (
            board,
            slot.before.as_ref().map(|d| d.id.as_str()),
            slot.after.as_ref().map(|d| d.id.as_str()),
        ),
        Edit::Panel { board, slot } => (
            board,
            slot.before.as_ref().map(|c| c.id.as_str()),
            slot.after.as_ref().map(|c| c.id.as_str()),
        ),
        Edit::Storyboard { board, slot } => (
            board,
            slot.before.as_ref().map(|s| s.id.as_str()),
            slot.after.as_ref().map(|s| s.id.as_str()),
        ),
        _ => return None,
    };
    let id = avant.or(apres)?.to_string();
    Some(((board.clone(), id), avant.is_some(), apres.is_some()))
}

/// Les nœuds que des gestes prennent quelque part, et les mots qu'ils y avaient.
type Partis = HashMap<String, Option<String>>;

fn partis(gestes: &[GestePartage]) -> Partis {
    let editions = gestes.iter().flat_map(|g| &g.editions);
    let parti = editions.filter_map(|e| match e {
        EditionPartagee::Telle(e) => match case(e)? {
            ((_, id), true, false) => Some((id, lus_et_ecrits(e).0)),
            _ => None,
        },
        EditionPartagee::Deplacement(_) => None,
    });
    parti.collect()
}

/// **Se garde ce qui n'existerait plus nulle part** (🐞 429) : des mots neufs, ou un nœud neuf. Rangé là depuis un autre onglet, il
/// n'est pas neuf : l'histoire l'a montré où il était.
fn en_apporte(faite: &Transaction, partis: &Partis) -> bool {
    faite.edits.iter().any(|e| {
        if let Edit::Board { slot } = e {
            return slot.before.is_none();
        }
        let Some(((_, id), avant, apres)) = case(e) else {
            return false;
        };
        let (lus, ecrits) = lus_et_ecrits(e);
        match partis.get(&id).filter(|_| !avant) {
            Some(ailleurs) => sont_neufs(&ecrits, ailleurs),
            None => (apres && !avant) || sont_neufs(&ecrits, &lus),
        }
    })
}

/// Le tableau de ce nom dans ce petit document, né s'il n'y est pas.
fn chez<'a>(projet: &'a mut Project, id: &str) -> &'a mut Board {
    let i = projet.boards.iter().position(|b| b.id == id);
    let i = i.unwrap_or_else(|| {
        projet.boards.push(Board::new(id, ""));
        projet.boards.len() - 1
    });
    &mut projet.boards[i]
}

/// Ne garde de ce tableau que ces nœuds, de toutes les sortes.
fn ne_garder(b: &mut Board, garde: &dyn Fn(&str) -> bool) {
    b.images.retain(|i| garde(&i.id));
    b.annotations.retain(|a| garde(a.id()));
    b.folders.retain(|d| garde(&d.id));
    b.panels.retain(|c| garde(&c.id));
    b.storyboards.retain(|s| garde(&s.id));
}

/// Ce nœud est dans ce tableau.
fn y_est(b: &Board, id: &str) -> bool {
    b.images.iter().any(|i| i.id == id)
        || b.annotation(id).is_some()
        || b.folders.iter().any(|d| d.id == id)
        || b.panels.iter().any(|c| c.id == id)
        || b.storyboards.iter().any(|s| s.id == id)
}

/// **Le rang d'une case appartient à sa suite** (`suites.rs`), et la grille va avec : l'écart ne les dit pas. Les autres cases ont
/// bougé depuis, et le rang qu'elle aurait eu est peut-être pris.
fn sans_les_places(connu: &mut Board, vrai: &Board) {
    for c in &mut connu.panels {
        if let Some(v) = vrai.panels.iter().find(|v| v.id == c.id) {
            (c.order, c.x, c.y) = (v.order, v.x, v.y);
            (c.width, c.height) = (v.width, v.height);
        }
    }
    for s in &mut connu.storyboards {
        if let Some(v) = vrai.storyboards.iter().find(|v| v.id == s.id) {
            s.grille = v.grille;
        }
    }
}

/// Un petit document sans rien dedans.
fn rien() -> Project {
    let mut p = Project::new("");
    p.boards.clear();
    p
}

/// **Ce que ce geste retire**, dans un petit document. `garde` : ce qu'on en prend.
fn retire(geste: &GestePartage, garde: &dyn Fn(&Place) -> bool) -> Project {
    let mut parti = rien();
    for e in &geste.editions {
        let EditionPartagee::Telle(e) = e else {
            continue;
        };
        if let Edit::Board { slot } = e {
            if let (Some(b), None) = (&slot.before, &slot.after) {
                let seuls = std::mem::replace(chez(&mut parti, &b.id), (**b).clone());
                let ici = chez(&mut parti, &b.id);
                ici.images.extend(seuls.images);
                ici.annotations.extend(seuls.annotations);
                ici.folders.extend(seuls.folders);
                ici.panels.extend(seuls.panels);
                ici.storyboards.extend(seuls.storyboards);
            }
        }
        if !matches!(case(e), Some((place, true, false)) if garde(&place)) {
            continue;
        }
        match e {
            Edit::Image { board, slot } => {
                let image = slot.before.as_deref().cloned();
                chez(&mut parti, board).images.extend(image);
            }
            Edit::Annotation { board, slot } => {
                let note = slot.before.as_deref().cloned();
                chez(&mut parti, board).annotations.extend(note);
            }
            Edit::Folder { board, slot } => {
                let dossier = slot.before.as_deref().cloned();
                chez(&mut parti, board).folders.extend(dossier);
            }
            Edit::Panel { board, slot } => {
                let case = slot.before.as_deref().cloned();
                chez(&mut parti, board).panels.extend(case);
            }
            Edit::Storyboard { board, slot } => {
                let storyboard = slot.before.as_deref().cloned();
                chez(&mut parti, board).storyboards.extend(storyboard);
            }
            _ => {}
        }
    }
    parti
}

/// **Un rideau n'en est pas** : seul celui qui l'a ouvert y écrit, et sa porte revient d'elle-même (`journal/portes_ouvertes.rs`).
fn sans_les_rideaux(mut p: Project) -> Project {
    p.boards.retain(|b| rideau_dit(&b.id).is_none());
    for a in p.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        if let Annotation::Membrane { curtains, .. } = a {
            curtains.clear();
        }
    }
    p
}

impl Emporte {
    /// Ce que ma lettre retire, et qu'elle ne repose pas elle-même.
    fn de(lettre: &str, main: &Main, geste: &GestePartage) -> Option<Self> {
        let poses = Poses::de(geste);
        let garde = |place: &Place| !poses.noeuds.contains(place);
        let connu = sans_les_rideaux(retire(geste, &garde));
        if connu.boards.is_empty() {
            return None;
        }
        let telles = geste.editions.iter().filter_map(|e| match e {
            EditionPartagee::Telle(e) => Some(e),
            EditionPartagee::Deplacement(_) => None,
        });
        let (mut tableaux, mut noeuds) = (HashSet::new(), HashSet::new());
        for e in telles {
            match (case(e), e) {
                (Some((place, true, false)), _) if garde(&place) => drop(noeuds.insert(place)),
                (_, Edit::Board { slot }) if slot.after.is_none() => {
                    tableaux.extend(slot.before.as_ref().map(|b| b.id.clone()));
                }
                _ => {}
            }
        }
        // Mon geste à l'envers, voisins compris : une case rendue veut que les autres lui refassent sa place. Sauf ce qu'il a posé
        // ou changé de tableau : c'est là où c'est, avec ce que d'autres y ont écrit depuis.
        let a_defaire = |e: &&EditionPartagee| match e {
            EditionPartagee::Telle(e) => match (case(e), e) {
                (Some((place, true, false)), _) => garde(&place),
                (Some((_, avant, _)), _) => avant,
                (_, Edit::Board { slot }) => slot.before.is_some(),
                _ => true,
            },
            EditionPartagee::Deplacement(_) => true,
        };
        let a_defaire = GestePartage {
            editions: geste.editions.iter().filter(a_defaire).cloned().collect(),
        };
        Some(Self {
            retire: lettre.to_string(),
            repose: None,
            main: main.clone(),
            defait: a_defaire.inverse(),
            a_montrer: false,
            adopte: false,
            tableaux,
            noeuds,
            vrai: connu.clone(),
            connu,
        })
    }

    /// Ce geste en repose quelque chose.
    fn est_repose_par(&self, poses: &Poses) -> bool {
        !self.tableaux.is_disjoint(&poses.tableaux) || !self.noeuds.is_disjoint(&poses.noeuds)
    }

    /// La part d'un geste qui touche ce que j'ai retiré, sans rien y faire naître à côté.
    fn sa_part(&self, geste: &GestePartage) -> GestePartage {
        let touche = |e: &&EditionPartagee| match e {
            EditionPartagee::Deplacement(d) => self.vrai.boards.iter().any(|b| b.id == d.board),
            EditionPartagee::Telle(e) => match case(e) {
                Some((place, avant, _)) => {
                    self.tableaux.contains(&place.0) || (avant && self.noeuds.contains(&place))
                }
                None => e.board_id().is_some_and(|b| self.tableaux.contains(b)),
            },
        };
        let editions = geste.editions.iter().filter(touche).cloned().collect();
        GestePartage { editions }
    }

    /// Ce qu'un autre y écrit après moi se rejoue à part.
    fn recevoir(&mut self, geste: &GestePartage) {
        let part = self.sa_part(geste);
        if !part.editions.is_empty() {
            let fait = part.appliquer_sans_balai(&mut self.vrai);
            self.a_montrer |= en_apporte(&fait.realisee, &partis(std::slice::from_ref(geste)));
        }
    }

    /// Ce qui en est là aujourd'hui.
    fn present(&self, projet: &Project) -> Project {
        let mut la = rien();
        for b in &projet.boards {
            if self.tableaux.contains(&b.id) {
                la.boards.push(b.clone());
            } else if self.connu.boards.iter().any(|c| c.id == b.id) {
                let mut ici = b.clone();
                ne_garder(&mut ici, &|id| {
                    self.noeuds.contains(&(b.id.clone(), id.to_string()))
                });
                la.boards.push(ici);
            }
        }
        sans_les_rideaux(la)
    }

    /// **L'écart**, sur ce qui en est revenu : ce que les autres y ont changé et que je ne savais pas.
    fn ecart(&self, projet: &Project) -> Vec<Edit> {
        if self.connu == self.vrai {
            return Vec::new();
        }
        let la = self.present(projet);
        let vrai = sans_les_rideaux(self.vrai.clone());
        // Ce qu'un autre avait retiré avant moi, et que je repose : c'est ce que je demande, et rien n'est à y ajouter.
        let vit = |p: &Project, t: &str| p.boards.iter().any(|b| b.id == t);
        let mut connu = self.connu.clone();
        connu
            .boards
            .retain(|b| vit(&vrai, &b.id) && vit(&la, &b.id));
        for b in &mut connu.boards {
            let seuls = !self.tableaux.contains(&b.id);
            if let Some(v) = vrai.boards.iter().find(|v| seuls && v.id == b.id) {
                ne_garder(b, &|id| y_est(v, id));
            }
        }
        for b in &mut connu.boards {
            if let Some(v) = vrai.boards.iter().find(|v| v.id == b.id) {
                sans_les_places(b, v);
            }
        }
        let garder = |mut p: Project| {
            p.boards.retain(|b| vit(&connu, &b.id));
            p
        };
        fondre_le_document(&connu, &garder(vrai), &garder(la)).a_envoyer
    }
}

/// Ce qu'un geste pose.
struct Poses {
    tableaux: HashSet<String>,
    noeuds: HashSet<Place>,
}

impl Poses {
    fn de(geste: &GestePartage) -> Self {
        let (mut tableaux, mut noeuds) = (HashSet::new(), HashSet::new());
        for e in &geste.editions {
            let EditionPartagee::Telle(e) = e else {
                continue;
            };
            match (case(e), e) {
                (Some((place, false, true)), _) => drop(noeuds.insert(place)),
                (_, Edit::Board { slot }) if slot.before.is_none() => {
                    tableaux.extend(slot.after.as_ref().map(|b| b.id.clone()));
                }
                _ => {}
            }
        }
        Self { tableaux, noeuds }
    }
}

/// Les mots avec lesquels ce geste pose ce nœud.
fn mots_poses(geste: &GestePartage, place: &Place) -> Option<String> {
    geste.editions.iter().find_map(|e| match e {
        EditionPartagee::Telle(e) => {
            let (_, _, apres) = case(e).filter(|(la, ..)| la == place)?;
            lus_et_ecrits(e).1.filter(|_| apres)
        }
        EditionPartagee::Deplacement(_) => None,
    })
}

/// Ce que mes lettres ont retiré, dans leur ordre.
#[derive(Debug, Clone, Default)]
pub(in crate::store) struct Emportes(Vec<Emporte>);

impl Emportes {
    /// Ma lettre part : ce qu'elle retire vit désormais à part, ce qu'elle repose est à compléter.
    pub(super) fn partir(&mut self, lettre: &str, main: &Main, geste: &GestePartage) {
        let poses = Poses::de(geste);
        let attendent = self.0.iter_mut().filter(|e| e.repose.is_none());
        for e in attendent.filter(|e| e.est_repose_par(&poses)) {
            e.repose = Some(lettre.to_string());
        }
        self.0.extend(Emporte::de(lettre, main, geste));
    }

    /// Les lettres des autres viennent de s'appliquer. Tant que la mienne attend, elle se refait après elles, et ce qu'elle retire
    /// vraiment se lit dans ce qu'elle a fait ; ensuite, leurs gestes ne trouvent plus rien ici : ils se rejouent à part.
    pub(super) fn suivre(
        &mut self,
        gestes: &[GestePartage],
        (file, poses): (&VecDeque<EnAttente>, &HashMap<String, GestePartage>),
    ) {
        for e in &mut self.0 {
            let attend = file.iter().any(|(id, ..)| *id == e.retire);
            if let Some(pose) = poses.get(&e.retire).filter(|_| attend) {
                let vrai = sans_les_rideaux(retire(pose, &|place| e.noeuds.contains(place)));
                e.a_montrer |=
                    difference(&e.vrai, &vrai).is_none_or(|d| en_apporte(&d, &partis(gestes)));
                e.vrai = vrai;
                continue;
            }
            for g in gestes {
                e.recevoir(g);
            }
        }
    }

    /// **Ce que ma main a supprimé, et que ce geste d'un autre repose** (🐞 568) : là où il était.
    pub(super) fn remis_par(&self, geste: &GestePartage, par: &Main) -> Vec<Remis> {
        let poses = Poses::de(geste).noeuds;
        let remis = poses.iter().filter_map(|place| {
            let miens = |e: &&Emporte| {
                e.main == Main::Humain && e.repose.is_none() && e.noeuds.contains(place)
            };
            let dernier = self.0.iter().rev().find(miens)?;
            Some(Remis {
                id: place.1.clone(),
                par: par.clone(),
                autres_mots: mots_poses(geste, place) != mots_poses(&dernier.defait, place),
            })
        });
        remis.collect()
    }

    /// Ma lettre repart sous un autre nom.
    pub(super) fn renommer(&mut self, vieux: &str, neuf: &str) {
        for e in &mut self.0 {
            if e.retire == vieux {
                e.retire = neuf.to_string();
            }
            if e.repose.as_deref() == Some(vieux) {
                e.repose = Some(neuf.to_string());
            }
        }
    }

    /// Cette lettre à moi revient numérotée : ce qu'elle reposait n'a plus rien à attendre après elle.
    pub(super) fn revenu(&mut self, lettre: &str) -> Vec<Emporte> {
        let la = |e: &mut Emporte| e.repose.as_deref() == Some(lettre);
        self.0.extract_if(.., la).collect()
    }

    /// Ceux qui sont reposés, et ce qu'on en sait déjà : le reste suivra.
    fn a_completer(&mut self) -> Vec<Emporte> {
        let mut rendus = Vec::new();
        for e in &mut self.0 {
            if e.repose.is_some() && e.connu != e.vrai {
                rendus.push(e.clone());
                e.connu = e.vrai.clone();
            }
        }
        rendus
    }
}

impl Store {
    /// Ce que je viens de reposer se complète de ce que les autres y avaient mis. Jamais pendant qu'un geste s'écrit : l'histoire
    /// dirait les deux dans le mauvais ordre.
    pub(super) fn completer_ce_qui_revient(&mut self) {
        if self.journal.is_open() {
            return;
        }
        let p = self.partage.as_mut().filter(|p| p.ecrivain);
        let rendus = p.map(|p| p.emportes.a_completer()).unwrap_or_default();
        self.rendre_l_ecart(&rendus);
    }

    /// L'écart de chacun part, comme un geste ordinaire, hors de la pile de `Ctrl+Z`. Une membrane que l'autre avait retirée s'y
    /// retire encore : celle où vit mon rideau revient, comme à toute arrivée.
    pub(super) fn rendre_l_ecart(&mut self, rendus: &[Emporte]) {
        if rendus.is_empty() {
            return;
        }
        let portes = portes_de(&self.project);
        for e in rendus {
            let edits = e.ecart(&self.project);
            if !edits.is_empty() {
                let geste = Transaction { edits }.a_partager(&self.project);
                self.faire_de_la_salle(&geste);
            }
        }
        self.reposer_mes_portes(portes);
    }

    /// **Un geste de plus, qui répare ce que la salle a croisé** : il part entier, sans passer par la main ni par la pile.
    pub(super) fn faire_de_la_salle(&mut self, geste: &GestePartage) {
        self.faire_de_la_salle_de(Main::Humain, geste);
    }

    /// Le même, de cette main.
    pub(super) fn faire_de_la_salle_de(&mut self, main: Main, geste: &GestePartage) {
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            appareil,
            ..
        } = self
        else {
            return;
        };
        let realisee = geste.appliquer(project).realisee;
        let ici = tableaux_d_ici(project, None);
        let nom = p.envoyer(
            main.clone(),
            realisee.a_partager(project),
            (&ici, (appareil, proprietaire.as_deref())),
        );
        journal.publier_de_la_salle(realisee.clone(), main, nom);
        crate::store::undo::oublier_les_retires(self, &realisee);
        self.settle_navigation();
        self.bump_version();
    }
}

#[cfg(test)]
#[path = "emportes_tests.rs"]
mod tests;
