//! **La copie de secours en `.md`** (conformité NASA, étape 4 ; demande du 23/11 : « que Glucose ne
//! meure jamais ») : tout le texte d'un document, en fichiers Markdown lisibles partout — un dossier
//! par tableau, puis un dossier par membrane, un fichier par texte ou post-it. La loi pure : le
//! noyau ne lit ni n'écrit aucun disque, il dit quels fichiers existeraient. L'application les écrit
//! (sens unique : ce qu'on y change ne revient pas dans le document ; on
//! peut en revanche importer une carte `.canvas` dans un onglet neuf, [`crate::persist::json_canvas`]).
//!
//! Les photos sont copiées aussi (07/12) : une photo collée ne vit que dans le `.glucose`. Un nœud
//! qui n'est que le miroir d'un autre n'est pas copié deux fois.
//!
//! **Le sens ne tient pas dans les fichiers seuls** (07/12) : les flèches et la place de chaque
//! nœud se perdaient. Chaque tableau a donc aussi sa carte, `<tableau>.canvas`, au format ouvert
//! JSON Canvas 1.0 ([`canvas`]) : ses textes y renvoient à leurs `.md`, ses membranes y sont des
//! groupes titrés, ses flèches des arêtes.

use crate::types::{Annotation, AssetRef, Board, BoardImage, NomsDesPhotos, Project};
use std::collections::{HashMap, HashSet};

/// **Un fichier de la copie** : son chemin (dossiers puis nom, avec son extension), son contenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fichier {
    pub chemin: Vec<String>,
    pub contenu: Contenu,
}

/// Ce qu'un fichier de la copie porte : un texte, que le noyau écrit, ou une photo, dont seule
/// l'application lit les octets (par sa clé, dans le registre des objets du document).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contenu {
    Texte(String),
    Photo { cle: String },
}

impl Contenu {
    /// Le texte, s'il en est un.
    pub fn texte(&self) -> Option<&str> {
        match self {
            Self::Texte(t) => Some(t),
            Self::Photo { .. } => None,
        }
    }
}

/// La longueur maximale d'un nom, en lettres : bien sous la borne des systèmes de fichiers.
const NOM_MAX: usize = 60;

/// Les noms que Windows réserve, quelle que soit l'extension.
const RESERVES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// **Un nom que tout système accepte** : sans séparateur ni signe interdit, sans point ni espace au
/// bout, borné, jamais vide ni réservé.
pub fn nom_sur(brut: &str) -> String {
    let net: String = brut
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let net: String = net.split_whitespace().collect::<Vec<_>>().join(" ");
    let net: String = net.chars().take(NOM_MAX).collect();
    let net = net.trim_matches(|c| c == '.' || c == ' ').to_string();
    if net.is_empty() {
        return "sans titre".into();
    }
    let racine = net.split('.').next().unwrap_or("").to_lowercase();
    if RESERVES.contains(&racine.as_str()) {
        return format!("_{net}");
    }
    net
}

