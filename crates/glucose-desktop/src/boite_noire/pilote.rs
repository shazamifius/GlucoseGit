//! **La version du pilote d'une carte graphique, en nombres seulement** (fiche 592, 🐞 366).
//!
//! Le pilote se décrit par une phrase libre (« Mesa 25.2.6 (git-…) », « 1.15@6133110 »). La boîte noire n'écrit aucun texte
//! venu de l'appareil : ce type n'en garde que la version, deux à quatre nombres et le numéro de fabrication qui suit un « @ ».
//! Une phrase sans version ainsi faite ne donne rien.

/// Ce qu'un pilote dit de sa version. Les zéros de tête se perdent : `580.95.05` s'écrit `580.95.5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pilote {
    nombres: [u32; 4],
    combien: usize,
    fabrication: Option<u32>,
}

impl Pilote {
    /// La version que dit ce pilote. OpenGL commence toujours la sienne par celle de la norme (« OpenGL ES 3.2 … ») : elle
    /// n'est pas celle du pilote. Sous DirectX, elle est dans l'autre champ.
    pub fn de(info: &wgpu::AdapterInfo) -> Option<Self> {
        let norme = usize::from(info.backend == wgpu::Backend::Gl);
        Self::lire(&info.driver_info, norme).or_else(|| Self::lire(&info.driver, 0))
    }

    /// La dernière version de cette phrase, les `passees` premières ne comptant pas.
    pub(super) fn lire(phrase: &str, passees: usize) -> Option<Self> {
        (phrase.split(|c: char| c.is_whitespace() || "(),;".contains(c)))
            .filter_map(Self::d_un_mot)
            .skip(passees)
            .last()
    }

    /// Un mot est une version s'il n'est que cela, un « v » devant ou une suite après un tiret mis à part.
    fn d_un_mot(mot: &str) -> Option<Self> {
        let mot = mot.trim_start_matches(['v', 'V', '@']);
        let mot = mot.split_once('-').map_or(mot, |(version, _)| version);
        let (version, fabrication) = match mot.split_once('@') {
            Some((version, n)) => (version, Some(nombre(n)?)),
            None => (mot, None),
        };
        let mut nombres = [0; 4];
        let mut combien = 0;
        for n in version.split('.') {
            *nombres.get_mut(combien)? = nombre(n)?;
            combien += 1;
        }
        (combien >= 2).then_some(Self {
            nombres,
            combien,
            fabrication,
        })
    }
}

/// Des chiffres et rien d'autre : `parse` seul accepterait un « + ».
fn nombre(n: &str) -> Option<u32> {
    let chiffres = n.bytes().all(|c| c.is_ascii_digit());
    n.parse().ok().filter(|_| chiffres)
}

impl std::fmt::Display for Pilote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, n) in self.nombres[..self.combien].iter().enumerate() {
            let point = if i == 0 { "" } else { "." };
            write!(f, "{point}{n}")?;
        }
        self.fabrication.map_or(Ok(()), |n| write!(f, "@{n}"))
    }
}

#[cfg(test)]
mod tests {
    use super::Pilote;

    fn lue(phrase: &str, passees: usize) -> Option<String> {
        Pilote::lire(phrase, passees).map(|p| p.to_string())
    }

    /// Les phrases de vrais pilotes : la version en sort, et rien d'autre.
    #[test]
    fn pilote_592_la_version_sort_seule_de_la_phrase() {
        for (phrase, passees, attendue) in [
            ("1.15@6133110", 0, Some("1.15@6133110")),
            ("Mesa 25.2.6 (git-0a1b2c3d4e)", 0, Some("25.2.6")),
            ("Mesa 26.0.0-devel (git-0a1b2c3d4e)", 0, Some("26.0.0")),
            ("580.95.05", 0, Some("580.95.5")),
            ("32.0.16.1074", 0, Some("32.0.16.1074")),
            ("OpenGL ES 3.2 build 1.15@6133110", 1, Some("1.15@6133110")),
            ("4.6.0 NVIDIA 580.95.05", 1, Some("580.95.5")),
            ("OpenGL ES 3.2 V@0615.60 (GIT@abc)", 1, Some("615.60")),
            // Un pilote qui ne dit pas la sienne en nombres : rien, et surtout pas celle de la norme.
            ("OpenGL ES 3.2 v1.r38p1-01eac0.8b", 1, None),
            ("v1.r38p1-01eac0.8b", 0, None),
        ] {
            assert_eq!(lue(phrase, passees).as_deref(), attendue, "{phrase}");
        }
    }

    /// Aucun mot de l'appareil ne passe, ni un nombre qui n'est pas une version.
    #[test]
    fn pilote_592_rien_d_autre_qu_une_version() {
        for phrase in [
            "",
            "?",
            "marie",
            "le PC de marie",
            "marie.dupont",
            "7",
            "1.",
            ".1",
            "1.2.3.4.5",
            "1.+2",
            "1.2@",
            "1.2@marie",
            "1.99999999999",
        ] {
            assert_eq!(lue(phrase, 0), None, "{phrase}");
        }
    }

    /// **Le serveur prend tout ce que ce type sait écrire** : une version qu'il ignorerait ferait refuser la session entière.
    #[test]
    fn pilote_592_le_serveur_connait_la_forme() {
        let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
        assert!(serveur.contains("pilote: \"pilote?\""));
        assert!(serveur.contains(r"/^\d{1,10}(\.\d{1,10}){1,3}(@\d{1,10})?$/"));
        let plus_longue = format!("{0}.{0}.{0}.{0}@{0}", u32::MAX);
        assert_eq!(lue(&plus_longue, 0), Some(plus_longue));
    }
}
