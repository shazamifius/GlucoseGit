//! **Retrouver un mot écrit autrement** (fiches 687 et 688) : ce que `Ctrl+F` met sous les résultats exacts, « À peu près ».
//!
//! # PROCHE-1 — un mot répond aussi à qui l'écrit autrement
//!
//! Un mot du document répond à un mot cherché s'il **sonne pareil** ([`son`] : « farmacie » et « pharmacie »), s'il n'en est qu'à
//! **une lettre** — en trop, en moins, changée, ou deux échangées ; deux à partir de huit lettres —, ou s'il est le même coupé par
//! une espace (« chat gpt »). La différence est aussi souvent dans la note que dans la recherche : on ne regarde pas de quel côté
//! elle est. Un mot de moins de quatre lettres ne se devine pas, un nombre non plus.
//!
//! # PROCHE-2 — l'exact ne bouge pas
//!
//! Ce qui répond mot pour mot garde sa place et son ordre ; ce qui répond à peu près vient **après**, à chaque fois. L'attendre
//! d'une recherche vide n'aiderait pas : sur un vrai tableau, le mot juste est presque toujours écrit quelque part.
//!
//! # Le coût
//!
//! On ne compare pas la recherche aux textes, mais aux mots **différents** du document ([`Lexique`]), et l'alphabet de chacun en
//! écarte presque tous sans les lire. Un texte n'est ensuite qu'une suite de rangs dans ce lexique. Quand le document change, seuls
//! les textes changés se relisent.

use super::{mots_de, phrases, pli, regrouper_par_membrane, Entree, Index, Trouve};
use std::collections::HashMap;

/// Sous cette longueur, un mot ne se devine pas.
const COURT: usize = 4;
/// À partir de cette longueur, un mot peut différer de deux lettres.
const LONG: usize = 8;
/// L'écart d'un mot qui ne répond pas.
const LOIN: u8 = u8::MAX;
/// L'écart d'un mot qui se lit au milieu d'un autre, et celui d'un mot coupé par une espace.
const DEDANS: u8 = 1;
const COUPE: u8 = 2;

/// Les mots d'un texte plié, et l'octet où chacun commence.
fn mots_situes(plie: &str) -> impl Iterator<Item = (usize, &str)> {
    let depart = plie.as_ptr() as usize;
    plie.split(|c: char| !c.is_alphanumeric())
        .filter(|m| !m.is_empty())
        .map(move |m| (m.as_ptr() as usize - depart, m))
}

/// **La forme d'un mot à l'oreille** : « pharmacie » et « farmacie », « œil » et « oeuil », « cheval » et « chevaux » y sont le même.
/// Le mot est déjà plié. Trop court, il reste comme il s'écrit.
fn son(mot: &str) -> String {
    if mot.chars().count() < COURT {
        return mot.to_string();
    }
    if mot == "yeux" {
        return "oil".to_string();
    }
    let mut dit = match mot.strip_suffix("aux") {
        Some(debut) => format!("{debut}al"),
        None => mot.to_string(),
    };
    for (ecrit, entendu) in [("oeu", "eu"), ("oei", "oi"), ("eui", "oi"), ("uei", "oi")] {
        dit = dit.replace(ecrit, entendu);
    }
    dit = nasales(&dit);
    for (ecrit, entendu) in [
        ("ph", "f"),
        ("eau", "o"),
        ("au", "o"),
        ("ck", "k"),
        ("qu", "k"),
        ("q", "k"),
    ] {
        dit = dit.replace(ecrit, entendu);
    }
    let dit = consonnes(&dit);
    let sans_pluriel = dit.strip_suffix(['s', 'x']).unwrap_or(&dit);
    let muettes = ["er", "ez", "e", "t", "d"];
    let sans_fin = (muettes.iter())
        .find_map(|fin| sans_pluriel.strip_suffix(fin))
        .unwrap_or(sans_pluriel);
    let nu = sans_fin.strip_suffix('e').unwrap_or(sans_fin);
    match nu.chars().count() < COURT - 1 {
        true => dit,
        false => nu.to_string(),
    }
}

/// « an », « am », « en », « em » s'entendent pareil, sauf devant une voyelle ou une nasale.
fn nasales(mot: &str) -> String {
    let lettres: Vec<char> = mot.chars().collect();
    let mut dit = String::with_capacity(mot.len());
    let mut i = 0;
    while i < lettres.len() {
        let nasale = matches!(lettres[i], 'a' | 'e')
            && matches!(lettres.get(i + 1), Some('n' | 'm'))
            && !(lettres.get(i + 2)).is_some_and(|c| "aeiouynm".contains(*c));
        if nasale {
            dit.push_str("an");
            i += 2;
        } else {
            dit.push(lettres[i]);
            i += 1;
        }
    }
    dit
}

