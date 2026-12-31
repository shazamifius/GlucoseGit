//! **Le grain de la lumière, tel qu'on le choisit** (fiche 717) : quatre sortes, une force, une taille. Sa parole du 31/12 : *« je
//! suis très difficile à satisfaire pour le grain »*. Ce qu'il en fait à l'écran est dans `renderer/essais/grain.rs`.

/// D'où vient le grain, et ce qu'il fait à la lumière.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sorte {
    /// Celui de la première fenêtre (fiche 713) : des points clairs et sombres, jusque dans le noir.
    Pellicule,
    Doux,
    #[default]
    Franc,
    Poudre,
}

impl Sorte {
    pub const TOUTES: [Self; 4] = [Self::Franc, Self::Doux, Self::Poudre, Self::Pellicule];

    fn nom(self) -> &'static str {
        match self {
            Self::Pellicule => "pellicule",
            Self::Doux => "doux",
            Self::Franc => "franc",
            Self::Poudre => "poudre",
        }
    }

    /// Le mot, et la phrase qui dit ce qu'on verra.
    pub fn dit(self) -> (&'static str, &'static str) {
        match self {
            Self::Franc => ("Franc", "Les couleurs se défont en points nets."),
            Self::Doux => ("Doux", "Un grain qu'on devine à peine."),
            Self::Poudre => ("Poudre", "Du sable de couleur, qui déborde."),
            Self::Pellicule => ("Pellicule", "Des points jusque dans le noir."),
        }
    }

    /// De combien un point va chercher sa lumière à côté, en points d'écran ; combien sa clarté varie ; et combien ce qui brûle le
    /// perd.
    pub(crate) fn loi(self) -> [f32; 3] {
        match self {
            Self::Pellicule => [0.0, 1.1, 0.7],
            Self::Doux => [5.0, 0.28, 0.5],
            Self::Franc => [8.5, 0.45, 0.5],
            Self::Poudre => [17.0, 0.75, 0.5],
        }
    }
}

/// Trois crans : le deuxième est le nôtre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cran {
    Moins,
    #[default]
    Moyen,
    Plus,
}

impl Cran {
    const TOUS: [Self; 3] = [Self::Moins, Self::Moyen, Self::Plus];

    #[must_use]
    pub fn suivant(self) -> Self {
        Self::TOUS[(self as usize + 1) % 3]
    }

    fn lire(mot: &str) -> Self {
        let rang = mot.trim().parse().unwrap_or(1);
        Self::TOUS.get(rang).copied().unwrap_or_default()
    }
}

/// **Le grain choisi.**
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Grain {
    pub sorte: Sorte,
    pub force: Cran,
    pub taille: Cran,
}

impl Grain {
    pub fn dit_la_force(self) -> &'static str {
        ["légère", "moyenne", "forte"][self.force as usize]
    }

    pub fn dit_la_taille(self) -> &'static str {
        ["fine", "moyenne", "grosse"][self.taille as usize]
    }

    /// Ce que sa force multiplie.
    pub(crate) fn poids(self) -> f32 {
        [0.6, 1.0, 1.5][self.force as usize]
    }

    /// Le côté d'un grain, en points d'écran : 0,2 mm sur un téléphone, 0,3 sur un bureau, au cran du milieu.
    pub(crate) fn cote(self) -> f32 {
        [0.8, 1.25, 2.0][self.taille as usize]
    }

    /// Sa ligne dans le fichier : `grain franc 1 1`.
    pub(super) fn ligne(self) -> String {
        let (f, t) = (self.force as usize, self.taille as usize);
        format!("grain {} {f} {t}\n", self.sorte.nom())
    }

    /// Ce que le fichier dit ; le nôtre s'il n'en dit rien.
    pub(super) fn lire(texte: &str) -> Self {
        let Some(ligne) = texte.lines().find_map(|l| l.trim().strip_prefix("grain ")) else {
            return Self::default();
        };
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        let mot = |i: usize| mots.get(i).copied().unwrap_or_default();
        let sorte = Sorte::TOUTES.into_iter().find(|s| s.nom() == mot(0));
        Self {
            sorte: sorte.unwrap_or_default(),
            force: Cran::lire(mot(1)),
            taille: Cran::lire(mot(2)),
        }
    }
}
