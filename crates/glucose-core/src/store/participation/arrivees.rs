//! **Ce qui arrive de la salle s'applique**, dans son ordre, et ce qu'on en retient.

use super::emportes::{ouverts_par_les_miens, UnInstant};
use super::file::{ou_elle_ecrit, rebaser};
use super::{doubles, partis, portes, Arrivee, Croisement, Participation};
use crate::store::interdit::DeQui;
use crate::store::journal::partage::{EditionPartagee, GestePartage, Rencontre};
use crate::store::journal::portes_ouvertes::Porte;
use crate::store::journal::reste_ici::ce_qui_arrive;
use crate::store::journal::{Edit, Journal, Main, Transaction};
use crate::store::noms_de_tableaux::ouvert_par;
use crate::store::rideau_ouvert::{fiches, ouverts_dits};
use crate::store::Store;
use crate::types::Project;
use std::collections::HashSet;
use std::iter::Peekable;
use std::vec::IntoIter;

/// Ces rencontres avec le geste de `par`, dites avec qui l'emporte.
fn croiser(par: &Main, rencontres: Vec<Rencontre>, ici_l_emporte: bool) -> Vec<Croisement> {
    let croise = |rencontre| Croisement {
        rencontre,
        par: par.clone(),
        ici_l_emporte,
    };
    rencontres.into_iter().map(croise).collect()
}

/// Écrit ce pas dans l'histoire, et retient ce qu'il retire.
fn publier(
    journal: &mut Journal,
    retires: &mut Transaction,
    (pas, main, nom): (Transaction, Main, Option<String>),
) {
    retires.edits.extend(pas.edits.iter().cloned());
    journal.publier_tel(pas, main, nom);
}

impl Participation {
    /// La mienne revient, et rien des miennes n'est passé devant : elle était déjà là. Rend ce qu'elle fait vivre deux fois.
    fn revenue_en_tete(&mut self, projet: &Project, a: &Arrivee) -> Vec<doubles::Double> {
        self.en_attente.pop_front();
        self.morts.apprendre(&a.geste);
        self.realises.remove(&a.id);
        self.a_rendre.extend(self.emportes.a_rendre(a, projet));
        // À cet instant précis : ce que la salle a mis après lui n'est pas de son fait.
        doubles::fait_vivre_deux_fois(projet, &a.geste)
    }

    /// La mienne revient avant les `i` que j'avais envoyées d'abord : elles se refont après elle. Sur une membrane retirée
    /// depuis, leurs rideaux perdraient leur porte.
    fn revenue_apres(
        &mut self,
        i: usize,
        a: &Arrivee,
        ici: (&Project, DeQui),
        portes: &mut Vec<Porte>,
    ) {
        for g in self.en_attente.iter().take(i).filter_map(|l| l.2.as_ref()) {
            portes.extend(portes::portes_voulues(g));
        }
        self.reprendre_les_sautees(ici, i);
        self.a_rendre.extend(self.emportes.a_rendre(a, ici.0));
    }

    /// Les `combien` premières arrivées, sorties de la file ; `usize::MAX` : toutes.
    fn prendre_les_premieres(&mut self, combien: usize) -> Peekable<IntoIter<Arrivee>> {
        let combien = combien.min(self.arrivees.len());
        let prises: Vec<Arrivee> = self.arrivees.drain(..combien).collect();
        prises.into_iter().peekable()
    }

    /// Celles qui attendent encore reprennent la tête, dans leur ordre. Rend combien elles sont.
    fn remettre(&mut self, restent: impl DoubleEndedIterator<Item = Arrivee>) -> usize {
        let avant = self.arrivees.len();
        for a in restent.rev() {
            self.arrivees.push_front(a);
        }
        self.arrivees.len() - avant
    }
}

/// Lu dans sa lettre : ce que mes gestes en attente y changent n'est pas son pas.
fn son_pas(a: &Arrivee) -> impl Iterator<Item = crate::store::passages::Passage> {
    crate::store::passages::passages(&a.geste).into_iter()
}

