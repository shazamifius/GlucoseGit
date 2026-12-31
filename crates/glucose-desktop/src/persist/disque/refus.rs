//! **Ce qui empêche d'écrire dans un document qu'on ouvre.** Il s'ouvre quand même, tel quel : ce qu'on y change part dans un
//! brouillon.

use crate::app::GlucoseApp;
use glucose_core::persist::histoire::Ouvert;
use std::path::Path;

impl GlucoseApp {
    /// La raison, dans les mots de l'utilisateur ; `None` : on peut y écrire.
    pub(super) fn pourquoi_ne_pas_y_ecrire(
        &self,
        ouvert: &Ouvert,
        chemin: &Path,
    ) -> Option<String> {
        // Une copie de secours se regarde, elle ne s'écrit pas (fiche 455).
        if crate::persist::copies::est_une_copie(chemin) {
            return Some("c'est une copie de secours".into());
        }
        if let Some(e) = &self.disque.refuse_encore {
            return Some(format!(
                "des changements attendent d'y être écrits, et le disque les refuse encore ({e}) : ils sont à l'abri, et \
                 reviendront quand tu le rouvriras, la place faite"
            ));
        }
        if self.un_retour_reste_a_defaire(chemin, ouvert) {
            return Some(
                "une mise à jour de son document partagé s'y est arrêtée au milieu, et se refera quand tu le rouvriras".into(),
            );
        }
        // 🐞 97 : jamais d'écriture après un rejeu incomplet. Un geste qui ne se rejoue pas laissait écrire un instantané de
        // l'état lu, qui recouvrait pour toujours ce qui le suivait — le travail d'une version plus récente, ou ce qu'une
        // version réparée saurait relire.
        let rang = ouvert.geste_en_echec?;
        Some(format!(
            "rien ne s'écrit après son geste n° {rang}, qui ne se rejoue pas"
        ))
    }
}
