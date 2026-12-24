//! **Mes rideaux et la salle s'accordent, par racine**, avant que les documents se fondent.
//!
//! * Je l'ai repris loin d'elle, elle l'a encore ouvert : ce qui s'y est écrit depuis entre dans le mien, qui l'emporte, et une
//!   lettre dit la reprise. La fusion, elle, donnerait raison à la salle, et le rendrait à tous.
//! * Un autre de mes appareils l'a rouvert : le mien reste à moi, à part.
//! * Je l'ai ouvert, il a été repris : ce que j'y ai écrit part en lettre, à qui l'a. Repris puis rouvert : il prend son nom
//!   d'aujourd'hui, et tout s'y fond.

use super::super::journal::fusion_projet::{fondre_le_document, Rebati};
use super::super::journal::partage::{EditionPartagee, GestePartage};
use super::super::journal::reste_ici::squelette_de_tableau;
use super::super::journal::rideaux_par_id::squelette;
use super::super::journal::{Edit, Slot};
use super::super::noms_de_tableaux::{
    est_d_ici, noms_sous, oter, racine, renommer_partout, rideau_dit, rideau_seul, vivant, Neufs,
};
use super::super::rideau_ouvert::fiches;
use super::super::Store;
use crate::types::{Annotation, MembraneCurtain, Project};

/// Ce qu'il reste à faire une fois rentré.
#[derive(Default)]
pub(super) struct Accord {
    /// Mes lettres sans effet ici : les reprises, et mes mots dans des rideaux repris.
    pub lettres: Vec<GestePartage>,
    /// Les propriétaires des rideaux que je voyais, et qui sont repris.
    pub repris: Vec<String>,
}

impl Store {
    /// `passe` : la salle au dernier numéro que ce document contient, quand elle est celle qu'il a connue.
    pub(super) fn accorder_mes_rideaux(
        &mut self,
        la_bas: &mut Rebati,
        ancetre: &mut Project,
        passe: Option<&Rebati>,
    ) -> Accord {
        let mut accord = Accord::default();
        let miens: Vec<String> = (self.project.boards.iter().map(|b| &b.id))
            .filter(|id| rideau_dit(id) == Some(id))
            .cloned()
            .collect();
        for nom in miens {
            if est_d_ici(&nom) {
                self.accorder_un_ferme(&nom, la_bas, ancetre, passe, &mut accord);
            } else if la_bas.morts.est_mort(&nom) {
                self.accorder_un_repris(&nom, la_bas, ancetre, passe, &mut accord);
            }
        }
        accord
    }

    fn accorder_un_ferme(
        &mut self,
        nom: &str,
        la_bas: &mut Rebati,
        ancetre: &mut Project,
        passe: Option<&Rebati>,
        accord: &mut Accord,
    ) {
        let Some(r) = racine(nom).map(str::to_string) else {
            return;
        };
        let connu = |n: &str| passe.is_some_and(|p| p.a(n));
        // Sans passé commun, un nom qui a déjà changé dit que je l'ai repris.
        let repris = |n: &str| connu(n) || passe.is_none() && nom.contains('~');
        let morts = (la_bas.repris.boards.iter().map(|b| b.id.clone()))
            .filter(|n| rideau_dit(n) == Some(n) && racine(n) == Some(&r) && connu(n));
        let mut a_lire: Vec<String> = morts.collect();
        if let Some(ouvert) = vivant(&la_bas.projet, &r).map(str::to_string) {
            if !repris(&ouvert) {
                self.ceder_la_racine(&r, &la_bas.projet);
                return;
            }
            accord.lettres.push(reprise(&ouvert, &la_bas.projet));
            a_lire.push(ouvert);
        }
        for n in &a_lire {
            self.prendre_ce_qui_s_y_est_ecrit(n, nom, la_bas, passe);
        }
        for n in &a_lire {
            oter(&mut la_bas.projet, n);
            oter(ancetre, n);
        }
    }

    /// Ce que d'autres ont écrit dans `ouvert` pendant mon absence entre dans mon rideau : le mien l'emporte, rien ne se retire.
    fn prendre_ce_qui_s_y_est_ecrit(
        &mut self,
        ouvert: &str,
        mien: &str,
        la_bas: &Rebati,
        passe: Option<&Rebati>,
    ) {
        let avant = passe.map_or_else(Project::sans_tableau, |p| p.rideau(ouvert, mien));
        let depuis = la_bas.rideau(ouvert, mien);
        let ici = rideau_seul(&self.project.boards, mien, mien);
        let edits = ecrit_entre(&avant, &depuis, &ici);
        self.appliquer_par_le_nom(edits);
    }

