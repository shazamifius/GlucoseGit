//! **Chercher dans un document** (`Ctrl+F`, fiche 89) : ce que l'humain cherche, ce qu'un agent
//! cherche, la même loi.
//!
//! # PLI-1 — on cherche sans majuscules ni accents
//!
//! « ete » trouve « Été », « oeuvre » trouve « Œuvre » : [`pli`] ramène chaque lettre latine à sa
//! lettre de base, et retire les accents écrits à part (U+0300 à U+036F). Le noyau n'a aucune
//! dépendance, donc aucune table Unicode : la table est écrite ici, pour le latin (le Latin-1 et le
//! Latin étendu A). L'apostrophe courbe d'un téléphone vaut la droite d'un PC, et les guillemets se valent (🐞 520). Une écriture qui n'est pas latine se cherche telle quelle, en minuscules.
//!
//! **Chercher n'est pas nommer** : un nom de domaine garde ses accents (« pêche » n'est pas
//! « péché », DOM-4), parce qu'il désigne ; une recherche les ignore, parce qu'elle trouve.
//!
//! # TROUVE-1 — chaque mot, n'importe où ; ce qui se lit d'un trait d'abord
//!
//! Un nœud répond si **chacun** des mots cherchés est dans son texte. Ceux qui les disent **d'un trait**, dans cet ordre, passent
//! devant tous les autres ; puis ceux dont les mots commencent par ceux qu'on a écrits (« eau » trouve « l'eau » avant
//! « bureau ») ; à égalité, l'ordre du document. Ce qu'on montre de lui est **la phrase** qui les dit d'un trait, sinon celle où le
//! premier mot paraît — l'unité du texte lui-même, comme pour un agent (fiche 79).
//!
//! Ce qui n'y répond qu'à peu près vient dessous : [`proches`].
//!
//! # Le coût
//!
//! Chaque texte se plie une fois, et se replie quand il change ([`Index`]) ; chercher ne fait plus que comparer, et la
//! phrase d'un résultat ne se calcule que pour les rangées qu'on montre ([`passage_du`]). Mesuré
//! (`examples/bench_recherche`) : voir la fiche 89. La cible des 10⁷ demandera un index de trigrammes
//! (la méthode de Google Code Search), sans changer ce que [`Index::chercher`] rend.

use crate::store::agents::Sorte;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, Project};
use proches::{Lexique, Lu};
use std::collections::HashMap;

mod proches;

