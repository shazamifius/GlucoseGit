//! **Les mots différents d'un document** (INDEX-1) : comment chacun s'écrit et s'entend, de combien il s'écarte d'un autre, et
//! quels textes le portent.

use super::pli;
use std::collections::HashMap;

/// Sous cette longueur, un mot ne se devine pas.
const COURT: usize = 4;
/// À partir de cette longueur, un mot peut différer de deux lettres.
const LONG: usize = 8;
/// **De combien un mot s'écarte de celui qu'on cherche** : au plus près, de l'oreille ou de l'écrit ; puis, à égalité, de l'écrit —
/// « lis » et « lycée » sonnent pareil à trop d'autres.
pub(super) type Ecart = (u8, u8);
/// L'écart d'un mot qui ne répond pas.
pub(super) const LOIN: Ecart = (u8::MAX, u8::MAX);

/// Ce que pèse une lettre oubliée, en trop ou échangée avec sa voisine, et une lettre changée. Deux des plus lourdes pèsent moins
/// que trois des plus légères : le poids dit aussi leur nombre.
const OUBLIEE: usize = 4;
const CHANGEE: usize = 5;

/// Les mots d'un texte plié, et l'octet où chacun commence.
pub(super) fn mots_situes(plie: &str) -> impl Iterator<Item = (usize, &str)> {
    let depart = plie.as_ptr() as usize;
    plie.split(|c: char| !c.is_alphanumeric())
        .filter(|m| !m.is_empty())
        .map(move |m| (m.as_ptr() as usize - depart, m))
}

/// **Les mots liés par un trait d'union**, et l'octet où chacun commence. Une date ou un numéro n'en est pas un.
pub(super) fn mots_lies(plie: &str) -> impl Iterator<Item = (usize, &str)> {
    let depart = plie.as_ptr() as usize;
    plie.split(|c: char| c != '-' && !c.is_alphanumeric())
        .map(|m| m.trim_matches('-'))
        .filter(|m| m.contains('-') && m.contains(char::is_alphabetic))
        .map(move |m| (m.as_ptr() as usize - depart, m))
}

/// « ch » se dit « k » devant une consonne, et au début de ces mots venus du grec ; « ps » y perd son « p ».
const DEBUTS: [(&str, &str); 7] = [
    ("ps", "s"),
    ("chao", "kao"),
    ("charis", "karis"),
    ("chiro", "kiro"),
    ("choeu", "keu"),
    ("chol", "kol"),
    ("chor", "kor"),
];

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
    let debut = (DEBUTS.iter()).find_map(|(ecrit, dite)| Some((dit.strip_prefix(ecrit)?, dite)));
    if let Some((suite, dite)) = debut {
        dit = format!("{dite}{suite}");
    }
    for (ecrit, entendu) in [("oeu", "eu"), ("oei", "oi"), ("eui", "oi"), ("uei", "oi")] {
        dit = dit.replace(ecrit, entendu);
    }
    dit = nasales(&dit);
    for (ecrit, entendu) in [
        ("ph", "f"),
        ("chr", "kr"),
        ("chl", "kl"),
        ("chn", "kn"),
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

/// Combien de lettres peuvent différer entre deux mots dont le plus court en a tant.
fn admises(lettres: usize) -> usize {
    match lettres {
        n if n < COURT => 0,
        n if n < LONG => 1,
        _ => 2,
    }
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

    /// **Ce qui sépare ces deux formes** : le poids des lettres en trop, en moins, changées, ou échangées avec leur voisine. Rien
    /// au-delà du nombre qu'on admet pour leur longueur.
    fn fautes(&self, autre: &Self) -> Option<u8> {
        if self.lettres == autre.lettres {
            return Some(0);
        }
        let (a, b) = (&self.lettres, &autre.lettres);
        let admises = admises(a.len().min(b.len()));
        if admises == 0 {
            return None;
        }
        // Une lettre changée ôte une lettre à l'alphabet et lui en donne une : au-delà, inutile de lire.
        let differentes = (self.alphabet ^ autre.alphabet).count_ones() as usize;
        if a.len().abs_diff(b.len()) > admises || differentes > 2 * admises {
            return None;
        }
        #[cfg(test)]
        compte::COMPARES.with(|n| n.set(n.get() + 1));
        let ecart = lettres_d_ecart(a, b);
        (ecart <= admises * CHANGEE).then_some(ecart as u8)
    }
}

/// La distance de Damerau et Levenshtein, sans retoucher deux fois la même lettre, chaque faute à son poids (PROCHE-3).
fn lettres_d_ecart(a: &[char], b: &[char]) -> usize {
    let mut avant: Vec<usize> = vec![0; b.len() + 1];
    let mut ligne: Vec<usize> = (0..=b.len()).map(|j| j * OUBLIEE).collect();
    for i in 1..=a.len() {
        let mut suivante = vec![i * OUBLIEE];
        for j in 1..=b.len() {
            let changee = ligne[j - 1] + CHANGEE * usize::from(a[i - 1] != b[j - 1]);
            let mut v = changee.min(ligne[j].min(suivante[j - 1]) + OUBLIEE);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(avant[j - 2] + OUBLIEE);
            }
            suivante.push(v);
        }
        avant = std::mem::replace(&mut ligne, suivante);
    }
    ligne[b.len()]
}