impl Store {
    /// **Applique ce qui est arrivé**, dans l'ordre de la salle — sauf pendant un geste ouvert. Rend
    /// les croisements : où un autre et moi avons touché la même chose, et qui l'a emporté.
    pub fn appliquer_les_arrivees(&mut self) -> Vec<Croisement> {
        self.partager_les_gestes();
        self.completer_ce_qui_revient();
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
    fn appliquer_les_premieres(&mut self, mut combien: usize) -> Vec<Croisement> {
        let mut croisements = Vec::new();
        while combien > 0 {
            let (rencontres, restent) = self.appliquer_d_une_traite(combien);
            croisements.extend(rencontres);
            combien = restent;
        }
        croisements
    }

    /// Les `combien` premières, ou celles d'avant une suite de cases à refaire (🐞 384) : elle se refait à cet instant précis, ce que
    /// la salle a mis après n'est pas de son fait. Rend combien il en reste.
    fn appliquer_d_une_traite(&mut self, combien: usize) -> (Vec<Croisement>, usize) {
        let choisis = self.selected_annotation_ids.clone();
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            appareil,
            passages,
            ..
        } = self
        else {
            return (Vec::new(), 0);
        };
        if journal.is_open() || p.arrivees.is_empty() || combien == 0 {
            return (Vec::new(), 0);
        }
        // Rien de ce qui arrive ne ferme la porte d'un de mes rideaux personnels.
        let mut portes = portes::portes_de(project);
        let (mut rencontres, mut change) = (Vec::new(), false);
        let (mut doubles, mut perimes, mut de_trop) = (Vec::new(), Vec::new(), Vec::new());
        let (mut refaites, mut emportes, mut non_lus) = (Vec::new(), Vec::new(), Vec::new());
        let mut retires = Transaction::default();
        let dernieres = p.suites.dernieres_des_autres(&p.arrivees, &p.en_attente);
        let mut arrivees = p.prendre_les_premieres(combien);
        while refaites.is_empty() {
            let Some(a) = arrivees.next() else { break };
            if a.n <= p.confirme {
                continue; // Déjà appliqué : la salle le répète, on ne le rejoue pas.
            }
            p.confirme = a.n;
            perimes.extend(p.rangements.revenu(&a, &p.en_attente, &p.realises));
            refaites.extend(p.suites.revenu(
                (&a.id, a.n),
                &dernieres,
                (&p.en_attente, &p.realises),
            ));
            emportes.extend(p.emportes.revenu(&a.id));
            de_trop.extend(p.etalements.revenu(&a.id, p.realises.get(&a.id)));
            p.retenir_ce_qu_elle_recouvre(&a.id);
            // Le mien, revenu, reconnu par son nom et non par sa place (🐞 83, fiche 337).
            match p.en_attente.iter().position(|(id, ..)| *id == a.id) {
                Some(0) => doubles.extend(p.revenue_en_tete(project, &a)),
                Some(i) => {
                    let ici = (&*project, (appareil.as_str(), proprietaire.as_deref()));
                    p.revenue_apres(i, &a, ici, &mut portes);
                    change = true;
                }
                None => {
                    let serie = p.la_serie(a, &mut arrivees);
                    passages.extend(serie.iter().flat_map(son_pas));
                    p.retires_sans_lire(&serie, project, &mut non_lus);
                    let (poses, croises, retire) =
                        p.poser_la_serie(project, proprietaire.as_deref(), &serie);
                    rencontres.extend(croises);
                    let pas =
                        (poses.into_iter().zip(serie)).map(|(tx, a)| (tx, a.main, Some(a.id)));
                    for pas in pas.chain(retire.map(|(tx, main)| (tx, main, None))) {
                        p.partis.suivre(&pas.0, &pas.1);
                        publier(journal, &mut retires, pas);
                    }
                    change = true;
                }
            }
        }
        let restent = p.remettre(arrivees);
        super::super::undo::oublier_les_retires(self, &retires);
        self.apres(change);
        self.rendre_l_ecart(&emportes);
        self.rendre_ce_qui_s_ouvre();
        self.reposer_mes_mots(non_lus, &choisis);
        self.ranger_mes_doubles(doubles);
        self.poser_les_recouverts();
        self.retirer_mes_rangements(perimes);
        self.retirer_mes_etalements(de_trop);
        self.refaire_mes_suites(refaites);
        // Après tout ce qui range : ma membrane revenue ailleurs, puis rangée dans la sienne, y perdait mon rideau (🐞 387).
        self.reposer_mes_portes(portes);
        (rencontres, restent)
    }