/// **La forme d'un texte qu'on compare** pour chercher (PLI-1).
pub fn pli(texte: &str) -> String {
    let mut out = String::with_capacity(texte.len());
    for c in texte.chars() {
        // La lettre ASCII, presque toutes : sa minuscule est immédiate (mesuré : fiche 89).
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
            continue;
        }
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        // L'espace insécable, qu'on ne tape pas, est une espace.
        if c.is_whitespace() {
            out.push(' ');
            continue;
        }
        match base_latine(c).or_else(|| guillemet_droit(c)) {
            Some(base) => out.push_str(base),
            None => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// **Où ce qu'on cherche se trouve dans ce texte** (fiche 196) : les tranches du texte **tel qu'il
/// s'écrit** — octets de début et de fin — où un mot de la requête se lit, pli fait (PLI-1),
/// dans l'ordre et fondues quand elles se touchent. C'est ce que la liste des résultats éclaire.
pub fn eclats(texte: &str, requete: &str) -> Vec<(usize, usize)> {
    eclairer(texte, |plie| {
        (mots_de(requete).iter())
            .flat_map(|m| plie.match_indices(m.as_str()).map(|(i, m)| (i, m.len())))
            .collect()
    })
}

/// Les tranches du texte tel qu'il s'écrit, pour celles — début, longueur — que `ou` désigne dans sa forme pliée.
fn eclairer(texte: &str, ou: impl Fn(&str) -> Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    // Chaque octet du texte plié se souvient de la lettre d'origine qui l'a donné.
    let mut plie = String::with_capacity(texte.len());
    let mut origine: Vec<(usize, usize)> = Vec::with_capacity(texte.len());
    for (i, c) in texte.char_indices() {
        plie.push_str(&pli(c.encode_utf8(&mut [0; 4])));
        origine.resize(plie.len(), (i, i + c.len_utf8()));
    }
    let mut tranches: Vec<(usize, usize)> = ou(&plie)
        .into_iter()
        .map(|(i, n)| (origine[i].0, origine[i + n - 1].1))
        .collect();
    tranches.sort_unstable();
    let mut fondues: Vec<(usize, usize)> = Vec::with_capacity(tranches.len());
    for (debut, fin) in tranches {
        match fondues.last_mut() {
            Some(der) if debut <= der.1 => der.1 = der.1.max(fin),
            _ => fondues.push((debut, fin)),
        }
    }
    fondues
}

/// L'apostrophe et le guillemet tels qu'un clavier de PC les tape.
fn guillemet_droit(c: char) -> Option<&'static str> {
    match c as u32 {
        0x2018..=0x201B | 0x2BC | 0x2032 => Some("'"),
        0xAB | 0xBB | 0x201C..=0x201F | 0x2033 => Some("\""),
        _ => None,
    }
}

/// La lettre de base d'une lettre latine accentuée, majuscule ou minuscule.
fn base_latine(c: char) -> Option<&'static str> {
    let b = match c as u32 {
        0xC0..=0xC5 | 0xE0..=0xE5 | 0x100..=0x105 => "a",
        0xC6 | 0xE6 => "ae",
        0xC7 | 0xE7 | 0x106..=0x10D => "c",
        0xD0 | 0xF0 | 0x10E..=0x111 => "d",
        0xC8..=0xCB | 0xE8..=0xEB | 0x112..=0x11B => "e",
        0x11C..=0x123 => "g",
        0x124..=0x127 => "h",
        0xCC..=0xCF | 0xEC..=0xEF | 0x128..=0x131 => "i",
        0x132..=0x133 => "ij",
        0x134..=0x135 => "j",
        0x136..=0x138 => "k",
        0x139..=0x142 => "l",
        0xD1 | 0xF1 | 0x143..=0x14B => "n",
        0xD2..=0xD6 | 0xD8 | 0xF2..=0xF6 | 0xF8 | 0x14C..=0x151 => "o",
        0x152..=0x153 => "oe",
        0x154..=0x159 => "r",
        0xDF => "ss",
        0x15A..=0x161 | 0x17F => "s",
        0x162..=0x167 => "t",
        0xDE | 0xFE => "th",
        0xD9..=0xDC | 0xF9..=0xFC | 0x168..=0x173 => "u",
        0x174..=0x175 => "w",
        0xDD | 0xFD | 0xFF | 0x176..=0x178 => "y",
        0x179..=0x17E => "z",
        // Le trait d'union de l'imprimeur, et l'insécable qu'un téléphone ou un traitement de texte met tout seul.
        0x2010..=0x2011 => "-",
        _ => return None,
    };
    Some(b)
}

/// Les phrases d'un texte : coupées après `.`, `!` ou `?` suivis d'un blanc, et à chaque ligne.
pub fn phrases(texte: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut debut = 0;
    let mut precedent: Option<char> = None;
    for (i, c) in texte.char_indices() {
        let fin_de_phrase = c.is_whitespace() && matches!(precedent, Some('.' | '!' | '?'));
        if c == '\n' || fin_de_phrase {
            v.push(&texte[debut..i]);
            debut = i + c.len_utf8();
        }
        precedent = Some(c);
    }
    v.push(&texte[debut..]);
    v.into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

/// La première phrase d'un texte.
pub fn premiere_phrase(texte: &str) -> Option<&str> {
    phrases(texte).into_iter().next()
}

/// La première phrase qui contient `cherche`, sans majuscules ni accents (PLI-1).
pub fn passage(texte: &str, cherche: &str) -> Option<String> {
    let c = pli(cherche.trim());
    if c.is_empty() {
        return None;
    }
    phrases(texte)
        .into_iter()
        .find(|p| pli(p).contains(&c))
        .map(str::to_string)
}

/// **Ce qu'on a trouvé** : un tableau, un dossier ou un nœud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Tableau,
    Dossier,
    Noeud(Sorte),
}

impl Genre {
    pub fn nom(self) -> &'static str {
        match self {
            Self::Tableau => "tableau",
            Self::Dossier => "dossier",
            Self::Noeud(s) => s.nom(),
        }
    }
}

