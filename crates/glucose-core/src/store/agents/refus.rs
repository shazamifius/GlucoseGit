//! **Ce qui empêche un appel d'agent**, en phrases : le noyau dit pourquoi, l'agent corrige.

/// **Pourquoi un appel n'a rien fait**, dans des mots qu'un agent peut corriger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    TableauInconnu(String),
    NoeudInconnu(String),
    AutreSorte {
        id: String,
        est: &'static str,
    },
    /// Ce qu'un domaine ne permet pas : le noyau dit pourquoi, et quoi faire.
    Domaine(String),
    /// L'identifiant est déjà porté ailleurs — sur un autre tableau, ou par un dossier.
    Pris(String),
    PassageAbsent {
        noeud: String,
        passage: String,
    },
    /// Le passage à changer s'y lit plusieurs fois : lequel, rien ne le dit.
    PassageRepete {
        noeud: String,
        fois: usize,
    },
    /// L'utilisateur est au milieu d'un geste : l'appel attend qu'il finisse.
    GesteEnCours,
    /// On ne pose rien « dans » ce qui n'est pas une membrane (MEMB-8).
    PasUneMembrane {
        id: String,
        est: &'static str,
    },
    /// Une membrane ne se pose pas dans ce qu'elle contient (MEMB-8).
    Emboitement {
        membrane: String,
        dans: String,
    },
    /// Rien de ce qui est nommé n'a de boîte : il n'y a rien à entourer (GROUPER-1).
    RienAGrouper,
    /// Un nom fait de blancs ne nomme rien (MCP-DOSSIER-2).
    NomVide,
    /// On ne range que dans un dossier de ce tableau (RANGER-1).
    PasUnDossier(String),
    /// Un dossier ne se range ni en lui-même (RANGER-1), ni dans ce qu'il ouvre (🐞 505).
    DansSoiMeme(String),
    /// Une flèche ne relie pas un nœud à lui-même : la main non plus ne le peut pas (ARROW-2,
    /// BOUT-1 ; trouvé par le singe, fiche 230 § 4).
    SurSoiMeme(String),
    /// Une photo verrouillée ne bouge pas, sous la main comme sous une IA (DEPLACER-1).
    Verrouillee(String),
    /// Une flèche tenue par ses deux nœuds va où ils vont.
    FlecheTenue(String),
    /// Un déplacement qui ne dit ni une place, ni une membrane.
    SansDestination(String),
    /// Une photo, un dossier ou une flèche : une IA n'en donne pas la taille par un déplacement.
    SansTaille(String),
    /// Un dossier n'appartient à aucune membrane.
    DossierSansMembrane(String),
    /// La membrane de cette IA n'est plus là : supprimée, ou partie sur un autre tableau (ENCLOS-3).
    SansMembrane,
    /// Ce que cette IA voit a changé pendant son appel (ENCLOS-3).
    MembraneBouge,
    /// Sa membrane aurait grandi sur un voisin (ENCLOS-2).
    PasDePlace,
    /// Rien de ce qu'elle lit ne lui est ouvert à l'écriture (REGISTRE-1).
    LectureSeule,
    /// Le geste sort de sa membrane (ENCLOS-2) : toujours la même phrase, quoi qu'il touche.
    PasPermis,
}

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TableauInconnu(t) => write!(f, "aucun tableau ne porte l'identifiant « {t} »"),
            Self::NoeudInconnu(n) => write!(f, "aucun nœud ne porte l'identifiant « {n} »"),
            Self::AutreSorte { id, est } => {
                write!(f, "« {id} » est déjà un nœud d'une autre sorte ({est})")
            }
            Self::Domaine(pourquoi) => f.write_str(pourquoi),
            Self::Pris(id) => write!(f, "l'identifiant « {id} » est déjà pris ailleurs"),
            Self::PassageAbsent { noeud, passage } => write!(
                f,
                "le passage « {passage} » n'est pas, mot pour mot, dans le nœud « {noeud} »"
            ),
            Self::PassageRepete { noeud, fois } => write!(
                f,
                "ce passage est {fois} fois dans le nœud « {noeud} » : cite quelques mots de plus autour de lui"
            ),
            Self::GesteEnCours => write!(f, "l'utilisateur est au milieu d'un geste"),
            Self::PasUneMembrane { id, est } => {
                write!(f, "« {id} » n'est pas une membrane ({est}) : rien ne se pose dedans")
            }
            Self::Emboitement { membrane, dans } => write!(
                f,
                "« {dans} » est dans « {membrane} » : une membrane ne se pose pas dans ce qu'elle contient"
            ),
            Self::RienAGrouper => f.write_str(
                "rien de ce qui est nommé n'a de boîte : une flèche seule ne se groupe pas",
            ),
            Self::NomVide => f.write_str("un nom vide ne nomme rien"),
            Self::SansDestination(id) => write!(
                f,
                "« {id} » : il manque quoi changer, « x » et « y », « dans » (une membrane), ou « largeur »"
            ),
            Self::SansTaille(id) => write!(
                f,
                "« {id} » : seuls un texte, un post-it et une membrane prennent une largeur ici"
            ),
            Self::DossierSansMembrane(id) => write!(
                f,
                "« {id} » est un dossier : aucune membrane ne le porte, il se place par « x » et « y »"
            ),
            Self::PasUnDossier(d) => write!(f, "« {d} » n'est pas un dossier de ce tableau"),
            Self::DansSoiMeme(d) => write!(
                f,
                "« {d} » ne se range ni en lui-même, ni dans ce qu'il contient, ni dans son miroir"
            ),
            Self::SurSoiMeme(n) => write!(f, "une flèche ne relie pas « {n} » à lui-même"),
            Self::Verrouillee(i) => write!(
                f,
                "la photo « {i} » est verrouillée : elle ne bouge pas tant que l'utilisateur ne l'a pas déverrouillée"
            ),
            Self::FlecheTenue(a) => write!(
                f,
                "« {a} » est une flèche : elle suit les nœuds qu'elle relie, déplace-les"
            ),
            Self::SansMembrane => f.write_str("ta membrane n'est plus là"),
            Self::MembraneBouge => {
                f.write_str("ta membrane vient de changer : relis-la, puis recommence")
            }
            Self::PasDePlace => {
                f.write_str("il n'y a plus de place dans ta membrane : demande à l'utilisateur")
            }
            Self::LectureSeule => {
                f.write_str("tu peux lire ici, pas écrire : l'utilisateur en a décidé ainsi")
            }
            Self::PasPermis => f.write_str("ce geste n'est pas permis ici"),
        }
    }
}
