//! **Quand la minicarte se montre** : toujours, jamais, ou seulement quand la vue bouge — ce que fait le
//! téléphone, où elle prend trop de place pour rester. Elle paraît d'un coup au premier mouvement, reste un
//! instant après le dernier, le temps de la toucher, puis s'efface sur place, comme un message.
//!
//! **De passage, elle ne déplace rien et rien ne la couvre** : elle se pose au-dessus des barres d'une
//! sélection ou d'un message qui tiendraient son coin ; s'il n'y a pas la place, elle ne se montre pas.
//!
//! L'heure est un argument : ce qu'on voit à un instant donné se prouve sans attendre.

use super::{au_repos, BORD};
use crate::typography::Typography;
use crate::ui::bas::AU_DESSUS;
use crate::ui::toast::{bas_du_toast, placer_le_toast, Toast};
use crate::ui::visible::Visible;
use crate::ui::{couleurs, UiState};
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use std::time::{Duration, Instant};

/// Le temps qu'elle reste après le dernier mouvement : de quoi y porter le doigt. Un nombre de ressenti
/// (valeurs essayées : une seconde).
const RESTE: Duration = Duration::from_secs(1);

/// Le choix de l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quand {
    Toujours,
    QuandCaBouge,
    Jamais,
}

impl Quand {
    pub const TOUS: [Self; 3] = [Self::Toujours, Self::QuandCaBouge, Self::Jamais];

    /// Ce que fait Glucose tant que personne n'a choisi.
    pub fn d_origine(telephone: bool) -> Self {
        match telephone {
            true => Self::QuandCaBouge,
            false => Self::Toujours,
        }
    }
}

/// Ce que la boucle doit à la minicarte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attente {
    /// Rien ne changera de soi-même.
    Rien,
    /// Rien à redessiner avant ce délai, en millisecondes.
    Dort(u64),
    /// Elle s'efface : il faut l'image suivante.
    SEfface,
}

/// Sa présence à l'écran, d'une image à l'autre.
#[derive(Debug, Clone)]
pub struct Presence {
    pub quand: Quand,
    /// La vue de la dernière image, et son tableau : changer de tableau n'est pas bouger.
    vue: Option<(String, Viewport)>,
    /// Le dernier mouvement.
    bouge: Option<Instant>,
    /// Son opacité à cette image, de 0 (partie) à 1 (là). Écrite une fois par image : le dessin et le doigt
    /// lisent la même.
    opacite: f32,
    /// La hauteur de ce qui tient son coin sous elle ; `None` s'il ne lui laisse pas la place.
    dessous: Option<f32>,
}

impl Default for Presence {
    fn default() -> Self {
        Self::de(Quand::d_origine(cfg!(target_os = "android")))
    }
}

impl Presence {
    pub fn de(quand: Quand) -> Self {
        let opacite = if quand == Quand::Toujours { 1.0 } else { 0.0 };
        Self {
            quand,
            vue: None,
            bouge: None,
            opacite,
            dessous: Some(0.0),
        }
    }

    /// De 0 (partie) à 1 (là).
    pub fn opacite(&self) -> f32 {
        self.opacite
    }

    /// Ce qui la porte, en pixels au-dessus de son coin ; `None` : pas la place.
    pub fn dessous(&self) -> Option<f32> {
        self.dessous
    }

    /// **La vue de cette image** : a-t-elle bougé depuis la précédente ?
    pub fn voir(&mut self, tableau: &str, vue: Viewport, maintenant: Instant) {
        let bouge = match &self.vue {
            Some((t, v)) => t == tableau && *v != vue,
            None => false,
        };
        if bouge {
            self.bouge = Some(maintenant);
        }
        if bouge || self.vue.as_ref().is_none_or(|(t, _)| t != tableau) {
            self.vue = Some((tableau.to_string(), vue));
        }
        self.opacite = self.opacite_a(maintenant);
    }

    /// **Elle se montre sans que la vue bouge** : le doigt la tient, ou l'on règle sa taille.
    pub fn eveiller(&mut self, maintenant: Instant) {
        self.bouge = Some(maintenant);
        self.opacite = self.opacite_a(maintenant);
    }

    fn opacite_a(&self, maintenant: Instant) -> f32 {
        match (self.quand, self.bouge) {
            (Quand::Toujours, _) => 1.0,
            (Quand::Jamais, _) | (_, None) => 0.0,
            (Quand::QuandCaBouge, Some(t)) => {
                let apres = maintenant.saturating_duration_since(t + RESTE);
                (1.0 - apres.as_secs_f32() * 1000.0 / Toast::FADE_OUT_MS).max(0.0)
            }
        }
    }

    pub fn attente(&self, maintenant: Instant) -> Attente {
        let Some(t) = self.bouge.filter(|_| self.quand == Quand::QuandCaBouge) else {
            return Attente::Rien;
        };
        let reste = (t + RESTE).saturating_duration_since(maintenant);
        if !reste.is_zero() {
            // La milliseconde entamée compte : se réveiller avant l'heure ne montrerait rien.
            return Attente::Dort(reste.as_millis() as u64 + 1);
        }
        match self.opacite > 0.0 {
            true => Attente::SEfface,
            false => Attente::Rien,
        }
    }
}