/// Le « c » s'entend « s » ou « k » selon la lettre qui le suit ; une lettre double s'entend une fois ; « y » est « i ».
fn consonnes(mot: &str) -> String {
    let mut dit = String::with_capacity(mot.len());
    let mut lettres = mot.chars().peekable();
    while let Some(c) = lettres.next() {
        let entendue = match (c, lettres.peek()) {
            ('c', Some('e' | 'i' | 'y')) => 's',
            ('c', Some('h')) => 'c',
            ('c', _) => 'k',
            _ => c,
        };
        if !dit.ends_with(entendue) {
            dit.push(entendue);
        }
    }
    dit.replace('y', "i")
}

/// Une suite de lettres, et son alphabet : un bit par lettre qu'elle porte.
#[derive(Debug, Clone)]
struct Forme {
    lettres: Vec<char>,
    alphabet: u64,
}

impl Forme {
    fn de(mot: &str) -> Self {
        Self {
            lettres: mot.chars().collect(),
            alphabet: mot.chars().fold(0, |a, c| a | 1 << (u32::from(c) % 64)),
        }
    }

    /// **Combien de lettres séparent ces deux formes** : en trop, en moins, changées, ou deux voisines échangées. Rien au-delà de ce
    /// qu'on admet pour leur longueur.
    fn fautes(&self, autre: &Self) -> Option<u8> {
        if self.lettres == autre.lettres {
            return Some(0);
        }
        let (a, b) = (&self.lettres, &autre.lettres);
        let admises = match a.len().min(b.len()) {
            n if n < COURT => return None,
            n if n < LONG => 1,
            _ => 2,
        };
        // Une lettre changée ôte une lettre à l'alphabet et lui en donne une : au-delà, inutile de lire.
        let differentes = (self.alphabet ^ autre.alphabet).count_ones() as usize;
        if a.len().abs_diff(b.len()) > admises || differentes > 2 * admises {
            return None;
        }
        #[cfg(test)]
        tests::COMPARES.with(|n| n.set(n.get() + 1));
        let ecart = lettres_d_ecart(a, b);
        (ecart <= admises).then_some(ecart as u8)
    }
}

