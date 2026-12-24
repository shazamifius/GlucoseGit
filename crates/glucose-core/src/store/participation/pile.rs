//! **Ma pile sur un canevas partagé** : ce qui défait mes gestes, et ce qui refait ce que j'ai défait.

use super::{portes, Participation};
use crate::store::journal::partage::GestePartage;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Etiquette, Main, Signer};
use crate::store::noms_de_tableaux::{au_present as nom_present, renommer_l_edition};
use crate::store::rideau_ouvert::PasDOuverture;
use crate::store::Store;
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
    /// **Défaire une ouverture est une reprise, la refaire une réouverture** ([`Store::refaire_une_ouverture`]). Son pas reste
    /// dans la pile, à sa place : c'est lui qui empêche `Ctrl+Z` de rendre dans un rideau ouvert un mot effacé pendant
    /// qu'il était fermé. Trop tôt pour rouvrir, il y attend. `None` si ce pas n'ouvre ni ne reprend rien.
    pub(super) fn refaire_l_ouverture(
        &mut self,
        geste: &GestePartage,
        en_arriere: bool,
    ) -> Option<bool> {
        let refaisable = self.partage.as_mut()?.prendre_le_refaisable();
        let avant = self.partage.as_ref()?.defaire.len();
        let fait = self.refaire_une_ouverture(geste);
        self.partager_les_gestes();
        let p = self.partage.as_mut()?;
        p.refaire = refaisable;
        if p.defaire.len() > avant {
            p.sommet = None;
            if en_arriere {
                let retour = p.defaire.pop()?;
                p.refaire.push(retour);
            }
        }
        if fait == Some(PasDOuverture::TropTot) {
            let pile = if en_arriere {
                &mut p.defaire
            } else {
                &mut p.refaire
            };
            pile.push(geste.clone());
        }
        fait.map(|f| f == PasDOuverture::Fait)
    }

    /// **`Ctrl+Z` et `Ctrl+Maj+Z` partagés** : défaire mon dernier geste, ou refaire ce que j'ai
    /// défait. Rend `false` s'il n'y a rien — ou si ce qu'il touchait n'est plus là.
    pub(in crate::store) fn pas_partage(&mut self, en_arriere: bool) -> bool {
        // Le geste qui vient d'être fait doit être sur la pile avant qu'on la lise.
        self.partager_les_gestes();
        let Store {
            partage: Some(p),
            journal,
            ..
        } = self
        else {
            return false;
        };
        if journal.is_open() {
            return false;
        }
        let pris = if en_arriere {
            p.defaire.pop()
        } else {
            p.refaire.pop()
        };
        let Some(geste) = pris else {
            return false;
        };
        p.sommet = None;
        if let Some(fait) = self.refaire_l_ouverture(&geste, en_arriere) {
            return fait;
        }
        self.rejouer_un_pas(geste, en_arriere)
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
        // Les noms que mes lettres en route tuent ne reviennent pas davantage.
        let mut morts = p.morts.clone();
        for (.., part) in &p.en_attente {
            morts.apprendre(part);
        }
        let geste = morts.trier(&au_present(geste, project, appareil));
        let mut portes = portes::portes_de(project);
        let realisee = geste.appliquer(project).realisee;
        // Ce qu'il retire peut porter aujourd'hui le rideau d'un autre : c'est le pas réalisé qui le dit, pas celui d'alors.
        if realisee.is_empty() || self.refuser_au_lecteur(&realisee.edits) {
            return false;
        }
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            ..
        } = self
        else {
            return false;
        };
        let fait = realisee.a_partager(project);
        let retour = portes::avec_ses_portes(&fait, &geste).inverse();
        if en_arriere {
            p.refaire.push(retour);
        } else {
            p.defaire.push(retour);
        }
        let ici = tableaux_d_ici(project, None);
        let nom = p.envoyer(Main::Humain, fait, (&ici, proprietaire.as_deref()));
        journal.publier_tel(realisee.clone(), Main::Humain, nom);
        crate::store::undo::oublier_les_retires(self, &realisee);
        portes.extend(portes::portes_voulues(&geste));
        self.reposer_mes_portes(portes);
        self.settle_navigation();
        self.bump_version();
        true
    }

    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(in crate::store) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}
