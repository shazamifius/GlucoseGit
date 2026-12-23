//! **L'écran que le bas de l'interface peut occuper, et ce qui y tient déjà** (fiche 455).
//!
//! Les barres d'une sélection et les messages évitent la minicarte ([`super::bas::poser`]) ; la
//! minicarte a la taille que l'utilisateur lui donne. Les deux voyagent donc ensemble : qui
//! reçoit un [`Visible`] sait où finit l'écran **et** où est la minicarte, sans pouvoir oublier
//! l'une en passant l'autre.
//!
//! **Le clavier du téléphone voyage avec eux** (🐞 267, fiche 530) : sorti, il tient le bas de
//! l'écran à lui seul. Les barres d'une sélection et la minicarte montaient au-dessus de lui, et
//! ne laissaient voir du texte qu'on écrit qu'une bande étroite. Elles s'effacent tant qu'il est
//! là, et reviennent quand il rentre : aucun bouton n'est perdu, le geste retour les rend.

use super::minimap::taille::Taille;
use super::UiState;

/// L'écran visible, en pixels, et la taille choisie de la minicarte qui en tient le coin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visible {
    pub w: f32,
    pub h: f32,
    pub minicarte: Taille,
    /// Le clavier du téléphone est sorti : ni barre de sélection, ni minicarte.
    pub clavier: bool,
}

impl Visible {
    /// Largeur et hauteur seules, pour ce qui n'évite pas la minicarte (une question, le clavier).
    pub fn cotes(self) -> (f32, f32) {
        (self.w, self.h)
    }

    /// Un écran nu, la minicarte à sa taille d'origine — pour les épreuves.
    #[cfg(test)]
    pub fn nu((w, h): (f32, f32)) -> Self {
        Self {
            w,
            h,
            minicarte: Taille::default(),
            clavier: false,
        }
    }
}

impl UiState {
    /// **L'écran que le bas de l'interface peut occuper** (BORD-1) : sans la navigation du
    /// système — en bas, ou à droite d'un téléphone couché —, ni le clavier quand il est sorti.
    /// Le message, la question, les barres du bas et la minimap s'y posent ; le canevas, lui, va
    /// jusqu'au bord. Son coin bas-droit est celui de la minimap ([`super::minimap::emprise`]) : la
    /// marge de droite manquait ici, et les barres du bas n'auraient pas su où elle est.
    #[inline]
    pub fn ecran_visible(&self, (w, h): (f32, f32)) -> Visible {
        Visible {
            w: w - self.marges.droite,
            h: h - self.sous(),
            minicarte: self.taille_minicarte,
            clavier: self.marges.clavier > 0.0,
        }
    }

    /// **Ce que le bas de l'écran cache** : la navigation du système ou son clavier, et la frise
    /// chronologique quand elle est ouverte — une bande du bas, comme le clavier (FRISE-1). La seule
    /// source de cette grandeur : l'écran visible, la minimap et ses gestes la lisent.
    #[inline]
    pub fn sous(&self) -> f32 {
        let frise = self.frise.is_some() && !self.sans_interface();
        self.marges.sous()
            + if frise {
                super::frise::prise_au_bas(self.scale())
            } else {
                0.0
            }
    }

    /// **L'écran que le système laisse voir**, sans la frise : celui où elle se pose.
    #[inline]
    pub fn ecran_du_systeme(&self, (w, h): (f32, f32)) -> (f32, f32) {
        (w - self.marges.droite, h - self.marges.sous())
    }
}
