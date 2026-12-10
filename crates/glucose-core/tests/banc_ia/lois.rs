//! **Les lois de rang** (le chef, 10/12 22 h 17 ; fiche 319) : des familles tirées de l'ordre des
//! voisins, sans seuil sur la valeur des ressemblances — le banc de la fiche 318 a montré que l'ordre
//! est bon (76 % au plus proche voisin) et que c'est le seuil qui ment. Chaque loi rend, pour chaque
//! texte, sa famille (au moins deux textes) et une sûreté de 0 à 1 que le banc juge par l'AUC du
//! « plus proche voisin juste » (🐞 95 : une sûreté qui dit quelque chose).

use glucose_core::sens::familles::Ressemblances;

/// Ce qu'une loi rend : la famille de chaque texte, et sa sûreté.
pub struct Loi {
    pub famille: Vec<Option<usize>>,
    pub surete: Vec<f32>,
}

/// Le plus proche voisin de chaque texte (le premier, à égalité).
pub fn plus_proches(s: &Ressemblances, n: usize) -> Vec<Option<usize>> {
    (0..n)
        .map(|i| {
            (0..n).filter(|&j| j != i).max_by(|&a, &b| {
                s.de_paire(i, a)
                    .total_cmp(&s.de_paire(i, b))
                    .then(b.cmp(&a))
            })
        })
        .collect()
}

/// Le rang de `i` parmi les voisins de `j` (1 : `i` est son plus proche).
fn rang(s: &Ressemblances, n: usize, j: usize, i: usize) -> usize {
    let r = s.de_paire(j, i);
    1 + (0..n)
        .filter(|&k| k != j && k != i && s.de_paire(j, k) > r)
        .count()
}

/// **La réciprocité** : pour chaque texte, l'inverse du rang qu'il tient chez son plus proche voisin
/// — 1 si l'élu le choisit aussi, ½ s'il est son second… Une sûreté faite de rangs seuls.
pub fn reciprocite(s: &Ressemblances, n: usize, proche: &[Option<usize>]) -> Vec<f32> {
    (0..n)
        .map(|i| proche[i].map_or(0.0, |j| 1.0 / rang(s, n, j, i) as f32))
        .collect()
}

/// Les composantes d'un graphe donné par ses arêtes : la famille de chaque texte (aucune s'il est
/// seul), numérotées dans l'ordre de leur premier texte.
pub fn composantes(
    n: usize,
    aretes: impl IntoIterator<Item = (usize, usize)>,
) -> Vec<Option<usize>> {
    let mut chef: Vec<usize> = (0..n).collect();
    fn racine(chef: &mut [usize], mut i: usize) -> usize {
        while chef[i] != i {
            chef[i] = chef[chef[i]];
            i = chef[i];
        }
        i
    }
    for (a, b) in aretes {
        let (ra, rb) = (racine(&mut chef, a), racine(&mut chef, b));
        chef[ra.max(rb)] = ra.min(rb);
    }
    let racines: Vec<usize> = (0..n).map(|i| racine(&mut chef, i)).collect();
    let mut taille = vec![0usize; n];
    racines.iter().for_each(|&r| taille[r] += 1);
    let mut numero = vec![None; n];
    let mut suivant = 0;
    racines
        .iter()
        .map(|&r| {
            (taille[r] >= 2).then(|| {
                *numero[r].get_or_insert_with(|| {
                    suivant += 1;
                    suivant - 1
                })
            })
        })
        .collect()
}

/// **(a) Les voisins mutuels** : deux textes sont parents si chacun est le plus proche de l'autre.
/// Avec un seul voisin, chaque texte n'a qu'une arête sortante : les composantes ne sont que des
/// paires. Aucune constante.
pub fn voisins_mutuels(s: &Ressemblances, n: usize) -> Loi {
    let proche = plus_proches(s, n);
    let aretes: Vec<(usize, usize)> = (0..n)
        .filter_map(|i| {
            proche[i]
                .filter(|&j| proche[j] == Some(i) && i < j)
                .map(|j| (i, j))
        })
        .collect();
    let famille = composantes(n, aretes);
    let surete = reciprocite(s, n, &proche);
    Loi { famille, surete }
}

