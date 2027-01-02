//! **Les deux ont travaillé pendant l'absence** (fiche 610) : ce que le document doit être au retour, dit sans lire la fusion.
//!
//! Chaque nœud se juge à trois versions : le passé commun, la mienne, celle de la salle. Changé d'un seul côté, il est comme de ce
//! côté-là. Changé des deux, les mots de chacun sont encore quelque part. Et mes lettres mènent la salle au document que je vois.

use super::contenu;
use super::difference_tests::difference;
use glucose_core::store::journal::fusion_projet::rebatir;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::reste_ici::projet_pour_la_salle;
use glucose_core::store::participation::Envoi;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, BoardImage, Project};
use std::collections::BTreeSet;

/// Les trois versions d'un document qui revient.
pub(super) struct Rencontre<'a> {
    pub base: &'a Project,
    pub ici: &'a Project,
    /// Ma version, si j'avais retiré moi-même ce que la salle a retiré : ce qu'un nœud parti avait poussé revient (POUSSEES-1).
    pub sans_les_partis: &'a Project,
    pub gestes: &'a [(u64, GestePartage)],
}

/// Un nœud, quelle que soit sa sorte.
#[derive(Clone, Copy)]
enum Noeud<'a> {
    Note(&'a Annotation),
    Photo(&'a BoardImage),
}

impl<'a> Noeud<'a> {
    fn du_tableau(b: &'a Board) -> impl Iterator<Item = Self> {
        let photos = b.images.iter().map(Self::Photo);
        b.annotations.iter().map(Self::Note).chain(photos)
    }

    fn nom(self) -> &'a str {
        match self {
            Self::Note(a) => a.id(),
            Self::Photo(i) => &i.id,
        }
    }

    /// Ce qui y est écrit ; rien, si ce ne sont que des blancs.
    fn mots(self) -> Option<String> {
        let mots = match self {
            Self::Note(Annotation::Arrow { text, .. }) => text.clone(),
            Self::Note(a) => a.own_text(),
            Self::Photo(_) => None,
        };
        mots.filter(|m| !m.trim().is_empty())
    }

    fn ecart(self, autre: Self) -> Option<String> {
        match (self, autre) {
            (Self::Note(a), Self::Note(b)) => difference(a, b),
            (Self::Photo(a), Self::Photo(b)) => difference(a, b),
            _ => Some("une autre sorte de nœud".into()),
        }
    }
}

/// Chaque nœud, et son tableau.
fn tous(p: &Project) -> impl Iterator<Item = (&str, Noeud<'_>)> {
    (p.boards.iter()).flat_map(|b| Noeud::du_tableau(b).map(|n| (b.id.as_str(), n)))
}

/// Ce nœud de ce tableau.
fn chercher<'a>(p: &'a Project, (tableau, nom): (&str, &str)) -> Option<Noeud<'a>> {
    let b = p.boards.iter().find(|b| b.id == tableau)?;
    Noeud::du_tableau(b).find(|n| n.nom() == nom)
}

fn ecart(voulu: Option<Noeud>, vu: Option<Noeud>) -> Option<String> {
    match (voulu, vu) {
        (None, None) => None,
        (Some(a), Some(b)) => a.ecart(b),
        (Some(_), None) => Some("il n'est plus là".into()),
        (None, Some(_)) => Some("il est revenu".into()),
    }
}

/// Une flèche part avec le nœud qu'elle touchait : la salle n'en garde pas sans ses bouts.
fn sans_ses_bouts(n: Option<Noeud>, tableau: &str, apres: &Project) -> bool {
    let Some(Noeud::Note(Annotation::Arrow {
        source_id,
        target_id,
        ..
    })) = n
    else {
        return false;
    };
    let mut bouts = source_id.iter().chain(target_id);
    bouts.any(|id| chercher(apres, (tableau, id)).is_none())
}