/// Le titre qu'un texte se donne : sa première ligne qui dit quelque chose, sans les signes de
/// Markdown de tête (`#`, `>`, `-`, `*`).
fn titre_du_texte(texte: &str) -> String {
    texte
        .lines()
        .map(|l| {
            l.trim_start_matches(|c: char| "#>-*+ \t".contains(c))
                .trim()
        })
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

/// Les noms déjà pris dans un dossier, et pour chacun le dernier numéro essayé : sans lui, n textes
/// de même titre se comptaient depuis « (2) » à chaque fois, soit n² essais (25 s pour 30 000).
#[derive(Default)]
struct Pris {
    noms: HashSet<String>,
    dernier: std::collections::HashMap<String, usize>,
    /// Les numéros essayés, tous noms confondus : le travail de la recherche, compté (pas chronométré).
    essais: u64,
}

/// Un nom libre parmi ceux déjà pris (sans tenir compte des majuscules : un disque de Windows ou
/// de Mac ne les distingue pas), en ajoutant « (2) », « (3) »…
fn nom_libre(pris: &mut Pris, nom: &str, extension: &str) -> String {
    let cle = format!("{nom}{extension}").to_lowercase();
    if pris.noms.insert(cle.clone()) {
        return format!("{nom}{extension}");
    }
    let mut n = pris.dernier.get(&cle).copied().unwrap_or(1);
    loop {
        n += 1;
        pris.essais += 1;
        let essai = format!("{nom} ({n}){extension}");
        if pris.noms.insert(essai.to_lowercase()) {
            pris.dernier.insert(cle, n);
            return essai;
        }
    }
}

/// Le titre d'une membrane : son texte, première ligne.
fn titre_de_membrane(a: &Annotation) -> String {
    match a {
        Annotation::Membrane { text, .. } => titre_du_texte(text.as_deref().unwrap_or("")),
        _ => String::new(),
    }
}

/// **Le chemin de dossiers d'une membrane** : du dehors au dedans, chaque niveau d'un nom libre
/// parmi ses frères. Une membrane qui s'enroule sur elle-même s'arrête au premier tour.
fn chemin_de_membrane(
    b: &Board,
    id: &str,
    noms: &mut std::collections::HashMap<String, Vec<String>>,
    pris: &mut std::collections::HashMap<Vec<String>, Pris>,
    vues: &mut Vec<String>,
) -> Vec<String> {
    if let Some(deja) = noms.get(id) {
        return deja.clone();
    }
    let Some(m) = b
        .annotations
        .iter()
        .find(|a| a.id() == id && matches!(a, Annotation::Membrane { .. }))
    else {
        return Vec::new();
    };
    if vues.iter().any(|v| v == id) {
        return Vec::new();
    }
    vues.push(id.to_string());
    let mut chemin = match m.membrane_id() {
        Some(parent) => chemin_de_membrane(b, parent, noms, pris, vues),
        None => Vec::new(),
    };
    vues.pop();
    let frere = pris.entry(chemin.clone()).or_default();
    let nom = nom_libre(frere, &nom_sur(&titre_de_membrane(m)), "");
    chemin.push(nom);
    noms.insert(id.to_string(), chemin.clone());
    chemin
}

/// **Un tableau qu'on copie** : sa racine, les noms déjà pris dans chacun de ses dossiers, le chemin
/// de chaque membrane, et le fichier de chaque nœud copié (que la carte cite).
struct Tableau<'a> {
    b: &'a Board,
    photos: &'a NomsDesPhotos,
    racine: String,
    noms: HashMap<String, Vec<String>>,
    pris: HashMap<Vec<String>, Pris>,
    places: HashMap<String, Vec<String>>,
    /// L'en-tête des domaines de chaque texte qui en a ([`domaines`]).
    en_tetes: HashMap<String, String>,
}

impl Tableau<'_> {
    /// Le chemin d'un fichier neuf, dans le dossier de sa membrane, d'un nom libre.
    fn placer(
        &mut self,
        id: &str,
        membrane: Option<&str>,
        nom: &str,
        extension: &str,
    ) -> Vec<String> {
        let mut dossiers = vec![self.racine.clone()];
        if let Some(m) = membrane {
            let c = chemin_de_membrane(self.b, m, &mut self.noms, &mut self.pris, &mut Vec::new());
            dossiers.extend(c);
        }
        let freres = self.pris.entry(dossiers.clone()).or_default();
        dossiers.push(nom_libre(freres, &nom_sur(nom), extension));
        self.places.insert(id.to_string(), dossiers.clone());
        dossiers
    }

    /// Les textes et post-it qui disent quelque chose, sauf les miroirs (leur original suffit).
    fn textes(&mut self, sortie: &mut Vec<Fichier>) {
        for a in &self.b.annotations {
            let (texte, mirroir) = match a {
                Annotation::Text {
                    text, mirror_of, ..
                }
                | Annotation::Sticky {
                    text, mirror_of, ..
                } => (text.as_str(), mirror_of.is_some()),
                _ => continue,
            };
            if mirroir || texte.trim().is_empty() {
                continue;
            }
            let chemin = self.placer(a.id(), a.membrane_id(), &titre_du_texte(texte), ".md");
            let mut contenu = self.en_tetes.get(a.id()).cloned().unwrap_or_default();
            contenu.push_str(texte.trim_end());
            contenu.push('\n');
            sortie.push(Fichier {
                chemin,
                contenu: Contenu::Texte(contenu),
            });
        }
    }

    /// **Les photos** (et les vidéos gardées dans le document) : une photo collée ne vit que dans le
    /// `.glucose` — sans elle, la copie de secours la perdait (07/12). Une vidéo gardée à côté
    /// reste un fichier à lui, déjà sur son disque.
    fn photos(&mut self, sortie: &mut Vec<Fichier>) {
        for img in &self.b.images {
            let Some(cle) = img.src.as_deref().filter(|_| !img.video.a_cote) else {
                continue;
            };
            let (nom, extension) = nom_de_photo(img, self.photos);
            let chemin = self.placer(&img.id, img.membrane_id.as_deref(), &nom, &extension);
            sortie.push(Fichier {
                chemin,
                contenu: Contenu::Photo {
                    cle: cle.to_string(),
                },
            });
        }
    }
}

