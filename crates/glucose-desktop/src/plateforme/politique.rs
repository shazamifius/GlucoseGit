//! **Ce que l'administrateur de ce poste coupe** : une institution peut couper tout ce qui sort de Glucose,
//! et le verrouiller.
//!
//! **Une seule loi : ce que l'administrateur coupe, rien ne le rallume** — ni un réglage, ni une variable
//! d'environnement, qui ne sont pas lus ici. Il ne peut que couper : un accord reste à la personne.
//!
//! Le réglage vit là où seul un administrateur écrit : [`SOURCE`]. Une ligne par sortie, `partage=coupe`, ou
//! `tout=coupe`, qui vaut aussi pour une sortie qui n'existe pas encore. **Ce qui ne se comprend pas ferme tout** :
//! l'inverse laisserait sortir par une faute de frappe.
//!
//! **Une connexion ne peut pas oublier de demander** : les voies du réseau ne s'ouvrent qu'avec un [`Passe`], que seul
//! [`demander`] donne. Il se demande avant de chercher le nom du serveur : cette question sort déjà de la machine.

use std::fmt::Write as _;

#[cfg(windows)]
mod registre;

/// Où l'administrateur l'écrit.
#[cfg(windows)]
pub const SOURCE: &str = r"HKLM\Software\Policies\Glucose";
#[cfg(not(windows))]
pub const SOURCE: &str = "/etc/glucose/politique.txt";

/// La seule valeur qu'un réglage prend.
const COUPE: &str = "coupe";
/// Le nom qui les coupe tous.
const TOUT: &str = "tout";

/// **Par où quelque chose sort de Glucose**. Les adresses web qu'un `Ctrl` + clic ouvre n'en sont pas : c'est le
/// navigateur du poste qui y va.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sortie {
    MisesAJour,
    Journal,
    Partage,
    /// Les IA qui entrent par le relais, et la page où elles disent qui elles sont.
    IaDuNuage,
    IaDeGoogle,
    /// Les IA installées ici : rien ne passe par le réseau de Glucose, mais elles ont le leur.
    IaDuPoste,
    ImagesDuWeb,
    Plugins,
}

impl Sortie {
    pub const TOUTES: [Self; 8] = [
        Self::MisesAJour,
        Self::Journal,
        Self::Partage,
        Self::IaDuNuage,
        Self::IaDeGoogle,
        Self::IaDuPoste,
        Self::ImagesDuWeb,
        Self::Plugins,
    ];

    /// Son nom dans le réglage.
    pub fn nom(self) -> &'static str {
        match self {
            Self::MisesAJour => "mises-a-jour",
            Self::Journal => "journal",
            Self::Partage => "partage",
            Self::IaDuNuage => "ia-du-nuage",
            Self::IaDeGoogle => "ia-de-google",
            Self::IaDuPoste => "ia-du-poste",
            Self::ImagesDuWeb => "images-du-web",
            Self::Plugins => "plugins",
        }
    }

    /// Ce qu'elle est, pour qui lit l'interface.
    pub fn en_clair(self) -> &'static str {
        match self {
            Self::MisesAJour => "les mises à jour",
            Self::Journal => "le journal technique",
            Self::Partage => "le document partagé",
            Self::IaDuNuage => "les IA en ligne",
            Self::IaDeGoogle => "l'IA de Google",
            Self::IaDuPoste => "les IA de ce poste",
            Self::ImagesDuWeb => "les images du web",
            Self::Plugins => "les plugins",
        }
    }
}

/// **Ce que l'administrateur a décidé** pour ce poste.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Politique {
    tout: bool,
    coupees: Vec<Sortie>,
    /// Pourquoi le réglage ne se comprend pas : tout est coupé.
    faute: Option<String>,
}

impl Politique {
    /// **Lit le réglage** : une ligne par sortie ; `#` ouvre un commentaire.
    pub fn lire(texte: &str) -> Self {
        let mut lue = Self::default();
        for (i, ligne) in texte.trim_start_matches('\u{feff}').lines().enumerate() {
            let ligne = ligne.trim();
            if ligne.is_empty() || ligne.starts_with('#') {
                continue;
            }
            let regle = ligne.split_once('=').map(|(n, v)| (n.trim(), v.trim()));
            match regle {
                Some((TOUT, COUPE)) => lue.tout = true,
                Some((nom, COUPE)) => match Sortie::TOUTES.into_iter().find(|s| s.nom() == nom) {
                    Some(s) => lue.coupees.push(s),
                    None => {
                        return Self::fautive(format!("ligne {}, « {nom} » n'existe pas", i + 1))
                    }
                },
                _ => {
                    return Self::fautive(format!(
                        "ligne {}, « {ligne} » ne se comprend pas",
                        i + 1
                    ))
                }
            }
        }
        if !lue.tout && lue.coupees.is_empty() {
            return Self::fautive("il ne dit rien".into());
        }
        lue
    }

