//! **Ma pile sur un canevas partagé** : ce qui défait mes gestes, et ce qui refait ce que j'ai défait.

use super::mes_mots::avec_les_mots_d_ici;
use super::{doubles, portes, suites, Participation};
use crate::store::journal::partage::GestePartage;
use crate::store::journal::portes_ouvertes::Porte;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Etiquette, Main, Signer};
use crate::store::noms_de_tableaux::{au_present as nom_present, ouvert_par, renommer_l_edition};
use crate::store::rideau_ouvert::{ouverts_dits, referme};
use crate::store::storyboard::rejouer::suites_touchees;
use crate::store::{Retenue, Store};
use crate::types::Project;

impl Participation {
    /// Ce qui défait mon geste entre dans la pile — fondu dans le sommet s'il est un pas de la même
    /// saisie (FONDRE-145, fiche 145) : on défait alors le dernier pas d'abord, son inverse devant.
    pub(super) fn empiler(&mut self, inverse: GestePartage, etiquette: Option<Etiquette>) {
        let meme = etiquette.is_some_and(|e| e.suit(self.sommet));
        match self.defaire.last_mut().filter(|_| meme) {
            Some(sommet) => {
                let anciens = std::mem::replace(&mut sommet.editions, inverse.editions);
                sommet.editions.extend(anciens);
            }
            None => {
                self.defaire.push(inverse);
                self.sommet = etiquette;
            }
        }
        self.refaire.clear();
    }

    /// Le dernier pas de cette pile qui répond à `est` en sort : ce qu'il ferait n'a plus de sens.
    pub(super) fn oublier_ce_pas(&mut self, est: impl Fn(&GestePartage) -> bool, en_arriere: bool) {
        let pile = match en_arriere {
            true => &mut self.defaire,
            false => &mut self.refaire,
        };
        if let Some(k) = pile.iter().rposition(est) {
            pile.remove(k);
            self.sommet = None;
        }
    }

    /// Ce pas de ma pile devient `neuf`, ou en sort s'il n'en reste rien.
    pub(super) fn corriger_ce_pas(&mut self, ancien: &GestePartage, neuf: GestePartage) {
        if neuf.editions.is_empty() {
            return self.oublier_ce_pas(|g| g == ancien, true);
        }
        if let Some(pas) = self.defaire.iter_mut().rfind(|g| *g == ancien) {
            *pas = neuf;
        }
    }

    /// Chaque rideau que ma pile garde prend le nom neuf (`journal/signataires.rs`).
    pub(in crate::store) fn signer_les_rideaux(&mut self, signer: Signer<'_>) {
        for geste in self.defaire.iter_mut().chain(&mut self.refaire) {
            geste.signer_les_rideaux(signer);
        }
    }

    /// Ce que je pouvais refaire, pris avant un geste qui ne doit rien effacer.
    pub(in crate::store) fn prendre_le_refaisable(&mut self) -> Vec<GestePartage> {
        std::mem::take(&mut self.refaire)
    }

    /// Le geste du sommet, parti, sort de ma pile ; ce que je pouvais refaire revient.
    pub(in crate::store) fn sortir_de_la_pile(
        &mut self,
        ecrit: bool,
        refaisable: Vec<GestePartage>,
    ) {
        if ecrit {
            self.defaire.pop();
            self.sommet = None;
        }
        self.refaire = refaisable;
    }
}

/// **Ce pas, au nom que mes rideaux portent aujourd'hui** : ouvert ou repris depuis, un rideau en a changé. Rien n'est à tenir à
/// jour dans la pile : la racine retrouve le vivant.
pub(super) fn au_present(
    mut geste: GestePartage,
    projet: &Project,
    appareil: &str,
) -> GestePartage {
    for e in &mut geste.editions {
        renommer_l_edition(e, &|nom| nom_present(projet, nom, appareil));
    }
    geste
}

impl Store {
    /// **`Ctrl+Z` et `Ctrl+Maj+Z` partagés** : défaire mon dernier geste, ou refaire ce que j'ai
    /// défait. Rend `false` s'il n'y a rien — ou si ce qu'il touchait n'est plus là.
    pub(in crate::store) fn pas_partage(&mut self, en_arriere: bool) -> bool {
        // Le geste qui vient d'être fait doit être sur la pile avant qu'on la lise.
        self.partager_les_gestes();
        if self.journal.is_open() {
            return false;
        }
        while let Some(geste) = self.prendre_un_pas(en_arriere) {
            let ouverture = referme(&geste).filter(|_| en_arriere).map(str::to_string);
            let Some(ouvert) = ouverture else {
                return self.rejouer_un_pas(geste, en_arriere);
            };
            // **Défaire une ouverture demande sa reprise.** Son pas reste au sommet tant qu'il est ouvert : c'est lui qui
            // empêche `Ctrl+Z` de rendre dans un rideau ouvert un mot effacé pendant qu'il était fermé. Fermé, il ne défait
            // plus rien, et ne se refait pas : rouvrir est une décision, pas un pas de pile.
            if self.mon_rideau(&ouvert).is_some() {
                self.rendre_un_pas(geste, true);
                return self.reprendre_mon_rideau(&ouvert);
            }
        }
        false
    }