    fn accorder_un_repris(
        &mut self,
        nom: &str,
        la_bas: &mut Rebati,
        ancetre: &mut Project,
        passe: Option<&Rebati>,
        accord: &mut Accord,
    ) {
        let rouvert = racine(nom).and_then(|r| vivant(&la_bas.projet, r));
        if let Some(la) = rouvert.map(str::to_string) {
            let neufs = noms_sous(&self.project, nom, &la);
            self.changer_d_un_bloc(|p| {
                // Sa fiche d'aujourd'hui vient de la salle.
                sans_fiche(p, nom);
                renommer_partout(p, &neufs, &Neufs::new());
            });
            if let Some(p) =
                passe.filter(|_| vivant(ancetre, racine(nom).unwrap_or("")) != Some(&la))
            {
                ancetre.boards.extend(p.rideau(nom, &la).boards);
            }
            oter(ancetre, nom);
            return;
        }
        let siennes = fiches(&self.project).filter(|c| c.board_id.as_deref() == Some(nom));
        accord.repris.extend(siennes.map(|c| c.owner_id.clone()));
        let ici = rideau_seul(&self.project.boards, nom, nom);
        // Sans passé commun, ce que la salle en a lu, et mes ajouts seuls.
        let avant = passe.unwrap_or(la_bas).rideau(nom, nom);
        let mut mots = ecrit_entre(&avant, &ici, &avant);
        if passe.is_none() {
            mots.retain(ajoute);
        }
        let editions = mots.into_iter().map(EditionPartagee::Telle).collect();
        accord.lettres.push(GestePartage { editions });
        // Tel qu'ici des deux côtés, jusqu'à ce que mes mots soient arrivés : la fusion n'y voit rien à faire.
        for doc in [&mut la_bas.projet, ancetre] {
            tel_qu_ici(doc, &self.project, nom);
        }
    }
}

/// La lettre qui dit la reprise de ce rideau : son nom seul, et celui de sa fiche.
fn reprise(nom: &str, projet: &Project) -> GestePartage {
    let mut editions = Vec::new();
    for b in &projet.boards {
        for (i, a) in b.annotations.iter().enumerate() {
            let Annotation::Membrane { curtains, .. } = a else {
                continue;
            };
            let siennes: Vec<MembraneCurtain> = (curtains.iter())
                .filter(|c| c.board_id.as_deref() == Some(nom))
                .map(squelette)
                .collect();
            if siennes.is_empty() {
                continue;
            }
            let avec = |c| {
                let mut a = a.clone();
                if let Annotation::Membrane { curtains, .. } = &mut a {
                    *curtains = c;
                }
                a
            };
            let slot = Slot::changed(i, avec(siennes), avec(Vec::new()));
            let board = b.id.clone();
            editions.push(EditionPartagee::Telle(Edit::Annotation { board, slot }));
        }
    }
    for (i, b) in projet.boards.iter().enumerate() {
        if rideau_dit(&b.id) == Some(nom) {
            let slot = Slot::removed(i, squelette_de_tableau(b));
            editions.push(EditionPartagee::Telle(Edit::Board { slot }));
        }
    }
    GestePartage { editions }
}

/// Ce qui s'est écrit d'`avant` à `apres`, à poser sur `la` : ce que `la` a changé l'emporte, et rien ne se retire.
fn ecrit_entre(avant: &Project, apres: &Project, la: &Project) -> Vec<Edit> {
    let mut edits = fondre_le_document(avant, apres, la).a_envoyer;
    edits.retain(|e| !e.retire());
    edits
}

fn ajoute(e: &Edit) -> bool {
    match e {
        Edit::Image { slot, .. } => slot.before.is_none(),
        Edit::Annotation { slot, .. } => slot.before.is_none(),
        Edit::Folder { slot, .. } => slot.before.is_none(),
        Edit::Panel { slot, .. } => slot.before.is_none(),
        Edit::Storyboard { slot, .. } => slot.before.is_none(),
        Edit::Board { slot } => slot.before.is_none(),
        _ => false,
    }
}

impl Rebati {
    fn a(&self, nom: &str) -> bool {
        let tous = self.projet.boards.iter().chain(&self.repris.boards);
        tous.map(|b| &b.id).any(|id| id == nom)
    }

    /// Ce rideau seul, vivant ou repris, sous le nom `neuf`.
    fn rideau(&self, nom: &str, neuf: &str) -> Project {
        let vit = self.projet.boards.iter().any(|b| b.id == nom);
        let ou = if vit { &self.projet } else { &self.repris };
        rideau_seul(&ou.boards, nom, neuf)
    }
}

fn sans_fiche(p: &mut Project, nom: &str) {
    for a in p.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        if let Annotation::Membrane { curtains, .. } = a {
            curtains.retain(|c| c.board_id.as_deref() != Some(nom));
        }
    }
}

fn tel_qu_ici(doc: &mut Project, ici: &Project, nom: &str) {
    oter(doc, nom);
    let siens = ici.boards.iter().filter(|b| rideau_dit(&b.id) == Some(nom));
    doc.boards.extend(siens.cloned());
    for a in ici.boards.iter().flat_map(|b| &b.annotations) {
        let Annotation::Membrane { curtains, .. } = a else {
            continue;
        };
        for (j, c) in curtains.iter().enumerate() {
            if c.board_id.as_deref() != Some(nom) {
                continue;
            }
            let notes = doc.boards.iter_mut().flat_map(|b| &mut b.annotations);
            for la in notes.filter(|n| n.id() == a.id()) {
                if let Annotation::Membrane { curtains, .. } = la {
                    curtains.insert(j.min(curtains.len()), c.clone());
                }
            }
        }
    }
}
