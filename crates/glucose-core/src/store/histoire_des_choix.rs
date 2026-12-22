//! **L'histoire de la sélection** (CHOIX-2, fiche 294) : `Ctrl+Z` revient à ce qu'on avait choisi
//! avant, `Ctrl+Y` le rend.
//!
//! La sélection n'est pas dans le document, ni dans le journal (UNDO-1) : la mêler au journal ferait
//! défaire un clic en même temps qu'un déplacement, ou écrirait des pas que personne ne rejoue
//! (PARTAGE-1). Elle a donc **sa pile**, qui ne vit que tant que le document ne bouge pas :
//!
//! * un pas n'entre que si **le document n'a pas changé** pendant le geste — un glisser qui
//!   choisit la carte et la déplace n'est qu'un pas, celui du journal ;
//! * à la première modification du document, la pile s'efface : `Ctrl+Z` défait alors le geste, et
//!   un pas de sélection plus ancien ne peut plus passer devant lui (son « avant » est périmé) ;
//! * un pas n'entre que si **ce qui est choisi a changé à l'œil** : un clic dans le vide sans rien de
//!   choisi, ou sur la carte déjà choisie, mangeait un `Ctrl+Z` sans rien rendre (🐞 218) ;
//! * rien n'entre tant que la main est posée ou qu'un geste est ouvert : un rectangle de
//!   sélection qui grandit ne laisse qu'un pas, celui d'avant le premier appui.

use super::choix::Choix;
use super::Store;

/// Les trois listes de ce qui est choisi, d'un seul tenant.
#[derive(Debug, Clone, Default)]
struct Choisis {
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

    /// Les mêmes nœuds, dans n'importe quel ordre : ce que l'œil voit. Les marques d'abord, qui
    /// ne relisent aucun nom ; elles changent aussi quand on vide ce qui était vide.
    fn montre_comme(&self, autre: &Self) -> bool {
        self.marques() == autre.marques()
            || (self.images.memes_que(&autre.images)
                && self.annotations.memes_que(&autre.annotations)
                && self.dossiers.memes_que(&autre.dossiers))
    }
}

/// Le plafond de la pile : de quoi revenir sur une séance de choix, sans grossir sans fin.
const PROFONDEUR: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct HistoireDesChoix {
    /// Ce qu'on avait choisi avant chaque pas, le plus récent en dernier.
    pile: Vec<Choisis>,
    refaire: Vec<Choisis>,
    /// La sélection et la version du document à la dernière main levée.
    vu: Option<(Choisis, u64)>,
}

impl Store {
    fn choisis(&self) -> Choisis {
        Choisis {
            images: self.selected_image_ids.clone(),
            annotations: self.selected_annotation_ids.clone(),
            dossiers: self.selected_folder_ids.clone(),
        }
    }