    /// Un réglage qui ne se comprend pas : tout est coupé.
    fn fautive(faute: String) -> Self {
        Self {
            tout: true,
            coupees: Vec::new(),
            faute: Some(faute),
        }
    }

    /// **Cette sortie est-elle coupée ?**
    pub fn coupe(&self, sortie: Sortie) -> bool {
        self.tout || self.coupees.contains(&sortie)
    }

    /// L'administrateur a-t-il réglé ce poste ?
    pub fn est_posee(&self) -> bool {
        self.tout || !self.coupees.is_empty()
    }

    /// Ce que l'interface dit d'une sortie coupée.
    pub fn raison(&self) -> String {
        match &self.faute {
            None => "coupé par ton organisation".into(),
            Some(f) => format!("coupé : le réglage de ton organisation est illisible ({f})"),
        }
    }

    /// **« Ce poste est géré »**, et ce qui est coupé ; rien sur un poste que personne ne règle.
    pub fn annonce(&self) -> Option<String> {
        if let Some(f) = &self.faute {
            return Some(format!(
                "Ce poste est géré par ton organisation, mais son réglage est illisible ({f}) : tout ce qui sort de \
                 Glucose est coupé. À corriger dans {SOURCE}."
            ));
        }
        let quoi = if self.tout {
            "tout ce qui sort de Glucose".to_string()
        } else {
            let noms = Sortie::TOUTES.into_iter().filter(|s| self.coupe(*s));
            noms.map(Sortie::en_clair).collect::<Vec<_>>().join(", ")
        };
        self.est_posee()
            .then(|| format!("Ce poste est géré par ton organisation. Coupé : {quoi}."))
    }

    /// **`glucose politique`** : chaque sortie, son état, et d'où il vient.
    pub fn compte_rendu(&self) -> String {
        let mut texte = match (&self.faute, self.est_posee()) {
            (Some(f), _) => format!("{SOURCE} : illisible, donc tout est coupé ({f})\n"),
            (None, true) => format!("{SOURCE} : lu\n"),
            (None, false) => format!("{SOURCE} : absent, rien n'est coupé\n"),
        };
        for s in Sortie::TOUTES {
            let etat = if self.coupe(s) { "coupe" } else { "permis" };
            let _ = writeln!(texte, "{:<14} {etat}", s.nom());
        }
        texte
    }

    /// **Ce que l'administrateur a écrit sur ce poste**. Seule l'absence du réglage laisse tout ouvert.
    #[cfg_attr(test, allow(dead_code))]
    fn du_systeme() -> Self {
        #[cfg(windows)]
        let lu = registre::lire();
        #[cfg(not(windows))]
        let lu = lire_le_fichier(std::path::Path::new(SOURCE));
        Self::de(lu)
    }

    fn de(lu: Result<Option<String>, String>) -> Self {
        match lu {
            Ok(None) => Self::default(),
            Ok(Some(texte)) => Self::lire(&texte),
            Err(e) => Self::fautive(e),
        }
    }
}

/// Le texte de ce fichier ; rien s'il n'existe pas. Un lien qui ne mène nulle part existe.
#[cfg(not(windows))]
fn lire_le_fichier(chemin: &std::path::Path) -> Result<Option<String>, String> {
    use std::io::ErrorKind::NotFound;
    match std::fs::symlink_metadata(chemin) {
        Err(e) if e.kind() == NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(_) => {}
    }
    std::fs::read_to_string(chemin)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// **La politique de ce poste**, lue une fois : un changement vaut au lancement suivant.
#[cfg(not(test))]
pub fn du_poste() -> std::sync::Arc<Politique> {
    static LUE: std::sync::OnceLock<std::sync::Arc<Politique>> = std::sync::OnceLock::new();
    LUE.get_or_init(|| Politique::du_systeme().into()).clone()
}

/// En épreuve, celle que l'épreuve joue sur ce fil ([`tests::jouer`]), jamais celle de la machine.
#[cfg(test)]
pub fn du_poste() -> std::sync::Arc<Politique> {
    tests::JOUEE.with(|p| p.borrow().clone())
}

/// Cette sortie est-elle coupée sur ce poste ?
pub fn coupe(sortie: Sortie) -> bool {
    du_poste().coupe(sortie)
}

/// **Le droit de sortir**, une fois : seul [`demander`] en donne.
#[derive(Debug)]
pub struct Passe(Sortie);

impl Passe {
    /// **Le nom sous lequel Glucose se présente** : celui d'un navigateur pour une image du web, le sien partout ailleurs.
    pub fn nom_de_client(&self) -> &'static str {
        match self.0 {
            Sortie::ImagesDuWeb => super::NAVIGATEUR,
            _ => "Glucose",
        }
    }
}

/// **Demande à sortir** : un passe, ou la raison du refus.
pub fn demander(sortie: Sortie) -> Result<Passe, String> {
    let politique = du_poste();
    if politique.coupe(sortie) {
        return Err(politique.raison());
    }
    Ok(Passe(sortie))
}

#[cfg(test)]
pub(crate) mod tests;