/// **Ce que ce retour a perdu ou inventé**, s'il l'a fait.
pub(super) fn ce_qui_s_est_perdu(r: &Rencontre, apres: &Project) -> Option<String> {
    let la_bas = rebatir(r.base, r.gestes, u64::MAX, Lecture::ParChamp);
    let mut noms = BTreeSet::new();
    for p in [r.base, r.ici, &la_bas] {
        noms.extend(tous(p).map(|(tableau, n)| (tableau, n.nom())));
    }
    let juger = |ou: &(&str, &str)| {
        let de = |p| chercher(p, *ou);
        let mut versions = [de(r.base), de(r.ici), de(&la_bas)];
        match versions {
            [None, Some(_), None] => {
                versions = range_ici(r, &la_bas, ou.1).unwrap_or(versions);
            }
            [None, None, Some(_)] => {
                versions = range_la_bas(r, &la_bas, ou.1).unwrap_or(versions);
            }
            // Rangé au même endroit par les deux : ce qu'il disait avant n'est un mot neuf de personne.
            [None, Some(_), Some(_)] => {
                versions[0] = tous(r.base).map(|(_, n)| n).find(|n| n.nom() == ou.1);
            }
            _ if onglet_rendu(r, &la_bas, *ou) => versions[1] = versions[0],
            _ => {}
        }
        // Ma version se juge aussi sans ce qu'un nœud parti avait poussé ; celle de la salle, jamais excusée.
        let sans = de(r.sans_les_partis).filter(|_| versions[1].is_some());
        let revenu_a_sa_place = |mien| un_noeud([versions[0], Some(mien), versions[2]], *ou, apres);
        let faute = un_noeud(versions, *ou, apres)
            .filter(|_| sans.is_none_or(|mien| revenu_a_sa_place(mien).is_some()));
        faute.map(|d| format!("« {} » : {d}", ou.1))
    };
    let faute = noms.iter().find_map(juger);
    faute
        .or_else(|| un_noeud_de_trop(r, &la_bas, apres))
        .or_else(|| un_noeud_deux_fois(apres))
}

/// **Un onglet que j'ai supprimé pendant que la salle y travaillait revient comme elle l'a**, entier : elle l'emporte, comme pour un
/// nœud. Resté tel quel chez elle, il part.
fn onglet_rendu(r: &Rencontre, la_bas: &Project, (tableau, nom): (&str, &str)) -> bool {
    let de = |p: &Project| p.boards.iter().find(|b| b.id == tableau).cloned();
    let ailleurs = tous(r.ici).any(|(_, n)| n.nom() == nom);
    !ailleurs && de(r.ici).is_none() && de(la_bas).is_some() && de(la_bas) != de(r.base)
}

/// **Un nœud n'existe qu'une fois** (🐞 372) : rangé par l'un, changé par l'autre, il ne vit pas dans deux tableaux.
fn un_noeud_deux_fois(apres: &Project) -> Option<String> {
    let mut vus = BTreeSet::new();
    let (_, double) = tous(apres).find(|(_, n)| !vus.insert(n.nom()))?;
    Some(format!("« {} » vit deux fois", double.nom()))
}

/// **Rangé ici pendant l'absence** : ses trois versions, dites à la place qu'il a quittée. Rien si la salle n'en a rien changé, ou l'a
/// supprimé : mon rangement reste. Rangé ailleurs par elle, il part d'ici.
fn range_ici<'a>(
    r: &Rencontre<'a>,
    la_bas: &'a Project,
    nom: &str,
) -> Option<[Option<Noeud<'a>>; 3]> {
    let de = |p| tous(p).find(|(_, n)| n.nom() == nom);
    let ((quitte, avant), (_, ici), (la, change)) = (de(r.base)?, de(r.ici)?, de(la_bas)?);
    let a_sa_place = la == quitte;
    if a_sa_place && avant.ecart(change).is_none() {
        return None;
    }
    Some([Some(avant), Some(ici), a_sa_place.then_some(change)])
}

/// **Rangé là-bas pendant l'absence, et resté à sa place ici** (🐞 577) : ses trois versions, dites là où la salle l'a mis.
fn range_la_bas<'a>(
    r: &Rencontre<'a>,
    la_bas: &'a Project,
    nom: &str,
) -> Option<[Option<Noeud<'a>>; 3]> {
    let de = |p| tous(p).find(|(_, n)| n.nom() == nom);
    let ((quitte, avant), (reste, ici), (_, change)) = (de(r.base)?, de(r.ici)?, de(la_bas)?);
    (reste == quitte).then_some([Some(avant), Some(ici), Some(change)])
}

