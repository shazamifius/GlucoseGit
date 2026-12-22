//! **« Disposer en colonnes » sur un vrai document** (COLONNES-1, fiche 488) : chaque tableau rangé en entier, puis chacune de
//! ses membranes, une à une, toujours depuis le document d'origine. Le geste est jugé par ce qu'il ajoute à
//! `verifier_le_tableau` : un chevauchement, un nœud sorti de sa membrane. Et un second appui ne bouge rien.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example essai_colonnes <copie.glucose>
//! ```

use glucose_core::persist::histoire;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Project};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

const PROPORTION: f64 = 1920.0 / 1040.0;

fn store(projet: &Project) -> Store {
    let mut s = Store::new("essai");
    s.project = projet.clone();
    s
}

/// Ce que la vérification reproche au tableau : une ligne par reproche.
fn reproches(s: &Store, board: &str) -> BTreeSet<String> {
    let c = s.verifier_le_tableau(board).expect("un tableau");
    let couvre = c.chevauchements.iter().map(|x| format!("couvre {x:?}"));
    let sorti = c.appartenances.iter().map(|x| format!("sorti {x:?}"));
    couvre.chain(sorti).collect()
}

/// Les mêmes nœuds, dans les mêmes membranes, avec les mêmes mots et les mêmes tailles (sauf les membranes).
fn memes_noeuds(avant: &Project, apres: &Project) {
    for (a, b) in avant.boards.iter().zip(&apres.boards) {
        assert_eq!(
            (a.annotations.len(), a.images.len()),
            (b.annotations.len(), b.images.len())
        );
        for (x, y) in a.annotations.iter().zip(&b.annotations) {
            assert_eq!((x.id(), x.membrane_id()), (y.id(), y.membrane_id()));
            if let (
                Annotation::Text {
                    text: t,
                    width: l,
                    height: h,
                    ..
                },
                Annotation::Text {
                    text: u,
                    width: m,
                    height: i,
                    ..
                },
            ) = (x, y)
            {
                assert!((t, l, h) == (u, m, i), "{} a changé", x.id());
            }
        }
        for (x, y) in a.images.iter().zip(&b.images) {
            assert_eq!((&x.id, &x.membrane_id), (&y.id, &y.membrane_id));
        }
    }
}

/// Ce que l'annulation laisse d'écart : une translation défaite en flottants, jamais plus.
fn ecart_apres_annulation(a: &Project, b: &Project) -> f64 {
    let mut pire: f64 = 0.0;
    for (a, b) in a.boards.iter().zip(&b.boards) {
        for (x, y) in a.annotations.iter().zip(&b.annotations) {
            let (p, q) = (x.bounds(), y.bounds());
            for e in [
                p.left - q.left,
                p.top - q.top,
                p.width - q.width,
                p.height - q.height,
            ] {
                pire = pire.max(e.abs());
            }
        }
    }
    pire
}

/// Range, juge ; rend ce qui est nouveau, la durée, et si un second appui bouge quelque chose.
fn essayer(
    projet: &Project,
    board: &str,
    ranger: impl Fn(&mut Store) -> usize,
) -> (usize, Vec<String>, Duration, bool) {
    let mut s = store(projet);
    let avant = reproches(&s, board);
    let t = Instant::now();
    s.begin_live_edit();
    let n = ranger(&mut s);
    s.end_live_edit();
    let duree = t.elapsed();
    let neufs = (reproches(&s, board).difference(&avant).cloned()).collect();
    let range = s.project.clone();
    memes_noeuds(projet, &range);
    if n > 0 && s.undo() {
        let ecart = ecart_apres_annulation(projet, &s.project);
        assert!(ecart < 1e-9, "{board} : un Ctrl+Z laisse {ecart}");
        s.redo();
    }
    ranger(&mut s);
    (n, neufs, duree, s.project != range)
}

/// Où étaient, et où sont, ces nœuds (`a,b,c`).
fn detailler(projet: &Project, board: &str, membrane: &str, ids: &str) {
    let mut s = store(projet);
    let boite = |s: &Store, id: &str| {
        s.project
            .annotation(board, id)
            .map(|a| (a.bounds(), a.membrane_id().map(str::to_string)))
    };
    let ids: Vec<&str> = ids.split(',').chain([membrane]).collect();
    let avant: Vec<_> = ids.iter().map(|id| boite(&s, id)).collect();
    s.disposer_en_colonnes(board, membrane, PROPORTION);
    for (id, a) in ids.iter().zip(avant) {
        println!("   {id}\n      {a:?}\n      {:?}", boite(&s, id));
    }
}

fn main() {
    let Some(chemin) = std::env::args().nth(1) else {
        return eprintln!("usage : essai_colonnes <copie.glucose>");
    };
    let f = std::fs::File::open(&chemin).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(f)).expect("un document");
    let projet = ouvert.projet;
    for b in &projet.boards {
        let (n, neufs, duree, bouge) =
            essayer(&projet, &b.id, |s| s.disposer_le_tableau(&b.id, PROPORTION));
        println!(
            "TABLEAU {} : {n} rangés, {duree:?}, {} reproches neufs, second appui bouge : {bouge}",
            b.id,
            neufs.len()
        );
        neufs
            .iter()
            .take(3)
            .for_each(|r| println!("   {}", r.chars().take(220).collect::<String>()));
        let membranes = (b.annotations.iter()).filter(|a| matches!(a, Annotation::Membrane { .. }));
        let (mut total, mut fautives, mut instables, mut pire) = (0, 0, 0, Duration::ZERO);
        for m in membranes {
            let (n, neufs, duree, bouge) = essayer(&projet, &b.id, |s| {
                s.disposer_en_colonnes(&b.id, m.id(), PROPORTION)
            });
            total += usize::from(n > 0);
            instables += usize::from(bouge);
            pire = pire.max(duree);
            if !neufs.is_empty() {
                fautives += 1;
                if let Some(cherche) = std::env::args().nth(2) {
                    detailler(&projet, &b.id, m.id(), &cherche);
                }
                if fautives <= 4 {
                    println!(
                        "   {} : {} neufs, {}",
                        m.id(),
                        neufs.len(),
                        neufs[0].chars().take(260).collect::<String>()
                    );
                }
            }
        }
        println!("   membranes : {total} rangées, {fautives} avec un reproche neuf, {instables} instables, la plus lente {pire:?}");
    }
}
