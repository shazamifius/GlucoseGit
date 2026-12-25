//! **Ce que les membranes minimisées font voir** (fiche 278, tranche 3) : la membrane garde
//! sa taille, son contenu rapetisse pour y tenir.
//!
//! Les coordonnées vraies ne bougent jamais : chaque nœud reste où il est dans le document. Une
//! membrane minimisée prête seulement à son contenu une **vue composée** — l'échelle `k` de
//! [`content_scale`] autour de son coin intérieur (le coin plus la marge), l'axe le plus court (MEMB-1). Le rendu
//! dessine ce contenu avec cette vue, et le clic la défait : polices, traits et images suivent
//! sans le savoir, comme ils suivent déjà le zoom.
//!
//! La carte se calcule une fois par état du document, comme le masque du focus : par rang de
//! présentation (images, annotations, dossiers), la réduction qui porte ce nœud, ou aucune.
//!
//! En focus sur une membrane, elle et ses ancêtres ne réduisent rien — « en focus, on ne
//! s'aperçoit de rien » ; une minimisée **dans** la membrane focalisée reste minimisée : elle fait
//! partie de ce qu'on regarde.

mod naissance;
pub(crate) use naissance::reduit_son_contenu;
pub use naissance::{cadre_vu_du_dedans, naissance, Naissance};

use crate::geometry::Rect;
use crate::membrane_space::{content_scale, point_fixe};
use crate::types::{Annotation, Board, MembraneMode};
use std::collections::HashMap;

/// **Une membrane minimisée qui réduit son contenu** : ce qui y est dessiné à `(x, y)` se voit
/// à `decalage + echelle · (x, y)`, réductions englobantes comprises.
#[derive(Debug, Clone, PartialEq)]
pub struct Reduction {
    pub membrane: String,
    /// Son échelle propre, celle de [`content_scale`].
    pub k: f64,
    /// L'échelle composée avec celles des minimisées qui la contiennent.
    pub echelle: f64,
    pub decalage: (f64, f64),
    /// La réduction qui porte la membrane elle-même, s'il y en a une.
    pub englobante: Option<u32>,
    /// Où la membrane se voit dans le monde : son contenu y tient tout entier.
    pub boite: Rect,
}

impl Reduction {
    /// Où se voit, dans le monde, le point `(x, y)` de son contenu.
    pub fn vers_le_monde(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.decalage.0 + self.echelle * x,
            self.decalage.1 + self.echelle * y,
        )
    }

    /// Où se voit, dans le monde, une boîte de son contenu.
    pub fn boite_vers_le_monde(&self, r: Rect) -> Rect {
        let (x, y) = self.vers_le_monde((r.left, r.top));
        Rect::new(x, y, r.width * self.echelle, r.height * self.echelle)
    }

    /// La boîte de son contenu qui se voit en `r` du monde.
    pub fn boite_depuis_le_monde(&self, r: Rect) -> Rect {
        let (x, y) = self.depuis_le_monde((r.left, r.top));
        Rect::new(x, y, r.width / self.echelle, r.height / self.echelle)
    }

    /// Le point de son contenu qui se voit en `(x, y)` du monde.
    pub fn depuis_le_monde(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            (x - self.decalage.0) / self.echelle,
            (y - self.decalage.1) / self.echelle,
        )
    }
}

/// **La carte des réductions d'un tableau**.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CarteDesReductions {
    /// Les englobantes avant celles qu'elles contiennent.
    pub reductions: Vec<Reduction>,
    /// Par rang de présentation : l'indice de la réduction qui porte ce nœud.
    pub par_rang: Vec<Option<u32>>,
    /// Les mêmes, par identifiant (les seuls nœuds réduits).
    pub par_id: HashMap<String, u32>,
    /// **La minimisée du focus et l'échelle `k` qu'elle a hors du focus** (sur
    /// un retour d'usage : « en mode focus on s'apercevra de rien ») : vue de l'intérieur, elle se
    /// montre comme si elle ne l'était pas — son cadre est sa boîte ramenée à l'échelle 1.
    pub cadre_du_focus: Option<(String, f64)>,
}

impl CarteDesReductions {
    /// **Le cadre qui porte le nœud de ce rang** : l'indice de sa minimisée, ou `None` pour le
    /// monde.
    pub fn cadre_du_rang(&self, rang: u32) -> Option<u32> {
        self.par_rang.get(rang as usize).copied().flatten()
    }

