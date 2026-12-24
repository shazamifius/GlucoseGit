//! **Ce qui sépare deux états d'un même document**, en éditions du journal (🐞 283).
//!
//! Restaurer un état du passé mettait bout à bout les gestes retournés : juste, mais le geste portait alors tout le
//! chemin — un texte écrit puis effacé en route y était en entier, et dans un canevas partagé il partait chez les autres.
//! La différence ne dit que les deux bouts.
//!
//! C'est la fusion du retour dans la salle, quand la salle n'a rien changé ([`fondre_le_document`]), plus **l'ordre** :
//! ce qui est devant et derrière, qu'elle ne compare pas.

use super::fusion_projet::fondre_le_document;
use super::partage::Nomme;
use super::{Edit, Slot, Transaction, Whole};
use crate::types::Project;
use std::collections::HashMap;

/// **Ce qui fait de `avant` cet `apres`**, à appliquer dans l'ordre. Ce que le journal ne porte pas (où l'on regarde, les
/// signets) n'y est pas.
///
/// **Exacte, ou rien** : elle se rejoue avant d'être rendue. Elle va par le nom ; un document abîmé, où deux nœuds portent
/// le même, n'en a pas.
pub(in crate::store) fn difference(avant: &Project, apres: &Project) -> Option<Transaction> {
    let edits = fondre_le_document(avant, apres, avant).a_envoyer;
    let mut p = avant.clone();
    let mut tx = Transaction { edits };
    if !tx.apply(&mut p) {
        return None;
    }
    let ordre = ranger_le_document(&p, apres);
    let exacte = ordre.apply(&mut p) && p == *apres;
    tx.edits.extend(ordre.edits);
    exacte.then_some(tx)
}

/// Les éditions qui mettent `p` dans l'ordre d'`apres` : ce qui est devant et derrière, l'ordre des tableaux, et celui qu'on
/// regarde.
fn ranger_le_document(p: &Project, apres: &Project) -> Transaction {
    let mut tx = Transaction::default();
    let ordre = |p: &Project| -> Vec<String> { p.boards.iter().map(|b| b.id.clone()).collect() };
    let (la, voulu) = (ordre(p), ordre(apres));
    if la != voulu {
        let whole = Whole {
            before: la,
            after: voulu,
        };
        tx.edits.push(Edit::BoardOrder { whole });
    }
    for b in &p.boards {
        let Some(z) = apres.boards.iter().find(|z| z.id == b.id) else {
            continue;
        };
        let board = || b.id.clone();
        let e = &mut tx.edits;
        let image = |slot| Edit::Image {
            board: board(),
            slot,
        };
        ranger(&b.images, &z.images, image, e);
        let note = |slot| Edit::Annotation {
            board: board(),
            slot,
        };
        ranger(&b.annotations, &z.annotations, note, e);
        let dossier = |slot| Edit::Folder {
            board: board(),
            slot,
        };
        ranger(&b.folders, &z.folders, dossier, e);
        let case = |slot| Edit::Panel {
            board: board(),
            slot,
        };
        ranger(&b.panels, &z.panels, case, e);
        let histoire = |slot| Edit::Storyboard {
            board: board(),
            slot,
        };
        ranger(&b.storyboards, &z.storyboards, histoire, e);
    }
    let domaine = |slot| Edit::Domain { slot };
    ranger(&p.domains, &apres.domains, domaine, &mut tx.edits);
    let preglage = |slot| Edit::Preset { slot };
    ranger(&p.presets, &apres.presets, preglage, &mut tx.edits);
    if p.active_board_id != apres.active_board_id {
        let whole = Whole {
            before: p.active_board_id.clone(),
            after: apres.active_board_id.clone(),
        };
        tx.edits.push(Edit::ActiveBoard { whole });
    }
    tx
}

/// **Met `la` dans l'ordre de `voulu`**, qui a les mêmes éléments, en bougeant le moins possible : la plus longue suite déjà
/// en ordre ne bouge pas ; chaque autre se retire, puis se repose à son rang.
fn ranger<T: Nomme + Clone>(
    la: &[T],
    voulu: &[T],
    edition: impl Fn(Slot<T>) -> Edit,
    edits: &mut Vec<Edit>,
) {
    let place: HashMap<&str, usize> = (voulu.iter().enumerate())
        .map(|(k, x)| (x.nom(), k))
        .collect();
    let rangs: Vec<usize> = (la.iter())
        .filter_map(|x| place.get(x.nom()).copied())
        .collect();
    if rangs.len() != la.len() || rangs.is_sorted() {
        return;
    }
    let restent = la_plus_longue_suite(&rangs);
    let mut bougent: Vec<usize> = (0..la.len()).filter(|i| !restent[*i]).collect();
    for i in bougent.iter().rev() {
        edits.push(edition(Slot::removed(*i, la[*i].clone())));
    }
    bougent.sort_by_key(|i| rangs[*i]);
    for i in bougent {
        edits.push(edition(Slot::inserted(rangs[i], la[i].clone())));
    }
}

