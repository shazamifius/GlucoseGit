//! **Ce qu'est un fil** (ORDRE-2, fiches 586 et 587) : une discussion se reconnaît aux flèches et aux mains, sans lire un texte.
//!
//! * Une flèche est **une réponse** si elle joint deux textes de deux mains, si elle porte le mot du geste « Répondre », ou si
//!   elle touche une photo.
//! * **Un fil** est ce que des flèches relient, si on y a répondu au moins une fois d'une main à l'autre, si au moins la
//!   moitié des flèches entre deux mains le disent, et si aucune ne dit autre chose.
//! * Une flèche d'une main à elle-même ne joint que deux fils. Au moindre doute, ce n'en est pas un, et rien n'y bouge.
//!
//! Un schéma dessiné à deux n'est pas une discussion : c'est lui que ces conditions écartent.

use super::arbre::{Arbre, Sorte};
use super::Savoir;
use crate::geometry::{ARRONDI, RIEN};
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

/// Le mot que porte la flèche du geste « Répondre ».
pub const REPONSE: &str = "réponse";

/// Une flèche entre deux textes ou photos de l'arbre.
struct Lien {
    de: usize,
    vers: usize,
    /// Deux textes, de deux mains.
    croise: bool,
    repond: bool,
    /// Elle dit autre chose que « réponse ».
    autre_mot: bool,
    reponse: bool,
}

/// Des ensembles qui se réunissent.
pub(super) struct Reunis(Vec<usize>);

impl Reunis {
    pub(super) fn de(n: usize) -> Self {
        Self((0..n).collect())
    }

    pub(super) fn tete(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    pub(super) fn joindre(&mut self, a: usize, b: usize) {
        let (a, b) = (self.tete(a), self.tete(b));
        // Le plus petit rang mène : le même résultat, quel que soit l'ordre des flèches.
        self.0[a.max(b)] = a.min(b);
    }
}

/// Les fils du tableau, chacun dans l'ordre où il se lit. `mains` : qui a écrit chaque texte ; un texte qu'elle ne nomme pas
/// est de l'humain d'ici. `dehors` : ce qu'une main a sorti de son fil.
pub(super) fn fils(board: &Board, arbre: &Arbre<'_>, savoir: &Savoir) -> Vec<Vec<usize>> {
    let liens = liens(board, arbre, savoir);
    let n = arbre.noeuds.len();
    let (mut tout, mut repondus) = (Reunis::de(n), Reunis::de(n));
    for l in &liens {
        tout.joindre(l.de, l.vers);
        if l.reponse {
            repondus.joindre(l.de, l.vers);
        }
    }
    let vrais: HashSet<usize> = (liens.iter())
        .filter(|l| l.croise && l.repond)
        .map(|l| repondus.tete(l.de))
        .collect();
    let mut groupes: HashMap<usize, Vec<&Lien>> = HashMap::new();
    for l in &liens {
        groupes.entry(tout.tete(l.de)).or_default().push(l);
    }
    let mut tetes: Vec<usize> = (groupes.iter())
        .filter(|(_, g)| est_un_fil(g, &vrais, &mut repondus))
        .map(|(tete, _)| *tete)
        .collect();
    tetes.sort_unstable();
    let mut membres: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        membres.entry(tout.tete(i)).or_default().push(i);
    }
    (tetes.iter())
        .filter_map(|t| {
            Some(dans_l_ordre(
                arbre,
                membres.remove(t)?,
                &groupes[t],
                &savoir.naissances,
            ))
        })
        .collect()
}

/// **Les discussions de ce tableau** : les nœuds de chacune, dans l'ordre où elle se lit. Aucun texte ne se lit.
pub fn les_discussions(board: &Board, savoir: &Savoir) -> Vec<Vec<String>> {
    let arbre = Arbre::de(board);
    let noms = |f: &Vec<usize>| (f.iter().map(|i| arbre.noeuds[*i].id.to_string())).collect();
    (fils(board, &arbre, savoir).iter()).map(noms).collect()
}

fn est_un_fil(groupe: &[&Lien], vrais: &HashSet<usize>, repondus: &mut Reunis) -> bool {
    let croises = groupe.iter().filter(|l| l.croise);
    let (mut entre_mains, mut dits) = (0, 0);
    for l in croises {
        entre_mains += 1;
        dits += usize::from(l.repond);
    }
    let mut suites = groupe.iter().filter(|l| !l.reponse);
    !groupe.iter().any(|l| l.autre_mot)
        && dits > 0
        && 2 * dits >= entre_mains
        && suites.all(|l| [l.de, l.vers].map(|i| vrais.contains(&repondus.tete(i))) == [true, true])
}

fn liens(board: &Board, arbre: &Arbre<'_>, savoir: &Savoir) -> Vec<Lien> {
    let (mains, dehors) = (&savoir.mains, &savoir.dehors);
    let bout = |id: &Option<String>| {
        let i = arbre.rang(id.as_deref()?)?;
        let sorte = arbre.noeuds[i].sorte;
        let compte = matches!(sorte, Sorte::Texte | Sorte::Photo);
        (compte && !dehors.contains(arbre.noeuds[i].id)).then_some(i)
    };
    let lien = |a: &Annotation| {
        let Annotation::Arrow {
            source_id,
            target_id,
            text,
            predicate,
            ..
        } = a
        else {
            return None;
        };
        let (de, vers) = (bout(source_id)?, bout(target_id)?);
        if de == vers {
            return None;
        }
        let deux_textes = [de, vers].map(|i| arbre.noeuds[i].sorte) == [Sorte::Texte; 2];
        let main = |i: usize| mains.get(arbre.noeuds[i].id);
        let croise = deux_textes && main(de) != main(vers);
        let mot = text.as_deref().unwrap_or_default().trim();
        let repond = mot == REPONSE;
        Some(Lien {
            de,
            vers,
            croise,
            repond,
            // Une photo est montrée, pas répondue : sa flèche dit ce qu'elle veut.
            autre_mot: deux_textes && (predicate.is_some() || !(mot.is_empty() || repond)),
            reponse: croise || repond || !deux_textes,
        })
    };
    board.annotations.iter().filter_map(lien).collect()
}

