//! **Ma pile sur un canevas partagé** : ce qui défait mes gestes, et ce qui refait ce que j'ai défait.

use super::mes_mots::avec_les_mots_d_ici;
use super::{doubles, manquees, portes, suites, Participation};
use crate::store::journal::noms_morts::NomsMorts;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::portes_ouvertes::Porte;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Etiquette, Main, Signer};
use crate::store::noms_de_tableaux::{au_present as nom_present, ouvert_par, renommer_l_edition};
use crate::store::rideau_ouvert::{ouverts_dits, referme};
use crate::store::storyboard::rejouer::suites_touchees;
use crate::store::{Retenue, Store};
use crate::types::Project;

/// **Un pas de ma pile** : ce qu'il fera, et ce qu'il devra laisser à son retour.
#[derive(Debug, Clone, Default)]
pub(in crate::store) struct Pas {
    geste: GestePartage,
    /// **Ce que le pas d'avant n'a pas pu faire**, sa cible retirée par un autre (🐞 464). Ce pas-ci ne le touche pas — il
    /// ne refait que ce qui a été défait —, mais son retour le retente : un geste fini de défaire l'est en entier.
    reste: Vec<EditionPartagee>,
}

impl From<GestePartage> for Pas {
    fn from(geste: GestePartage) -> Self {
        let reste = Vec::new();
        Self { geste, reste }
    }
}

impl Participation {
    /// Les noms que ce pas ne rendra pas.
    fn morts_pour(&self, le_pas: &Pas, project: &Project, appareil: &str) -> NomsMorts {
        // Les noms que mes lettres en route tuent ne reviennent pas davantage. Une reprise ne tue le sien qu'à son retour : d'ici là,
        // ce pas l'attend.
        let mut morts = self.morts.clone();
        for (.., part) in (self.en_attente.iter()).filter(|(_, _, geste, _)| geste.is_some()) {
            morts.apprendre(part);
        }
        // Le rideau d'un autre appareil, qui n'est plus là, ne se rend pas ; le reste du pas, si.
        for nom in ouverts_dits(&le_pas.geste, true) {
            if !ouvert_par(nom, appareil) && project.boards.iter().all(|b| b.id != nom) {
                morts.tenir_pour_mort(nom);
            }
        }
        morts
    }