/// Ceux d'une plus longue suite croissante de `rangs`, tous différents.
fn la_plus_longue_suite(rangs: &[usize]) -> Vec<bool> {
    // `bouts[n]` : où finit, le plus bas possible, une suite de n + 1 ; `avant[i]` : ce qui y précède i.
    let (mut bouts, mut avant) = (Vec::<usize>::new(), vec![None; rangs.len()]);
    for i in 0..rangs.len() {
        let n = bouts.partition_point(|b| rangs[*b] < rangs[i]);
        avant[i] = n.checked_sub(1).map(|n| bouts[n]);
        if n == bouts.len() {
            bouts.push(i);
        } else {
            bouts[n] = i;
        }
    }
    let mut suite = vec![false; rangs.len()];
    let mut i = bouts.last().copied();
    while let Some(k) = i {
        suite[k] = true;
        i = avant[k];
    }
    suite
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasard::Hasard;
    use crate::types::{Annotation, Board, BoardImage, CanvasFolder};

    /// Une liste au hasard : ce qui y est peut partir, changer ou se ranger ailleurs ; du neuf y entre.
    fn brouiller<T>(
        h: &mut Hasard,
        l: &mut Vec<T>,
        neuf: impl Fn(usize) -> T,
        change: impl Fn(&mut T),
    ) {
        for _ in 0..h.sous(5) {
            let i = h.sous(l.len().max(1));
            match h.sous(4) {
                0 if !l.is_empty() => drop(l.remove(i)),
                1 if !l.is_empty() => change(&mut l[i]),
                2 if !l.is_empty() => {
                    let x = l.remove(i);
                    let k = h.sous(l.len() + 1);
                    l.insert(k, x);
                }
                _ => {
                    let k = h.sous(l.len() + 1);
                    l.insert(k, neuf(h.sous(1 << 40)));
                }
            }
        }
    }

    fn un_autre_etat(h: &mut Hasard, p: &Project) -> Project {
        let mut z = p.clone();
        brouiller(
            h,
            &mut z.boards,
            |n| Board::new(format!("b{n}"), "neuf"),
            |b| b.name.push('x'),
        );
        if z.boards.is_empty() {
            z.boards.push(Board::new("seul", "seul"));
        }
        for b in &mut z.boards {
            brouiller(
                h,
                &mut b.images,
                |n| BoardImage::new(format!("i{n}"), 0.0, 0.0, 10.0, 10.0),
                |i| i.x += 1.0,
            );
            brouiller(
                h,
                &mut b.annotations,
                |n| Annotation::text(format!("t{n}"), 0.0, 0.0, "mot"),
                |a| *a = Annotation::text(a.id().to_string(), 5.0, 5.0, "autre"),
            );
            brouiller(
                h,
                &mut b.folders,
                |n| CanvasFolder::new(format!("f{n}"), "d", ""),
                |f| f.name.push('x'),
            );
        }
        z.active_board_id = z.boards[h.sous(z.boards.len())].id.clone();
        z
    }

    /// **La différence mène d'un état à l'autre, exactement**, l'ordre compris ; retournée, elle rend le premier.
    #[test]
    fn difference_283_au_hasard_elle_est_exacte_dans_les_deux_sens() {
        for graine in 0..4000 {
            let mut h = Hasard::de(graine);
            let vide = Project::new("p");
            let avant = un_autre_etat(&mut h, &vide);
            let avant = un_autre_etat(&mut h, &avant);
            let apres = un_autre_etat(&mut h, &avant);
            let tx = difference(&avant, &apres).expect("une différence");
            let mut p = avant.clone();
            assert!(tx.apply(&mut p), "graine {graine}");
            assert_eq!(p, apres, "graine {graine}");
            assert!(tx.inverse().apply(&mut p), "graine {graine}");
            assert_eq!(p, avant, "graine {graine}, le retour");
        }
    }

    /// **Un seul élément passé devant n'en bouge qu'un**, si grand que soit le tableau.
    #[test]
    fn difference_283_un_element_passe_devant_n_en_bouge_qu_un() {
        let mut avant = Project::new("p");
        avant.boards[0].images = (0..500)
            .map(|n| BoardImage::new(format!("i{n}"), 0.0, 0.0, 10.0, 10.0))
            .collect();
        for (de, vers) in [(0, 499), (499, 0), (250, 10)] {
            let mut apres = avant.clone();
            let x = apres.boards[0].images.remove(de);
            apres.boards[0].images.insert(vers, x);
            let tx = difference(&avant, &apres).expect("une différence");
            assert_eq!(tx.edits.len(), 2, "{de} → {vers}");
        }
    }

    /// **Un document abîmé, où deux nœuds portent le même nom, n'a pas de différence fausse** : exacte, ou aucune.
    #[test]
    fn difference_283_deux_noeuds_du_meme_nom_elle_est_exacte_ou_absente() {
        let mut absentes = 0;
        for graine in 0..2000 {
            let mut h = Hasard::de(graine);
            let avant = un_autre_etat(&mut h, &Project::new("p"));
            let mut apres = un_autre_etat(&mut h, &avant);
            let images = &mut apres.boards[0].images;
            if let Some(mut x) = images.first().cloned() {
                x.x += 7.0;
                images.push(x);
            }
            match difference(&avant, &apres) {
                None => absentes += 1,
                Some(tx) => {
                    let mut p = avant.clone();
                    assert!(tx.apply(&mut p) && p == apres, "graine {graine}");
                }
            }
        }
        assert!(absentes > 100, "aveugle : {absentes}");
    }
}
