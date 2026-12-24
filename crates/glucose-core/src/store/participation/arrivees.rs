//! **Ce qui arrive de la salle s'applique**, dans son ordre, et ce qu'on en retient.

use super::file::rebaser;
use super::{portes, Croisement, Participation};
use crate::store::journal::partage::GestePartage;
use crate::store::journal::reste_ici::ce_qui_arrive;
use crate::store::journal::Transaction;
use crate::store::noms_de_tableaux::ouvert_par;
use crate::store::rideau_ouvert::{fiches, ouverts_dits};
use crate::store::Store;
use crate::types::Project;

impl Store {
    /// **Applique ce qui est arrivé**, dans l'ordre de la salle — sauf pendant un geste ouvert. Rend
    /// les croisements : où un autre et moi avons touché la même chose, et qui l'a emporté.
    pub fn appliquer_les_arrivees(&mut self) -> Vec<Croisement> {
        self.partager_les_gestes();
        self.refermer_ce_qu_une_arrivee_retire();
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
        if journal.is_open() || p.arrivees.is_empty() {
            return Vec::new();
        }
        // Rien de ce qui arrive ne ferme la porte d'un de mes rideaux personnels.
        let mut portes = portes::portes_de(project);
        let mut rencontres = Vec::new();
        let mut change = false;
        let mut retires = Transaction::default();
        while let Some(a) = p.arrivees.pop_front() {
            if a.n <= p.confirme {
                continue; // Déjà appliqué : la salle le répète, on ne le rejoue pas.
            }
            p.confirme = a.n;
            // Le mien, revenu, reconnu par son nom et non par sa place (🐞 83, fiche 337).
            match p.en_attente.iter().position(|(id, ..)| *id == a.id) {
                Some(0) => {
                    p.en_attente.pop_front(); // En tête : il était déjà là.
                    p.morts.apprendre(&a.geste);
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
                    let mes_portes = portes.iter().map(|(_, membrane)| membrane);
                    let (vivant, repris) = p.morts.lire(&a.geste);
                    p.retenir_qui_reprend(&repris, project);
                    let geste = ce_qui_arrive(&vivant, project, mes_portes, moi);
                    let file = (&p.en_attente, &p.en_attente);
                    let (tx, chez_moi, les_miens) =
                        rebaser(project, file, &mut p.realises, (&geste, &p.morts));
                    let croise = |rencontre, ici_l_emporte| Croisement {
                        rencontre,
                        par: a.main.clone(),
                        ici_l_emporte,
                    };
                    rencontres.extend(chez_moi.into_iter().map(|r| croise(r, false)));
                    rencontres.extend(les_miens.into_iter().map(|r| croise(r, true)));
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
        rencontres
    }

    /// **La salle retire un rideau que j'ai ouvert d'ici** — ma reprise lui est arrivée, ou un autre de mes appareils l'a
    /// retiré : il se ferme d'abord, et ce que j'y ai écrit reste.
    fn refermer_ce_qu_une_arrivee_retire(&mut self) {
        let Some(p) = self.partage.as_ref().filter(|_| !self.journal.is_open()) else {
            return;
        };
        let la = |r: &&str| self.project.boards.iter().any(|b| b.id == *r);
        let retires: Vec<String> = (p.arrivees.iter())
            .filter(|a| a.n > p.confirme && p.vaut_reprise(&a.id))
            .flat_map(|a| ouverts_dits(&a.geste, false))
            .filter(|r| ouvert_par(r, &self.appareil))
            .filter(la)
            .map(str::to_string)
            .collect();
        self.refermer(&retires);
    }
}

impl Participation {
    /// Cette lettre, si elle retire un de mes rideaux, le reprend : elle est d'un autre appareil, ou c'est ma demande. La mienne
    /// qui supprime la membrane a déjà fait ici ce qu'elle dit, et `Ctrl+Z` la défait.
    fn vaut_reprise(&self, id: &str) -> bool {
        let la_mienne = self.en_attente.iter().find(|(mien, ..)| mien == id);
        la_mienne.is_none_or(|(_, _, geste, _)| geste.is_none())
    }

    /// La reprise de ce rideau est partie, et n'est pas revenue.
    pub(in crate::store) fn reprise_en_route(&self, rideau: &str) -> bool {
        let demandes = self
            .en_attente
            .iter()
            .filter(|(_, _, geste, _)| geste.is_none());
        demandes
            .into_iter()
            .any(|(.., part)| ouverts_dits(part, false).any(|r| r == rideau))
    }

    /// Une de mes lettres, pas encore numérotée, dit quelque chose de ce rideau.
    pub(in crate::store) fn dit_encore(&self, rideau: &str) -> bool {
        let en_parle = |part: &GestePartage| {
            let mut dits = ouverts_dits(part, true).chain(ouverts_dits(part, false));
            dits.any(|r| r == rideau)
        };
        self.en_attente.iter().any(|(.., part)| en_parle(part))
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
