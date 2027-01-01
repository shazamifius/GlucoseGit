//! **Les essais** (fiche 715) : ce qu'on allume pour voir ce que cela donne en vrai, éteint au départ.
//!
//! Un essai est un réglage de l'appareil : jamais dans le document, jamais chez les autres, jamais dans un export. Il ne voyage
//! que dans [`crate::params::SceneOverlay`], ce que l'écran seul ajoute à la scène. Éteint, il ne coûte rien et ne change pas un
//! pixel.

pub mod grain;
pub mod teinte;
pub mod trace;

/// La couche de couleurs du papier clair, posée sur celle de Glucose.
pub(crate) const PAPIER_CLAIR: &str = include_str!("../assets/themes/papier-clair.txt");

/// Un essai. La fenêtre les range à sa façon (`app/essais_reglage.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Essai {
    /// Une fenêtre éclairée derrière le bloc choisi (fiche 713).
    Fenetre,
    /// La couleur choisie d'un bloc, franche autour de lui (fiche 701, a).
    Franche,
    /// Un bloc de couleur éclaire ses voisins (fiche 701, c).
    Lampe,
    /// Où des textes effacés ont vécu (fiches 710 et 711).
    Feuille,
    /// Le fond en papier clair (fiche 710).
    Papier,
    /// Les sujets de chaque texte, en couleurs autour de lui (fiche 707).
    Couleurs,
}

impl Essai {
    pub const TOUS: [Self; 6] = [
        Self::Fenetre,
        Self::Franche,
        Self::Lampe,
        Self::Feuille,
        Self::Papier,
        Self::Couleurs,
    ];

    /// Son nom dans le fichier : il ne change jamais, même si le mot montré change.
    fn nom(self) -> &'static str {
        match self {
            Self::Fenetre => "fenetre",
            Self::Franche => "couleur-franche",
            Self::Lampe => "lampe",
            Self::Feuille => "feuille",
            Self::Papier => "papier-clair",
            Self::Couleurs => "couleurs",
        }
    }

    /// Le mot, et la phrase qui dit ce qu'on verra.
    pub fn dit(self) -> (&'static str, &'static str) {
        match self {
            Self::Fenetre => (
                "Fenêtre allumée",
                "Choisis un texte : une lumière s'allume derrière lui.",
            ),
            Self::Franche => (
                "Couleur franche",
                "La couleur choisie pour un texte brille fort autour de lui.",
            ),
            Self::Lampe => ("Lampe", "Un texte que tu as coloré éclaire ceux d'à côté."),
            Self::Feuille => (
                "La feuille se souvient",
                "Un texte effacé laisse une tache de couleur, qui pâlit avec les jours.",
            ),
            Self::Papier => (
                "Papier clair",
                "Le fond noir devient une feuille claire, et les boutons aussi.",
            ),
            Self::Couleurs => (
                "Toutes les couleurs",
                "Chaque texte brille de la couleur de son sujet, ou de sa membrane.",
            ),
        }
    }

    fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// **Ceux qui sont allumés**, le grain de leur lumière, et la couleur de la fenêtre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Essais {
    allumes: u32,
    pub grain: grain::Grain,
    pub teinte: teinte::Teinte,
}

impl Essais {
    pub fn a(self, essai: Essai) -> bool {
        self.allumes & essai.bit() != 0
    }

    /// En est-il un d'allumé ?
    pub fn un_seul(self) -> bool {
        self.allumes != 0
    }

    pub fn combien(self) -> u32 {
        self.allumes.count_ones()
    }

    /// En est-il un dont la lumière a du grain ?
    pub fn du_grain(self) -> bool {
        [
            Essai::Fenetre,
            Essai::Franche,
            Essai::Lampe,
            Essai::Feuille,
            Essai::Couleurs,
        ]
        .iter()
        .any(|e| self.a(*e))
    }

    /// Tous éteints ; le grain et la couleur choisis se retrouvent au prochain qu'on allume.
    #[must_use]
    pub fn eteints(self) -> Self {
        Self { allumes: 0, ..self }
    }

    /// Les mêmes, celui-ci basculé.
    #[must_use]
    pub fn basculer(self, essai: Essai) -> Self {
        Self {
            allumes: self.allumes ^ essai.bit(),
            ..self
        }
    }

    /// Ce que le fichier dit, un nom par ligne. Un nom d'une autre version se tait.
    pub fn lire(texte: &str) -> Self {
        let dit = |e: &Essai| texte.lines().any(|l| l.trim() == e.nom());
        Self {
            allumes: Essai::TOUS.iter().filter(|e| dit(e)).map(|e| e.bit()).sum(),
            grain: grain::Grain::lire(texte),
            teinte: teinte::Teinte::lire(texte),
        }
    }

    pub fn ecrire(self) -> String {
        let allumes = Essai::TOUS.iter().filter(|e| self.a(**e));
        let noms: String = allumes.map(|e| format!("{}\n", e.nom())).collect();
        noms + &self.grain.ligne() + &self.teinte.ligne()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn essais_715_le_fichier_rend_ce_qu_on_y_a_mis() {
        let mut essais = Essais::default();
        assert!(!essais.un_seul(), "tout est éteint au départ");
        for essai in Essai::TOUS {
            essais = essais.basculer(essai);
            assert!(essais.a(essai));
            for sorte in grain::Sorte::TOUTES {
                essais.grain.sorte = sorte;
                essais.grain.force = essais.grain.force.suivant();
                assert_eq!(Essais::lire(&essais.ecrire()), essais);
            }
            for teinte in teinte::Teinte::TOUTES {
                essais.teinte = teinte;
                assert_eq!(Essais::lire(&essais.ecrire()), essais);
            }
        }
        assert_eq!(Essais::lire("une-idee-d-ailleurs\nlampe\n").combien(), 1);
        assert_eq!(Essais::lire(""), Essais::default());
    }
}