/// La distance de Damerau et Levenshtein, sans retoucher deux fois la même lettre.
fn lettres_d_ecart(a: &[char], b: &[char]) -> usize {
    let mut avant: Vec<usize> = vec![0; b.len() + 1];
    let mut ligne: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut suivante = vec![i];
        for j in 1..=b.len() {
            let changee = ligne[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut v = changee.min(ligne[j] + 1).min(suivante[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(avant[j - 2] + 1);
            }
            suivante.push(v);
        }
        avant = std::mem::replace(&mut ligne, suivante);
    }
    ligne[b.len()]
}

/// **Un mot du document**, tel qu'il s'écrit et tel qu'il s'entend.
#[derive(Debug, Clone)]
struct Mot {
    plie: String,
    ecrit: Forme,
    entendu: Forme,
    /// Rien que des lettres : un nombre ne se devine pas.
    de_lettres: bool,
}

impl Mot {
    fn de(plie: &str) -> Self {
        Self {
            plie: plie.to_string(),
            ecrit: Forme::de(plie),
            entendu: Forme::de(&son(plie)),
            de_lettres: plie.chars().all(char::is_alphabetic),
        }
    }

    fn se_devine(&self) -> bool {
        self.de_lettres && self.ecrit.lettres.len() >= COURT
    }

    /// **À quel point `autre` répond à ce mot cherché** : 0, le même ; [`LOIN`], pas du tout.
    fn ecart(&self, autre: &Self) -> u8 {
        if self.plie == autre.plie {
            return 0;
        }
        if !self.se_devine() || !autre.de_lettres {
            return LOIN;
        }
        let deux = [
            self.entendu.fautes(&autre.entendu),
            self.ecrit.fautes(&autre.ecrit),
        ];
        (deux.into_iter().flatten().min()).map_or(LOIN, |fautes| 1 + 2 * fautes)
    }
}

/// **Un texte du document, lu une fois** : tel qu'il s'écrit, plié (PLI-1), et ses mots par leur rang dans le [`Lexique`].
#[derive(Debug, Clone)]
pub(super) struct Lu {
    pub(super) dit: String,
    pub(super) plie: String,
    pub(super) mots: Vec<u32>,
}

/// **Les mots différents du document.** Il ne perd rien : un mot que plus aucun texte ne porte ne répond à personne.
#[derive(Debug, Clone, Default)]
pub(super) struct Lexique {
    rangs: HashMap<String, u32>,
    mots: Vec<Mot>,
}

impl Lexique {
    /// Lit ce texte — ou garde la lecture d'avant, s'il n'a pas changé.
    pub(super) fn lire(&mut self, avant: Option<Lu>, dit: &str) -> Lu {
        if let Some(lu) = avant.filter(|lu| lu.dit == dit) {
            return lu;
        }
        #[cfg(test)]
        tests::LUS.with(|n| n.set(n.get() + 1));
        let plie = pli(dit);
        let mots = mots_situes(&plie).map(|(_, m)| self.rang(m)).collect();
        Lu {
            dit: dit.to_string(),
            plie,
            mots,
        }
    }

    fn rang(&mut self, mot: &str) -> u32 {
        if let Some(rang) = self.rangs.get(mot) {
            return *rang;
        }
        let rang = self.mots.len() as u32;
        self.rangs.insert(mot.to_string(), rang);
        self.mots.push(Mot::de(mot));
        rang
    }

    /// Compare ce mot cherché à tous ceux du document, une fois.
    fn chercher(&self, plie: &str) -> Cherche {
        let mot = Mot::de(plie);
        let ecarts = self.mots.iter().map(|m| mot.ecart(m)).collect();
        let coupes = plie.char_indices().skip(1).filter(|_| mot.se_devine());
        let coupes = coupes
            .filter_map(|(i, _)| Some((*self.rangs.get(&plie[..i])?, *self.rangs.get(&plie[i..])?)))
            .collect();
        Cherche {
            mot,
            ecarts,
            coupes,
        }
    }
}

/// **Un mot cherché, devant le lexique.**
struct Cherche {
    mot: Mot,
    /// L'écart de chaque mot du lexique, à son rang.
    ecarts: Vec<u8>,
    /// Les paires de mots du document qui, collés, font celui-ci.
    coupes: Vec<(u32, u32)>,
}

impl Cherche {
    /// **Ce qui lui répond le mieux dans ce texte**, et de combien il s'en écarte : le premier mot, à égalité.
    fn meilleur(&self, mots: &[u32]) -> (u8, Option<u32>) {
        let mut meilleur = (LOIN, None);
        for rang in mots {
            let ecart = self.ecarts[*rang as usize];
            if ecart < meilleur.0 {
                meilleur = (ecart, Some(*rang));
            }
        }
        let coupe = !self.coupes.is_empty()
            && meilleur.0 > COUPE
            && (mots.windows(2)).any(|p| self.coupes.contains(&(p[0], p[1])));
        if coupe {
            return (COUPE, None);
        }
        meilleur
    }

    /// Les mots du texte qui se lisent à la place de celui-ci : lui-même s'il y est, le sien sinon, ou les deux morceaux.
    fn lus(
        &self,
        (ecart, rang): (u8, Option<u32>),
        mots: &[u32],
        lexique: &Lexique,
    ) -> Vec<String> {
        let dire = |rang: u32| lexique.mots[rang as usize].plie.clone();
        match (ecart, rang) {
            (_, Some(rang)) => vec![dire(rang)],
            (COUPE, None) => (mots.windows(2))
                .find(|p| self.coupes.contains(&(p[0], p[1])))
                .map_or_else(Vec::new, |p| vec![dire(p[0]), dire(p[1])]),
            _ => vec![self.mot.plie.clone()],
        }
    }
}

impl Index {
    /// **Ce que cette recherche trouve** : ce qui répond mot pour mot, les meilleurs d'abord (TROUVE-1) ; puis, dessous, ce qui y
    /// répond à peu près (PROCHE-2). Une recherche vide ne trouve rien.
    pub fn chercher(&self, requete: &str) -> Vec<Trouve> {
        let mut trouves = self.exacts(requete);
        trouves.extend(self.proches(requete));
        trouves
    }

    /// **Ce qui répond à peu près**, le plus proche d'abord ; à égalité, l'ordre de l'index, les nœuds d'une même membrane ensemble.
    fn proches(&self, requete: &str) -> Vec<Trouve> {
        let exacts = mots_de(requete);
        let plie = pli(requete);
        let cherches: Vec<Cherche> = mots_situes(&plie)
            .map(|(_, m)| self.lexique.chercher(m))
            .collect();
        // Rien à deviner : « 3.5 » ne ramène pas tout ce qui porte un 3 et un 5.
        if !cherches.iter().any(|c| c.mot.se_devine()) {
            return Vec::new();
        }
        let mut notes: Vec<(u32, bool, Trouve)> = (self.entrees.iter())
            .filter_map(|e| {
                let (note, lus) = self.a_peu_pres(e, &cherches, &exacts)?;
                let trouve = Trouve {
                    tableau: self.tableaux[e.tableau].clone(),
                    id: e.id.clone(),
                    genre: e.genre,
                    debuts: 0,
                    membranes: e.membranes.clone(),
                    lus,
                };
                Some((note, e.d_une_ia, trouve))
            })
            .collect();
        notes.sort_by_key(|(note, ..)| *note);
        (notes.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)))
            .flat_map(|egaux| regrouper_par_membrane(egaux.iter().map(|n| n.2.clone()).collect()))
            .collect()
    }

    /// **De combien ce texte s'écarte de ce qu'on cherche**, et ses mots qui y répondent — rien si l'un des mots cherchés n'y a
    /// aucun répondant, ou s'il les dit tous exactement.
    fn a_peu_pres(
        &self,
        e: &Entree,
        cherches: &[Cherche],
        exacts: &[String],
    ) -> Option<(u32, Vec<String>)> {
        let mut meilleurs: Vec<(u8, Option<u32>)> =
            cherches.iter().map(|c| c.meilleur(&e.mots)).collect();
        // Sans un seul mot qui réponde, il ne reste que ce qui se lit au milieu des siens : c'est l'affaire de l'exact.
        if meilleurs.iter().all(|m| m.0 == LOIN) {
            return None;
        }
        for (c, meilleur) in cherches.iter().zip(&mut meilleurs) {
            if meilleur.0 > DEDANS && e.plie.contains(&c.mot.plie) {
                *meilleur = (DEDANS, None);
            }
            if meilleur.0 == LOIN {
                return None;
            }
        }
        if exacts.iter().all(|m| e.plie.contains(m.as_str())) {
            return None;
        }
        let note = meilleurs.iter().map(|m| u32::from(m.0)).sum();
        let lus = (cherches.iter().zip(meilleurs))
            .flat_map(|(c, meilleur)| c.lus(meilleur, &e.mots, &self.lexique))
            .collect();
        Some((note, lus))
    }
}

