//! **Reprendre un rideau ouvert se demande, et se fait quand la salle l'a reçu.** D'ici là il est toujours ouvert, et ne se lit
//! plus que : rien de secret ne s'écrit sous un nom que les autres voient.
//!
//! ```text
//! ouvert ── « Reprendre », relié ──▶ la lettre est en route ── la salle la numérote ──▶ fermé
//!    ▲                                 │
//!    └──────── perdue, refusée ────────┘
//! ```
//!
//! **La demande n'est nulle part ailleurs que dans cette lettre** : elle retire le rideau de chez les autres, et ne fait rien ici.
//! Son retour ferme le rideau, comme le ferait celle d'un autre de mes appareils. Rien n'est donc à retenir ni à retirer, et
//! l'attente finit toujours avec elle. Reçue, et son retour perdu : la salle n'a plus le rideau, et le retour le ferme
//! (`revenir/rideaux`).

use super::journal::{difference, Main};
use super::noms_de_tableaux::{
    au_present, ferme_de, noms_sous, ouvert_dit, renommer_partout, rideau_dit, rideaux_dits, Neufs,
};
use super::rideau_ouvert::{Ouverture, Retenue};
use super::Store;
use crate::types::{Annotation, Project};

impl Store {
    /// **Le bureau dit si l'on est relié à la salle.** Tant qu'il ne l'a pas dit, on ne l'est pas : aucun rideau ne change d'état.
    pub fn relier_a_la_salle(&mut self, relie: bool) {
        if let Some(p) = self.partage.as_mut() {
            p.relie = relie;
        }
    }

    /// Le nom que mon rideau porte aujourd'hui, si ce n'est plus celui-ci.
    pub fn nom_d_aujourd_hui(&self, tableau: &str) -> Option<String> {
        au_present(&self.project, tableau, &self.appareil)
    }

    /// Les rideaux où est ce tableau, le plus proche d'abord : le sien, celui où est sa membrane, et ainsi de suite.
    pub(super) fn rideaux_autour<'a>(&'a self, tableau: &'a str) -> Vec<&'a str> {
        let mut vus = Vec::new();
        let mut ici = Some(tableau);
        while let Some(rideau) = ici.and_then(rideau_dit).filter(|r| !vus.contains(r)) {
            vus.push(rideau);
            ici = self.membrane_du_rideau(rideau).map(|(porteur, _)| porteur);
        }
        vus
    }

    /// Mes rideaux dont la reprise est en route.
    pub fn reprises_en_route(&self) -> Vec<String> {
        (self.partage.as_ref()).map_or_else(Vec::new, super::Participation::reprises_en_route)
    }

    /// **Ce tableau attend-il ?** La reprise d'un rideau où il est, à quelque profondeur, est en route : ce qui est ouvert dedans
    /// se fermera avec lui, et ne se lit plus que. Un rideau d'ici, lui, n'attend rien : ce qu'on y écrit ne part pas.
    pub fn reprise_demandee(&self, tableau: &str) -> bool {
        let en_route = self.reprises_en_route();
        !en_route.is_empty()
            && ouvert_dit(tableau).is_some()
            && (self.rideaux_autour(tableau).iter()).any(|r| en_route.iter().any(|e| e == r))
    }

    /// **Pourquoi ce rideau ouvert ne peut pas se reprendre maintenant** ; rien ne le retient sinon.
    pub fn ce_qui_retient_sa_reprise(&self, tableau: &str) -> Option<Retenue> {
        let relie = |p: &super::Participation| p.relie && p.ecrivain;
        if !self.partage.as_ref().is_some_and(relie) {
            return Some(Retenue::ReprendreLoinDeLaSalle);
        }
        self.reprise_demandee(tableau)
            .then_some(Retenue::RepriseDemandee)
    }