    /// Ce qui est arrivé a-t-il changé le monde ? Un pair d'une autre version peut en sortir : ramené, dit (fiche 405 § 6.4).
    fn apres(&mut self, change: bool) {
        if !change {
            return;
        }
        self.ramener_au_monde();
        self.settle_navigation();
        self.bump_version();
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

/// Cette lettre pose un de ces tableaux.
fn pose_un_de(geste: &GestePartage, tableaux: &HashSet<String>) -> bool {
    geste.editions.iter().any(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => {
            let pose = slot.after.as_ref().filter(|_| slot.before.is_none());
            pose.is_some_and(|b| tableaux.contains(&b.id))
        }
        _ => false,
    })
}

impl Participation {
    /// **Ce qui est supprimé ou remis sans que l'un ait vu l'autre** (🐞 568) : ce que ces lettres reposent de ce que ma main avait
    /// supprimé, et ce qu'elles retirent sans l'avoir vu changer.
    fn noter_les_suppressions(
        &mut self,
        serie: &[Arrivee],
        poses: &[Transaction],
        croises: &[Croisement],
    ) {
        let changes = self.changes_sans_etre_vus(croises);
        for (a, pas) in serie.iter().zip(poses) {
            (self.remis_par_un_autre).extend(self.emportes.remis_par(&a.geste, &a.main));
            (self.supprimes_sans_voir).extend(partis::retires_de((pas, &a.main), &changes));
        }
    }

    /// Ce que la lettre d'un autre a touché sans voir ce qui venait d'y changer : mes gestes en route, et ceux qu'elle a recouverts.
    fn changes_sans_etre_vus(&self, croises: &[Croisement]) -> HashSet<String> {
        let gestes = self.en_attente.iter().filter_map(|(_, _, g, _)| g.as_ref());
        let recouverts = croises.iter().filter(|c| !c.ici_l_emporte);
        let recouverts = recouverts.filter_map(|c| match &c.rencontre {
            Rencontre::Conflit(nom, _) => Some(nom.clone()),
            Rencontre::Absent(_) => None,
        });
        partis::changes_par(gestes)
            .into_iter()
            .chain(recouverts)
            .collect()
    }

    /// Les tableaux où mes gestes en attente écrivent.
    fn tableaux_en_attente(&self) -> HashSet<String> {
        let gestes = self.en_attente.iter().filter_map(|(_, _, g, _)| g.as_ref());
        let tableau = |e: &EditionPartagee| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => {
                slot.after.as_ref().map(|b| b.id.clone())
            }
            e => ou_elle_ecrit(e).map(str::to_string),
        };
        gestes
            .flat_map(|g| &g.editions)
            .filter_map(tableau)
            .collect()
    }

    /// Cette lettre d'un autre, et celles des autres qui la suivent : elles se posent ensemble. Celle qui repose un tableau où
    /// j'écris finit la série : elle le rend tel que l'autre le connaît, et mes gestes s'y refont aussitôt (🐞 388). Celle qui
    /// touche ce que j'ai retiré n'est suivie que de la même main : ce qu'elle y apporte se montre sous son nom (🐞 399). Celle qui retire un nœud où j'ai écrit,
    /// ou le repose, en commence une : ce que j'y rendrais se lit juste avant elle (🐞 410).
    fn la_serie(
        &mut self,
        premiere: Arrivee,
        suite: &mut Peekable<impl Iterator<Item = Arrivee>>,
    ) -> Vec<Arrivee> {
        let mut serie = vec![premiere];
        #[cfg(test)]
        if self.une_a_une {
            return serie;
        }
        let miennes: HashSet<&String> = self.en_attente.iter().map(|(id, ..)| id).collect();
        let j_y_ecris = self.tableaux_en_attente();
        let mut dans_le_retire = self.emportes.touche(&serie[0].geste);
        while !serie
            .last()
            .is_some_and(|a| pose_un_de(&a.geste, &j_y_ecris))
        {
            let derniere = &serie[serie.len() - 1].main;
            let suit = |a: &Arrivee| {
                !miennes.contains(&a.id)
                    && (!dans_le_retire || a.main == *derniere)
                    && !self.mes_mots.en_retire_ou_repose_un(&a.geste)
            };
            let Some(a) = suite.next_if(suit) else {
                break;
            };
            if a.n > self.confirme {
                self.confirme = a.n;
                dans_le_retire |= self.emportes.touche(&a.geste);
                serie.push(a);
            }
        }
        serie
    }

