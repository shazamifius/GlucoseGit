//! **Mes rideaux et la salle s'accordent, par racine**, avant que les documents se fondent.
//!
//! * Je l'ai repris loin d'elle, rouvert peut-être, et elle l'a encore sous le nom d'avant : ce qui s'y est écrit depuis entre
//!   dans le mien, qui l'emporte, et une lettre dit la reprise. La fusion, elle, donnerait raison à la salle, et le rendrait à
//!   tous.
//! * Un autre de mes appareils l'a rouvert : le mien reste à moi, à part.
//! * Je l'ai ouvert, il a été repris : ce que j'y ai écrit part en lettre, à qui l'a. Repris puis rouvert : il prend son nom
//!   d'aujourd'hui, et tout s'y fond.

use super::super::journal::fusion_projet::{fondre_le_document, Rebati};
use super::super::journal::partage::{EditionPartagee, GestePartage};
use super::super::journal::reste_ici::squelette_de_tableau;
use super::super::journal::rideaux_par_id::squelette;
use super::super::journal::{Edit, Slot};
use super::super::noms_de_tableaux::{
    est_d_ici, est_sous, noms_sous, oter, racine, renommer_partout, rideau_dit, rideau_seul,
    rideaux_dits, vivant, Neufs,
};
use super::super::rideau_ouvert::{fiches, fiches_de};
use super::super::Store;
use crate::types::{Annotation, MembraneCurtain, Project};
use std::collections::HashSet;

/// Ce qu'il reste à faire une fois rentré.
#[derive(Default)]
pub(super) struct Accord {
    /// Mes lettres sans effet ici : les reprises, et mes mots dans des rideaux repris.
    pub lettres: Vec<GestePartage>,
    /// Les propriétaires des rideaux que je voyais, et qui sont repris.
    pub repris: Vec<String>,
}

/// **Les documents du retour** : la salle d'aujourd'hui, et le passé commun.
pub(super) struct Documents<'a> {
    pub la_bas: &'a mut Rebati,
    pub ancetre: &'a mut Project,
    /// La salle, telle que ce document la contient à coup sûr, quand elle est celle qu'il a connue.
    pub passe: Option<&'a Rebati>,
    /// Mes marques depuis.
    pub marques: &'a [String],
}

impl Documents<'_> {
    fn connu(&self, nom: &str) -> bool {
        self.passe.is_some_and(|p| p.a(nom))
    }

    fn oter(&mut self, nom: &str) {
        oter(&mut self.la_bas.projet, nom);
        oter(self.ancetre, nom);
    }
}

impl Store {
    pub(super) fn accorder_mes_rideaux(&mut self, d: &mut Documents) -> Accord {
        let mut accord = Accord::default();
        let la: Vec<String> = rideaux_dits(&self.project).map(str::to_string).collect();
        for nom in la {
            match d.la_bas.morts.est_mort(&nom) {
                true => self.accorder_un_repris(&nom, d, &mut accord),
                false => self.accorder_un_vivant(&nom, d, &mut accord),
            }
        }
        if range_autrement(&self.project, &d.la_bas.projet) {
            self.changer_d_un_bloc(|p| ranger_comme(p, &d.la_bas.projet));
        }
        accord
    }

