//! **Les jeux du banc** : des textes et leurs groupes, lus dans `docs/banc-ia/` (le dépôt privé).

use std::collections::HashMap;
use std::path::PathBuf;

/// Un jeu étiqueté : chaque texte, son groupe, et les autres groupes avec lesquels il va aussi
/// (une ambiguïté dite à l'étiquetage ; vide pour les jeux publics).
pub struct Jeu {
    pub nom: String,
    /// Le nom de son fichier, sans `.tsv` : celui des vecteurs des candidats hors du noyau.
    pub fichier: String,
    pub textes: Vec<String>,
    pub groupes: Vec<usize>,
    pub aussi: Vec<Vec<usize>>,
}

impl Jeu {
    pub fn nombre_de_groupes(&self) -> usize {
        self.groupes.iter().max().map_or(0, |&m| m + 1)
    }
}

pub fn dossier() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/banc-ia")
}

/// `groupe<TAB>texte` par ligne ; les groupes renumérotés dans l'ordre où ils paraissent.
fn tsv(fichier: &str) -> Option<(Vec<String>, Vec<usize>)> {
    let texte = std::fs::read_to_string(dossier().join(fichier)).ok()?;
    let mut noms: HashMap<String, usize> = HashMap::new();
    let (mut textes, mut groupes) = (Vec::new(), Vec::new());
    for ligne in texte.lines() {
        let Some((groupe, t)) = ligne.split_once('\t') else {
            continue;
        };
        let suivant = noms.len();
        groupes.push(*noms.entry(groupe.to_string()).or_insert(suivant));
        textes.push(t.to_string());
    }
    Some((textes, groupes))
}

/// Un jeu public de MTEB (tiré par `outils/sens/banc_tirer.py`).
pub fn jeu_public(nom: &str, fichier: &str) -> Option<Jeu> {
    let (textes, groupes) = tsv(fichier)?;
    let aussi = vec![Vec::new(); textes.len()];
    Some(Jeu {
        nom: nom.to_string(),
        fichier: fichier.trim_end_matches(".tsv").to_string(),
        textes,
        groupes,
        aussi,
    })
}

/// Le corpus varié du hasard de référence (sans groupes).
pub fn reference() -> Option<Jeu> {
    jeu_public("référence", "reference-wikipedia.tsv")
}

/// Les numéros de notes (de 1 à `n`) écrits dans `texte`.
fn numeros(texte: &str, n: usize) -> Vec<usize> {
    texte
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|m| m.parse::<usize>().ok())
        .filter(|&m| (1..=n).contains(&m))
        .collect()
}

/// **Les notes d'un vrai tableau**, regroupées à la main : `notes-a-lui.tsv` (`id<TAB>texte`, dans l'ordre de leurs
/// numéros) et `groupes-du-chef.md` — une ligne par groupe (`nom : 3, 7, 12`), puis, sous
/// « ## Ambiguïtés », une ligne par note qui va aussi ailleurs (`- 26 (…) va aussi avec « nom »`).
/// Une note qu'aucun groupe ne nomme reste seule.
pub fn ses_notes() -> Option<Jeu> {
    let (textes, _) = tsv("notes-a-lui.tsv")?;
    let page = std::fs::read_to_string(dossier().join("groupes-du-chef.md")).ok()?;
    let (groupes_ecrits, ambiguites) = page.split_once("## Ambigu").unwrap_or((&page, ""));
    let n = textes.len();
    let mut groupes: Vec<Option<usize>> = vec![None; n];
    let mut noms: Vec<String> = Vec::new();
    for ligne in groupes_ecrits.lines().filter(|l| !l.starts_with('#')) {
        let Some((nom, liste)) = ligne.rsplit_once(':') else {
            continue;
        };
        let rangs = numeros(liste, n);
        if rangs.is_empty() {
            continue;
        }
        rangs
            .iter()
            .for_each(|&r| groupes[r - 1] = Some(noms.len()));
        noms.push(nom.trim().to_string());
    }
    if noms.is_empty() {
        return None;
    }
    let mut aussi = vec![Vec::new(); n];
    for ligne in ambiguites.lines() {
        let (Some(avant), Some(nom)) = (ligne.split('(').next(), ligne.split('«').nth(1)) else {
            continue;
        };
        let nom = nom.split('»').next().unwrap_or("").trim();
        let Some(g) = noms
            .iter()
            .position(|m| !nom.is_empty() && m.starts_with(nom))
        else {
            continue;
        };
        numeros(avant, n)
            .into_iter()
            .for_each(|r| aussi[r - 1].push(g));
    }
    let mut seules = noms.len();
    let groupes = groupes
        .into_iter()
        .map(|g| {
            g.unwrap_or_else(|| {
                seules += 1;
                seules - 1
            })
        })
        .collect();
    Some(Jeu {
        nom: "ses notes".to_string(),
        fichier: "notes-a-lui".to_string(),
        textes,
        groupes,
        aussi,
    })
}