/// Le nom d'une photo et son extension (avec le point) : ceux du fichier d'où elle vient, sinon
/// « photo » et l'extension de son type (`image/png` → `.png`, `image/jpeg` → `.jpg`).
fn nom_de_photo(img: &BoardImage, noms: &NomsDesPhotos) -> (String, String) {
    if let Some((nom, ext)) = noms.de(img).and_then(|n| n.rsplit_once('.')) {
        if !nom.is_empty() && !ext.is_empty() {
            return (nom.to_string(), format!(".{}", nom_sur(ext).to_lowercase()));
        }
    }
    let mime = match &img.asset {
        Some(AssetRef::Embed { mime, .. }) => mime.as_str(),
        _ => "",
    };
    let sorte = mime
        .rsplit('/')
        .next()
        .unwrap_or("")
        .split('+')
        .next()
        .unwrap_or("");
    let ext = match sorte {
        "jpeg" => "jpg",
        "" => {
            if img.is_video {
                "mp4"
            } else {
                "png"
            }
        }
        s => s,
    };
    let nom = noms
        .de(img)
        .unwrap_or(if img.is_video { "video" } else { "photo" });
    (nom.to_string(), format!(".{}", nom_sur(ext).to_lowercase()))
}

/// **Tous les fichiers de la copie** d'un document, dans l'ordre de ses tableaux.
pub fn arbre(projet: &Project, photos: &NomsDesPhotos) -> Vec<Fichier> {
    let mut sortie = vec![Fichier {
        chemin: vec!["LISEZ-MOI.md".into()],
        contenu: Contenu::Texte(LISEZ_MOI.into()),
    }];
    let mut tableaux = Pris::default();
    for b in &projet.boards {
        let mut t = Tableau {
            b,
            photos,
            racine: nom_libre(&mut tableaux, &nom_sur(&b.name), ""),
            noms: HashMap::new(),
            pris: HashMap::new(),
            places: HashMap::new(),
            en_tetes: domaines::en_tetes(b, &projet.domains),
        };
        t.textes(&mut sortie);
        t.photos(&mut sortie);
        let titres = b.annotations.iter().map(|a| (a.id(), titre_de_membrane(a)));
        let titres: HashMap<&str, String> = titres.collect();
        sortie.push(Fichier {
            chemin: vec![t.racine.clone(), format!("{}.canvas", t.racine)],
            contenu: Contenu::Texte(canvas::du_tableau(b, &t.places, &titres, &projet.domains)),
        });
    }
    sortie
}

const LISEZ_MOI: &str = "# Copie de secours de Glucose\n\nCe dossier est une copie en Markdown de \
ton document Glucose : un dossier par tableau, un dossier par membrane, un fichier par texte ou \
post-it. Dans chaque dossier de tableau, un fichier `.canvas` (le format ouvert JSON Canvas, \
jsoncanvas.org : Obsidian l'ouvre) garde sa carte : la place de chaque texte, ses membranes et ses \
flèches. Glucose récrit le tout à chaque enregistrement ; il ne relit jamais ce que tu y changes ici \
(modifie plutôt dans Glucose). Les photos y sont, à côté des textes de leur membrane. En tête d'un texte, ses domaines (les \
sujets qui traversent les membranes) : `tags` pour Obsidian, `domaines` avec leur poids.\n";

pub(crate) mod canvas;
mod domaines;
pub use domaines::sans_en_tete;

#[cfg(test)]
#[path = "copie_md_tests.rs"]
mod tests;
