//! **« Restaurer ce nœud »** (fiche 571) : tant que la réglette est à un nœud, le bouton ambre ne rend que lui. La ligne dessous dit ce
//! qui revient, ou pourquoi rien ne revient ; « Tout le document » est à côté.

use super::{TempsUi, WidgetRect};
use crate::dock::paint::{Brush, ButtonLook};
use crate::typography::Face;
use glucose_core::store::{Quoi, Rendu, RienARendre};
use tiny_skia::PixmapMut;

/// Ce que cette ligne ajoute à la hauteur du panneau.
pub(super) const HAUTEUR: f32 = 28.0;
/// Le corps de la phrase.
pub(super) const CORPS: f32 = 9.5;

/// La ligne sous les boutons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LigneDuNoeud {
    pub phrase: WidgetRect,
    pub tout: WidgetRect,
}

impl TempsUi {
    /// On regarde l'un des états de ce nœud : le bouton est à lui.
    pub(super) fn restaure_un_noeud(&self) -> bool {
        self.regarde.is_some() && self.du_noeud().is_some()
    }

    /// Le bouton ambre a quelque chose à rendre. À tout le document, dès qu'on sait ce que les autres y perdraient.
    pub(super) fn bouton_ambre(&self) -> bool {
        match self.restaure_un_noeud() {
            true => matches!(self.ce_qu_il_rendrait(), Some(Ok(_))),
            false => !self.lit_encore(),
        }
    }

    /// Le clic donnerait à lire à tous ce qui n'était que pour soi, ou retirerait à d'autres ce qu'ils ont fait.
    pub(super) fn pour_tous(&self) -> bool {
        self.retire_aux_autres()
            || self.restaure_un_noeud()
                && matches!(self.ce_qu_il_rendrait(), Some(Ok(r)) if r.pour_tous)
    }

    fn ce_qu_il_rendrait(&self) -> Option<Result<Rendu, RienARendre>> {
        self.noeud.as_ref()?.rendu
    }
}

/// Où elle se pose, sous des boutons qui finissent à `y`.
pub(super) fn ligne(
    ui: &TempsUi,
    (x, y, largeur): (f32, f32, f32),
    s: f32,
) -> Option<LigneDuNoeud> {
    let bouton = 104.0 * s;
    ui.restaure_un_noeud().then(|| LigneDuNoeud {
        phrase: WidgetRect::new(x, y + 6.0 * s, largeur - bouton - 6.0 * s, 20.0 * s),
        tout: WidgetRect::new(x + largeur - bouton, y + 6.0 * s, bouton, 20.0 * s),
    })
}

/// Ce que fera le clic, en quelques mots ; vrai si d'autres liront ce qui n'était que pour soi.
pub(super) fn en_mots(rendu: Result<Rendu, RienARendre>) -> (&'static str, bool) {
    let quoi = match rendu {
        Ok(Rendu {
            pour_tous: true, ..
        }) => return ("Écrit pour toi : tous le liront", true),
        Ok(Rendu { quoi, .. }) => quoi,
        Err(RienARendre::PasLa) => return ("Il n'était pas là", false),
        Err(RienARendre::Pareil) => return ("Il est déjà ainsi", false),
        Err(RienARendre::CadreSeul) => return ("Seul son cadre a changé", false),
        Err(RienARendre::TableauParti) => return ("Son tableau n'existe plus", false),
        Err(RienARendre::BoutParti) => return ("Ce qu'elle reliait n'est plus là", false),
    };
    let phrase = match quoi {
        Quoi::Contenu => "Son contenu revient, pas sa place",
        Quoi::Place => "Sa place et sa taille reviennent",
        Quoi::Retour { copie: false } => "Effacé : il revient où il était",
        Quoi::Retour { copie: true } => "Il revient en copie",
    };
    (phrase, false)
}

pub(super) fn peindre(pixmap: &mut PixmapMut, brush: &Brush, l: LigneDuNoeud, ui: &TempsUi) {
    brush.button(
        pixmap,
        l.tout,
        "Tout le document",
        CORPS,
        ButtonLook::default(),
    );
    let Some(rendu) = ui.ce_qu_il_rendrait() else {
        return;
    };
    let (phrase, attention) = en_mots(rendu);
    let couleur = if attention {
        brush.theme.danger
    } else {
        brush.theme.text_secondary
    };
    let (_, haut) = brush
        .typo
        .measure_text(phrase, brush.px(CORPS), Face::Regular);
    let at = (l.phrase.x, l.phrase.y + (l.phrase.h - haut) / 2.0);
    brush.text(pixmap, phrase, at, CORPS, couleur, Face::Regular);
}

#[cfg(test)]
#[path = "rendre_tests.rs"]
mod tests;