/// **L'ordre d'un fil** : celui que la main lui a donné, s'il est déjà en colonne ; puis celui où ses textes sont nés. Une photo
/// suit le texte que sa flèche touche.
fn dans_l_ordre(
    arbre: &Arbre<'_>,
    membres: Vec<usize>,
    liens: &[&Lien],
    naissances: &HashMap<String, i64>,
) -> Vec<usize> {
    let mut poses: Vec<usize> = colonne(arbre, &membres);
    let nes = de_la_premiere_a_la_derniere(arbre, membres, naissances);
    let rang: HashMap<usize, usize> = (nes.iter().enumerate()).map(|(k, i)| (*i, k)).collect();
    let naissance = |i: &usize| rang.get(i).copied();
    let restent: Vec<usize> = (nes.iter().copied())
        .filter(|i| !poses.contains(i))
        .collect();
    let voisin = |i: usize| {
        let autres = liens.iter().filter_map(|l| match (l.de == i, l.vers == i) {
            (true, _) => Some(l.vers),
            (_, true) => Some(l.de),
            _ => None,
        });
        autres.min_by_key(|v| (arbre.noeuds[*v].sorte != Sorte::Texte, naissance(v)))
    };
    let (textes, mut photos): (Vec<usize>, Vec<usize>) =
        (restent.into_iter()).partition(|i| arbre.noeuds[*i].sorte == Sorte::Texte);
    poses.extend(textes);
    // La dernière née d'abord : posées juste après leur texte, elles s'y lisent dans l'ordre.
    photos.reverse();
    while !photos.is_empty() {
        let avant = photos.len();
        photos.retain(|&p| {
            let place = voisin(p).and_then(|v| poses.iter().position(|x| *x == v));
            if let Some(k) = place {
                poses.insert(k + 1, p);
            }
            place.is_none()
        });
        if photos.len() == avant {
            poses.append(&mut photos);
        }
    }
    poses
}

/// **Dans l'ordre où ils sont nés** ; nés ensemble, de haut en bas à l'écran. Celui dont personne ne sait le jour se glisse
/// juste avant le premier qui est plus bas que lui. Jamais l'ordre du dessin : mettre un nœud devant ne change pas une discussion.
fn de_la_premiere_a_la_derniere(
    arbre: &Arbre<'_>,
    membres: Vec<usize>,
    naissances: &HashMap<String, i64>,
) -> Vec<usize> {
    let jour = |i: &usize| naissances.get(arbre.noeuds[*i].id);
    let plus_haut = |a: &usize, b: &usize| {
        let (p, q) = (arbre.noeuds[*a].boite, arbre.noeuds[*b].boite);
        (p.top.total_cmp(&q.top))
            .then(p.left.total_cmp(&q.left))
            .then(arbre.noeuds[*a].id.cmp(arbre.noeuds[*b].id))
    };
    let (mut nes, mut sans_jour): (Vec<usize>, Vec<usize>) =
        membres.into_iter().partition(|i| jour(i).is_some());
    nes.sort_by(|a, b| jour(a).cmp(&jour(b)).then(plus_haut(a, b)));
    sans_jour.sort_by(plus_haut);
    for i in sans_jour {
        let place = nes.iter().position(|j| plus_haut(&i, j).is_lt());
        nes.insert(place.unwrap_or(nes.len()), i);
    }
    nes
}

/// **Ce qui forme déjà une colonne**, de haut en bas : plus de la moitié de ces nœuds au même bord gauche, l'un sous l'autre,
/// dans la même membrane. Vide sinon.
pub(super) fn colonne(arbre: &Arbre<'_>, membres: &[usize]) -> Vec<usize> {
    let boite = |i: usize| arbre.noeuds[i].boite;
    let au_bord = |i: usize| {
        let memes = membres.iter().copied().filter(move |&j| {
            (boite(i).left - boite(j).left).abs() < ARRONDI
                && arbre.noeuds[i].parent == arbre.noeuds[j].parent
        });
        memes.collect::<Vec<usize>>()
    };
    let mut c = (membres.iter().map(|&i| au_bord(i)))
        .max_by(|a, b| a.len().cmp(&b.len()).then(b.cmp(a)))
        .unwrap_or_default();
    c.sort_by(|&a, &b| boite(a).top.total_cmp(&boite(b).top).then(a.cmp(&b)));
    let sous = |p: &[usize]| boite(p[0]).bottom() <= boite(p[1]).top + RIEN;
    let est_une = c.len() > 1 && 2 * c.len() > membres.len() && c.windows(2).all(sous);
    if est_une {
        c
    } else {
        Vec::new()
    }
}

#[cfg(test)]
#[path = "fils_tests.rs"]
mod tests;
