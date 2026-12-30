//! **La salle, relue pour un retour** (🐞 407, fiche 610) : telle qu'elle est, et telle que ce document l'a connue. C'est ce qui suit
//! la longueur de toute la salle, et rien n'y lit le document : cela se fait sur un autre fil, pendant qu'on écrit.
//!
//! **Une seule lecture pour les deux** : jusqu'à la première lettre que ce document n'a pas, elles sont la même.

use super::{CeQueLaSalleGarde, Store, Touches};
use crate::store::journal::fusion_projet::Relue;
use crate::store::journal::noms_morts::NomsMorts;
use crate::store::journal::par_propriete::Lecture;
use crate::store::journal::partage::GestePartage;
use crate::store::noms_de_tableaux::ouvert_par;
use crate::store::rideau_ouvert::ouverts_dits;
use crate::types::Project;
use std::collections::HashSet;

/// **Ce que ce document contient de la salle à coup sûr**, pris avant de la relire.
#[derive(Debug, Clone)]
pub struct Connu {
    /// Jusqu'à quel numéro, et comment son fichier l'a lue.
    retenu: (u64, Lecture),
    /// Les lettres d'après que son fichier porte, dans l'ordre.
    deja: Vec<u64>,
    /// Cet appareil : une lettre refusée retient le numéro bien avant les ouvertures de mes rideaux, mais elles portent leur nom.
    appareil: String,
    /// Les rideaux que ce document a, ou qu'il a retirés.
    rideaux: HashSet<String>,
}

/// **La salle relue**, jusqu'à la lettre `n`.
#[derive(Debug, Clone)]
pub struct Relecture {
    pub(super) n: u64,
    pub(super) la_bas: Relue,
    connu: Option<Connu>,
    /// Le passé commun, dès qu'il n'est plus la salle.
    commun: Option<Relue>,
    /// Le passé commun, lu comme une version d'avant l'a lu (🐞 385).
    autrement: Option<Relue>,
    /// Les noms morts, juste avant la première lettre que ce document n'a pas, et son numéro.
    a_la_fourche: Option<(u64, NomsMorts)>,
    /// Les rideaux ouverts d'ici dont une lettre a parlé, et si ce document les avait.
    miens: Vec<(String, bool)>,
    /// Ce que les gestes d'ici ont touché depuis que la salle avait tout de ce document ; `None` : on ne le sait pas, et tout ce
    /// qui diffère passe pour un travail (🐞 417).
    pub touches: Option<Touches>,
}

impl Connu {
    /// Ce que son fichier a d'après la borne ([`CeQueLaSalleGarde::deja`]), quand un autre fil l'a compté.
    pub fn avec_deja(mut self, deja: Vec<u64>) -> Self {
        self.deja = deja;
        self
    }

    fn contient(&self, n: u64) -> bool {
        n <= self.retenu.0 || self.deja.binary_search(&n).is_ok()
    }
}

impl Relecture {
    /// **Ce que j'ai touché d'ici** : le reste est à la salle (🐞 417). Rien, pour un lecteur : ce qu'il a changé n'est pas un
    /// travail, et elle l'emporte partout (🐞 398). `None` : on ne sait pas, ou rien ne nous est commun.
    pub(super) fn ce_que_j_ai_touche(&mut self, ecrivain: bool) -> Option<Touches> {
        let touches = self.touches.take();
        match ecrivain {
            true => touches.filter(|_| self.a_un_passe()),
            false => Some(Touches::default()),
        }
    }

    /// À la base de la salle. `connu` : rien si ce document n'a aucun passé avec elle.
    pub fn depuis(base: &Project, connu: Option<Connu>) -> Self {
        let autrement = (connu.as_ref())
            .filter(|c| c.retenu.1 != Lecture::ParChamp)
            .map(|c| Relue::depuis(base, c.retenu.1));
        Self {
            n: 0,
            la_bas: Relue::depuis(base, Lecture::ParChamp),
            connu,
            commun: None,
            autrement,
            a_la_fourche: None,
            miens: Vec::new(),
            touches: None,
        }
    }