    /// Tout autre nom de cette racine que la salle a, que je lui connais et qui n'est plus ici : je l'ai repris, elle ne le sait
    /// pas.
    fn accorder_un_vivant(&mut self, nom: &str, d: &mut Documents, accord: &mut Accord) {
        let Some(r) = racine(nom).map(str::to_string) else {
            return;
        };
        let ferme = est_d_ici(nom);
        // Sans passé commun, un nom qui a déjà changé dit que je l'ai repris.
        let repris = |n: &str| d.connu(n) || d.passe.is_none() && ferme && nom.contains('~');
        let ici: HashSet<String> = rideaux_dits(&self.project).map(str::to_string).collect();
        let autres = |p: &Project| -> Vec<String> {
            let noms = rideaux_dits(p).filter(|n| !ici.contains(*n) && racine(n) == Some(&r));
            noms.map(str::to_string).collect()
        };
        let (a_reprendre, d_un_autre): (Vec<String>, Vec<String>) =
            (autres(&d.la_bas.projet).into_iter()).partition(|n| repris(n));
        (accord.lettres).extend(a_reprendre.iter().map(|n| reprise(n, &d.la_bas.projet)));
        let mut a_lire = autres(&d.la_bas.repris);
        // Rouvert avant mon passé avec elle, ce qui s'y disait est déjà dans ce qu'elle a.
        let inconnu = !rideaux_dits(&d.la_bas.projet).any(|n| n == nom);
        a_lire.retain(|n| (inconnu || est_sous(nom, d.marques)) && d.connu(n));
        a_lire.extend(a_reprendre);
        for n in &a_lire {
            self.prendre_ce_qui_s_y_est_ecrit(n, nom, d.la_bas, d.passe);
        }
        for n in &a_lire {
            d.oter(n);
        }
        if ferme && !d_un_autre.is_empty() {
            self.ceder_la_racine(&r, &d.la_bas.projet);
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

    fn accorder_un_repris(&mut self, nom: &str, d: &mut Documents, accord: &mut Accord) {
        let (r, passe) = (racine(nom).unwrap_or_default(), d.passe);
        if let Some(la) = vivant(&d.la_bas.projet, r).map(str::to_string) {
            if self.project.boards.iter().any(|b| b.id == la) {
                self.y_porter_mes_mots(nom, &la, passe.unwrap_or(d.la_bas));
                oter(d.ancetre, nom);
                return;
            }
            let neufs = noms_sous(&self.project, nom, &la);
            self.changer_d_un_bloc(|p| {
                // Sa fiche d'aujourd'hui vient de la salle.
                sans_fiche(p, nom);
                renommer_partout(p, &neufs, &Neufs::new());
            });
            if let Some(p) = passe.filter(|_| vivant(d.ancetre, r) != Some(&la)) {
                d.ancetre.boards.extend(p.rideau(nom, &la).boards);
            }
            oter(d.ancetre, nom);
            return;
        }
        let siennes = fiches(&self.project).filter(|c| c.board_id.as_deref() == Some(nom));
        accord.repris.extend(siennes.map(|c| c.owner_id.clone()));
        let ici = rideau_seul(&self.project.boards, nom, nom);
        // Sans passé commun, ce que la salle en a lu, et mes ajouts seuls.
        let avant = passe.unwrap_or(d.la_bas).rideau(nom, nom);
        let mut mots = ecrit_entre(&avant, &ici, &avant);
        if passe.is_none() {
            mots.retain(ajoute);
        }
        let editions = mots.into_iter().map(EditionPartagee::Telle).collect();
        accord.lettres.push(GestePartage { editions });
        // Tel qu'ici des deux côtés, jusqu'à ce que mes mots soient arrivés : la fusion n'y voit rien à faire.
        for doc in [&mut d.la_bas.projet, &mut *d.ancetre] {
            tel_qu_ici(doc, &self.project, nom);
        }
    }
}

impl Store {
    /// Fermé pendant que mes mots attendaient de partir, le rideau repris est encore ici, à côté de `la`, qui l'a remplacé : ce
    /// que j'y ai écrit y entre, et il s'en va.
    fn y_porter_mes_mots(&mut self, repris: &str, la: &str, passe: &Rebati) {
        let boards = &self.project.boards;
        let (ici, vivant) = (rideau_seul(boards, repris, la), rideau_seul(boards, la, la));
        let mots = ecrit_entre(&passe.rideau(repris, la), &ici, &vivant);
        self.appliquer_par_le_nom(mots);
        self.changer_d_un_bloc(|p| {
            sans_fiche(p, repris);
            oter(p, repris);
        });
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

/// **Les rideaux d'une membrane sont dans l'ordre de la salle** : posés loin d'elle, ou leurs lettres croisées, ils pouvaient
/// l'être dans un autre, et une membrane qui ne diffère que par là passerait pour changée.
fn ranger_comme(ici: &mut Project, la_bas: &Project) {
    for a in ici.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        let la = la_bas.boards.iter().find_map(|b| b.annotation(a.id()));
        let (Some(la), Annotation::Membrane { curtains, .. }) = (la, a) else {
            continue;
        };
        let rang = |c: &MembraneCurtain| fiches_de(la).iter().position(|l| l.id == c.id);
        let places: Vec<usize> = (0..curtains.len())
            .filter(|i| rang(&curtains[*i]).is_some())
            .collect();
        let mut connus: Vec<MembraneCurtain> =
            places.iter().map(|i| curtains[*i].clone()).collect();
        connus.sort_by_key(rang);
        for (i, c) in places.into_iter().zip(connus) {
            curtains[i] = c;
        }
    }
}

fn range_autrement(ici: &Project, la_bas: &Project) -> bool {
    let mut range = ici.clone();
    ranger_comme(&mut range, la_bas);
    range != *ici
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