    /// La réduction qui porte ce nœud, s'il est dans une minimisée.
    pub fn de(&self, id: &str) -> Option<&Reduction> {
        self.par_id.get(id).map(|&i| &self.reductions[i as usize])
    }

    /// **La boîte `r` du nœud `id`, vue depuis le cadre `cadre`** — le monde (`None`), ou le
    /// contenu d'une réduction : là où ce cadre la voit. Le bout d'une flèche qui sort d'une
    /// minimisée est là où son nœud se dessine, pas à sa place vraie.
    pub fn vue_depuis(&self, cadre: Option<u32>, id: &str, r: Rect) -> Rect {
        let de = self.par_id.get(id).copied();
        if de == cadre {
            return r;
        }
        let monde = de.map_or(r, |i| self.reductions[i as usize].boite_vers_le_monde(r));
        cadre.map_or(monde, |c| {
            self.reductions[c as usize].boite_depuis_le_monde(monde)
        })
    }
}

/// **La boîte dessinée d'un nœud — l'unique définition** (décision, fiche 278) : là
/// où l'œil la voit, à l'échelle de sa minimisée s'il est dans une, sa boîte vraie sinon. Le lasso
/// (`Board::pris_par`), cadrer la sélection (`Store::selection_bounds_dessinee`), Ctrl+F, l'écriture
/// et le cadre du groupe passent par elle : ni copie, ni formule refaite ailleurs (fiche 299).
///
/// **La minimisée du focus** se dessine à son cadre vu de l'intérieur : sa réduction
/// `p ↦ o + k·(p − o)` autour de son coin intérieur `o`, défaite sur sa propre boîte — `k` fois plus
/// grande, autour du même point fixe. Ce que son
/// contenu occupait dans la boîte, il l'occupe dans ce cadre à l'échelle 1 : rien ne déborde, rien
/// ne change à l'œil, et la caméra du focus le cadre par cette même loi.
pub fn boite_dessinee(carte: Option<&CarteDesReductions>, id: &str, r: Rect) -> Rect {
    let Some(c) = carte else {
        return r;
    };
    if let Some((_, k)) = c.cadre_du_focus.as_ref().filter(|(m, _)| m == id) {
        let (px, py) = point_fixe(r);
        return Rect::new(
            px + (r.left - px) / k,
            py + (r.top - py) / k,
            r.width / k,
            r.height / k,
        );
    }
    c.de(id).map_or(r, |x| x.boite_vers_le_monde(r))
}

/// Une membrane du tableau, telle que la carte la lit.
struct Membrane<'a> {
    id: &'a str,
    boite: Rect,
    mode: MembraneMode,
    parent: Option<usize>,
    /// Sa chaîne d'appartenance ne boucle pas : ce qu'elle contient lui appartient vraiment.
    saine: bool,
}

/// **La carte des réductions**, ou `None` quand rien n'est réduit — le chemin du tableau sans
/// minimisée, qui ne coûte qu'un passage sur ses annotations.
pub fn carte_des_reductions(board: &Board, focus: Option<&str>) -> Option<CarteDesReductions> {
    carte_des_reductions_figee(board, focus, None)
}