/// **FINCH** (Sarfraz, Sharma et Stiefelhagen, CVPR 2019) : chaque texte est lié à son plus proche
/// voisin (et deux textes de même plus proche, par là) ; les composantes font la première partition.
/// Chaque partition suivante refait de même entre les familles, leur ressemblance étant la moyenne de
/// celles de leurs textes (la liaison moyenne, qui vaut le cosinus des centres non normés). Aucune
/// constante ; `niveau` choisit la partition (1, la première).
pub fn finch(s: &Ressemblances, n: usize, niveau: usize) -> Loi {
    let proche = plus_proches(s, n);
    let mut famille = composantes(n, (0..n).filter_map(|i| proche[i].map(|j| (i, j))));
    for _ in 1..niveau {
        let k = famille.iter().flatten().max().map_or(0, |m| m + 1);
        if k < 2 {
            break;
        }
        let mut somme = vec![0f64; k * k];
        let mut taille = vec![0f64; k];
        for i in 0..n {
            let Some(a) = famille[i] else { continue };
            taille[a] += 1.0;
            for (j, f) in famille.iter().enumerate() {
                if let (Some(b), true) = (*f, i != j) {
                    somme[a * k + b] += f64::from(s.de_paire(i, j));
                }
            }
        }
        let moyenne = Ressemblances::par(k, |a, b| {
            (somme[a * k + b] / (taille[a] * taille[b])) as f32
        });
        let haut = plus_proches(&moyenne, k);
        let au_dessus = composantes(k, (0..k).filter_map(|a| haut[a].map(|b| (a, b))));
        famille = famille
            .iter()
            .map(|f| f.and_then(|a| au_dessus[a]))
            .collect();
    }
    let surete = reciprocite(s, n, &proche);
    Loi { famille, surete }
}

/// Les `k` plus proches voisins de chaque texte.
fn k_voisins(s: &Ressemblances, n: usize, k: usize) -> Vec<Vec<usize>> {
    (0..n)
        .map(|i| {
            let mut autres: Vec<usize> = (0..n).filter(|&j| j != i).collect();
            let k = k.min(autres.len());
            if k > 0 && k < autres.len() {
                autres.select_nth_unstable_by(k - 1, |&a, &b| {
                    s.de_paire(i, b).total_cmp(&s.de_paire(i, a))
                });
            }
            autres.truncate(k);
            autres.sort_unstable();
            autres
        })
        .collect()
}

/// **(b) Les voisins partagés** (SNN ; Jarvis et Patrick, 1973) : la parenté de deux textes est le
/// nombre de leurs `k` plus proches voisins qu'ils ont en commun. Deux constantes : `k = ⌈√n⌉`, et
/// la règle de Jarvis-Patrick — parents s'ils sont chacun dans la liste de l'autre et partagent au
/// moins la moitié de leurs voisins. La sûreté d'un texte est la part partagée avec son meilleur.
pub fn voisins_partages(s: &Ressemblances, n: usize) -> Loi {
    let k = (n as f64).sqrt().ceil() as usize;
    let voisins = k_voisins(s, n, k);
    let commun = |a: &[usize], b: &[usize]| a.iter().filter(|x| b.binary_search(x).is_ok()).count();
    let mut aretes = Vec::new();
    let mut surete = vec![0f32; n];
    for i in 0..n {
        for &j in &voisins[i] {
            let c = commun(&voisins[i], &voisins[j]);
            surete[i] = surete[i].max(c as f32 / k.max(1) as f32);
            if i < j && voisins[j].binary_search(&i).is_ok() && 2 * c >= k {
                aretes.push((i, j));
            }
        }
    }
    Loi {
        famille: composantes(n, aretes),
        surete,
    }
}

/// L'arbre de liaison simple d'HDBSCAN : l'arbre couvrant minimal des distances d'atteinte mutuelle
/// (Prim, en O(n²)), ses arêtes prises de la plus courte à la plus longue. Le nœud `n + k` naît de la
/// `k`-ième fusion : ses deux enfants, sa distance, sa taille.
struct Fusions {
    enfants: Vec<(usize, usize)>,
    distance: Vec<f64>,
    taille: Vec<usize>,
}

fn liaison_simple(s: &Ressemblances, n: usize) -> Fusions {
    // La distance d'atteinte mutuelle d'HDBSCAN est max(cœur(a), cœur(b), d(a, b)), le cœur étant la
    // distance au premier voisin (min_samples = 2, le texte compris) ; or ce cœur ne dépasse jamais
    // d(a, b) : à des familles d'au moins deux, l'atteinte EST la distance, et HDBSCAN la liaison
    // simple condensée. Aucune constante de plus.
    let atteinte = |i: usize, j: usize| (1.0 - f64::from(s.de_paire(i, j))).max(1e-6);
    let mut dans = vec![false; n];
    let mut meilleur = vec![(f64::INFINITY, 0usize); n];
    let mut aretes = Vec::with_capacity(n.saturating_sub(1));
    let mut courant = 0;
    for _ in 1..n {
        dans[courant] = true;
        let mut suivant = None;
        for j in (0..n).filter(|&j| !dans[j]) {
            let a = atteinte(courant, j);
            if a < meilleur[j].0 {
                meilleur[j] = (a, courant);
            }
            if suivant.is_none_or(|k: usize| meilleur[j].0 < meilleur[k].0) {
                suivant = Some(j);
            }
        }
        let j = suivant.expect("un texte reste hors de l'arbre");
        aretes.push((meilleur[j].0, meilleur[j].1, j));
        courant = j;
    }
    aretes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut chef: Vec<usize> = (0..2 * n).collect();
    fn racine(chef: &mut [usize], mut i: usize) -> usize {
        while chef[i] != i {
            chef[i] = chef[chef[i]];
            i = chef[i];
        }
        i
    }
    let mut f = Fusions {
        enfants: Vec::new(),
        distance: Vec::new(),
        taille: vec![1; n],
    };
    for (w, a, b) in aretes {
        let (ra, rb) = (racine(&mut chef, a), racine(&mut chef, b));
        let neuf = n + f.enfants.len();
        chef[ra] = neuf;
        chef[rb] = neuf;
        f.enfants.push((ra, rb));
        f.distance.push(w);
        f.taille.push(f.taille[ra] + f.taille[rb]);
    }
    f
}