    /// **Lit les lettres qu'elle n'a pas encore lues**, jusqu'au n° `jusqu_a`.
    pub fn suivre(&mut self, gestes: &[(u64, GestePartage)], jusqu_a: u64) {
        let deja_lues = gestes.partition_point(|g| g.0 <= self.n);
        for (n, geste) in gestes[deja_lues..].iter().take_while(|g| g.0 <= jusqu_a) {
            let compris = self.est_compris(*n, geste);
            if !compris && self.a_la_fourche.is_none() {
                self.a_la_fourche = Some((*n, self.la_bas.morts.clone()));
                self.commun = self.connu.is_some().then(|| self.la_bas.clone());
            }
            self.la_bas.lire(geste);
            if compris {
                (self.commun.iter_mut().chain(&mut self.autrement)).for_each(|r| r.lire(geste));
            }
            self.n = *n;
        }
    }

    fn est_compris(&mut self, n: u64, geste: &GestePartage) -> bool {
        let Some(c) = &self.connu else {
            return false;
        };
        if c.contient(n) {
            return true;
        }
        let miens = ouverts_dits(geste, true).filter(|r| ouvert_par(r, &c.appareil));
        let dits: Vec<(String, bool)> =
            (miens.map(|r| (r.to_string(), c.rideaux.contains(r)))).collect();
        let su = dits.iter().any(|d| d.1);
        self.miens.extend(dits);
        su
    }

    /// Ce document a-t-il encore, de mes rideaux ouverts, ce qu'il en avait au départ ?
    fn vaut_encore(&self, rideaux: &HashSet<String>) -> bool {
        self.miens.iter().all(|(r, su)| rideaux.contains(r) == *su)
    }

    /// **Ce document a-t-il cette lettre à coup sûr ?** Sans passé avec la salle, il n'y a rien à lui reprocher de n'avoir pas lu.
    pub(in crate::store) fn contient(&self, n: u64) -> bool {
        self.connu.as_ref().is_none_or(|c| c.contient(n))
    }

    /// Ce document a-t-il un passé avec la salle ?
    pub(super) fn a_un_passe(&self) -> bool {
        self.connu.is_some()
    }

    /// Les noms morts avant la lettre `n`, s'ils sont sus : rien de repris entre la fourche et elle.
    pub(super) fn morts_avant(&self, n: u64) -> Option<&(u64, NomsMorts)> {
        self.a_la_fourche.as_ref().filter(|f| f.0 <= n)
    }

    /// Le passé commun ; lu autrement aussi, si une version d'avant a tenu ce document.
    pub(super) fn passe_commun(&mut self) -> Option<(Project, Option<Project>)> {
        self.connu.as_ref()?;
        let commun = self.commun.take().map(|r| r.projet);
        let commun = commun.unwrap_or_else(|| self.la_bas.projet.clone());
        Some((commun, self.autrement.take().map(|r| r.projet)))
    }
}

impl Store {
    /// **Ce que ce document connaît de sa salle**, à donner à [`Relecture::depuis`]. `deja` : [`CeQueLaSalleGarde::deja`].
    pub fn ce_que_je_connais(&self, retenu: (u64, Lecture), deja: &[u64]) -> Connu {
        Connu {
            retenu,
            deja: deja.to_vec(),
            appareil: self.appareil.clone(),
            rideaux: self.rideaux_sus(),
        }
    }

    fn rideaux_sus(&self) -> HashSet<String> {
        let boards = self.project.boards.iter().map(|b| b.id.clone());
        (self.rideaux_retires.iter().cloned())
            .chain(boards)
            .collect()
    }

    /// **La relecture, menée jusqu'à la dernière lettre.** Faite pendant qu'on écrivait, elle se refait si un de mes rideaux ouverts
    /// est venu ou parti entre-temps.
    pub(super) fn finir_la_relecture(
        &self,
        mut relue: Relecture,
        salle: &CeQueLaSalleGarde,
    ) -> Relecture {
        let (rideaux, deja) = (self.rideaux_sus(), salle.deja.to_vec());
        // Les lettres venues depuis ont pu en ajouter que le fichier porte ; jamais en reprendre une.
        let suite = (relue.connu.as_mut()).is_none_or(|c| {
            let suite = deja.starts_with(&c.deja);
            c.deja.clone_from(&deja);
            suite
        });
        relue.suivre(salle.gestes, salle.n);
        if suite && relue.vaut_encore(&rideaux) {
            return relue;
        }
        let connu = (relue.connu.take()).map(|c| Connu { rideaux, ..c });
        let mut refaite = Relecture::depuis(salle.base, connu);
        refaite.touches = relue.touches;
        refaite.suivre(salle.gestes, salle.n);
        refaite
    }
}

#[cfg(test)]
#[path = "relecture_tests.rs"]
mod tests;
