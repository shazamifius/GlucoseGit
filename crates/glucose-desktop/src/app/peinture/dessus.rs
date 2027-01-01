//! **Ce qui se pose par-dessus la scène** à chaque image (extrait de `peinture.rs`) : les
//! passages qui brillent, les cartes désignées, le fantôme d'un outil armé — rien, sur le passé
//! que la Time Machine montre (🐞 31).

use crate::app::GlucoseApp;
use crate::params::SceneOverlay;
use glucose_core::smart_align::SnapGuides;

impl GlucoseApp {
    /// **Ce qui se pose par-dessus la scène à cette image** : les passages qui brillent, les
    /// cartes désignées, et le fantôme : celui d'un outil de création armé, ou celui que l'aimant
    /// propose à la main qui déplace ou agrandit.
    ///
    /// Le fantôme porte ses propres guides d'alignement : un outil de création n'est armé qu'entre
    /// deux gestes, donc les deux n'existent jamais en même temps.
    pub(super) fn ce_qui_se_pose_dessus(&mut self) -> Dessus {
        // Sur le passé, rien du présent ne se pose : ni ses lueurs, ni ce que la main viserait.
        if self.disque.voyage.is_some() {
            let souris = self.souris_dans_le_monde();
            return Dessus {
                souris,
                essais: self.ui.essais,
                ..Dessus::default()
            };
        }
        Dessus {
            eclairages: self.eclairages(),
            badges: self.suivre_les_badges(),
            designees: self.suivre_la_designation(),
            fantome: self.fantome_montre().or_else(|| self.fantome_du_geste()),
            gabarit: [self.fantome_du_gabarit(), self.fantome_du_storyboard()].concat(),
            survole: self.ui.noeud_survole.clone(),
            souris: self.souris_dans_le_monde(),
            curseurs: self.curseurs_des_pairs(),
            acces: [
                self.marques_montrees(),
                Vec::from_iter(self.pastille_des_reponses()),
            ]
            .concat(),
            non_lus: self.points_des_non_lus(),
            depot: self.boite_du_depot(),
            essais: self.ui.essais,
        }
    }
}

/// Ce qui se pose par-dessus la scène, calculé avant de la peindre.
#[derive(Default)]
pub(super) struct Dessus {
    eclairages: Vec<crate::params::Eclairage>,
    badges: Vec<(String, f32)>,
    designees: Vec<(String, f32)>,
    fantome: Option<crate::interactions::placement::Fantome>,
    gabarit: Vec<glucose_core::geometry::Rect>,
    survole: Option<String>,
    souris: Option<(f64, f64)>,
    curseurs: Vec<crate::params::CurseurDuPair>,
    acces: Vec<crate::params::MarqueDAcces>,
    non_lus: Vec<(f32, f32, f32)>,
    /// Le dossier où lâcher range ce qu'on glisse (RANGER-2).
    depot: Option<glucose_core::geometry::Rect>,
    /// Les essais allumés (fiche 715), sur le passé aussi : ils ne disent rien du présent.
    essais: crate::essais::Essais,
}

impl Dessus {
    /// Les guides à montrer : ceux du fantôme s'il y en a un, sinon ceux du geste en cours.
    fn guides<'a>(&'a self, du_geste: &'a SnapGuides) -> &'a SnapGuides {
        self.fantome.as_ref().map_or(du_geste, |f| &f.guides)
    }

    /// **Ce qui se pose par-dessus la scène** : les passages qui brillent, les pastilles qui
    /// s'effacent, les cartes désignées, le fantôme — et les guides du geste, sauf si le fantôme
    /// porte les siens. Le reste du geste en cours s'y ajoute là où on le connaît.
    pub(super) fn scene<'a>(&'a self, du_geste: &'a SnapGuides) -> SceneOverlay<'a> {
        SceneOverlay {
            eclairages: &self.eclairages,
            badges: &self.badges,
            designees: &self.designees,
            fantome: self.fantome.as_ref().map(|f| f.rect),
            tenu: self.fantome.as_ref().and_then(|f| f.tenu),
            gabarit: &self.gabarit,
            survole: self.survole.as_deref(),
            souris: self.souris,
            curseurs: &self.curseurs,
            acces: &self.acces,
            non_lus: &self.non_lus,
            depot: self.depot,
            essais: self.essais,
            ..SceneOverlay::sans_rien(self.guides(du_geste))
        }
    }
}
