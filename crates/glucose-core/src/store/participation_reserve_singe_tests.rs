//! RESERVE-1 : **une version qui connaît un champ et une qui ne le connaît pas, dans le même canevas.** Alice décrit, Bob corrige et
//! déplace, chacun de son côté, et la salle livre quand elle veut : aucun champ n'est jamais faux, chez personne, et les deux
//! finissent pareils.

use super::tests::{depart, Salle};
use crate::hasard::Hasard;
use crate::store::journal::reserve::tests::{decrire, decrit, mensonge};
use crate::store::Store;
use crate::types::Annotation;

const T: &str = "main";

/// Un pas ; rien n'y dépend d'un pas voisin : on peut en retirer.
#[derive(Clone, Debug)]
struct Pas {
    alice: bool,
    choix: usize,
    lequel: usize,
    x: usize,
    n: usize,
    poste: bool,
    livre: [bool; 2],
}

fn tirer(h: &mut Hasard, n: usize) -> Pas {
    Pas {
        alice: h.sous(2) == 0,
        choix: h.sous(10),
        lequel: h.sous(1000),
        x: h.sous(300),
        n,
        poste: h.sous(3) > 0,
        livre: [h.sous(2) == 0, h.sous(2) == 0],
    }
}

fn geste(p: &Pas, qui: &mut Store, marque: &str) -> String {
    let ids: Vec<String> = (qui.project.boards[0].annotations.iter())
        .map(|a| a.id().to_string())
        .collect();
    let id = (!ids.is_empty()).then(|| ids[p.lequel % ids.len()].clone());
    let glisser = |qui: &mut Store, id: &str| {
        qui.set_selected_annotation_ids(vec![id.to_string()]);
        qui.move_selected(T, p.x as f64, 0.0);
    };
    match (p.choix, id) {
        (0, _) | (_, None) => {
            let id = format!("{marque}-t{}", p.n);
            qui.add_annotation(T, decrit(&id, p.x as f64, "un mot"));
            format!("pose {id}")
        }
        // Alice seule connaît ces champs.
        (1..=2, Some(id)) if p.alice => {
            qui.update_annotation(T, &id, decrire);
            format!("décrit {id}")
        }
        (1..=3, Some(id)) => {
            qui.ecrire_le_texte(T, &id, &format!("mot {}", p.x % 4));
            format!("écrit {id}")
        }
        (4..=5, Some(id)) => {
            glisser(qui, &id);
            format!("glisse {id} de {}", p.x)
        }
        (6, Some(id)) => {
            qui.begin_live_edit();
            glisser(qui, &id);
            qui.ecrire_le_texte(T, &id, &format!("mot {}", p.x % 4));
            qui.end_live_edit();
            format!("glisse et écrit {id}")
        }
        // Retiré pendant que l'autre y écrit : ses mots le font revenir, et un `Ctrl+Z` le repose avec ceux d'aujourd'hui.
        (8, Some(id)) => {
            qui.remove_annotations(T, &[id.as_str()]);
            format!("retire {id}")
        }
        (7, _) => format!("Ctrl+Z : {}", qui.undo()),
        _ => format!("Ctrl+Y : {}", qui.redo()),
    }
}

/// Ce que chacun voit, l'ordre des piles mis à part.
fn vu(s: &Store) -> Vec<String> {
    let mut notes: Vec<String> = (s.project.boards[0].annotations.iter())
        .map(|a: &Annotation| format!("{a:?}"))
        .collect();
    notes.sort();
    notes
}

fn jouer(pas: &[Pas]) -> Option<String> {
    let (mut salle, mut alice, mut bob): (Salle, Store, Store) = depart();
    let mut jeu = Vec::new();
    for p in pas {
        let (qui, marque) = match p.alice {
            true => (&mut alice, "a7"),
            false => (&mut bob, "k3"),
        };
        jeu.push(format!("{marque} {}", geste(p, qui, marque)));
        if p.poste {
            salle.poster(qui);
        }
        for (s, livre) in [&mut alice, &mut bob].into_iter().zip(p.livre) {
            if livre {
                salle.livrer(s);
            }
            if let Some(faux) = mensonge(&s.project) {
                return Some(format!("{faux}\n  {}", jeu.join("\n  ")));
            }
        }
    }
    for _ in 0..4 {
        for s in [&mut alice, &mut bob] {
            salle.poster(s);
        }
        for s in [&mut alice, &mut bob] {
            salle.livrer(s);
        }
    }
    let faux = mensonge(&alice.project).or_else(|| mensonge(&bob.project));
    let (a, b) = (vu(&alice), vu(&bob));
    let ecart = || (a != b).then(|| format!("ils diffèrent\n  {a:?}\n  {b:?}"));
    faux.or_else(ecart)
        .map(|f| format!("{f}\n  {}", jeu.join("\n  ")))
}

#[test]
fn reserve_1_singe_a_deux_aucun_champ_faux_chez_personne() {
    for graine in 0..2000 {
        let mut h = Hasard::de(graine);
        let mut pas: Vec<Pas> = (0..24).map(|n| tirer(&mut h, n)).collect();
        if jouer(&pas).is_none() {
            continue;
        }
        // Réduire : retirer chaque pas dont l'absence ne guérit rien.
        let mut i = 0;
        while i < pas.len() {
            let mut moins = pas.clone();
            moins.remove(i);
            match jouer(&moins) {
                Some(_) => (pas, i) = (moins, 0),
                None => i += 1,
            }
        }
        panic!("graine {graine} : {}", jouer(&pas).unwrap_or_default());
    }
}