    /// **Les lettres des autres qui se suivent, d'un coup** : mes gestes en attente se défont et se refont une fois pour
    /// toutes, et non une fois par lettre — mille contre mille figeaient l'écran six secondes.
    ///
    /// Rend une transaction par lettre, telles qu'elles s'écrivent dans l'histoire. Avant la dernière, chacune se pose
    /// par-dessus ce qu'on voyait, mes gestes compris : le passé ne montre jamais le tableau sans eux. La dernière reprend ces
    /// poses et rejoue l'ordre de la salle ([`rebaser`]). Puis, de ma main, ce qui n'a été là qu'un instant ([`UnInstant`]).
    fn poser_la_serie(
        &mut self,
        projet: &mut Project,
        moi: Option<&str>,
        serie: &[Arrivee],
    ) -> (
        Vec<Transaction>,
        Vec<Croisement>,
        Option<(Transaction, Main)>,
    ) {
        let ramenes = projet.ramenes.clone();
        let ouverts = ouverts_par_les_miens(&self.en_attente, projet, serie);
        let (mut gestes, mut poses) = (Vec::new(), Vec::<Transaction>::new());
        for (i, a) in serie.iter().enumerate() {
            // Rien de ce qui arrive ne touche un tableau d'ici (PARTAGE-3, 🐞 137), ni un rideau repris.
            let (vivant, repris) = self.morts.lire(&a.geste);
            self.retenir_qui_reprend(&repris, projet);
            self.retenir_les_versions(&vivant);
            let geste = ce_qui_arrive(&vivant, projet, moi);
            self.rangements.croiser(&geste);
            self.etalements.croiser(&geste);
            self.suites.croiser(&geste);
            if i + 1 < serie.len() {
                poses.push(geste.appliquer(projet).realisee);
            }
            gestes.push(geste);
        }
        let mut derniere = Transaction::default();
        for pose in poses.iter().rev() {
            let retour = pose.clone().inverse();
            let repris = retour.apply(projet);
            debug_assert!(repris, "ce qu'on vient de poser se reprend");
            derniere.edits.extend(retour.edits);
        }
        projet.ramenes = ramenes;
        let file = (&self.en_attente, &self.en_attente);
        let (tx, chez_moi, les_miens) =
            rebaser(projet, file, &mut self.realises, (&gestes, &self.morts));
        self.emportes
            .suivre(&gestes, (&self.en_attente, &self.realises));
        self.emportes.adopter(ouverts, &gestes);
        derniere.edits.extend(tx.edits);
        let instant = self.emportes.au_passe(projet);
        let retire = instant.map(
            |UnInstant {
                 repose,
                 retire,
                 main,
             }| {
                derniere.edits.extend(repose.edits);
                (retire, main)
            },
        );
        if !poses.is_empty() {
            derniere.fondre();
        }
        poses.push(derniere);
        let mut croisements = Vec::new();
        for (a, rencontres) in serie.iter().zip(chez_moi) {
            croisements.extend(croiser(&a.main, rencontres, false));
        }
        if let Some(a) = serie.last() {
            croisements.extend(croiser(&a.main, les_miens, true));
        }
        self.noter_les_suppressions(serie, &poses, &croisements);
        (poses, croisements, retire)
    }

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