/// Où ce mot se lit dans un texte plié : là où il est un mot entier, sinon au milieu des autres.
fn ou_se_lit(plie: &str, mot: &str) -> Vec<(usize, usize)> {
    let entiers: Vec<(usize, usize)> = mots_situes(plie)
        .filter(|(_, m)| *m == mot)
        .map(|(debut, m)| (debut, m.len()))
        .collect();
    match entiers.is_empty() {
        true => (plie.match_indices(mot))
            .map(|(debut, m)| (debut, m.len()))
            .collect(),
        false => entiers,
    }
}

/// **La phrase qui porte le plus de ces mots** ; la première, à égalité.
pub(super) fn phrase_des(texte: &str, lus: &[String]) -> String {
    let portes = |phrase: &str| {
        let plie = pli(phrase);
        lus.iter()
            .filter(|m| !ou_se_lit(&plie, m).is_empty())
            .count()
    };
    let mut meilleure = (0, "");
    for phrase in phrases(texte) {
        let n = portes(phrase);
        if n > meilleure.0 || meilleure.1.is_empty() {
            meilleure = (n, phrase);
        }
    }
    meilleure.1.to_string()
}

impl Trouve {
    /// Il répond à peu près, pas mot pour mot.
    pub fn a_peu_pres(&self) -> bool {
        !self.lus.is_empty()
    }

    /// **Ce qui s'éclaire dans cette phrase de lui** : les mots cherchés ; à peu près, ceux du texte qui leur répondent.
    pub fn eclats(&self, phrase: &str, requete: &str) -> Vec<(usize, usize)> {
        if !self.a_peu_pres() {
            return super::eclats(phrase, requete);
        }
        super::eclairer(phrase, |plie| {
            (self.lus.iter()).flat_map(|m| ou_se_lit(plie, m)).collect()
        })
    }
}

#[cfg(test)]
mod tests;
