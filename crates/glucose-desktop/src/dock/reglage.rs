//! **Un bouton d'un tiroir, et sa commande** (fiche 744) : Trier, le Timer, la planche d'images. Le clic demande, l'application fait : un seul
//! chemin pour la main, la palette et une touche. Les trois nombres de Trier se tapent ou se glissent ([`super::champ`]) ; les planches à
//! poser sont celles du document : ni les uns ni les autres ne sont des commandes.

use super::{DockManager, LayoutMode, SortType, TabId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reglage {
    Tri(SortType),
    Disposition(LayoutMode),
    /// « Appliquer » : ranger les photos avec ce qui est choisi.
    Trier,
    /// Lancer le minuteur, ou le mettre en pause.
    Minuteur,
    MinuteurAZero,
    /// Une durée, en secondes.
    Duree(u32),
    RetirerLaPlanche,
}

use LayoutMode as L;
use Reglage as R;
use SortType as S;

/// Chacun, son identifiant et son nom, dans l'ordre de la palette.
pub static TOUS: [(Reglage, &str, &str); 24] = [
    (R::Trier, "trier.appliquer", "Trier les photos : appliquer"),
    (
        R::Tri(S::None),
        "tri.actuel",
        "Trier les photos : ordre actuel",
    ),
    (
        R::Tri(S::Color),
        "tri.couleur",
        "Trier les photos : par couleur",
    ),
    (
        R::Tri(S::SizeDesc),
        "tri.grand-petit",
        "Trier les photos : de la plus grande à la plus petite",
    ),
    (
        R::Tri(S::SizeAsc),
        "tri.petit-grand",
        "Trier les photos : de la plus petite à la plus grande",
    ),
    (
        R::Tri(S::RatioPort),
        "tri.portrait",
        "Trier les photos : portraits d'abord",
    ),
    (
        R::Tri(S::RatioLand),
        "tri.paysage",
        "Trier les photos : paysages d'abord",
    ),
    (
        R::Tri(S::LumAsc),
        "tri.sombre-clair",
        "Trier les photos : de la plus sombre à la plus claire",
    ),
    (
        R::Tri(S::LumDesc),
        "tri.clair-sombre",
        "Trier les photos : de la plus claire à la plus sombre",
    ),
    (R::Tri(S::Name), "tri.nom", "Trier les photos : par nom"),
    (
        R::Tri(S::Added),
        "tri.ajout",
        "Trier les photos : par ordre d'ajout",
    ),
    (
        R::Tri(S::Path),
        "tri.dossier",
        "Trier les photos : par dossier",
    ),
    (
        R::Tri(S::Random),
        "tri.hasard",
        "Trier les photos : au hasard",
    ),
    (
        R::Disposition(L::Compact),
        "disposition.compacte",
        "Photos en rangées compactes",
    ),
    (
        R::Disposition(L::Masonry),
        "disposition.colonnes",
        "Photos en colonnes (Masonry)",
    ),
    (
        R::Disposition(L::Grid),
        "disposition.grille",
        "Photos en grille alignée",
    ),
    (
        R::Disposition(L::SameHeight),
        "disposition.meme-hauteur",
        "Photos à la même hauteur",
    ),
    (
        R::Disposition(L::BySlot),
        "disposition.planche",
        "Photos par planche d'images",
    ),
    (
        R::Minuteur,
        "timer.lancer",
        "Timer : démarrer, ou mettre en pause",
    ),
    (R::MinuteurAZero, "timer.a-zero", "Timer : remettre à zéro"),
    (R::Duree(25 * 60), "timer.25", "Timer : 25 minutes"),
    (R::Duree(15 * 60), "timer.15", "Timer : 15 minutes"),
    (R::Duree(5 * 60), "timer.5", "Timer : 5 minutes"),
    (
        R::RetirerLaPlanche,
        "planche.retirer",
        "Retirer la planche d'images",
    ),
];

impl Reglage {
    /// Son identifiant et son nom.
    pub fn ligne(self) -> (&'static str, &'static str) {
        (TOUS.iter().find(|(r, ..)| *r == self)).map_or(("", ""), |(_, id, nom)| (id, nom))
    }

    /// Change-t-il le document ? Les autres ne changent que leur tiroir.
    pub fn ecrit(self) -> bool {
        matches!(self, R::Trier | R::RetirerLaPlanche)
    }

    /// Le tiroir où son effet se lit : demandé par son nom, il s'ouvre, sinon rien ne se verrait.
    fn tiroir(self) -> Option<TabId> {
        match self {
            R::Tri(_) | R::Disposition(_) => Some(TabId::Organize),
            R::Minuteur | R::MinuteurAZero | R::Duree(_) => Some(TabId::Pomodoro),
            R::Trier | R::RetirerLaPlanche => None,
        }
    }
}

impl DockManager {
    /// **Règle ce qui n'est que dans un tiroir**, et montre ce tiroir. Ce qui change le document est à l'application.
    pub fn regler(&mut self, reglage: Reglage) {
        match reglage {
            R::Tri(tri) => self.organize.sort_by = tri,
            R::Disposition(mode) => self.organize.layout = mode,
            R::Minuteur => self.pomodoro.toggle(),
            R::MinuteurAZero => self.pomodoro.reset(),
            R::Duree(secondes) => self.pomodoro.set_duration(secondes),
            R::Trier | R::RetirerLaPlanche => {}
        }
        if let Some(tiroir) = reglage.tiroir().filter(|t| !self.is_open(*t)) {
            self.toggle_tab(tiroir);
        }
    }
}
