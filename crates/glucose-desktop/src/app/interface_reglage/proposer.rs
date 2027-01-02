//! **« Une nouvelle interface est prête »** (🐞 589) : au téléphone, rien de visible ne menait à la neuve. Elle se propose donc d'elle-même,
//! une seule fois par appareil, quand rien d'autre n'est en cours. Sa réponse est le réglage lui-même : il n'y a rien de plus à retenir.

use crate::app::GlucoseApp;
use crate::renderer::essais::vignette::{self, Dessin};
use crate::ui::question::interrupteurs::{cote, Interrupteur};
use crate::ui::question::tuiles::Image;
use crate::ui::question::{Question, Reponse, Suite};

const TITRE: &str = "Une nouvelle interface est prête";
const TEXTE: &str =
    "Elle range les boutons autrement ; tes documents ne changent pas. Tu peux revenir à celle-ci quand tu veux.";
const PHRASE: &str = "Six boutons en bas ; tout le reste sous le nom du document.";
/// Ce que dit la neuve, une fois allumée : comment en revenir.
pub(super) const REVENIR: &str =
    "Pour revenir à l'ancienne : touche le nom du document, en haut, puis « L'ancienne interface ».";

impl GlucoseApp {
    /// **À chaque tour**, tant que personne n'a choisi : jamais à la première ouverture, qui montre l'accueil ; ni avant la première image,
    /// qui dit l'échelle de l'écran ; ni par-dessus quoi que ce soit.
    pub(crate) fn proposer_l_interface_neuve(&mut self) {
        let attendue = self.lancement.interface_a_proposer
            && self.lancement.deja_ouvert
            && self.renderer.horloge_ms.is_some();
        if attendue && self.rien_n_est_en_cours() {
            self.demander(self.la_proposition(), Suite::InterfaceNeuve);
        }
    }

    fn la_proposition(&self) -> Question {
        let image =
            vignette::d_ailleurs(Dessin::Neuve, cote(self.ui.scale()), &self.renderer.theme);
        let montree = image.map(|image| Interrupteur {
            image: Image::nouvelle(image),
            phrase: PHRASE.into(),
            allume: false,
        });
        Question {
            titre: TITRE.into(),
            texte: TEXTE.into(),
            choix: vec![
                ("L'essayer".into(), Reponse::Oui),
                ("Garder l'ancienne".into(), Reponse::Annuler),
            ],
            interrupteurs: montree.map(|i| (Reponse::Oui, i)).into_iter().collect(),
            ..Default::default()
        }
    }

    /// Sa réponse. « Garder l'ancienne », ou refermer : elle ne se propose plus, et dit où la trouver. « Plus tard » promettait qu'elle
    /// reviendrait (🐞 616).
    pub(crate) fn repondre_a_l_interface_neuve(&mut self, oui: bool) {
        self.poser_l_interface(oui);
        let retenu = self.retenir_l_interface(oui);
        self.tout_repeindre();
        // Sinon, l'alerte le dit, et passe devant.
        if retenu {
            self.ui.show_toast_a_lire(match oui {
                true => REVENIR.to_string(),
                false => self.ou_la_trouver(),
            });
        }
    }

    /// Le chemin jusqu'à elle, sur cet écran : le mot GLUCOSE n'est pas dessiné quand la barre part sur le côté.
    pub(super) fn ou_la_trouver(&self) -> String {
        let porte = match self.ui.rail.actif {
            true => "la flèche au bord gauche, « Réglages »",
            false => "le mot GLUCOSE, en haut à gauche",
        };
        format!("Elle t'attend : {porte}, puis « Essais… ».")
    }
}

#[cfg(test)]
mod tests;