    /// Ce qui défait mon geste entre dans la pile — fondu dans le sommet s'il est un pas de la même
    /// saisie (FONDRE-145, fiche 145) : on défait alors le dernier pas d'abord, son inverse devant.
    pub(super) fn empiler(&mut self, inverse: GestePartage, etiquette: Option<Etiquette>) {
        let meme = etiquette.is_some_and(|e| e.suit(self.sommet));
        match self.defaire.last_mut().filter(|_| meme) {
            Some(sommet) => {
                let anciens = std::mem::replace(&mut sommet.geste.editions, inverse.editions);
                sommet.geste.editions.extend(anciens);
            }
            None => {
                self.defaire.push(inverse.into());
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
        if let Some(k) = pile.iter().rposition(|p| est(&p.geste)) {
            pile.remove(k);
            self.sommet = None;
        }
    }

    /// Le rang, dans ma pile, du dernier pas qui répond à `est`.
    pub(super) fn rang_du_pas(&self, est: impl Fn(&GestePartage) -> bool) -> Option<usize> {
        self.defaire.iter().rposition(|p| est(&p.geste))
    }

    /// Un pas de plus, à ce rang ; ce que j'avais défait peut encore se refaire.
    pub(super) fn inserer_un_pas(&mut self, rang: usize, geste: GestePartage) {
        if rang == self.defaire.len() {
            self.sommet = None;
        }
        self.defaire.insert(rang, geste.into());
    }

    /// Ce pas de ma pile devient `neuf`, ou en sort s'il n'en reste rien.
    pub(super) fn corriger_ce_pas(&mut self, ancien: &GestePartage, neuf: GestePartage) {
        if neuf.editions.is_empty() {
            return self.oublier_ce_pas(|g| g == ancien, true);
        }
        if let Some(pas) = self.defaire.iter_mut().rfind(|p| p.geste == *ancien) {
            pas.geste = neuf;
        }
    }

    /// Chaque rideau que ma pile garde prend le nom neuf (`journal/signataires.rs`).
    pub(in crate::store) fn signer_les_rideaux(&mut self, signer: Signer<'_>) {
        for pas in self.defaire.iter_mut().chain(&mut self.refaire) {
            pas.geste.signer_les_rideaux(signer);
        }
    }

    /// Ce que je pouvais refaire, pris avant un geste qui ne doit rien effacer.
    pub(in crate::store) fn prendre_le_refaisable(&mut self) -> Vec<Pas> {
        std::mem::take(&mut self.refaire)
    }

    /// Le geste du sommet, parti, sort de ma pile ; ce que je pouvais refaire revient.
    pub(in crate::store) fn sortir_de_la_pile(&mut self, ecrit: bool, refaisable: Vec<Pas>) {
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
    /// **On revient les mains vides** : ce que j'ai fait loin de la salle y rentre en un seul geste, et `Ctrl+Z` défaisait alors
    /// toute l'absence d'un coup, chez les autres aussi (fiche 686). La Time Machine, elle, le garde.
    pub(in crate::store) fn repartir_d_une_pile_vide(&mut self) {
        self.partager_les_gestes();
        if let Some(p) = self.partage.as_mut() {
            p.defaire.clear();
            p.refaire.clear();
            p.sommet = None;
        }
    }

    /// **`Ctrl+Z` et `Ctrl+Maj+Z` partagés** : défaire mon dernier geste, ou refaire ce que j'ai
    /// défait. Rend `false` s'il n'y a rien — ou si ce qu'il touchait n'est plus là.
    pub(in crate::store) fn pas_partage(&mut self, en_arriere: bool) -> bool {
        // Le geste qui vient d'être fait doit être sur la pile avant qu'on la lise.
        self.partager_les_gestes();
        if self.journal.is_open() {
            return false;
        }
        while let Some(pas) = self.prendre_un_pas(en_arriere) {
            let ouverture = referme(&pas.geste)
                .filter(|_| en_arriere)
                .map(str::to_string);
            let Some(ouvert) = ouverture else {
                return self.rejouer_un_pas(pas, en_arriere);
            };
            // **Défaire une ouverture demande sa reprise.** Son pas reste au sommet tant qu'il est ouvert : c'est lui qui
            // empêche `Ctrl+Z` de rendre dans un rideau ouvert un mot effacé pendant qu'il était fermé. Fermé, il ne défait
            // plus rien, et ne se refait pas : rouvrir est une décision, pas un pas de pile.
            if self.mon_rideau(&ouvert).is_some() {
                self.rendre_un_pas(pas, true);
                return self.reprendre_mon_rideau(&ouvert);
            }
        }
        false
    }

    fn prendre_un_pas(&mut self, en_arriere: bool) -> Option<Pas> {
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
    fn rendre_un_pas(&mut self, pas: Pas, en_arriere: bool) {
        if let Some(p) = self.partage.as_mut() {
            match en_arriere {
                true => p.defaire.push(pas),
                false => p.refaire.push(pas),
            }
        }
    }

    /// Un pas ordinaire : par le nom que mes rideaux portent aujourd'hui, sans rien rendre sous un nom mort.
    fn rejouer_un_pas(&mut self, le_pas: Pas, en_arriere: bool) -> bool {
        let Store {
            partage: Some(p),
            project,
            appareil,
            ..
        } = self
        else {
            return false;
        };
        let morts = p.morts_pour(&le_pas, project, appareil);
        let geste = morts.trier(&au_present(le_pas.geste.clone(), project, appareil));
        let geste = super::emportes::sans_ce_qui_s_ouvre(geste, project);
        let geste = doubles::sans_les_revenants(geste, project);
        let geste = avec_les_mots_d_ici(geste, project);
        let mut portes = portes::portes_de(project);
        let droites = suites::droites(project, &geste);
        let absentes = manquees::manquees(&geste, project);
        let mut realisee = geste.appliquer(project).realisee;
        suites::tenir_les_suites(project, &droites, (&geste, &mut realisee));
        // Ce qu'il retire peut porter aujourd'hui le rideau d'un autre : c'est le pas réalisé qui le dit, pas celui d'alors.
        if realisee.is_empty() {
            p.perdre_un_pas(&absentes);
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
        p.rangements.suivre_la_pile(&le_pas.geste, en_arriere);
        p.etalements.suivre_la_pile(&le_pas.geste);
        let fait = realisee.a_partager(project);
        let mut geste_du_retour = portes::avec_ses_portes(&fait, &geste).inverse();
        geste_du_retour.editions.extend(le_pas.reste);
        let retour = Pas {
            geste: geste_du_retour,
            // Une cible que ce pas a posée lui-même n'a pas manqué.
            reste: manquees::manquees(&absentes, project).editions,
        };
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
    pub(in crate::store) fn mes_gestes_partages(&self, n: usize) -> Option<Vec<&GestePartage>> {
        let pile = &self.partage.as_ref()?.defaire;
        let miens = &pile[pile.len().saturating_sub(n)..];
        Some(miens.iter().map(|p| &p.geste).collect())
    }

    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(in crate::store) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}
