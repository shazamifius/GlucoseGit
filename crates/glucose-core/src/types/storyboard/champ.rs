//! **Les champs d'un storyboard, et la bande sous chaque case** (fiche 209 ; sa réponse du
//! 15/10, fiche 71 : « les champs (dialogue, action, notes) sous chaque case : oui »).
//!
//! # Ce que font Storyboarder et Boords
//!
//! Storyboarder imprime, sous l'image de chaque case, le dialogue, l'action et les notes, chacun
//! qu'on montre ou non (`enableDialogue`, `enableAction`, `enableNotes`,
//! `src/js/exporters/pdf/generate.js`), coupés à leur place. Boords montre ou cache chaque champ
//! d'un storyboard (Settings → Storyboard). Ici aussi, **chaque champ dit s'il s'écrit sous les
//! cases** ([`Champ::sous_les_cases`]) : un réglage du storyboard, le même pour toutes ses cases.
//!
//! # La bande est une pile de rangées
//!
//! La description a toujours sa rangée, de [`DESCRIPTION`] de haut ; **chaque champ montré en
//! ajoute une, de la même hauteur**, dans l'ordre des champs ([`Storyboard::textes_sous_les_cases`]).
//! Aucune autre mesure : la bande vaut une rangée par texte ([`Storyboard::bande`]), et la même
//! loi dit au dessin où s'écrit chaque texte et au clic lequel est sous la main
//! ([`Storyboard::texte_sous_le_cadre`]). Un champ vide garde sa rangée : une planche imprimée
//! est un formulaire, et toutes les cases d'une grille gardent le même pas.

use super::{Storyboard, StoryboardPanel, DESCRIPTION};
use crate::types::Board;

/// **Un champ du storyboard** : son nom, et s'il s'écrit sous les cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Champ {
    pub nom: String,
    /// Sa rangée dans la bande de chaque case — caché à la naissance : la bande d'un storyboard
    /// neuf est celle de Glucose Tauri.
    pub sous_les_cases: bool,
}

impl Champ {
    /// Un champ de ce nom, caché sous les cases.
    pub fn nomme(nom: impl Into<String>) -> Self {
        Self {
            nom: nom.into(),
            sous_les_cases: false,
        }
    }
}

/// **Un texte d'une case** : sa description — la légende sous son cadre —, ou l'un des champs
/// du storyboard, par son rang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texte {
    Description,
    Champ(usize),
}

impl Texte {
    /// Ce que la case dit à ce texte.
    pub fn lire(self, case: &StoryboardPanel) -> &str {
        match self {
            Self::Description => &case.description,
            Self::Champ(rang) => case.texte(rang),
        }
    }
}

impl Storyboard {
    /// **Les textes de la bande, de haut en bas** : la description, puis chaque champ montré
    /// sous les cases, dans l'ordre des champs.
    pub fn textes_sous_les_cases(&self) -> impl Iterator<Item = Texte> + '_ {
        let champs = self.champs.iter().enumerate();
        std::iter::once(Texte::Description)
            .chain(champs.filter_map(|(rang, c)| c.sous_les_cases.then_some(Texte::Champ(rang))))
    }

    /// **La hauteur de la bande sous chacune de ses cases** : une rangée par texte.
    pub fn bande(&self) -> f64 {
        DESCRIPTION * self.textes_sous_les_cases().count() as f64
    }

    /// **Le texte de la bande à `dy` sous le cadre** — aucun hors de la bande.
    pub fn texte_sous_le_cadre(&self, dy: f64) -> Option<Texte> {
        if !(0.0..=self.bande()).contains(&dy) {
            return None;
        }
        let rangee = ((dy / DESCRIPTION) as usize).min(self.textes_sous_les_cases().count() - 1);
        self.textes_sous_les_cases().nth(rangee)
    }
}

impl Board {
    /// **La bande sous les cases de ce storyboard** — sans storyboard, celle d'un storyboard qui
    /// naît : la description seule, ses champs étant cachés ([`super::champs_de_naissance`]).
    pub fn bande_du_storyboard(&self, sb: Option<&str>) -> f64 {
        sb.and_then(|sb| self.storyboards.iter().find(|s| s.id == sb))
            .map_or(DESCRIPTION, Storyboard::bande)
    }

    /// **La bande sous cette case** : celle de son storyboard.
    pub fn bande_de_la_case(&self, case: &StoryboardPanel) -> f64 {
        self.bande_du_storyboard(Some(&case.storyboard))
    }
}
