//! **Ce qui arrive de la salle s'applique**, dans son ordre, et ce qu'on en retient.

use super::file::rebaser;
use super::{doubles, portes, Croisement, Participation};
use crate::store::journal::partage::Rencontre;
use crate::store::journal::reste_ici::ce_qui_arrive;
use crate::store::journal::{Main, Transaction};
use crate::store::noms_de_tableaux::ouvert_par;
use crate::store::rideau_ouvert::{fiches, ouverts_dits};
use crate::store::Store;
use crate::types::Project;

/// Ces rencontres avec le geste de `par`, dites avec qui l'emporte.
fn croiser(par: &Main, rencontres: Vec<Rencontre>, ici_l_emporte: bool) -> Vec<Croisement> {
    let croise = |rencontre| Croisement {
        rencontre,
        par: par.clone(),
        ici_l_emporte,
    };
    rencontres.into_iter().map(croise).collect()
}

impl Store {
    /// **Applique ce qui est arrivé**, dans l'ordre de la salle — sauf pendant un geste ouvert. Rend
    /// les croisements : où un autre et moi avons touché la même chose, et qui l'a emporté.
    pub fn appliquer_les_arrivees(&mut self) -> Vec<Croisement> {
        self.partager_les_gestes();
        let mut croisements = Vec::new();
        // Un rideau se ferme quand vient le tour de la lettre qui le retire : ce que les lettres d'avant y posent y est encore
        // posé, et rien ne le refait sous un nom ouvert.
        while let Some((avant, retires)) = self.premiere_qui_retire() {
            croisements.extend(self.appliquer_les_premieres(avant));
            self.refermer(&retires);
            croisements.extend(self.appliquer_les_premieres(1));
        }
        croisements.extend(self.appliquer_les_premieres(usize::MAX));
        croisements
    }