/// L'arbre condensé, pour des familles d'au moins deux textes : chaque famille candidate (0, la
/// racine), sa mère, son λ de naissance (λ = 1 / distance), sa stabilité (Σ (λ_p − λ_naissance)) ;
/// chaque texte, la famille qu'il quitte et à quel λ.
struct Condense {
    mere: Vec<Option<usize>>,
    naissance: Vec<f64>,
    stabilite: Vec<f64>,
    quitte: Vec<(usize, f64)>,
}

fn condenser(f: &Fusions, n: usize) -> Condense {
    let mut c = Condense {
        mere: vec![None],
        naissance: vec![0.0],
        stabilite: vec![0.0],
        quitte: vec![(0, 0.0); n],
    };
    let mut pile = vec![(2 * n - 2, 0usize)];
    while let Some((noeud, famille)) = pile.pop() {
        if noeud < n {
            continue;
        }
        let k = noeud - n;
        let lambda = 1.0 / f.distance[k];
        let (g, d) = f.enfants[k];
        let deux = f.taille[g] >= 2 && f.taille[d] >= 2;
        for e in [g, d] {
            if deux || e < n {
                // Ces textes quittent la famille ici ; ceux qui y restent compteront plus bas.
                c.stabilite[famille] += (lambda - c.naissance[famille]) * f.taille[e] as f64;
            }
            if deux {
                c.mere.push(Some(famille));
                c.naissance.push(lambda);
                c.stabilite.push(0.0);
                pile.push((e, c.mere.len() - 1));
            } else if e < n {
                c.quitte[e] = (famille, lambda);
            } else {
                pile.push((e, famille));
            }
        }
    }
    c
}

/// **(c) HDBSCAN** (Campello, Moulavi et Sander, 2013 ; McInnes et Healy, 2017), avec des familles
/// d'au moins deux textes — la seule constante, la définition même d'une famille. La distance est
/// `1 − ressemblance` (bornée à 10⁻⁶) ; la distance de cœur, celle du premier voisin, n'y change rien
/// (voir `liaison_simple`) ; les familles
/// sont choisies par l'excès de masse, la racine exclue. La sûreté d'un texte est `λ_p / λ_max` de sa
/// famille (la `probabilities_` de la bibliothèque `hdbscan`), 0 sans famille.
pub fn hdbscan(s: &Ressemblances, n: usize) -> Loi {
    if n < 2 {
        return Loi {
            famille: vec![None; n],
            surete: vec![0.0; n],
        };
    }
    let c = condenser(&liaison_simple(s, n), n);
    let m = c.mere.len();
    // L'excès de masse : de la plus jeune à la plus vieille (une fille naît après sa mère).
    let mut choisie = vec![false; m];
    let mut des_filles = vec![0f64; m];
    let mut a_des_filles = vec![false; m];
    for k in (1..m).rev() {
        let mere = c.mere[k].expect("seule la racine n'a pas de mère");
        let valeur = if !a_des_filles[k] || c.stabilite[k] >= des_filles[k] {
            choisie[k] = true;
            c.stabilite[k]
        } else {
            des_filles[k]
        };
        des_filles[mere] += valeur;
        a_des_filles[mere] = true;
    }
    // Une famille choisie efface ses descendantes : on garde la plus vieille choisie de chaque lignée.
    let elue = |mut k: usize| {
        let mut garde = None;
        while k != 0 {
            if choisie[k] {
                garde = Some(k);
            }
            k = c.mere[k].expect("seule la racine n'a pas de mère");
        }
        garde
    };
    let brute: Vec<Option<usize>> = (0..n).map(|i| elue(c.quitte[i].0)).collect();
    let mut lambda_max = vec![0f64; m];
    for (f, q) in brute.iter().zip(&c.quitte) {
        if let Some(k) = *f {
            lambda_max[k] = lambda_max[k].max(q.1);
        }
    }
    let surete = (0..n)
        .map(|i| brute[i].map_or(0.0, |k| (c.quitte[i].1 / lambda_max[k]).min(1.0) as f32))
        .collect();
    // Les familles numérotées dans l'ordre de leur premier texte, comme les autres lois.
    let mut numero = vec![None; m];
    let mut suivant = 0;
    let famille = brute
        .iter()
        .map(|f| {
            f.map(|k| {
                *numero[k].get_or_insert_with(|| {
                    suivant += 1;
                    suivant - 1
                })
            })
        })
        .collect();
    Loi { famille, surete }
}
