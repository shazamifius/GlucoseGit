//! **Retrouver un mot écrit autrement** (fiches 687 et 688) : ce que `Ctrl+F` met sous les résultats exacts, « À peu près ».
//!
//! # PROCHE-1 — un mot répond aussi à qui l'écrit autrement
//!
//! Un mot du document répond à un mot cherché s'il **sonne pareil** ([`son`] : « farmacie » et « pharmacie »), s'il n'en est qu'à
//! **une lettre** — en trop, en moins, changée, ou deux échangées ; deux à partir de huit lettres —, ou s'il est le même coupé par
//! une espace (« chat gpt »). **Un trait d'union, une espace ou rien se valent** : « rendez-vous », « rendezvous ». La différence est aussi souvent dans la note que dans la recherche : on ne regarde pas de quel côté
//! elle est. Un mot de moins de quatre lettres ne se devine pas, un nombre non plus.
//!
//! # PROCHE-2 — l'exact ne bouge pas
//!
//! Ce qui répond mot pour mot garde sa place et son ordre ; ce qui répond à peu près vient **après**, à chaque fois. L'attendre
//! d'une recherche vide n'aiderait pas : sur un vrai tableau, le mot juste est presque toujours écrit quelque part.
//!
//! # PROCHE-3 — le plus proche d'abord
//!
//! Le même mot autrement lié, puis ce qui sonne pareil ; puis une lettre oubliée, en trop ou échangée avec sa voisine ; puis une
//! lettre changée, qui fait plus souvent un autre mot. À égalité, celui qui s'écrit le plus comme lui.
//!
//! # Le coût
//!
//! On ne compare pas la recherche aux textes, mais aux mots **différents** du document ([`Lexique`]), et l'alphabet de chacun en
//! écarte presque tous sans les lire. Un texte n'est ensuite qu'une suite de rangs dans ce lexique. Quand le document change, seuls
//! les textes changés se relisent.

use super::index::{Index, Porte};
use super::lexique::{mots_lies, mots_situes, Ecart, Lexique, Mot, LOIN};
use super::{phrases, pli, regrouper_par_membrane, Trouve};

/// L'écart d'un mot qui se lit au milieu d'un autre, et celui d'un mot coupé par une espace.
const DEDANS: Ecart = (1, 0);
const COUPE: Ecart = (0, 0);

/// **Un mot cherché, devant le lexique.**
struct Cherche {
    mot: Mot,
    /// L'écart de chaque mot du lexique, à son rang.
    ecarts: Vec<Ecart>,
    /// Les paires de mots du document qui, collés, font celui-ci.
    coupes: Vec<(u32, u32)>,
    /// Les places dont un mot peut lui répondre, et celles où il se lit, seul ou au milieu d'un autre.
    repond: Vec<bool>,
    dedans: Vec<Porte>,
}

/// Ce dont un texte s'écarte de toute la recherche : la somme des écarts de ses mots.
type Note = (u32, u32);