    fn prendre_un_pas(&mut self, en_arriere: bool) -> Option<GestePartage> {
        let p = self.partage.as_mut()?;
        let pile = if en_arriere {
            &mut p.defaire
        } else {
            &mut p.refaire
        };
        let pas = pile.pop()?;
        p.sommet = None;
        Some(pas)
    }

    /// Ce pas revient au sommet de sa pile.
    fn rendre_un_pas(&mut self, pas: GestePartage, en_arriere: bool) {
        if let Some(p) = self.partage.as_mut() {
            match en_arriere {
                true => p.defaire.push(pas),
                false => p.refaire.push(pas),
            }
        }
    }

    /// Un pas ordinaire : par le nom que mes rideaux portent aujourd'hui, sans rien rendre sous un nom mort.
    fn rejouer_un_pas(&mut self, geste: GestePartage, en_arriere: bool) -> bool {
        let Store {
            partage: Some(p),
            project,
            appareil,
            ..
        } = self
        else {
            return false;
        };
        // Les noms que mes lettres en route tuent ne reviennent pas davantage. Une reprise ne tue le sien qu'à son retour : d'ici là,
        // ce pas l'attend.
        let mut morts = p.morts.clone();
        for (.., part) in (p.en_attente.iter()).filter(|(_, _, geste, _)| geste.is_some()) {
            morts.apprendre(part);
        }
        // Le rideau d'un autre appareil, qui n'est plus là, ne se rend pas ; le reste du pas, si.
        for nom in ouverts_dits(&geste, true) {
            if !ouvert_par(nom, appareil) && project.boards.iter().all(|b| b.id != nom) {
                morts.tenir_pour_mort(nom);
            }
        }
        let le_pas = geste.clone();
        let geste = morts.trier(&au_present(geste, project, appareil));
        let geste = doubles::sans_les_revenants(geste, project);
        let geste = avec_les_mots_d_ici(geste, project);
        let mut portes = portes::portes_de(project);
        let droites = suites::droites(project, &geste);
        let mut realisee = geste.appliquer(project).realisee;
        suites::tenir_les_suites(project, &droites, (&geste, &mut realisee));
        // Ce qu'il retire peut porter aujourd'hui le rideau d'un autre : c'est le pas réalisé qui le dit, pas celui d'alors.
        if realisee.is_empty() {
            return false;
        }
        if self.refuser_au_lecteur(&realisee.edits) {
            // Le rideau qu'on reprend ne se lit plus que, le temps d'une réponse ; ouvert, il ne reçoit que des nœuds : le pas
            // attend qu'il soit fermé.
            let attend = [Retenue::RepriseDemandee, Retenue::RienQueDesNoeuds];
            if self.rideau_retenu.is_some_and(|r| attend.contains(&r)) {
                self.rendre_un_pas(le_pas, en_arriere);
            }
            return false;
        }
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            appareil,
            ..
        } = self
        else {
            return false;
        };
        p.rangements.suivre_la_pile(&le_pas, en_arriere);
        p.etalements.suivre_la_pile(&le_pas);
        let fait = realisee.a_partager(project);
        let retour = portes::avec_ses_portes(&fait, &geste).inverse();
        if en_arriere {
            p.refaire.push(retour);
        } else {
            p.defaire.push(retour);
        }
        let ici = tableaux_d_ici(project, None);
        let touchees = suites_touchees(&fait);
        let nom = p.envoyer(
            Main::Humain,
            fait,
            (&ici, (appareil, proprietaire.as_deref())),
        );
        if let Some(nom) = &nom {
            p.suites.partir(nom, Main::Humain, touchees);
        }
        journal.publier_tel(realisee.clone(), Main::Humain, nom);
        crate::store::undo::oublier_les_retires(self, &realisee);
        portes.extend(portes::portes_voulues(&geste));
        self.apres_le_pas(portes);
        true
    }

    /// Un pas est joué : mes rideaux gardent leur porte, et ce qu'il rend se complète de ce que les autres y écrivaient.
    fn apres_le_pas(&mut self, portes: Vec<Porte>) {
        self.reposer_mes_portes(portes);
        self.completer_ce_qui_revient();
        self.settle_navigation();
        self.bump_version();
    }

    /// Ce qui défait mes `n` derniers gestes sur ce canevas partagé ; aucune réponse s'il ne l'est pas.
    pub(in crate::store) fn mes_gestes_partages(&self, n: usize) -> Option<&[GestePartage]> {
        let pile = &self.partage.as_ref()?.defaire;
        Some(&pile[pile.len().saturating_sub(n)..])
    }

    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(in crate::store) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}