/// **Un résultat** : où il est, et ce qu'il est. Sa phrase se demande à part ([`passage_du`]) :
/// on ne la calcule que pour les rangées qu'on montre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouve {
    pub tableau: String,
    /// Le nœud ou le dossier ; rien pour un tableau trouvé par son nom.
    pub id: Option<String>,
    pub genre: Genre,
    /// Ce qu'on a écrit s'y lit d'un trait.
    pub d_un_trait: bool,
    /// Combien des mots cherchés commencent un mot du texte : plus il y en a, mieux il répond.
    pub debuts: usize,
    /// Les membranes qui le contiennent, de la plus lointaine à la plus proche ; une membrane
    /// trouvée s'y compte elle-même (les rails de Ctrl+F, fiche 270).
    pub membranes: Vec<String>,
    /// Les mots du texte qui répondent à ceux qu'on cherche, **quand il n'y répond qu'à peu près** (PROCHE-1) ; vide, il les dit
    /// exactement.
    pub lus: Vec<String>,
}

/// Les mots d'une recherche, pliés.
fn mots_de(requete: &str) -> Vec<String> {
    pli(requete)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// **Combien des mots commencent un mot de ce texte** — ou rien, si l'un d'eux n'y est pas
/// (TROUVE-1).
fn repond(texte_plie: &str, mots: &[String]) -> Option<usize> {
    let mut debuts = 0;
    for m in mots {
        let mut present = false;
        let mut au_debut = false;
        for (i, _) in texte_plie.match_indices(m.as_str()) {
            present = true;
            if texte_plie[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric())
            {
                au_debut = true;
                break;
            }
        }
        if !present {
            return None;
        }
        debuts += usize::from(au_debut);
    }
    Some(debuts)
}

/// La sorte d'une annotation, et le texte qu'elle porte — emprunté, jamais recopié.
fn texte_d_une_annotation(a: &Annotation) -> (Sorte, &str) {
    match a {
        Annotation::Text { text, .. } => (Sorte::Texte, text),
        Annotation::Sticky { text, .. } => (Sorte::PostIt, text),
        Annotation::Membrane { text, .. } => (Sorte::Membrane, text.as_deref().unwrap_or("")),
        Annotation::Arrow { text, .. } => (Sorte::Fleche, text.as_deref().unwrap_or("")),
    }
}

/// Ce qu'une photo donne à chercher : ses étiquettes, puis l'adresse d'où elle vient.
fn texte_d_une_photo(i: &BoardImage) -> String {
    let mut t = i.tags.join(" ");
    if let Some(a) = &i.source_url {
        t.push('\n');
        t.push_str(a);
    }
    t
}

/// Une entrée de l'index : où, quoi, son texte — tel qu'il s'écrit, plié, et ses mots dans le lexique.
#[derive(Debug, Clone)]
struct Entree {
    tableau: usize,
    id: Option<String>,
    genre: Genre,
    dit: String,
    plie: String,
    mots: Vec<u32>,
    membranes: Vec<String>,
    /// Aucune main humaine ne l'a écrit : à égalité, il passe après.
    d_une_ia: bool,
}

/// **L'index d'un document** : chaque texte qu'on peut chercher, plié une fois (PLI-1). Quand le document
/// change, il ne relit que ce qui a changé ([`Index::rejoindre`]) ; chercher ne fait plus que comparer — ce
/// que l'on écrit lettre après lettre ne replie pas tout le document à chaque lettre.
#[derive(Debug, Clone, Default)]
pub struct Index {
    tableaux: Vec<String>,
    entrees: Vec<Entree>,
    lexique: Lexique,
}

impl Index {
    /// **Plie le document** : les noms des tableaux et des dossiers, le texte des nœuds (textes,
    /// post-it, titres de membranes, ce que disent les flèches), les étiquettes et l'adresse des
    /// photos.
    pub fn du(project: &Project) -> Self {
        let mut index = Index::default();
        index.suivre(project, |_, _| false);
        index
    }

    /// **Rejoint ce document-là**, et ce que son histoire dit de qui l'a écrit.
    pub fn rejoindre(&mut self, store: &Store) {
        let ecrits = &store.journal.provenances;
        self.suivre(&store.project, |tableau, id| {
            (ecrits.get(tableau).and_then(|t| t.get(id))).is_some_and(|p| p.d_une_ia_seule())
        });
    }

    /// Les textes déjà lus, chacun sous le nom de son nœud, ou de son tableau.
    fn reprendre(&mut self) -> HashMap<String, Lu> {
        let tableaux = std::mem::take(&mut self.tableaux);
        let lu = |e: Entree| {
            let Entree {
                dit, plie, mots, ..
            } = e;
            let nom = e.id.unwrap_or_else(|| tableaux[e.tableau].clone());
            (nom, Lu { dit, plie, mots })
        };
        std::mem::take(&mut self.entrees)
            .into_iter()
            .map(lu)
            .collect()
    }

    /// **Rejoint le document tel qu'il est** : un texte qui n'a pas changé ne se relit pas. `d_une_ia` dit, d'un tableau et d'un
    /// nœud, qu'aucune main humaine ne l'a écrit : **à égalité, ce que la personne a écrit passe devant**.
    fn suivre(&mut self, project: &Project, d_une_ia: impl Fn(&str, &str) -> bool) {
        let mut deja = self.reprendre();
        let index = self;
        for (rang, tableau) in project.boards.iter().enumerate() {
            index.tableaux.push(tableau.id.clone());
            // Qui contient qui, fait une fois par tableau (grouper::membrane_de coûte O(n) l'appel).
            let parent: HashMap<&str, &str> = tableau
                .images
                .iter()
                .filter_map(|i| Some((i.id.as_str(), i.membrane_id.as_deref()?)))
                .chain(
                    tableau
                        .annotations
                        .iter()
                        .filter_map(|a| Some((a.id(), a.membrane_id()?))),
                )
                .collect();
            let chaine = |id: Option<&str>, genre: Genre| -> Vec<String> {
                let Some(id) = id else { return Vec::new() };
                let mut v = Vec::new();
                if genre == Genre::Noeud(Sorte::Membrane) {
                    v.push(id.to_string());
                }
                let mut cur = id;
                // Un cycle (document abîmé) s'arrête à la taille du tableau.
                while let Some(m) = parent.get(cur).copied() {
                    if v.len() > parent.len() {
                        break;
                    }
                    v.push(m.to_string());
                    cur = m;
                }
                v.reverse();
                v
            };
            let mut garder = |id: Option<&str>, genre, texte: &str| {
                if !texte.trim().is_empty() {
                    let avant = deja.remove(id.unwrap_or(&tableau.id));
                    let Lu { dit, plie, mots } = index.lexique.lire(avant, texte);
                    index.entrees.push(Entree {
                        tableau: rang,
                        id: id.map(str::to_string),
                        genre,
                        dit,
                        plie,
                        mots,
                        membranes: chaine(id, genre),
                        d_une_ia: id.is_some_and(|id| d_une_ia(&tableau.id, id)),
                    });
                }
            };
            garder(None, Genre::Tableau, &tableau.name);
            for i in &tableau.images {
                garder(
                    Some(&i.id),
                    Genre::Noeud(Sorte::Photo),
                    &texte_d_une_photo(i),
                );
            }
            for a in &tableau.annotations {
                let (sorte, texte) = texte_d_une_annotation(a);
                garder(Some(a.id()), Genre::Noeud(sorte), texte);
            }
            for d in &tableau.folders {
                garder(Some(&d.id), Genre::Dossier, &d.name);
            }
        }
        // L'ordre de l'index est celui de l'égalité : un tri stable garde, de chaque côté, celui du document.
        index.entrees.sort_by_key(|e| e.d_une_ia);
    }

    /// **Ce qui répond mot pour mot**, les meilleurs d'abord (TROUVE-1).
    fn exacts(&self, requete: &str) -> Vec<Trouve> {
        let mots = mots_de(requete);
        if mots.is_empty() {
            return Vec::new();
        }
        let trait_ecrit = mots.join(" ");
        let mut trouves: Vec<Trouve> = self
            .entrees
            .iter()
            .filter_map(|e| {
                let debuts = repond(&e.plie, &mots)?;
                Some(Trouve {
                    tableau: self.tableaux[e.tableau].clone(),
                    id: e.id.clone(),
                    genre: e.genre,
                    d_un_trait: e.plie.contains(&trait_ecrit),
                    debuts,
                    membranes: e.membranes.clone(),
                    lus: Vec::new(),
                })
            })
            .collect();
        // Un tri stable : à égalité, l'ordre du document.
        trouves.sort_by_key(|t| std::cmp::Reverse((t.d_un_trait, t.debuts)));
        regrouper_par_membrane(trouves)
    }
}

/// **Un arbre** : la membrane du meilleur résultat d'abord, ses résultats ensemble, puis la suivante.
/// Clé de chaque résultat : d'un trait ou non — une membrane n'en fait passer aucun devant —, le rang du meilleur de chaque membrane
/// de sa chaîne, puis son propre rang.
fn regrouper_par_membrane(trouves: Vec<Trouve>) -> Vec<Trouve> {
    let mut meilleur: HashMap<(&str, &str), usize> = HashMap::new();
    for (rang, t) in trouves.iter().enumerate() {
        for m in &t.membranes {
            meilleur
                .entry((t.tableau.as_str(), m.as_str()))
                .or_insert(rang);
        }
    }
    let mut cles: Vec<(Vec<usize>, usize)> = trouves
        .iter()
        .enumerate()
        .map(|(rang, t)| {
            let mut c = vec![usize::from(!t.d_un_trait)];
            c.extend((t.membranes.iter()).map(|m| meilleur[&(t.tableau.as_str(), m.as_str())]));
            c.push(rang);
            (c, rang)
        })
        .collect();
    cles.sort();
    let mut pris: Vec<Option<Trouve>> = trouves.into_iter().map(Some).collect();
    cles.into_iter()
        .filter_map(|(_, rang)| pris[rang].take())
        .collect()
}

/// **Chercher dans tout le document**, une fois : l'index se fait et se jette. Ce qu'on cherche
/// lettre après lettre garde le sien ([`Index::rejoindre`]).
pub fn chercher(project: &Project, requete: &str) -> Vec<Trouve> {
    Index::du(project).chercher(requete)
}

/// **Ce qu'une membrane dit d'elle-même pour un rail** (fiche 270) : sa couleur propre et son titre
/// (sa première ligne, en Markdown encore) — entière : « M. Dupont » et « M. Durand » ne se liraient
/// tous deux que « M. ».
pub fn la_membrane(project: &Project, tableau: &str, id: &str) -> (Option<String>, Option<String>) {
    let Some(a) = (project.boards.iter().find(|b| b.id == tableau))
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
    else {
        return (None, None);
    };
    let titre = match a {
        Annotation::Membrane { text: Some(t), .. } => {
            (t.lines().map(str::trim).find(|l| !l.is_empty())).map(str::to_string)
        }
        _ => None,
    };
    (a.couleur_propre().map(str::to_string), titre)
}

/// **La phrase qui montre ce résultat** : celle qui dit d'un trait ce qu'on cherche, sinon celle où paraît le premier mot, sinon la
/// première.
pub fn passage_du(project: &Project, t: &Trouve, requete: &str) -> String {
    let Some(tableau) = project.boards.iter().find(|b| b.id == t.tableau) else {
        return String::new();
    };
    let texte = match (&t.id, t.genre) {
        (None, _) | (Some(_), Genre::Tableau) => tableau.name.clone(),
        (Some(id), Genre::Dossier) => tableau
            .folders
            .iter()
            .find(|d| &d.id == id)
            .map(|d| d.name.clone())
            .unwrap_or_default(),
        (Some(id), Genre::Noeud(Sorte::Photo)) => tableau
            .images
            .iter()
            .find(|i| &i.id == id)
            .map(texte_d_une_photo)
            .unwrap_or_default(),
        (Some(id), Genre::Noeud(_)) => tableau
            .annotations
            .iter()
            .find(|a| a.id() == id)
            .map(|a| texte_d_une_annotation(a).1.to_string())
            .unwrap_or_default(),
    };
    if t.a_peu_pres() {
        return proches::phrase_des(&texte, &t.lus);
    }
    let mots = mots_de(requete);
    passage(&texte, &mots.join(" "))
        .or_else(|| passage(&texte, mots.first()?))
        .or_else(|| premiere_phrase(&texte).map(str::to_string))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
