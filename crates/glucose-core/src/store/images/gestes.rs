//! **Les gestes sur des images choisies** qui changent chacune sur elle-même — la retourner
//! (MIROIR-1), la remettre à son origine (fiche 213), la montrer en pixels nets (fiche 214) — et
//! que le verrou refuse. Sortis de [`super`] quand il a passé les six cents lignes.

use super::super::Store;
use crate::types::BoardImage;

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

    /// **Les images nommées en pixels nets, ou lissées** (fiche 214), d'un seul sens pour
    /// toutes ([`Self::pixels_nets_a_poser`]) ; le verrou les garde, comme pour le reste.
    pub fn basculer_les_pixels_nets(&mut self, board_id: &str, ids: &[String]) {
        let voulu = self.pixels_nets_a_poser(board_id, ids);
        self.changer_les_images_libres(board_id, ids, |img| img.pixels_nets = voulu);
    }

    /// **Ce que le geste des pixels nets poserait** : nets si l'une des images libres ne l'est
    /// pas encore, lissés sinon — un mélange ne s'inverse pas image par image. Le menu le dit
    /// par ce qu'il deviendra, comme le verrou.
    pub fn pixels_nets_a_poser(&self, board_id: &str, ids: &[String]) -> bool {
        ids.iter()
            .filter_map(|id| self.image(board_id, id))
            .any(|i| !i.locked && !i.pixels_nets)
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