impl Cherche {
    /// **Ce qui lui répond le mieux dans ce texte**, et de combien il s'en écarte : le premier mot, à égalité.
    fn meilleur(&self, mots: &[u32]) -> (Ecart, Option<u32>) {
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
        (ecart, rang): (Ecart, Option<u32>),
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
    /// **Ce qui répond à peu près**, le plus proche d'abord ; à égalité, l'ordre de l'index, les nœuds d'une même membrane ensemble.
    /// `exactes` répondent déjà mot pour mot.
    pub(super) fn proches(&self, requete: &str, exactes: &[Option<usize>]) -> Vec<Trouve> {
        let plie = pli(requete);
        let mut colle = plie.clone();
        // Du dernier au premier : ôter un trait ne déplace que ce qui le suit.
        for (debut, lie) in mots_lies(&plie).collect::<Vec<_>>().into_iter().rev() {
            colle.replace_range(debut..debut + lie.len(), &lie.replace('-', ""));
        }
        // Un mot lié se cherche morceau par morceau, et d'un bloc.
        let mut lectures = vec![self.lire_la_recherche(&plie)];
        if colle != plie {
            lectures.push(self.lire_la_recherche(&colle));
        }
        // Rien à deviner : « 3.5 » ne ramène pas tout ce qui porte un 3 et un 5.
        lectures.retain(|l| l.iter().any(|c| c.mot.se_devine()));
        let mut notes: Vec<(Note, usize, Vec<String>)> = (exactes.iter().enumerate())
            .filter(|(_, exacte)| exacte.is_none())
            .filter_map(|(place, _)| {
                let (note, lus) = (lectures.iter())
                    .filter_map(|cherches| self.a_peu_pres(place, cherches))
                    .min_by_key(|(note, _)| *note)?;
                Some((note, place, lus))
            })
            .collect();
        notes.sort_unstable_by_key(|(note, place, _)| (*note, self.ordre(*place)));
        let egaux = |a: &(Note, usize, _), b: &(Note, usize, _)| {
            (a.0, self.ordre(a.1).0) == (b.0, self.ordre(b.1).0)
        };
        let trouve = |(_, place, lus): &(_, usize, Vec<String>)| {
            self.trouve(*place, (false, 0), lus.clone())
        };
        (notes.chunk_by(egaux))
            .flat_map(|egaux| regrouper_par_membrane(egaux.iter().map(trouve).collect()))
            .collect()
    }

    /// Chaque mot cherché, et les places où il peut répondre : par un mot du lexique, par deux qui le font, ou au milieu d'un autre.
    fn lire_la_recherche(&self, plie: &str) -> Vec<Cherche> {
        (mots_situes(plie))
            .map(|(_, m)| self.lire_un_mot(m))
            .collect()
    }

    fn lire_un_mot(&self, plie: &str) -> Cherche {
        let mot = Mot::de(plie);
        let ecarts = self.lexique.ecarts(&mot);
        let coupes = plie.char_indices().skip(1).filter(|_| mot.se_devine());
        let rang = |m: &str| self.lexique.rang_de(m);
        let coupes: Vec<(u32, u32)> = coupes
            .filter_map(|(i, _)| Some((rang(&plie[..i])?, rang(&plie[i..])?)))
            .collect();
        let mut repond = vec![false; self.entrees.len()];
        let des_ecarts = (0_u32..).zip(&ecarts).filter(|(_, e)| **e != LOIN);
        for rang in des_ecarts.map(|(r, _)| r).chain(coupes.iter().map(|c| c.0)) {
            for place in self.lexique.porteurs_et_lies(rang) {
                repond[*place as usize] = true;
            }
        }
        Cherche {
            dedans: self.portent(plie),
            mot,
            ecarts,
            coupes,
            repond,
        }
    }

    /// **De combien ce texte s'écarte de ce qu'on cherche**, et ses mots qui y répondent — rien si l'un des mots cherchés n'y a
    /// aucun répondant.
    fn a_peu_pres(&self, place: usize, cherches: &[Cherche]) -> Option<(Note, Vec<String>)> {
        let ici = |c: &Cherche| c.dedans[place] != Porte::Rien;
        // Presque tous s'arrêtent là, sans que leurs mots se relisent.
        let possible = cherches.iter().all(|c| c.repond[place] || ici(c));
        if !possible || !cherches.iter().any(|c| c.repond[place]) {
            return None;
        }
        let mots = &self.entrees[place].lu.mots;
        let mut meilleurs: Vec<(Ecart, Option<u32>)> =
            cherches.iter().map(|c| c.meilleur(mots)).collect();
        // Sans un seul mot qui réponde, il ne reste que ce qui se lit au milieu des siens : c'est l'affaire de l'exact.
        if meilleurs.iter().all(|m| m.0 == LOIN) {
            return None;
        }
        for (c, meilleur) in cherches.iter().zip(&mut meilleurs) {
            if meilleur.0 > DEDANS && ici(c) {
                *meilleur = (DEDANS, None);
            }
            if meilleur.0 == LOIN {
                return None;
            }
        }
        let note = (meilleurs.iter()).fold((0, 0), |(pres, ecrit), (m, _)| {
            (pres + u32::from(m.0), ecrit + u32::from(m.1))
        });
        let lus = (cherches.iter().zip(meilleurs))
            .flat_map(|(c, meilleur)| c.lus(meilleur, mots, &self.lexique))
            .collect();
        Some((note, lus))
    }
}

/// Où ce mot se lit dans un texte plié : là où il est un mot entier, lié ou non, sinon au milieu des autres.
fn ou_se_lit(plie: &str, mot: &str) -> Vec<(usize, usize)> {
    let entiers: Vec<(usize, usize)> = mots_situes(plie)
        .filter(|(_, m)| *m == mot)
        .chain(mots_lies(plie).filter(|(_, m)| m.replace('-', "") == mot))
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
