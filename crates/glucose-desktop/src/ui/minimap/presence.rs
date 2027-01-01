//! **Quand la minicarte se montre** : toujours, jamais, quand la vue bouge — ce que fait le téléphone, où elle
//! prend trop de place pour rester —, ou quand tout ne se voit pas (fiche 725) : une carte qui redit l'écran
//! n'apprend rien. Elle paraît d'un coup, reste un instant après sa dernière raison d'être là, le temps de la
//! toucher, puis s'efface sur place, comme un message.
//!
//! **De passage, elle ne déplace rien et rien ne la couvre** : elle se pose au-dessus des barres d'une
//! sélection ou d'un message qui tiendraient son coin ; s'il n'y a pas la place, elle ne se montre pas.
//!
//! L'heure est un argument : ce qu'on voit à un instant donné se prouve sans attendre.

use super::{au_repos, BORD};
use crate::typography::Typography;
use crate::ui::bas::AU_DESSUS;
use crate::ui::toast::{bas_du_toast, Toast};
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
    /// Quelque chose du tableau est hors de l'écran.
    ToutNeSeVoitPas,
    QuandCaBouge,
    Jamais,
}

impl Quand {
    pub const TOUS: [Self; 4] = [
        Self::Toujours,
        Self::ToutNeSeVoitPas,
        Self::QuandCaBouge,
        Self::Jamais,
    ];

    /// Ce que fait Glucose tant que personne n'a choisi.
    pub fn d_origine(telephone: bool, neuve: bool) -> Self {
        match (neuve, telephone) {
            (true, _) => Self::ToutNeSeVoitPas,
            (false, true) => Self::QuandCaBouge,
            (false, false) => Self::Toujours,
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
    /// Ce qu'il a choisi ; rien, et c'est l'interface et l'appareil qui décident ([`Quand::d_origine`]).
    choix: Option<Quand>,
    /// L'interface neuve est allumée.
    neuve: bool,
    /// Sur un téléphone, elle ne fait que passer, même quand il reste à voir ailleurs.
    telephone: bool,
    /// Quelque chose est hors de l'écran, à cette image.
    dehors: bool,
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
        Self::nouvelle(None, cfg!(target_os = "android"))
    }
}

impl Presence {
    pub fn de(quand: Quand) -> Self {
        Self::nouvelle(Some(quand), cfg!(target_os = "android"))
    }

    fn nouvelle(choix: Option<Quand>, telephone: bool) -> Self {
        let mut elle = Self {
            choix,
            neuve: false,
            telephone,
            dehors: false,
            vue: None,
            bouge: None,
            opacite: 0.0,
            dessous: Some(0.0),
        };
        elle.opacite = if elle.tient() { 1.0 } else { 0.0 };
        elle
    }

    pub fn quand(&self) -> Quand {
        (self.choix).unwrap_or_else(|| Quand::d_origine(self.telephone, self.neuve))
    }