/// **Un mot du document**, tel qu'il s'écrit et tel qu'il s'entend.
#[derive(Debug, Clone)]
pub(super) struct Mot {
    pub(super) plie: String,
    ecrit: Forme,
    entendu: Forme,
    /// Rien que des lettres : un nombre ne se devine pas.
    de_lettres: bool,
}

impl Mot {
    pub(super) fn de(plie: &str) -> Self {
        Self {
            plie: plie.to_string(),
            ecrit: Forme::de(plie),
            entendu: Forme::de(&son(plie)),
            de_lettres: plie.chars().all(char::is_alphabetic),
        }
    }

    pub(super) fn se_devine(&self) -> bool {
        self.de_lettres && self.ecrit.lettres.len() >= COURT
    }

    /// **À quel point `autre` répond à ce mot cherché** : rien, le même ; [`LOIN`], pas du tout.
    fn ecart(&self, autre: &Self) -> Ecart {
        if self.plie == autre.plie {
            return (0, 0);
        }
        if !self.se_devine() || !autre.de_lettres {
            return LOIN;
        }
        let deux = [
            self.entendu.fautes(&autre.entendu),
            self.ecrit.fautes(&autre.ecrit),
        ];
        (deux.into_iter().flatten().min()).map_or(LOIN, |fautes| {
            let ecrit = lettres_d_ecart(&self.ecrit.lettres, &autre.ecrit.lettres);
            (1 + fautes, ecrit.min(u8::MAX as usize) as u8)
        })
    }
}

/// **Ce qui écarte un mot sans le lire** : ses alphabets et ses longueurs, à l'écrit et à l'oreille. Rangés à la suite, tout un
/// lexique se parcourt sans aller chercher chaque mot en mémoire.
#[derive(Debug, Clone, Copy)]
struct Traits {
    ecrit: u64,
    entendu: u64,
    lettres: (u8, u8),
}

impl Traits {
    fn de(mot: &Mot) -> Self {
        let combien = |f: &Forme| f.lettres.len().min(u8::MAX as usize) as u8;
        Self {
            ecrit: mot.ecrit.alphabet,
            entendu: mot.entendu.alphabet,
            lettres: (combien(&mot.ecrit), combien(&mot.entendu)),
        }
    }

    /// Ces deux mots peuvent-ils se répondre ? Faux, c'est sûr ; vrai, il faut les lire.
    fn peut_repondre(self, autre: Self) -> bool {
        let pres = |a: u64, b: u64, m: u8, n: u8| {
            let admises = admises(usize::from(m.min(n)));
            usize::from(m.abs_diff(n)) <= admises && (a ^ b).count_ones() as usize <= 2 * admises
        };
        pres(self.ecrit, autre.ecrit, self.lettres.0, autre.lettres.0)
            || pres(self.entendu, autre.entendu, self.lettres.1, autre.lettres.1)
    }
}

/// **Un texte du document, lu une fois** : tel qu'il s'écrit, plié (PLI-1), et ses mots par leur rang dans le [`Lexique`] —
/// ceux qu'un trait d'union lie, d'un bloc, après tous les autres.
#[derive(Debug, Clone, Default)]
pub(super) struct Lu {
    pub(super) dit: String,
    pub(super) plie: String,
    pub(super) mots: Vec<u32>,
}