    /// **À appeler après chaque geste de l'utilisateur**, `main_posee` dit qu'un bouton ou un doigt
    /// tient encore : le pas se note à la main levée.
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
            // Le document a bougé : les pas d'avant ne sont plus ceux d'ici.
            h.pile.clear();
            h.refaire.clear();
        } else if !vus.montre_comme(&actuels) {
            h.pile.push(vus.clone());
            if h.pile.len() > PROFONDEUR {
                h.pile.remove(0);
            }
            h.refaire.clear();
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

    /// **Un choix à défaire (`en_arriere`) ou à refaire ?** Ce que la commande regarde avant
    /// d'agir (APPLIQUE-1) : la pile du document peut être vide — après une ouverture, elle
    /// l'est — et `Ctrl+Z` doit encore rendre la sélection d'avant (🐞 105).
    pub fn peut_passer_par_les_choix(&self, en_arriere: bool) -> bool {
        let h = &self.histoire_des_choix;
        // La version doit être celle de la dernière main levée : sinon un geste du document est
        // passé depuis, et c'est lui le plus récent.
        let a_jour = matches!(&h.vu, Some((_, v)) if *v == self.version);
        a_jour && !(if en_arriere { &h.pile } else { &h.refaire }).is_empty()
    }

    fn passer_par_les_choix(&mut self, en_arriere: bool) -> bool {
        if !self.peut_passer_par_les_choix(en_arriere) {
            return false;
        }
        let h = &mut self.histoire_des_choix;
        let Some(cible) = (if en_arriere {
            &mut h.pile
        } else {
            &mut h.refaire
        })
        .pop() else {
            return false;
        };
        let ici = self.choisis();
        let h = &mut self.histoire_des_choix;
        (if en_arriere {
            &mut h.refaire
        } else {
            &mut h.pile
        })
        .push(ici);
        // Ce que le document a perdu depuis ne se choisit plus (SELECTION-1).
        let filtrer = |s: &Self, c: &Choix| -> Choix {
            c.iter().filter(|id| s.id_exists(id)).cloned().collect()
        };
        self.selected_image_ids = filtrer(self, &cible.images);
        self.selected_annotation_ids = filtrer(self, &cible.annotations);
        self.selected_folder_ids = filtrer(self, &cible.dossiers);
        self.histoire_des_choix.vu = Some((self.choisis(), self.version));
        true
    }

    /// Profondeur de la pile des choix, pour les épreuves.
    pub fn pas_de_choix(&self) -> (usize, usize) {
        (
            self.histoire_des_choix.pile.len(),
            self.histoire_des_choix.refaire.len(),
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::store::Store;
    use crate::types::Annotation;

    /// Un tableau de trois textes a, b, c ; rien de choisi, la main levée.
    fn trois() -> Store {
        let mut s = Store::new("choix");
        let b = s.project.active_board_id.clone();
        for id in ["a", "b", "c"] {
            s.add_annotation(&b, Annotation::text(id, 0.0, 0.0, "x"));
        }
        s.clear_selection();
        s.noter_les_choix(false);
        s
    }

    fn choisis(s: &Store) -> Vec<String> {
        s.selected_annotation_ids.to_vec()
    }

    /// **🐞 218 : un clic qui ne change rien à l'œil ne mange pas un `Ctrl+Z`** — dans le vide sans
    /// rien de choisi, sur la carte déjà choisie, ou une carte ôtée puis remise dans un lot.
    #[test]
    fn bug_218_un_clic_qui_ne_change_rien_ne_mange_pas_un_ctrl_z() {
        let mut s = trois();
        for _ in 0..3 {
            s.clear_selection();
            s.noter_les_choix(false);
        }
        assert_eq!(s.pas_de_choix(), (0, 0), "trois clics dans le vide");
        assert!(!s.annuler_un_choix(), "Ctrl+Z revient au document");
        for _ in 0..2 {
            s.clear_selection();
            s.select_annotation("a".into(), false);
            s.noter_les_choix(false);
        }
        assert_eq!(s.pas_de_choix(), (1, 0), "la même carte, deux fois");
        s.select_annotation("b".into(), true);
        s.noter_les_choix(false);
        s.set_selected_annotation_ids(vec!["b".into(), "a".into()]);
        s.noter_les_choix(false);
        assert_eq!(s.pas_de_choix(), (2, 0), "le même lot, dans un autre ordre");
        assert!(s.annuler_un_choix());
        assert_eq!(choisis(&s), ["a"], "chaque Ctrl+Z rend une autre sélection");
        s.clear_selection();
        s.noter_les_choix(false);
        assert!(s.annuler_un_choix(), "vider un vrai choix reste un pas");
        assert_eq!(choisis(&s), ["a"]);
    }

    /// Chaque sorte de nœud compte : une photo, un texte ou un dossier de plus est un pas.
    #[test]
    fn bug_218_chaque_sorte_de_noeud_est_un_choix() {
        let mut s = trois();
        s.set_selected_image_ids(vec!["photo".into()]);
        s.noter_les_choix(false);
        s.set_selected_annotation_ids(vec!["a".into()]);
        s.noter_les_choix(false);
        s.select_folder("dossier".into(), true);
        s.noter_les_choix(false);
        assert_eq!(s.pas_de_choix(), (3, 0));
    }

    #[test]
    fn a_puis_b_puis_ctrl_z_rend_a_puis_rien_puis_ctrl_y_refait() {
        let mut s = trois();
        s.select_annotation("a".into(), false);
        s.noter_les_choix(false);
        s.select_annotation("b".into(), false);
        s.noter_les_choix(false);
        assert!(s.annuler_un_choix());
        assert_eq!(choisis(&s), ["a"]);
        assert!(s.annuler_un_choix());
        assert!(choisis(&s).is_empty());
        assert!(
            !s.annuler_un_choix(),
            "plus rien à rendre : c'est au journal"
        );
        assert!(s.refaire_un_choix());
        assert_eq!(choisis(&s), ["a"]);
    }

    #[test]
    fn un_rectangle_qui_grandit_ne_laisse_qu_un_pas() {
        let mut s = trois();
        s.select_annotation("a".into(), false);
        s.noter_les_choix(true); // la main tient encore
        s.select_annotation("b".into(), true);
        s.noter_les_choix(true);
        s.noter_les_choix(false); // levée
        assert_eq!(s.pas_de_choix().0, 1);
        assert!(s.annuler_un_choix());
        assert!(choisis(&s).is_empty());
    }

    #[test]
    fn un_geste_du_document_passe_avant_les_pas_de_choix() {
        let mut s = trois();
        s.select_annotation("a".into(), false);
        s.noter_les_choix(false);
        let b = s.project.active_board_id.clone();
        s.begin_live_edit();
        s.move_selected(&b, 5.0, 0.0);
        s.end_live_edit();
        s.noter_les_choix(false);
        assert!(
            !s.annuler_un_choix(),
            "le déplacement est le plus récent : Ctrl+Z le défait, pas le choix"
        );
        assert_eq!(s.pas_de_choix(), (0, 0));
    }

    #[test]
    fn un_geste_du_document_pas_encore_vu_passe_aussi_avant() {
        let mut s = trois();
        s.select_annotation("a".into(), false);
        s.noter_les_choix(false);
        let b = s.project.active_board_id.clone();
        s.begin_live_edit();
        s.move_selected(&b, 5.0, 0.0);
        s.end_live_edit();
        // `noter_les_choix` n'est pas encore passé : la version dit déjà que le document a bougé.
        assert!(!s.annuler_un_choix());
    }

    #[test]
    fn un_nouveau_choix_efface_ce_qu_on_pouvait_refaire() {
        let mut s = trois();
        s.select_annotation("a".into(), false);
        s.noter_les_choix(false);
        assert!(s.annuler_un_choix());
        s.select_annotation("c".into(), false);
        s.noter_les_choix(false);
        assert!(!s.refaire_un_choix());
    }
}
