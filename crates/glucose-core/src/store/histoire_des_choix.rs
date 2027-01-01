//! **L'histoire de la sélection** (CHOIX-2, fiche 294) : `Ctrl+Z` revient à ce qu'on avait choisi
//! avant, `Ctrl+Y` le rend.
//!
//! La sélection n'est pas dans le document, ni dans le journal (UNDO-1) : la mêler au journal ferait
//! défaire un clic en même temps qu'un déplacement, ou écrirait des pas que personne ne rejoue
//! (PARTAGE-1).
//!
//! # Un seul choix se rend, jamais une suite
//!
//! Ce qu'on veut retrouver, c'est une sélection *perdue* : quarante nœuds, et un clic à côté. Chaque
//! choix était un pas : après avoir entouré, cherché et cliqué, il fallait cinq `Ctrl+Z`, dont quatre
//! ne changeaient qu'un cadre, avant que le premier vrai geste se défasse (🐞 250). **Des choix à la
//! suite ne font donc qu'un pas** : `Ctrl+Z` rend le dernier qui portait quelque chose, le suivant
//! défait un geste du document.
//!
//! * ne plus rien avoir choisi n'est pas un choix à rendre ;
//! * à la première modification du document, il s'oublie : `Ctrl+Z` défait alors ce geste ;
//! * il ne se rend que **sur le tableau où il a été fait** : ailleurs, la barre parlerait de nœuds
//!   qu'on ne voit pas ;
//! * rien ne se note tant que la main est posée ou qu'un geste est ouvert : un rectangle de sélection
//!   qui grandit n'est qu'un choix.

use super::choix::Choix;
use super::Store;
use crate::types::Id;

/// Les trois listes de ce qui est choisi, d'un seul tenant, et le tableau où elles l'ont été.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choisis {
    tableau: Id,
    images: Choix,
    annotations: Choix,
    dossiers: Choix,
}

impl Choisis {
    /// Les trois marques : la copie les partage, comparer ne relit aucun nom.
    fn marques(&self) -> [u64; 3] {
        [
            self.images.marque(),
            self.annotations.marque(),
            self.dossiers.marque(),
        ]
    }

    fn est_vide(&self) -> bool {
        self.images.is_empty() && self.annotations.is_empty() && self.dossiers.is_empty()
    }

    /// Les mêmes nœuds, dans n'importe quel ordre : ce que l'œil voit. Les marques d'abord, qui
    /// ne relisent aucun nom ; elles changent aussi quand on vide ce qui était vide.
    fn montre_comme(&self, autre: &Self) -> bool {
        self.marques() == autre.marques()
            || (self.images.memes_que(&autre.images)
                && self.annotations.memes_que(&autre.annotations)
                && self.dossiers.memes_que(&autre.dossiers))
    }
}

/// Le choix qu'une réponse a mis de côté, et celui sous lequel elle s'est faite.
#[derive(Debug)]
pub struct ChoixEcarte {
    ecarte: Choisis,
    remis: Choisis,
}

#[derive(Debug, Clone, Default)]
pub struct HistoireDesChoix {
    /// Le dernier choix perdu, que `Ctrl+Z` rend.
    perdu: Option<Choisis>,
    /// Ce que `Ctrl+Z` a quitté en le rendant.
    a_refaire: Option<Choisis>,
    /// La sélection et la version du document à la dernière main levée.
    vu: Option<(Choisis, u64)>,
}

impl Store {
    /// Ce qui est choisi à cet instant, et où.
    pub fn choisis(&self) -> Choisis {
        Choisis {
            tableau: self.project.active_board_id.clone(),
            images: self.selected_image_ids.clone(),
            annotations: self.selected_annotation_ids.clone(),
            dossiers: self.selected_folder_ids.clone(),
        }
    }

