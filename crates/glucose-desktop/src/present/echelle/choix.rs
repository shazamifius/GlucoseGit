//! **Le moteur que l'utilisateur choisit** (🐞 366), et le chemin du retour.
//!
//! Un mauvais choix ne doit enfermer personne dehors : un moteur peut s'ouvrir, présenter ses images, et ne rien montrer. Glucose
//! ne le voit pas, et le bouton du retour non plus ne se voit pas. Un moteur choisi n'est donc d'abord qu'**à l'essai** : seul
//! « Garder », touché à l'écran, le retient. Sans ce geste, l'ouverture suivante reprend l'ordre de Glucose. Aucune minuterie.
//!
//! Gardé, il peut encore cesser de marcher, avec un pilote neuf : s'il n'a montré aucune image, qu'il soit tombé ou qu'on ait
//! fermé Glucose, il est écarté et le choix s'oublie.

use super::{avec_l_echelle, Echelle, Habitee};

/// Où en est le choix.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Choix {
    /// L'ordre de Glucose.
    #[default]
    Aucun,
    /// À essayer à l'ouverture suivante, où cette fenêtre-ci ne peut pas changer de moteur.
    Promis(String),
    /// Il dessine, et rien ne l'a encore retenu : ce n'est écrit nulle part.
    Essai(String),
    /// « Garder » : il s'ouvre le premier, chaque fois.
    Garde(String),
}

impl Choix {
    /// Celui qui passe devant les autres à l'ouverture.
    pub fn devant(&self) -> Option<&str> {
        match self {
            Self::Essai(m) | Self::Garde(m) => Some(m),
            Self::Aucun | Self::Promis(_) => None,
        }
    }

    /// Ce qu'il dit de ce moteur : le choix d'un autre n'en dit rien.
    pub fn pour(self, moteur: &str) -> Self {
        match &self {
            Self::Promis(m) | Self::Essai(m) | Self::Garde(m) if m == moteur => self,
            _ => Self::Aucun,
        }
    }

    /// Sa ligne dans le fichier.
    pub(super) fn ligne(&self) -> String {
        match self {
            Self::Aucun | Self::Essai(_) => String::new(),
            Self::Promis(m) => format!("promis={m}\n"),
            Self::Garde(m) => format!("garde={m}\n"),
        }
    }

    /// Ce que le fichier disait, à l'ouverture suivante : une promesse s'y tient, une seule fois.
    pub(super) fn relire(promis: Option<String>, garde: Option<String>) -> Self {
        promis
            .map(Self::Essai)
            .or(garde.map(Self::Garde))
            .unwrap_or_default()
    }
}

impl Echelle {
    /// **Ceux qui restent, dans l'ordre où les essayer** : le choisi d'abord, sans ceux qui sont tombés.
    pub fn ranger<T>(
        &self,
        moteurs: impl Iterator<Item = (T, &'static str)>,
    ) -> Vec<(T, &'static str)> {
        let mut permis: Vec<_> = moteurs.filter(|(_, nom)| self.permet(nom)).collect();
        permis.sort_by_key(|(_, nom)| self.choix.devant() != Some(*nom));
        permis
    }

    /// Le moteur qui s'ouvre est-il là parce que l'utilisateur l'a choisi ?
    pub(super) fn ouvre_le_choisi(&self) -> bool {
        self.ouverture.is_some() && self.ouverture.as_deref() == self.choix.devant()
    }

    /// Ce moteur ne convient pas ici : il ne s'essaie plus, et ne se propose plus, jusqu'à une version neuve.
    pub(super) fn ecarter(&mut self, moteur: &str) {
        if self.permet(moteur) {
            self.tombes.push(moteur.to_string());
        }
        if self.choix.devant() == Some(moteur) {
            self.choix = Choix::Aucun;
        }
    }
}

impl Habitee {
    pub(super) fn choisir(&mut self, choix: Choix) {
        self.echelle.choix = choix;
        self.retenir();
    }

    pub(super) fn garder(&mut self) {
        if let Choix::Essai(m) = &self.echelle.choix {
            self.choisir(Choix::Garde(m.clone()));
        }
    }

    /// **Glucose se ferme avant la première image.** L'ordre de Glucose n'y est pour rien. Le moteur choisi, si : on a peut-être
    /// fermé une fenêtre vide. Son nom reste écrit, et l'ouverture suivante s'en passe.
    pub(super) fn fermer(&mut self) {
        if !self.echelle.ouvre_le_choisi() {
            self.survecu();
        }
    }
}

/// Retient ce choix. Un essai ne s'écrit pas : l'ouverture suivante l'a oublié.
pub fn choisir(choix: Choix) {
    avec_l_echelle(|e| e.choisir(choix));
}

/// « Garder » : l'essai devient le choix de chaque ouverture.
pub fn garder() {
    avec_l_echelle(Habitee::garder);
}

/// Où en est le choix.
pub fn actuel() -> Choix {
    let mut choix = Choix::Aucun;
    avec_l_echelle(|e| choix.clone_from(&e.echelle.choix));
    choix
}

/// Ce moteur ne sait pas dessiner Glucose ici : il ne se propose plus.
pub fn ecarter(moteur: &str) {
    avec_l_echelle(|e| {
        e.echelle.ecarter(moteur);
        e.retenir();
    });
}

/// Peut-il s'essayer ici ?
pub fn permet(moteur: &str) -> bool {
    let mut permis = true;
    avec_l_echelle(|e| permis = e.echelle.permet(moteur));
    permis
}