    /// Les `combien` premières arrivées, dans l'ordre.
    fn appliquer_les_premieres(&mut self, combien: usize) -> Vec<Croisement> {
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            appareil,
            ..
        } = self
        else {
            return Vec::new();
        };
        if journal.is_open() || p.arrivees.is_empty() || combien == 0 {
            return Vec::new();
        }
        // Rien de ce qui arrive ne ferme la porte d'un de mes rideaux personnels.
        let mut portes = portes::portes_de(project);
        let mut rencontres = Vec::new();
        let mut change = false;
        let mut doubles = Vec::new();
        let mut retires = Transaction::default();
        let combien = combien.min(p.arrivees.len());
        for a in p.arrivees.drain(..combien).collect::<Vec<_>>() {
            if a.n <= p.confirme {
                continue; // Déjà appliqué : la salle le répète, on ne le rejoue pas.
            }
            p.confirme = a.n;
            // Le mien, revenu, reconnu par son nom et non par sa place (🐞 83, fiche 337).
            match p.en_attente.iter().position(|(id, ..)| *id == a.id) {
                Some(0) => {
                    p.en_attente.pop_front(); // En tête : il était déjà là.
                    p.morts.apprendre(&a.geste);
                    // À cet instant précis : ce que la salle a mis après lui n'est pas de son fait.
                    doubles.extend(doubles::fait_vivre_deux_fois(project, &a.geste));
                    p.realises.remove(&a.id);
                    p.renvoyees.remove(&a.id);
                }
                Some(i) => {
                    // Refaites après elle, sur une membrane retirée depuis, elles perdraient leur porte.
                    for g in p.en_attente.iter().take(i).filter_map(|l| l.2.as_ref()) {
                        portes.extend(portes::portes_voulues(g));
                    }
                    let tx = p.reprendre_les_sautees(
                        (project, (appareil, proprietaire.as_deref())),
                        i,
                        &a.geste,
                    );
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
                None => {
                    // Rien de ce qui arrive ne touche un tableau d'ici (PARTAGE-3, 🐞 137), ni un rideau repris.
                    let moi = proprietaire.as_deref();
                    let (vivant, repris) = p.morts.lire(&a.geste);
                    p.retenir_qui_reprend(&repris, project);
                    let geste = ce_qui_arrive(&vivant, project, moi);
                    let file = (&p.en_attente, &p.en_attente);
                    let (tx, chez_moi, les_miens) =
                        rebaser(project, file, &mut p.realises, (&geste, &p.morts));
                    rencontres.extend(croiser(&a.main, chez_moi, false));
                    rencontres.extend(croiser(&a.main, les_miens, true));
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
            }
        }
        super::super::undo::oublier_les_retires(self, &retires);
        self.reposer_mes_portes(portes);
        if change {
            // Un pair d'une autre version peut sortir du monde : ramené, dit (fiche 405 § 6.4).
            self.ramener_au_monde();
            self.settle_navigation();
            self.bump_version();
        }
        self.ranger_mes_doubles(doubles);
        rencontres
    }

    /// **La salle retire un rideau que j'ai ouvert d'ici** — ma reprise lui est arrivée, ou un autre de mes appareils l'a
    /// retiré : la première de ces lettres, par son rang, et ce qu'elle retire. Il se ferme avant elle, et ce que j'y ai écrit
    /// reste.
    fn premiere_qui_retire(&self) -> Option<(usize, Vec<String>)> {
        let p = self.partage.as_ref().filter(|_| !self.journal.is_open())?;
        let mien = |r: &&str| {
            ouvert_par(r, &self.appareil) && self.project.boards.iter().any(|b| b.id == *r)
        };
        p.arrivees.iter().enumerate().find_map(|(i, a)| {
            if a.n <= p.confirme || !p.vaut_reprise(&a.id) {
                return None;
            }
            let retires = ouverts_dits(&a.geste, false).filter(mien);
            let retires = retires.filter(|r| !p.sera_repose(r, i));
            let retires: Vec<String> = retires.map(str::to_string).collect();
            (!retires.is_empty()).then_some((i, retires))
        })
    }
}

impl Participation {
    /// Cette lettre, si elle retire un de mes rideaux, le reprend : elle est d'un autre appareil, ou c'est ma demande. La mienne
    /// qui supprime la membrane a déjà fait ici ce qu'elle dit, et `Ctrl+Z` la défait.
    fn vaut_reprise(&self, id: &str) -> bool {
        let la_mienne = self.en_attente.iter().find(|(mien, ..)| mien == id);
        la_mienne.is_none_or(|(_, _, geste, _)| geste.is_none())
    }

    /// **Une de mes lettres repose ce rideau après l'arrivée de rang `i`** : retiré, puis rendu par `Ctrl+Z`, il est encore ouvert
    /// chez tous. Le fermer ici en laisserait deux. Sauf ma demande : elle tue le nom, et rien ne le repose.
    fn sera_repose(&self, rideau: &str, i: usize) -> bool {
        let arrivee = &self.arrivees[i];
        let la_mienne = (self.en_attente.iter()).any(|(id, ..)| *id == arrivee.id);
        let numerotee = |id: &str| self.arrivees.iter().take(i).any(|a| a.id == id);
        !la_mienne
            && (self.en_attente.iter())
                .filter(|(id, ..)| !numerotee(id))
                .filter_map(|(_, _, geste, _)| geste.as_ref())
                .any(|g| ouverts_dits(g, true).any(|r| r == rideau))
    }

    /// Les rideaux dont la reprise est partie, et n'est pas revenue : ma seule lettre qui ne fait rien ici, la base mise à part.
    pub(in crate::store) fn reprises_en_route(&self) -> Vec<String> {
        let demandes = (self.en_attente.iter()).filter(|(_, _, geste, _)| geste.is_none());
        demandes
            .flat_map(|(.., part)| ouverts_dits(part, false))
            .map(str::to_string)
            .collect()
    }

    /// Qui vient de reprendre un rideau que je voyais.
    fn retenir_qui_reprend(&mut self, repris: &[String], projet: &Project) {
        let siens = fiches(projet).filter(|c| {
            let tableau = c.board_id.as_ref();
            tableau.is_some_and(|t| repris.contains(t) && projet.boards.iter().any(|b| b.id == *t))
        });
        (self.rideaux_repris).extend(siens.map(|c| c.owner_name.clone()));
    }
}