/// **Les mots différents du document, et les textes qui portent chacun** (INDEX-1). Il ne perd rien : un mot que plus aucun texte
/// ne porte ne répond à personne.
#[derive(Debug, Clone, Default)]
pub(super) struct Lexique {
    rangs: HashMap<String, u32>,
    pub(super) mots: Vec<Mot>,
    traits: Vec<Traits>,
    porteurs: Vec<Vec<u32>>,
    /// Ceux qui l'écrivent avec un trait d'union : il ne s'y lit pas mot pour mot.
    lies: Vec<Vec<u32>>,
}

impl Lexique {
    /// Lit ce texte, qui a sa place dans l'index.
    pub(super) fn lire(&mut self, place: u32, dit: &str) -> Lu {
        #[cfg(test)]
        compte::LUS.with(|n| n.set(n.get() + 1));
        let plie = pli(dit);
        let mut mots: Vec<u32> = mots_situes(&plie).map(|(_, m)| self.rang(m)).collect();
        let ecrits = mots.len();
        mots.extend(mots_lies(&plie).map(|(_, m)| self.rang(&m.replace('-', ""))));
        for rang in differents(&mots[..ecrits]) {
            self.porteurs[rang as usize].push(place);
        }
        for rang in differents(&mots[ecrits..]) {
            self.lies[rang as usize].push(place);
        }
        Lu {
            dit: dit.to_string(),
            plie,
            mots,
        }
    }

    /// Ce texte n'est plus là : ses mots ne mènent plus à lui.
    pub(super) fn oublier(&mut self, place: u32, lu: &Lu) {
        for rang in differents(&lu.mots) {
            self.porteurs[rang as usize].retain(|p| *p != place);
            self.lies[rang as usize].retain(|p| *p != place);
        }
    }

    fn rang(&mut self, mot: &str) -> u32 {
        if let Some(rang) = self.rangs.get(mot) {
            return *rang;
        }
        let rang = self.mots.len() as u32;
        self.rangs.insert(mot.to_string(), rang);
        let mot = Mot::de(mot);
        self.traits.push(Traits::de(&mot));
        self.porteurs.push(Vec::new());
        self.lies.push(Vec::new());
        self.mots.push(mot);
        rang
    }

    pub(super) fn rang_de(&self, mot: &str) -> Option<u32> {
        self.rangs.get(mot).copied()
    }

    /// Les places des textes qui portent ce mot, et de ceux qui l'écrivent avec un trait d'union.
    pub(super) fn porteurs_et_lies(&self, rang: u32) -> impl Iterator<Item = &u32> {
        let rang = rang as usize;
        self.porteurs[rang].iter().chain(&self.lies[rang])
    }

    /// Les places des textes qui portent ce mot.
    pub(super) fn porteurs(&self, rang: u32) -> &[u32] {
        &self.porteurs[rang as usize]
    }

    /// **Les mots où ces lettres se lisent**, à la suite ; rien quand ils ont plus de porteurs que ce nombre de textes : les y lire
    /// va plus vite.
    pub(super) fn contenant(&self, lettres: &str, textes: usize) -> Option<Vec<u32>> {
        let alphabet = Forme::de(lettres).alphabet;
        let (mut mots, mut combien) = (Vec::new(), 0);
        for (i, t) in self.traits.iter().enumerate() {
            if t.ecrit & alphabet == alphabet && self.mots[i].plie.contains(lettres) {
                combien += self.porteurs[i].len();
                if combien > textes {
                    return None;
                }
                mots.push(i as u32);
            }
        }
        Some(mots)
    }

    /// L'écart de ce mot à chaque mot du document, à son rang.
    pub(super) fn ecarts(&self, mot: &Mot) -> Vec<Ecart> {
        let traits = Traits::de(mot);
        (self.traits.iter().zip(&self.mots))
            .map(|(t, m)| match traits.peut_repondre(*t) {
                true => mot.ecart(m),
                false => LOIN,
            })
            .collect()
    }
}

/// Ces rangs, chacun une fois.
fn differents(mots: &[u32]) -> Vec<u32> {
    let mut mots = mots.to_vec();
    mots.sort_unstable();
    mots.dedup();
    mots
}

#[cfg(test)]
pub(super) mod compte {
    use std::cell::Cell;

    thread_local! {
        /// Combien de fois deux mots se sont comparés lettre à lettre.
        pub(in crate::recherche) static COMPARES: Cell<usize> = const { Cell::new(0) };
        /// Combien de textes l'index a lus.
        pub(in crate::recherche) static LUS: Cell<usize> = const { Cell::new(0) };
    }
}