    /// **Demande la reprise de mon rideau ouvert.** Rend `true` si la lettre part ; sinon, `rideau_retenu` dit pourquoi.
    pub fn reprendre_mon_rideau(&mut self, tableau: &str) -> bool {
        if self.journal.is_open() || self.mon_rideau(tableau) != Some(Ouverture::Montre) {
            return false;
        }
        self.partager_les_gestes();
        self.rideau_retenu = self.ce_qui_retient_sa_reprise(tableau);
        if self.rideau_retenu.is_some() {
            return false;
        }
        // Ce que la reprise change, joué sur une copie : ici, rien ne bouge avant son retour.
        let neufs = self.noms_a_changer(Some(tableau));
        let mut apres = self.project.clone();
        renommer_partout(&mut apres, &neufs);
        let (Some(p), Some(tx)) = (&mut self.partage, difference(&self.project, &apres)) else {
            return false;
        };
        let moi = self.proprietaire.as_deref();
        p.envoyer_sans_rien_faire(Main::Humain, &tx.a_partager(&apres), (&apres, moi));
        true
    }

    /// **L'attente finit** : ces rideaux que j'avais ouverts se ferment ici, avec ceux que j'avais ouverts dedans, hors de ma
    /// pile et sans rien dire — la salle ne les a plus, ou n'en a jamais rien su, ou refuse que j'écrive. Fermés, ils portent
    /// mon nom d'aujourd'hui : il a pu changer pendant qu'ils attendaient.
    pub(super) fn refermer(&mut self, ouverts: &[String]) {
        for nom in ouverts {
            if self.mon_rideau(nom) != Some(Ouverture::Montre) {
                continue;
            }
            let neufs = self.noms_a_changer(Some(nom));
            let ancien = self.fiche_du_rideau(nom).map(|c| c.owner_id.clone());
            let moi = self.proprietaire.clone();
            self.sans_le_dire(|s| {
                s.changer_d_un_bloc(|p| {
                    renommer_partout(p, &neufs);
                    signer(p, &neufs, (ancien.as_deref(), moi.as_deref()));
                });
            });
            self.rideaux_refermes += 1;
        }
    }

    /// **Une salle neuve ne reçoit aucun rideau ouvert** : ce que j'avais montré à d'autres ne l'est pas à ceux-ci. Celui qu'un
    /// autre me montrait non plus : il se ferme ici, où je le lisais.
    pub(super) fn refermer_pour_une_salle_neuve(&mut self) {
        let ouverts: Vec<String> = (rideaux_dits(&self.project).filter_map(ouvert_dit))
            .map(str::to_string)
            .collect();
        self.refermer(&ouverts);
        let laisses = (ouverts.iter())
            .filter_map(|nom| self.fiche_du_rideau(nom).map(|c| c.owner_name.clone()))
            .collect();
        self.rideaux_laisses = laisses;
        for nom in &ouverts {
            // Les miens ont déjà leur nom d'ici : ils ne se trouvent plus sous celui-ci.
            if let Some(ferme) = ferme_de(nom) {
                let neufs = noms_sous(&self.project, nom, &ferme);
                self.changer_les_noms(&neufs);
            }
        }
    }

    /// Un geste d'ici que la salle n'apprend pas, et que ma pile ne garde pas.
    pub(super) fn sans_le_dire(&mut self, ecrire: impl FnOnce(&mut Self)) {
        self.partager_les_gestes();
        let partage = self.partage.take();
        self.journal.partager(false);
        self.hors_de_la_pile(ecrire);
        self.journal.partager(partage.is_some());
        self.partage = partage;
    }
}

/// Les rideaux qui viennent de prendre ces noms, et ceux qui sont dedans, sont à moi sous mon nom d'aujourd'hui.
fn signer(p: &mut Project, neufs: &Neufs, (ancien, moi): (Option<&str>, Option<&str>)) {
    let Some(moi) = moi.filter(|m| Some(*m) != ancien) else {
        return;
    };
    let neuf = |t: &String| neufs.values().any(|n| n == t);
    for b in &mut p.boards {
        let dedans = neuf(&b.id);
        let fiches = b.annotations.iter_mut().filter_map(|a| match a {
            Annotation::Membrane { curtains, .. } => Some(curtains),
            _ => None,
        });
        for c in fiches.flatten() {
            let la = dedans || c.board_id.as_ref().is_some_and(neuf);
            if la && Some(c.owner_id.as_str()) == ancien {
                c.owner_id = moi.to_string();
                c.owner_name = moi.to_string();
            }
        }
    }
}
