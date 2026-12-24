//! **Ce qui arrive de la salle s'applique**, dans son ordre, et ce qu'on en retient.

use super::file::rebaser;
use super::{portes, Croisement, Participation};
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Transaction};
use crate::store::noms_de_tableaux::{
    au_present, est_d_ici, ouvert_dit, racine, renommer_l_edition,
};
use crate::store::rideau_ouvert::fiches;
use crate::store::Store;
use crate::types::Project;

impl Store {
    /// **Applique ce qui est arrivé**, dans l'ordre de la salle — sauf pendant un geste ouvert. Rend
    /// les croisements : où un autre et moi avons touché la même chose, et qui l'a emporté.
    pub fn appliquer_les_arrivees(&mut self) -> Vec<Croisement> {
        self.partager_les_gestes();
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            ..
        } = self
        else {
            return Vec::new();
        };
        if journal.is_open() || p.arrivees.is_empty() {
            return Vec::new();
        }
        // Rien de ce qui arrive ne ferme la porte d'un de mes rideaux personnels.
        let portes = portes::portes_de(project);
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
                    p.redire_le_mien(&a.geste, project);
                    p.en_attente.pop_front(); // En tête : il était déjà là.
                    p.realises.remove(&a.id);
                    p.renvoyees.remove(&a.id);
                }
                Some(i) => {
                    p.redire_le_mien(&a.geste, project);
                    let tx =
                        p.reprendre_les_sautees((project, proprietaire.as_deref()), i, &a.geste);
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
                None => {
                    // Rien de ce qui arrive ne touche un tableau d'ici (PARTAGE-3, 🐞 137), ni un rideau repris.
                    let moi = proprietaire.as_deref();
                    let mes_portes = portes.iter().map(|(_, membrane)| membrane);
                    let (vivant, tardif, neufs) = p.morts.lire(&a.geste, project);
                    p.retenir_qui_reprend(&neufs, project);
                    let geste = super::super::journal::reste_ici::ce_qui_arrive(
                        &vivant, project, mes_portes, moi,
                    );
                    let file = (&p.en_attente, &p.en_attente);
                    let (mut tx, chez_moi, les_miens) =
                        rebaser(project, file, &mut p.realises, (&geste, &p.morts));
                    let croise = |rencontre, ici_l_emporte| Croisement {
                        rencontre,
                        par: a.main.clone(),
                        ici_l_emporte,
                    };
                    rencontres.extend(chez_moi.into_iter().map(|r| croise(r, false)));
                    rencontres.extend(les_miens.into_iter().map(|r| croise(r, true)));
                    tx.edits
                        .extend(p.prendre_un_mot_tardif(&tardif, project).edits);
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
            }
        }
        super::super::undo::oublier_les_retires(self, &retires);
        self.reposer_mes_portes(portes);
        self.apres_les_arrivees();
        if change {
            // Un pair d'une autre version peut sortir du monde : ramené, dit (fiche 405 § 6.4).
            self.ramener_au_monde();
            self.settle_navigation();
            self.bump_version();
        }
        rencontres
    }

    /// Une racine n'est qu'à un rideau : le mien, fermé, cède la sienne à celui qu'un autre de mes appareils a rouvert. Et ce
    /// que j'avais écrit dans un rideau avant de le savoir repris se redit dans celui d'aujourd'hui.
    fn apres_les_arrivees(&mut self) {
        let ouvertes: Vec<String> = (self.project.boards.iter())
            .filter(|b| ouvert_dit(&b.id) == Some(&b.id))
            .filter_map(|b| racine(&b.id).map(str::to_string))
            .collect();
        for racine in ouvertes {
            self.ceder_la_racine(&racine);
        }
        let a_redire = (self.partage.as_mut()).map(|p| std::mem::take(&mut p.a_redire));
        for geste in a_redire.into_iter().flatten() {
            let faite = geste.appliquer(&mut self.project).realisee;
            self.ecrire_hors_de_la_pile(faite.edits);
        }
    }
}