    /// **Elle garde son coin**, et les barres l'évitent ; sinon elle ne fait que passer.
    pub fn tient(&self) -> bool {
        match self.quand() {
            Quand::Toujours => true,
            Quand::ToutNeSeVoitPas => self.dehors && !self.telephone,
            Quand::QuandCaBouge | Quand::Jamais => false,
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

    /// **La vue de cette image** : a-t-elle bougé depuis la précédente, et laisse-t-elle quelque chose dehors ?
    pub fn voir(&mut self, tableau: &str, vue: Viewport, dehors: bool, maintenant: Instant) {
        let bouge = match &self.vue {
            Some((t, v)) => t == tableau && *v != vue,
            None => false,
        };
        let tenait = self.tient();
        self.dehors = dehors;
        let raison = match self.quand() {
            // Tout vient de rentrer à l'écran : elle s'en va comme elle s'en va toujours.
            Quand::ToutNeSeVoitPas => (bouge && dehors) || tenait,
            _ => bouge,
        };
        if raison {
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
        match self.bouge {
            _ if self.tient() => 1.0,
            _ if self.quand() == Quand::Jamais => 0.0,
            None => 0.0,
            Some(t) => {
                let apres = maintenant.saturating_duration_since(t + RESTE);
                (1.0 - apres.as_secs_f32() * 1000.0 / Toast::FADE_OUT_MS).max(0.0)
            }
        }
    }

    pub fn attente(&self, maintenant: Instant) -> Attente {
        let passe = !self.tient() && self.quand() != Quand::Jamais;
        let Some(t) = self.bouge.filter(|_| passe) else {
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
    ui.minicarte.presence.neuve = ui.neuve.is_some();
    if let Some(b) = store.active_board() {
        // Seule celle qui attend de le savoir le demande.
        let dehors = ui.minicarte.presence.quand() == Quand::ToutNeSeVoitPas
            && deborde(store, &b.id, b.viewport, ui.ecran_du_systeme(taille));
        (ui.minicarte.presence).voir(&b.id, b.viewport, dehors, Instant::now());
    }
    if ui.minicarte.presence.opacite > 0.0 {
        ui.minicarte.presence.dessous = ce_qui_la_porte(store, ui, typo, ui.ecran_visible(taille));
    }
}

/// **Quelque chose de ce tableau est hors de l'écran** : ses bornes, celles que la carte montre, en dépassent. Un tableau
/// vide n'a rien dehors.
fn deborde(store: &Store, tableau: &str, vue: Viewport, (w, h): (f32, f32)) -> bool {
    store.bornes_vues(tableau).is_some_and(|monde| {
        let b = vue.boite_a_l_ecran(monde);
        let (droite, bas) = (b.left + b.width, b.top + b.height);
        b.left < 0.0 || b.top < 0.0 || droite > f64::from(w) || bas > f64::from(h)
    })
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
        let (tx, ty, tw, th) = message.placer(typo, (visible, sol), echelle).pilule;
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
        p.voir("a", vue(0.0), true, t);
        assert_eq!(
            (p.opacite(), p.attente(t)),
            (0.0, Attente::Rien),
            "au lancement"
        );
        p.voir("a", vue(5.0), true, t + ms(10));
        assert_eq!(
            p.opacite(),
            1.0,
            "au premier mouvement, elle est là en entier"
        );
        assert_eq!(p.attente(t + ms(10)), Attente::Dort(1001));
        p.voir("a", vue(5.0), true, t + ms(900));
        assert_eq!(p.opacite(), 1.0, "elle attend le doigt");
        p.voir("a", vue(6.0), true, t + ms(900));
        p.voir("a", vue(6.0), true, t + ms(1800));
        assert_eq!(
            p.opacite(),
            1.0,
            "le dernier mouvement compte, pas le premier"
        );
        p.voir("a", vue(6.0), true, t + ms(2100));
        assert!(
            (0.4..0.6).contains(&p.opacite()),
            "elle s'efface : {}",
            p.opacite()
        );
        assert_eq!(p.attente(t + ms(2100)), Attente::SEfface);
        p.voir("a", vue(6.0), true, t + ms(2301));
        assert_eq!((p.opacite(), p.attente(t + ms(2301))), (0.0, Attente::Rien));
    }

    #[test]
    fn minicarte_575_changer_de_tableau_n_est_pas_bouger() {
        let t = Instant::now();
        let mut p = Presence::de(Quand::QuandCaBouge);
        p.voir("a", vue(0.0), true, t);
        p.voir("b", vue(400.0), true, t + ms(10));
        assert_eq!(p.opacite(), 0.0);
        p.voir("b", vue(401.0), true, t + ms(20));
        assert_eq!(p.opacite(), 1.0);
    }

    #[test]
    fn minicarte_575_toujours_et_jamais_n_attendent_rien() {
        let t = Instant::now();
        for (quand, part) in [(Quand::Toujours, 1.0), (Quand::Jamais, 0.0)] {
            let mut p = Presence::de(quand);
            assert_eq!(p.opacite(), part);
            p.voir("a", vue(0.0), true, t);
            p.voir("a", vue(9.0), true, t);
            p.eveiller(t);
            for apres in [0, 1100, 5000] {
                p.voir("a", vue(9.0), true, t + ms(apres));
                assert_eq!(
                    (p.opacite(), p.attente(t + ms(apres))),
                    (part, Attente::Rien)
                );
            }
        }
    }

    /// **Quand tout ne se voit pas** : là, sans s'effacer, tant que quelque chose est dehors ; puis elle s'en va comme les autres.
    #[test]
    fn minicarte_725_elle_ne_redit_pas_l_ecran() {
        let t = Instant::now();
        let mut p = Presence::nouvelle(Some(Quand::ToutNeSeVoitPas), false);
        p.voir("a", vue(0.0), false, t);
        p.voir("a", vue(5.0), false, t + ms(10));
        assert_eq!((p.opacite(), p.tient()), (0.0, false), "tout se voit");
        p.voir("a", vue(6.0), true, t + ms(20));
        p.voir("a", vue(6.0), true, t + ms(9000));
        assert_eq!((p.opacite(), p.tient()), (1.0, true), "elle reste");
        assert_eq!(p.attente(t + ms(9000)), Attente::Rien);
        p.voir("a", vue(7.0), false, t + ms(9010));
        assert_eq!(
            (p.opacite(), p.tient()),
            (1.0, false),
            "le temps d'un doigt"
        );
        assert_eq!(p.attente(t + ms(9010)), Attente::Dort(1001));
        p.voir("a", vue(8.0), false, t + ms(10_100));
        assert!((0.1..0.9).contains(&p.opacite()), "{}", p.opacite());
        p.voir("a", vue(8.0), false, t + ms(10_500));
        assert_eq!(p.attente(t + ms(10_500)), Attente::Rien);
        assert_eq!(p.opacite(), 0.0);
    }

    /// Au téléphone, elle ne fait que passer : bouger, et qu'il reste à voir ailleurs.
    #[test]
    fn minicarte_725_au_telephone_elle_ne_fait_que_passer() {
        let t = Instant::now();
        let mut p = Presence::nouvelle(Some(Quand::ToutNeSeVoitPas), true);
        p.voir("a", vue(0.0), true, t);
        assert_eq!(p.opacite(), 0.0, "rien n'a bougé");
        p.voir("a", vue(1.0), false, t + ms(10));
        assert_eq!(p.opacite(), 0.0, "tout se voit");
        p.voir("a", vue(2.0), true, t + ms(20));
        assert_eq!((p.opacite(), p.tient()), (1.0, false));
        p.voir("a", vue(2.0), true, t + ms(2000));
        assert_eq!(p.opacite(), 0.0);
    }

    /// **Son choix reste au-dessus** : l'interface neuve ne décide que pour qui n'a rien choisi.
    #[test]
    fn minicarte_725_son_choix_reste_au_dessus() {
        for (choix, ancienne, neuve) in [
            (None, Quand::Toujours, Quand::ToutNeSeVoitPas),
            (Some(Quand::Toujours), Quand::Toujours, Quand::Toujours),
            (Some(Quand::Jamais), Quand::Jamais, Quand::Jamais),
        ] {
            let mut p = Presence::nouvelle(choix, false);
            assert_eq!(p.quand(), ancienne);
            p.neuve = true;
            assert_eq!(p.quand(), neuve);
        }
        assert_eq!(Quand::d_origine(true, false), Quand::QuandCaBouge);
    }
}
