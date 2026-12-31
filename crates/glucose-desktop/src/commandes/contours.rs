//! **Les commandes du contour et du halo** (CONTOUR-1, fiche 709) : leur identifiant, et ce que la palette en dit — la forme, puis ce
//! qu'elle veut dire. La barre de couleur les porte aussi ([`crate::ui::couleurs`]).

use glucose_core::store::Entourage;
use glucose_core::types::Contour;

/// Chacune, dans l'ordre de la palette.
pub(super) const TOUS: [Entourage; 7] = [
    Entourage::Contour(Contour::Rond),
    Entourage::Contour(Contour::Carre),
    Entourage::Contour(Contour::Pointille),
    Entourage::Contour(Contour::Nu),
    Entourage::Libre,
    Entourage::Halo(true),
    Entourage::Halo(false),
];

pub(super) fn id(voulu: Entourage) -> &'static str {
    match voulu {
        Entourage::Contour(Contour::Rond) => "contour.rond",
        Entourage::Contour(Contour::Carre) => "contour.carre",
        Entourage::Contour(Contour::Pointille) => "contour.pointille",
        Entourage::Contour(Contour::Nu) => "contour.nu",
        Entourage::Libre => "contour.libre",
        Entourage::Halo(true) => "halo.allumer",
        Entourage::Halo(false) => "halo.eteindre",
    }
}

pub(super) fn nom(voulu: Entourage) -> &'static str {
    match voulu {
        Entourage::Contour(Contour::Rond) => "Contour : rond, je dis",
        Entourage::Contour(Contour::Carre) => "Contour : carré, un fait",
        Entourage::Contour(Contour::Pointille) => "Contour : pointillé, je glisse ça",
        Entourage::Contour(Contour::Nu) => "Contour : nu, rien autour",
        Entourage::Libre => "Contour : aucun choix, comme les autres textes",
        Entourage::Halo(true) => "Halo : l'allumer autour du texte",
        Entourage::Halo(false) => "Halo : l'éteindre autour du texte",
    }
}