/// **Un nœud que personne n'a posé** : seule ma version d'un nœud où la salle l'a emporté prend un nom neuf, et pour ses mots.
fn un_noeud_de_trop(r: &Rencontre, la_bas: &Project, apres: &Project) -> Option<String> {
    let connus: BTreeSet<&str> = [r.base, r.ici, la_bas]
        .into_iter()
        .flat_map(tous)
        .map(|(_, n)| n.nom())
        .collect();
    // Mes mots, là où la salle en dit d'autres ou n'a plus rien.
    let emportes: BTreeSet<String> = tous(r.ici)
        .filter_map(|(tableau, n)| {
            let mots = |p| chercher(p, (tableau, n.nom())).and_then(Noeud::mots);
            n.mots()
                .filter(|m| ![mots(r.base), mots(la_bas)].contains(&Some(m.clone())))
        })
        .collect();
    let de_trop =
        |n: &Noeud| !connus.contains(n.nom()) && !n.mots().is_some_and(|m| emportes.contains(&m));
    let trouve = tous(apres).map(|(_, n)| n).find(de_trop)?;
    Some(format!(
        "« {} » est de trop : {:?}",
        trouve.nom(),
        trouve.mots()
    ))
}

fn un_noeud(
    [base, ici, la_bas]: [Option<Noeud>; 3],
    ou: (&str, &str),
    apres: &Project,
) -> Option<String> {
    let vu = chercher(apres, ou);
    let (moi, lui) = (ecart(base, ici).is_some(), ecart(base, la_bas).is_some());
    if !(moi && lui) {
        let (voulu, a_qui) = if moi {
            (ici, "moi seul")
        } else {
            (la_bas, "la salle")
        };
        if vu.is_none() && sans_ses_bouts(voulu, ou.0, apres) {
            return None;
        }
        return ecart(voulu, vu).map(|d| format!("changé par {a_qui}, {d}"));
    }
    if matches!(ici.or(la_bas), Some(Noeud::Note(Annotation::Arrow { .. }))) {
        return None;
    }
    let lus = base.and_then(Noeud::mots);
    let neufs = |n: Option<Noeud>| n.and_then(Noeud::mots).filter(|m| Some(m) != lus.as_ref());
    // Retiré là-bas, seulement déplacé ici : il part (🐞 411).
    if la_bas.is_none() && neufs(ici).is_none() {
        return ecart(None, vu).map(|d| format!("retiré par la salle, sans un mot neuf, {d}"));
    }
    let perdus = |mots: &String| !tous(apres).any(|(_, n)| n.mots().as_ref() == Some(mots));
    let des = [("mes mots", neufs(ici)), ("les siens", neufs(la_bas))];
    (des.into_iter()).find_map(|(a_qui, mots)| {
        mots.filter(perdus)
            .map(|m| format!("{a_qui}, « {m} », ne sont plus nulle part"))
    })
}

/// **Mes lettres mènent la salle au document que je vois** : sinon, les autres en auraient un autre.
pub(super) fn la_salle_en_voit_un_autre(r: &Rencontre, s: &mut Store) -> Option<String> {
    s.partager_les_gestes();
    let premier = r.gestes.last().map_or(1, |g| g.0) + 1;
    let miens = (s.prendre_les_sortants().into_iter()).filter_map(|s| match s.envoi {
        Envoi::Geste(g) => Some(g),
        _ => None,
    });
    let mut tous = r.gestes.to_vec();
    tous.extend((premier..).zip(miens));
    let salle = rebatir(r.base, &tous, u64::MAX, Lecture::ParChamp);
    let trie = |p: &Project| {
        let mut c = contenu(p);
        c.0.sort_by(|a, b| a.id.cmp(&b.id));
        c
    };
    // Mes rideaux personnels ne sont qu'à moi : la salle n'en a rien (PARTAGE-3).
    let le_mien = projet_pour_la_salle(&s.project);
    difference(&trie(&salle), &trie(&le_mien)).map(|d| format!("la salle en voit un autre : {d}"))
}