impl Participation {
    /// **Un mot écrit dans un rideau avant de le savoir repris.** Fermé, l'appareil qui l'a le prend, et il reste ici. Rouvert
    /// par moi, mais la salle ne le sait pas encore : c'est encore à moi de le dire. Rouvert pour tous : son auteur le redit.
    fn prendre_un_mot_tardif(
        &mut self,
        tardif: &GestePartage,
        projet: &mut Project,
    ) -> Transaction {
        let mot = dans_le_vivant(tardif, projet);
        let (mut ici, mut a_dire) = (GestePartage::default(), GestePartage::default());
        for e in mot.editions {
            let Some(tableau) = crate::store::journal::noms_morts::dans_quel_tableau(&e) else {
                continue;
            };
            if est_d_ici(tableau) {
                ici.editions.push(e);
            } else if self.attend_de_s_ouvrir(tableau) {
                a_dire.editions.push(e);
            }
        }
        if !a_dire.editions.is_empty() {
            self.a_redire.push(a_dire);
        }
        ici.appliquer(projet).realisee
    }

    /// Mon geste, revenu numéroté : ce qu'il disait dans un rideau qu'un autre appareil a repris, puis rouvert, s'y redit.
    fn redire_le_mien(&mut self, geste: &GestePartage, projet: &Project) {
        let (_, mut tardif) = self.morts.trier(geste);
        tardif.editions.retain(|e| {
            let nom = crate::store::journal::noms_morts::dans_quel_tableau(e).and_then(ouvert_dit);
            nom.is_some_and(|n| !self.mes_reprises.contains(n))
        });
        let mut mot = dans_le_vivant(&tardif, projet);
        mot.editions.retain(|e| {
            let tableau = crate::store::journal::noms_morts::dans_quel_tableau(e);
            tableau.is_some_and(|t| !est_d_ici(t) && !self.attend_de_s_ouvrir(t))
        });
        if !mot.editions.is_empty() {
            self.a_redire.push(mot);
        }
    }

    /// Ce rideau, je l'ai ouvert, et la salle ne l'a pas encore numéroté.
    fn attend_de_s_ouvrir(&self, tableau: &str) -> bool {
        let Some(rideau) = ouvert_dit(tableau) else {
            return false;
        };
        let pose = |e: &EditionPartagee| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => {
                slot.before.is_none() && slot.after.as_ref().is_some_and(|b| b.id == rideau)
            }
            _ => false,
        };
        (self.en_attente.iter()).any(|(.., part)| part.editions.iter().any(pose))
    }

    /// Qui vient de reprendre un rideau que je voyais.
    fn retenir_qui_reprend(&mut self, neufs: &[String], projet: &Project) {
        let repris = fiches(projet).filter(|c| {
            let tableau = c.board_id.as_ref();
            tableau.is_some_and(|t| neufs.contains(t) && projet.boards.iter().any(|b| b.id == *t))
        });
        (self.rideaux_repris).extend(repris.map(|c| c.owner_id.clone()));
    }
}

/// **Un mot tardif, dans le rideau tel qu'il vit aujourd'hui.** Il ajoute et il change ; il ne retire rien : ce que son
/// propriétaire a écrit depuis n'est pas à lui.
fn dans_le_vivant(tardif: &GestePartage, projet: &Project) -> GestePartage {
    let retire = |e: &EditionPartagee| match e {
        EditionPartagee::Telle(Edit::Image { slot, .. }) => slot.after.is_none(),
        EditionPartagee::Telle(Edit::Annotation { slot, .. }) => slot.after.is_none(),
        EditionPartagee::Telle(Edit::Folder { slot, .. }) => slot.after.is_none(),
        EditionPartagee::Telle(Edit::Panel { slot, .. }) => slot.after.is_none(),
        EditionPartagee::Telle(Edit::Storyboard { slot, .. }) => slot.after.is_none(),
        // Le rideau lui-même ne se repose pas : seul un dossier né dedans.
        EditionPartagee::Telle(Edit::Board { slot }) => (slot.after.as_ref())
            .is_none_or(|b| slot.before.is_some() || ouvert_dit(&b.id) == Some(&b.id)),
        _ => false,
    };
    let mut editions: Vec<EditionPartagee> = (tardif.editions.iter())
        .filter(|e| !retire(e))
        .cloned()
        .collect();
    for e in &mut editions {
        renommer_l_edition(e, &|nom| au_present(projet, nom));
    }
    GestePartage { editions }
}