    /// **À appeler après chaque geste de l'utilisateur**, `main_posee` dit qu'un bouton ou un doigt
    /// tient encore : le choix se note à la main levée.
    pub fn noter_les_choix(&mut self, main_posee: bool) {
        if main_posee || self.in_live_edit() {
            return;
        }
        let actuels = self.choisis();
        let Some((vus, version)) = self.histoire_des_choix.vu.take() else {
            self.histoire_des_choix.vu = Some((actuels, self.version));
            return;
        };
        let h = &mut self.histoire_des_choix;
        if version != self.version {
            // Le document a bougé : ce choix n'est plus le geste le plus récent.
            (h.perdu, h.a_refaire) = (None, None);
        } else if !vus.montre_comme(&actuels) {
            h.a_refaire = None;
            if !vus.est_vide() {
                h.perdu = Some(vus);
            } else if h.perdu.as_ref().is_some_and(|p| p.montre_comme(&actuels)) {
                // Rechoisi à la main : le rendre ne changerait rien.
                h.perdu = None;
            }
        }
        h.vu = Some((actuels, self.version));
    }

    /// Revient à la sélection d'avant, si le geste le plus récent est un choix. `false` : c'est
    /// au journal de défaire.
    pub fn annuler_un_choix(&mut self) -> bool {
        self.passer_par_les_choix(true)
    }

    /// Rend la sélection que `annuler_un_choix` a quittée.
    pub fn refaire_un_choix(&mut self) -> bool {
        self.passer_par_les_choix(false)
    }

    /// **Un choix à rendre (`en_arriere`) ou à refaire ?** Ce que la commande regarde avant
    /// d'agir (APPLIQUE-1) : la pile du document peut être vide — après une ouverture, elle
    /// l'est — et `Ctrl+Z` doit encore rendre la sélection d'avant (🐞 105).
    pub fn peut_passer_par_les_choix(&self, en_arriere: bool) -> bool {
        let h = &self.histoire_des_choix;
        // La version doit être celle de la dernière main levée : sinon un geste du document est
        // passé depuis, et c'est lui le plus récent.
        let a_jour = matches!(&h.vu, Some((_, v)) if *v == self.version);
        let cible = if en_arriere { &h.perdu } else { &h.a_refaire };
        let ici = |c: &Choisis| c.tableau == self.project.active_board_id;
        a_jour && cible.as_ref().is_some_and(ici)
    }

    fn passer_par_les_choix(&mut self, en_arriere: bool) -> bool {
        if !self.peut_passer_par_les_choix(en_arriere) {
            return false;
        }
        let ici = self.choisis();
        let h = &mut self.histoire_des_choix;
        let (cible, retour) = match en_arriere {
            true => (&mut h.perdu, &mut h.a_refaire),
            false => (&mut h.a_refaire, &mut h.perdu),
        };
        let Some(cible) = cible.take() else {
            return false;
        };
        *retour = Some(ici);
        self.choisir_encore(&cible);
        self.histoire_des_choix.vu = Some((self.choisis(), self.version));
        true
    }

    /// Choisit ces nœuds-là, sauf ce que le document a perdu depuis : il ne se choisit plus (SELECTION-1).
    fn choisir_encore(&mut self, ceux: &Choisis) {
        let filtrer = |s: &Self, c: &Choix| -> Choix {
            c.iter().filter(|id| s.id_exists(id)).cloned().collect()
        };
        self.selected_image_ids = filtrer(self, &ceux.images);
        self.selected_annotation_ids = filtrer(self, &ceux.annotations);
        self.selected_folder_ids = filtrer(self, &ceux.dossiers);
    }

    /// **Une réponse porte sur ce qu'on avait choisi quand la question s'est posée** (🐞 509), jamais sur ce qu'un collage arrivé
    /// entre-temps a choisi. Remet ce choix-là ; rend celui d'à présent, à redonner après la réponse ([`Self::redonner_le_choix`]),
    /// ou rien si c'est le même.
    pub fn remettre_le_choix(&mut self, alors: &Choisis) -> Option<ChoixEcarte> {
        let ecarte = self.choisis();
        if ecarte.montre_comme(alors) {
            return None;
        }
        self.choisir_encore(alors);
        let remis = self.choisis();
        Some(ChoixEcarte { ecarte, remis })
    }

    /// La réponse est faite : le choix écarté revient, sauf si elle en a fait un autre.
    pub fn redonner_le_choix(&mut self, choix: &ChoixEcarte) {
        let ici = self.choisis();
        if ici.est_vide() || ici.montre_comme(&choix.remis) {
            self.choisir_encore(&choix.ecarte);
        }
    }
}

#[cfg(test)]
mod tests;
