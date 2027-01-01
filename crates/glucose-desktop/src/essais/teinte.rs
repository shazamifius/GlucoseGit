//! **La couleur de la fenêtre allumée, telle qu'on la choisit** (fiche 731) : le prisme en a plusieurs, et l'on peut
//! n'en vouloir qu'une. Ce qu'elle fait à l'écran est dans `renderer/essais/fenetre.rs`.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Teinte {
    /// Bleu d'un côté, orange de l'autre : un verre sépare les couleurs.
    #[default]
    Prisme,
    /// Celle du bloc, ou de son sujet.
    Une,
    Blanche,
}

impl Teinte {
    pub const TOUTES: [Self; 3] = [Self::Prisme, Self::Une, Self::Blanche];

    /// Son nom dans le fichier : il ne change jamais, même si le mot montré change.
    fn nom(self) -> &'static str {
        match self {
            Self::Prisme => "prisme",
            Self::Une => "une-couleur",
            Self::Blanche => "presque-blanche",
        }
    }

    /// Le mot, et la phrase qui dit ce qu'on verra.
    pub fn dit(self) -> (&'static str, &'static str) {
        match self {
            Self::Prisme => (
                "Prisme",
                "Bleue d'un côté, orange de l'autre, comme à travers du verre.",
            ),
            Self::Une => (
                "Une couleur",
                "Celle du texte ou de son sujet ; violette s'il n'en a pas.",
            ),
            Self::Blanche => ("Presque blanche", "Une lumière pâle, sans autre couleur."),
        }
    }

    pub(super) fn ligne(self) -> String {
        format!("teinte {}\n", self.nom())
    }

    /// Ce que le fichier dit ; le prisme s'il n'en dit rien, ou un nom d'une autre version.
    pub(super) fn lire(texte: &str) -> Self {
        let dit = |t: &Self| texte.lines().any(|l| l.trim() == t.ligne().trim());
        Self::TOUTES.into_iter().find(dit).unwrap_or_default()
    }
}
