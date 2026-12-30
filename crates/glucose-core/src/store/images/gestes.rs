//! **Les gestes sur des images choisies** qui changent chacune sur elle-même — la retourner
//! (MIROIR-1), la remettre à son origine (fiche 213), la montrer en pixels nets ou en gris (fiches
//! 214, 215) — et
//! que le verrou refuse. Sortis de [`super`] quand il a passé les six cents lignes.

use super::super::Store;
use crate::types::{Affichage, BoardImage};

impl Store {
    /// **Retourne les images nommées, chacune sur elle-même** (MIROIR-1) : de gauche à droite,
    /// ou de haut en bas, vu à l'écran. Une image verrouillée ne se retourne pas — le verrou
    /// la garde telle qu'elle est.
    pub fn retourner_les_images(
        &mut self,
        board_id: &str,
        ids: &[String],
        sens: crate::types::Retournement,
    ) {
        self.changer_les_images_libres(board_id, ids, |img| img.retourner(sens));
    }

    /// **Tourne d'un quart de tour les images nommées, chacune sur elle-même**, dans le sens des
    /// aiguilles d'une montre (fiche 654) ; le verrou les garde.
    pub fn tourner_les_images(&mut self, board_id: &str, ids: &[String]) {
        self.changer_les_images_libres(board_id, ids, |img| {
            img.rotation = crate::rotate::normalize(img.rotation + std::f64::consts::FRAC_PI_2);
        });
    }

    /// **Remet les images nommées à leur origine** (fiche 213) — leur taille et leur angle, ou
    /// leur cadre —, sauf celles qu'un verrou garde.
    pub fn remettre_les_images(
        &mut self,
        board_id: &str,
        ids: &[String],
        remise: crate::types::Remise,
    ) {
        self.changer_les_images_libres(board_id, ids, |img| img.remettre(remise));
    }

    /// **Les images nommées montrées ainsi, ou non** (fiches 214, 215 : leurs pixels nets, leurs
    /// niveaux de gris), d'un seul sens pour toutes ([`Self::affichage_a_poser`]) ; le verrou les
    /// garde, comme pour le reste.
    pub fn basculer_l_affichage(&mut self, board_id: &str, ids: &[String], affichage: Affichage) {
        let voulu = self.affichage_a_poser(board_id, ids, affichage);
        self.changer_les_images_libres(board_id, ids, |img| img.afficher(affichage, voulu));
    }

    /// **Ce que le geste poserait** : allumé si l'une des images libres ne l'est pas encore,
    /// éteint sinon — un mélange ne s'inverse pas image par image. Le menu le dit par ce qu'il
    /// deviendra, comme le verrou.
    pub fn affichage_a_poser(&self, board_id: &str, ids: &[String], affichage: Affichage) -> bool {
        ids.iter()
            .filter_map(|id| self.image(board_id, id))
            .any(|i| !i.locked && !i.affiche(affichage))
    }

    /// **L'opacité de chaque image nommée, poussée de `delta`** depuis celle de son départ
    /// (fiche 216 : le glisser de PureRef) — leurs écarts gardés, chacune ramenée à ce qu'une
    /// image peut prendre ([`BoardImage::opacite_permise`]) ; le verrou les garde.
    pub fn pousser_l_opacite(&mut self, board_id: &str, departs: &[(String, u8)], delta: f64) {
        for (id, depart) in departs {
            let voulue = BoardImage::opacite_permise(f64::from(*depart) / 255.0 + delta);
            self.changer_les_images_libres(board_id, std::slice::from_ref(id), |img| {
                img.opacite = voulue;
            });
        }
    }

    /// Change chaque image nommée que rien ne verrouille.
    fn changer_les_images_libres(
        &mut self,
        board_id: &str,
        ids: &[String],
        f: impl Fn(&mut BoardImage),
    ) {
        for id in ids {
            if self.image(board_id, id).is_some_and(|i| !i.locked) {
                self.update_image(board_id, id, &f);
            }
        }
    }
}