/// La carte, avec les échelles propres que `k_fige` nomme prises telles quelles (un nœud en transit
/// n'appartient à aucune étendue : le contenu ne bouge pas sous la main).
pub fn carte_des_reductions_figee(
    board: &Board,
    focus: Option<&str>,
    k_fige: Option<&HashMap<String, f64>>,
) -> Option<CarteDesReductions> {
    let minimisee = |a: &Annotation| matches!(a, Annotation::Membrane { mode, .. } if *mode == MembraneMode::Minimized);
    if !board.annotations.iter().any(minimisee) {
        return None;
    }
    let membranes = les_membranes(board);
    let rang: HashMap<&str, usize> = (membranes.iter().enumerate())
        .map(|(k, m)| (m.id, k))
        .collect();
    let focale = focus.and_then(|f| rang.get(f).copied());
    let actives = les_actives(&membranes, focale);
    let echelles = les_echelles(board, &membranes, &rang, &actives, k_fige);
    let cadre_du_focus = le_cadre_du_focus(board, (&membranes, &rang), focale, k_fige);
    let (reductions, de_contenu) = composer(&membranes, &actives, &echelles);
    if reductions.is_empty() && cadre_du_focus.is_none() {
        return None;
    }
    // Une appartenance qui mène à une boucle ne compte pas (la règle du focus, MEMB-2) ; une
    // membrane a déjà sa parente saine.
    let saine = |p: Option<&str>| p.and_then(|p| rang.get(p)).filter(|&&k| membranes[k].saine);
    let porteuse = |p: Option<&str>| saine(p).and_then(|&k| de_contenu[k]);
    let porteuse_de = |a: &Annotation| match a {
        Annotation::Membrane { .. } => match rang.get(a.id()) {
            Some(&k) => membranes[k].parent.and_then(|p| de_contenu[p]),
            None => porteuse(a.membrane_id()),
        },
        _ => porteuse(a.membrane_id()),
    };
    let mut par_rang: Vec<Option<u32>> = (board.images.iter())
        .map(|i| porteuse(i.membrane_id.as_deref()))
        .collect();
    // Les nœuds par leur nom : pour les flèches seules. Un tableau sans flèche n'en paie rien.
    let fleche = |a: &Annotation| matches!(a, Annotation::Arrow { .. });
    let bouts: HashMap<&str, Option<u32>> = match board.annotations.iter().any(fleche) {
        true => (board.images.iter())
            .map(|i| i.id.as_str())
            .zip(par_rang.iter().copied())
            .chain((board.annotations.iter()).map(|a| (a.id(), porteuse(a.membrane_id()))))
            .collect(),
        false => HashMap::new(),
    };
    for a in &board.annotations {
        par_rang.push(match a {
            Annotation::Arrow {
                source_id,
                target_id,
                ..
            } => {
                let bout = |b: &Option<String>| b.as_deref().and_then(|b| bouts.get(b)).copied();
                commune(
                    &reductions,
                    bout(source_id).flatten(),
                    bout(target_id).flatten(),
                )
            }
            _ => porteuse_de(a),
        });
    }
    // Les dossiers n'appartiennent à aucune membrane.
    par_rang.resize(par_rang.len() + board.folders.len(), None);
    let ids = (board.images.iter().map(|i| i.id.as_str()))
        .chain(board.annotations.iter().map(Annotation::id));
    let par_id = (ids.zip(&par_rang))
        .filter_map(|(id, r)| r.map(|r| (id.to_string(), r)))
        .collect();
    Some(CarteDesReductions {
        reductions,
        par_rang,
        par_id,
        cadre_du_focus,
    })
}

/// **La minimisée du focus et l'échelle qu'elle aurait**, ses ancêtres seuls levés (fiche 313).
fn le_cadre_du_focus(
    board: &Board,
    (membranes, rang): (&[Membrane<'_>], &HashMap<&str, usize>),
    focale: Option<usize>,
    k_fige: Option<&HashMap<String, f64>>,
) -> Option<(String, f64)> {
    let f = focale.filter(|&f| membranes[f].mode == MembraneMode::Minimized)?;
    let sans_elle = les_actives(membranes, membranes[f].parent);
    let k = les_echelles(board, membranes, rang, &sans_elle, k_fige)[f];
    Some((membranes[f].id.to_string(), k))
}

/// Les membranes, et la parente de chacune — une chaîne qui boucle n'en a aucune.
fn les_membranes(board: &Board) -> Vec<Membrane<'_>> {
    let mut membranes: Vec<Membrane<'_>> = (board.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Membrane { mode, .. } => Some(Membrane {
                id: a.id(),
                boite: a.rect()?,
                mode: *mode,
                parent: None,
                saine: false,
            }),
            _ => None,
        })
        .collect();
    let rang: HashMap<&str, usize> = (membranes.iter().enumerate())
        .map(|(k, m)| (m.id, k))
        .collect();
    let brut: Vec<Option<usize>> = (board.annotations.iter())
        .filter(|a| matches!(a, Annotation::Membrane { .. }) && a.rect().is_some())
        .map(|a| (a.membrane_id().filter(|p| *p != a.id())).and_then(|p| rang.get(p).copied()))
        .collect();
    let n = membranes.len();
    // Une chaîne plus longue que le nombre de membranes repasse forcément par l'une d'elles.
    for (depart, m) in membranes.iter_mut().enumerate() {
        let mut cur = Some(depart);
        let saine = (0..=n).any(|_| match cur {
            None => true,
            Some(c) => {
                cur = brut[c];
                false
            }
        });
        m.parent = brut[depart].filter(|_| saine);
        m.saine = saine;
    }
    membranes
}