/// **Sa présence à cette image** : la vue a-t-elle bougé, et où se pose-t-elle ? Ce qui la porte ne se
/// mesure que si elle se voit.
pub(in crate::ui) fn tenir(store: &Store, ui: &mut UiState, typo: &Typography, taille: (f32, f32)) {
    if let Some(b) = store.active_board() {
        (ui.minicarte.presence).voir(&b.id, b.viewport, Instant::now());
    }
    if ui.minicarte.presence.opacite > 0.0 {
        ui.minicarte.presence.dessous = ce_qui_la_porte(store, ui, typo, ui.ecran_visible(taille));
    }
}

/// La hauteur dont elle monte pour que rien ne la couvre. Celle qui reste toujours n'en monte jamais : ce
/// sont les barres qui l'évitent ([`crate::ui::bas::poser`]).
fn ce_qui_la_porte(
    store: &Store,
    ui: &UiState,
    typo: &Typography,
    visible: Visible,
) -> Option<f32> {
    if visible.minicarte_tient {
        return Some(0.0);
    }
    let (s, echelle) = (ui.scale(), ui.scale_factor);
    let (x, y, _, h) = au_repos(visible, s);
    let sous = ui.sous_les_barres(store);
    // Les barres la rencontrent si, devant elle, elles auraient monté : une seule géométrie le dit.
    let barres = |v| sous.and_then(|store| couleurs::sommet_des_barres(store, typo, (v, echelle)));
    let devant_elle = Visible {
        minicarte_tient: true,
        ..visible
    };
    let sommet = barres(visible).filter(|la| barres(devant_elle) != Some(*la));
    let mut bas = sommet.map_or(y + h, |b| b - AU_DESSUS * s);
    if let Some(message) = &ui.current_toast {
        let sol = bas_du_toast(sous, typo, (visible, echelle));
        let (boite, _) = placer_le_toast(&message.message, typo, (visible, sol), echelle);
        let (tx, ty, tw, th) = boite;
        if tx + tw > x && ty < bas && ty + th > bas - h {
            bas = ty - AU_DESSUS * s;
        }
    }
    let monte = y + h - bas;
    let tient = monte <= 0.0 || bas - h >= ui.header_height() + BORD * s;
    tient.then_some(monte.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vue(x: f64) -> Viewport {
        Viewport {
            x,
            ..Viewport::default()
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn minicarte_575_elle_parait_quand_la_vue_bouge_et_s_en_va() {
        let t = Instant::now();
        let mut p = Presence::de(Quand::QuandCaBouge);
        p.voir("a", vue(0.0), t);
        assert_eq!(
            (p.opacite(), p.attente(t)),
            (0.0, Attente::Rien),
            "au lancement"
        );
        p.voir("a", vue(5.0), t + ms(10));
        assert_eq!(
            p.opacite(),
            1.0,
            "au premier mouvement, elle est là en entier"
        );
        assert_eq!(p.attente(t + ms(10)), Attente::Dort(1001));
        p.voir("a", vue(5.0), t + ms(900));
        assert_eq!(p.opacite(), 1.0, "elle attend le doigt");
        p.voir("a", vue(6.0), t + ms(900));
        p.voir("a", vue(6.0), t + ms(1800));
        assert_eq!(
            p.opacite(),
            1.0,
            "le dernier mouvement compte, pas le premier"
        );
        p.voir("a", vue(6.0), t + ms(2100));
        assert!(
            (0.4..0.6).contains(&p.opacite()),
            "elle s'efface : {}",
            p.opacite()
        );
        assert_eq!(p.attente(t + ms(2100)), Attente::SEfface);
        p.voir("a", vue(6.0), t + ms(2301));
        assert_eq!((p.opacite(), p.attente(t + ms(2301))), (0.0, Attente::Rien));
    }

    #[test]
    fn minicarte_575_changer_de_tableau_n_est_pas_bouger() {
        let t = Instant::now();
        let mut p = Presence::de(Quand::QuandCaBouge);
        p.voir("a", vue(0.0), t);
        p.voir("b", vue(400.0), t + ms(10));
        assert_eq!(p.opacite(), 0.0);
        p.voir("b", vue(401.0), t + ms(20));
        assert_eq!(p.opacite(), 1.0);
    }

    #[test]
    fn minicarte_575_toujours_et_jamais_n_attendent_rien() {
        let t = Instant::now();
        for (quand, part) in [(Quand::Toujours, 1.0), (Quand::Jamais, 0.0)] {
            let mut p = Presence::de(quand);
            assert_eq!(p.opacite(), part);
            p.voir("a", vue(0.0), t);
            p.voir("a", vue(9.0), t);
            p.eveiller(t);
            for apres in [0, 1100, 5000] {
                p.voir("a", vue(9.0), t + ms(apres));
                assert_eq!(
                    (p.opacite(), p.attente(t + ms(apres))),
                    (part, Attente::Rien)
                );
            }
        }
    }
}
