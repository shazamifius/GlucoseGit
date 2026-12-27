//! **Ce qui s'est fait dans la salle pendant une absence s'écrit geste par geste** (fiche 582), chacun de la main de son auteur, comme
//! pour qui est resté là. En un seul geste, la Time Machine de celui qui revient n'avait plus rien à montrer de son absence.
//!
//! **La fusion n'en dépend pas** : ces gestes se posent d'abord, puis le document devient la salle par le même chemin qu'avant,
//! qui remet tout ce qui s'en écarterait.

use super::{CeQueLaSalleGarde, Relecture, Store};
use crate::store::journal::reste_ici::ce_qui_arrive;
use crate::store::journal::{Edit, Main, Whole};
use crate::store::participation::Emportes;
use crate::types::Project;
use std::ops::Range;

/// **Une lettre qui manque à l'histoire de ce document** : son numéro, son nom, et la main qui l'a écrite.
#[derive(Debug, Clone, PartialEq)]
pub struct Manquee {
    pub n: u64,
    pub id: String,
    pub main: Main,
}

impl Store {
    /// Pose les gestes manqués par-dessus ce qu'on voyait, mes gestes d'ici compris, dans l'ordre de la salle. Rend leur place
    /// dans ce qui attend de s'écrire : celui qui ne change plus rien ici n'en est pas un. Ce qu'ils disent dans ce que j'avais
    /// retiré se voit un instant, puis repart de ma main, comme en direct (🐞 399).
    pub(super) fn ecrire_l_absence(
        &mut self,
        salle: &CeQueLaSalleGarde,
        relue: &Relecture,
    ) -> Range<usize> {
        let debut = self.journal.en_attente_d_ecriture();
        let mut manquees = salle.manquees.iter().peekable();
        let Some(premiere) = manquees.peek().map(|m| m.n) else {
            return debut..debut;
        };
        let mut emportes = self.ce_que_j_ai_retire(salle);
        // Une lettre manquée peut citer un nom mort avant elle : la relecture les a appris jusque-là, sinon depuis le début.
        let (depuis, mut morts) = relue.morts_avant(premiere).cloned().unwrap_or_default();
        let d_avant = salle.gestes.partition_point(|g| g.0 < depuis);
        for (n, geste) in (salle.gestes[d_avant..].iter()).take_while(|g| g.0 <= salle.n) {
            let (vivant, _) = morts.lire(geste);
            while manquees.next_if(|m| m.n < *n).is_some() {}
            let Some(m) = manquees.next_if(|m| m.n == *n) else {
                continue;
            };
            let arrive = ce_qui_arrive(&vivant, &self.project, self.proprietaire.as_deref());
            let mut faite = arrive.appliquer(&mut self.project).realisee;
            emportes.recevoir(&arrive);
            // Ses lettres de suite se montrent ensemble : chaque instant repose tout ce que j'avais retiré.
            let la_derniere = manquees
                .peek()
                .is_none_or(|suivante| suivante.main != m.main);
            let instant = (la_derniere.then(|| emportes.au_passe(&mut self.project))).flatten();
            let retire = instant.map(|i| {
                faite.edits.extend(i.repose.edits);
                (i.retire, i.main)
            });
            (self.journal).publier_tel(faite, m.main.clone(), Some(m.id.clone()));
            if let Some((retire, main)) = retire {
                self.journal.publier_tel(retire, main, None);
            }
        }
        let ecrits = debut..self.journal.en_attente_d_ecriture();
        if !ecrits.is_empty() {
            // Quand ils suffisent à devenir la salle, rien d'autre au retour n'avancera la version : l'écran gardait l'index
            // d'avant, et ce que les autres ont posé n'avait que sa lueur (🐞 419).
            self.bump_version();
        }
        ecrits
    }

    /// Ce que mes lettres ont retiré, si quelqu'un a écrit pendant mon absence.
    fn ce_que_j_ai_retire(&self, salle: &CeQueLaSalleGarde) -> Emportes {
        if salle.manquees.is_empty() {
            return Emportes::default();
        }
        let mienne = |(n, main): &'_ (u64, Main)| {
            let rang = salle.gestes.binary_search_by_key(n, |g| g.0).ok()?;
            Some((main.clone(), &salle.gestes[rang].1))
        };
        let miennes: Vec<_> = salle.miennes.iter().filter_map(mienne).collect();
        Emportes::de_mes_lettres(miennes.iter().map(|(main, geste)| (main, *geste)))
    }

    /// **Les onglets reprennent l'ordre de la salle** après ces gestes : une lettre dit un rang, et le même rang compte ici les
    /// tableaux cachés de mes rideaux. Ce que la salle n'a pas garde sa place.
    pub(super) fn ranger_les_onglets_comme(&mut self, la_bas: &Project) {
        let rang = |id: &str| la_bas.boards.iter().position(|b| b.id == id);
        let avant: Vec<String> = self.project.boards.iter().map(|b| b.id.clone()).collect();
        let mut siens: Vec<(usize, &String)> = (avant.iter())
            .filter_map(|id| Some((rang(id)?, id)))
            .collect();
        siens.sort_unstable();
        let mut siens = siens.into_iter().map(|(_, id)| id);
        let apres: Vec<String> = (avant.iter())
            .map(|id| rang(id).and_then(|_| siens.next()).unwrap_or(id).clone())
            .collect();
        if apres != avant {
            let whole = Whole::new(avant, apres);
            self.appliquer_par_le_nom(vec![Edit::BoardOrder { whole }]);
        }
    }
}