/// Les minimisées qui réduisent : ni la focalisée, ni l'une de ses ancêtres.
fn les_actives(membranes: &[Membrane<'_>], focus: Option<usize>) -> Vec<bool> {
    let mut actives: Vec<bool> = (membranes.iter())
        .map(|m| m.mode == MembraneMode::Minimized)
        .collect();
    let mut cur = focus;
    while let Some(c) = cur {
        actives[c] = false;
        cur = membranes[c].parent;
    }
    actives
}

/// L'échelle propre de chaque minimisée active : son contenu direct, mesuré depuis son coin.
fn les_echelles(
    board: &Board,
    membranes: &[Membrane<'_>],
    rang: &HashMap<&str, usize>,
    actives: &[bool],
    k_fige: Option<&HashMap<String, f64>>,
) -> Vec<f64> {
    let mut etendue = vec![(0.0f64, 0.0f64); membranes.len()];
    let images = (board.images.iter()).map(|i| (i.rect(), i.membrane_id.as_deref()));
    let annotations = (board.annotations.iter())
        .filter_map(|a| Some((a.rect()?, a.membrane_id().filter(|p| *p != a.id()))));
    for (r, p) in images.chain(annotations) {
        let Some(&k) = (p.and_then(|p| rang.get(p))).filter(|&&k| membranes[k].saine) else {
            continue;
        };
        let b = membranes[k].boite;
        if actives[k] {
            let e = &mut etendue[k];
            *e = (e.0.max(r.right() - b.left), e.1.max(r.bottom() - b.top));
        }
    }
    (membranes.iter().zip(&etendue))
        .map(|(m, &(w, h))| {
            (k_fige.and_then(|f| f.get(m.id)).copied())
                .unwrap_or_else(|| content_scale(MembraneMode::Minimized, m.boite, w, h))
        })
        .collect()
}

/// Compose les réductions, des englobantes aux contenues ; rend aussi, par membrane, la
/// réduction qui porte son contenu (la sienne, ou celle d'une ancêtre).
fn composer(
    membranes: &[Membrane<'_>],
    actives: &[bool],
    echelles: &[f64],
) -> (Vec<Reduction>, Vec<Option<u32>>) {
    let n = membranes.len();
    let mut de_contenu: Vec<Option<Option<u32>>> = vec![None; n];
    let mut reductions = Vec::new();
    for depart in 0..n {
        // La chaîne de ses ancêtres pas encore réglés, réglée de la plus haute à elle.
        let mut chaine = vec![depart];
        let mut cur = membranes[depart].parent;
        while let Some(c) = cur.filter(|&c| de_contenu[c].is_none()) {
            chaine.push(c);
            cur = membranes[c].parent;
        }
        for &m in chaine.iter().rev() {
            if de_contenu[m].is_some() {
                continue;
            }
            let englobante = membranes[m].parent.and_then(|p| de_contenu[p].flatten());
            de_contenu[m] = Some(if actives[m] {
                reductions.push(reduire(&membranes[m], echelles[m], englobante, &reductions));
                Some(reductions.len() as u32 - 1)
            } else {
                englobante
            });
        }
    }
    (
        reductions,
        de_contenu.into_iter().map(Option::flatten).collect(),
    )
}

/// La réduction d'une minimisée : `k` autour de son coin intérieur, puis celle qui la porte.
fn reduire(m: &Membrane<'_>, k: f64, englobante: Option<u32>, faites: &[Reduction]) -> Reduction {
    let (ox, oy) = point_fixe(m.boite);
    // Chez elle, autour de son coin intérieur : p ↦ o + k·(p − o) = o·(1 − k) + k·p.
    let local = (ox * (1.0 - k), oy * (1.0 - k));
    let (echelle, decalage, boite) = match englobante.map(|e| &faites[e as usize]) {
        Some(e) => {
            let (x, y) = e.vers_le_monde((m.boite.left, m.boite.top));
            let (l, h) = (m.boite.width * e.echelle, m.boite.height * e.echelle);
            (e.echelle * k, e.vers_le_monde(local), Rect::new(x, y, l, h))
        }
        None => (k, local, m.boite),
    };
    Reduction {
        membrane: m.id.to_string(),
        k,
        echelle,
        decalage,
        englobante,
        boite,
    }
}

/// La réduction la plus basse qui porte les deux bouts d'une flèche.
fn commune(reductions: &[Reduction], a: Option<u32>, b: Option<u32>) -> Option<u32> {
    let chaine = |mut r: Option<u32>| {
        std::iter::from_fn(move || {
            let ici = r?;
            r = reductions[ici as usize].englobante;
            Some(ici)
        })
    };
    chaine(a).find(|x| chaine(b).any(|y| y == *x))
}

#[cfg(test)]
#[path = "membrane_reduite_tests.rs"]
mod tests;
