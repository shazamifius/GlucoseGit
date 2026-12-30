//! **Ce qui se range, et ce qui reste** (COLONNES-1, fiche 488) : l'arbre des membranes d'un tableau, lu en un passage.

use crate::geometry::Rect;
use crate::layout::colonnes::Bloc;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::store::arbre::PROFONDEUR_MAX;
use crate::store::cadre::encre_de;
use crate::types::{Annotation, Board, MembraneMode};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sorte {
    Photo,
    Dossier,
    Membrane,
    Minimisee,
    /// Un texte, un post-it.
    Autre,
}

pub(super) struct Noeud<'a> {
    id: &'a str,
    pub(super) boite: Rect,
    pub(super) sorte: Sorte,
    titre: Option<&'a str>,
}

/// **L'ordre où se lisent les nœuds d'une membrane.**
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ordre {
    /// De haut en bas, puis de gauche à droite.
    Lecture,
    /// Colonne après colonne : l'ordre de ce qui est déjà rangé.
    Colonnes,
}

/// Un nœud, d'où il part et où il va.
pub(super) struct Pose {
    pub(super) id: String,
    pub(super) de: Rect,
    pub(super) vers: Rect,
    pub(super) sorte: Sorte,
    /// Une membrane dont le contenu est rangé aussi : il a ses propres places.
    pub(super) rangee: bool,
    encre: Rect,
}

impl Pose {
    pub(super) fn sur_place(&self) -> bool {
        proches(self.de, self.vers)
    }
}

/// Au centième d'unité : ce qu'une somme de flottants perd, jamais ce qu'un œil voit.
pub(super) fn proches(a: Rect, b: Rect) -> bool {
    let ecarts = [
        a.left - b.left,
        a.top - b.top,
        a.width - b.width,
        a.height - b.height,
    ];
    ecarts.iter().all(|e| e.abs() < 0.01)
}

/// Le coin haut-gauche de ces boîtes.
pub(super) fn coin(boites: impl Iterator<Item = Rect>) -> Option<(f64, f64)> {
    boites
        .map(|b| (b.left, b.top))
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))
}

pub(super) struct Arbre<'a> {
    noeuds: HashMap<&'a str, Noeud<'a>>,
    /// Ce que porte chaque membrane ; sous `None`, le premier niveau.
    enfants: HashMap<Option<&'a str>, Vec<&'a str>>,
    /// Les photos verrouillées, et chaque membrane qui en porte une.
    murs: HashSet<&'a str>,
}

impl<'a> Arbre<'a> {
    pub(super) fn de(board: &'a Board) -> Self {
        let membranes: HashMap<&str, Option<&str>> = (board.annotations.iter())
            .filter(|a| matches!(a, Annotation::Membrane { .. }))
            .map(|a| (a.id(), a.membrane_id()))
            .collect();
        let mut arbre = Self {
            noeuds: HashMap::new(),
            enfants: HashMap::new(),
            murs: HashSet::new(),
        };
        for a in &board.annotations {
            let sorte = match a {
                Annotation::Arrow { .. } => continue,
                Annotation::Membrane {
                    mode: MembraneMode::Minimized,
                    ..
                } => Sorte::Minimisee,
                Annotation::Membrane { .. } => Sorte::Membrane,
                _ => Sorte::Autre,
            };
            let noeud = Noeud {
                id: a.id(),
                boite: a.bounds(),
                sorte,
                titre: a.titre_de_membrane(),
            };
            arbre.ajouter(noeud, a.membrane_id(), &membranes);
        }
        for i in &board.images {
            let noeud = Noeud {
                id: &i.id,
                // Penchée, elle prend la place de la boîte qui l'englobe.
                boite: i.bounds(),
                sorte: Sorte::Photo,
                titre: None,
            };
            arbre.ajouter(noeud, i.membrane_id.as_deref(), &membranes);
            let mut mur = i.locked.then_some(i.id.as_str());
            let mut parente = i.membrane_id.as_deref();
            // Déjà un mur : ce qui le contient l'est aussi, et une boucle s'arrête.
            while let Some(m) = mur.filter(|m| arbre.murs.insert(m)) {
                mur = parente.filter(|p| *p != m && membranes.contains_key(p));
                parente = mur.and_then(|p| membranes[p]);
            }
        }
        for d in &board.folders {
            let noeud = Noeud {
                id: &d.id,
                boite: d.rect(),
                sorte: Sorte::Dossier,
                titre: None,
            };
            arbre.ajouter(noeud, None, &membranes);
        }
        arbre
    }

    fn ajouter(
        &mut self,
        noeud: Noeud<'a>,
        membrane: Option<&'a str>,
        membranes: &HashMap<&str, Option<&str>>,
    ) {
        let porteuse = membrane.filter(|m| membranes.contains_key(m));
        self.enfants.entry(porteuse).or_default().push(noeud.id);
        self.noeuds.insert(noeud.id, noeud);
    }

    pub(super) fn noeud(&self, id: &str) -> Option<&Noeud<'a>> {
        self.noeuds.get(id)
    }

    fn portes<'s>(
        &'s self,
        dans: Option<&str>,
    ) -> impl Iterator<Item = &'s Noeud<'a>> + use<'s, 'a> {
        let cle = match dans {
            None => Some(None),
            Some(m) => self.noeuds.get(m).map(|n| Some(n.id)),
        };
        let ids = cle.and_then(|c| self.enfants.get(&c));
        (ids.into_iter().flatten()).map(|id| &self.noeuds[id])
    }

    /// Ce qui se range dans cette membrane, ou au premier niveau.
    pub(super) fn mobiles<'s>(
        &'s self,
        dans: Option<&str>,
    ) -> impl Iterator<Item = &'s Noeud<'a>> + use<'s, 'a> {
        self.portes(dans).filter(|n| !self.murs.contains(n.id))
    }

    /// Ce qui y reste où il est.
    pub(super) fn murs<'s>(
        &'s self,
        dans: Option<&str>,
    ) -> impl Iterator<Item = &'s Noeud<'a>> + use<'s, 'a> {
        self.portes(dans).filter(|n| self.murs.contains(n.id))
    }

    /// **Le bloc à disposer** : celui de cette membrane, ou du tableau. Rien s'il n'y a rien à ranger, ou si la proportion
    /// n'en est pas une.
    pub(super) fn bloc_racine(
        &self,
        dans: Option<&str>,
        ordre: Ordre,
        proportion: f64,
    ) -> Option<Bloc> {
        if !proportion.is_finite() || proportion <= 0.0 {
            return None;
        }
        // Une boucle de membranes ne se suit qu'une fois.
        let mut vues: HashSet<&str> = dans.into_iter().collect();
        let enfants: Vec<Bloc> = (self.ranges(dans, ordre).into_iter())
            // Le dedans des membranes d'un tableau reste intact.
            .map(|n| match dans {
                Some(_) => self.bloc(n, ordre, 1, &mut vues),
                None => feuille(n),
            })
            .collect();
        (!enfants.is_empty()).then(|| Bloc {
            id: dans.unwrap_or_default().to_string(),
            largeur: 0.0,
            hauteur: 0.0,
            enfants,
            titree: false,
        })
    }

    /// Au-delà d'une profondeur qu'aucun document sain n'atteint, une membrane se pose d'un bloc, son dedans intact : la
    /// pile d'un fil déborderait, et rien ne rattrape ce débordement (fiche 624).
    fn bloc<'n>(
        &'n self,
        n: &'n Noeud<'a>,
        ordre: Ordre,
        profondeur: usize,
        vues: &mut HashSet<&'n str>,
    ) -> Bloc {
        let mut bloc = feuille(n);
        if n.sorte == Sorte::Membrane && profondeur < PROFONDEUR_MAX && vues.insert(n.id) {
            let dedans = self.ranges(Some(n.id), ordre);
            bloc.enfants = (dedans.into_iter())
                .map(|e| self.bloc(e, ordre, profondeur + 1, vues))
                .collect();
        }
        bloc
    }

    fn ranges(&self, dans: Option<&str>, ordre: Ordre) -> Vec<&Noeud<'a>> {
        let mut v: Vec<&Noeud<'a>> = self.mobiles(dans).collect();
        let par_haut = |a: &&Noeud<'_>, b: &&Noeud<'_>| a.boite.top.total_cmp(&b.boite.top);
        let par_gauche = |a: &&Noeud<'_>, b: &&Noeud<'_>| a.boite.left.total_cmp(&b.boite.left);
        if ordre == Ordre::Lecture {
            v.sort_by(|a, b| par_haut(a, b).then(par_gauche(a, b)));
            return v;
        }
        v.sort_by(par_gauche);
        let mut droite = f64::NEG_INFINITY;
        let mut rang = 0;
        let mut colonnes: Vec<(usize, &Noeud<'a>)> = Vec::with_capacity(v.len());
        for n in v {
            // Une colonne finit là où plus rien ne la touche.
            rang += usize::from(n.boite.left >= droite);
            droite = droite.max(n.boite.right());
            colonnes.push((rang, n));
        }
        colonnes.sort_by(|a, b| a.0.cmp(&b.0).then(par_haut(&a.1, &b.1)));
        colonnes.into_iter().map(|c| c.1).collect()
    }

    /// Les boîtes disposées, à leur place sur le tableau.
    pub(super) fn poses(
        &self,
        boites: impl IntoIterator<Item = (String, Rect)>,
        (x, y): (f64, f64),
    ) -> Vec<Pose> {
        let boites: Vec<(String, Rect)> = boites.into_iter().collect();
        let places: HashSet<&str> = boites.iter().map(|b| b.0.as_str()).collect();
        let rangee = |id: &str| self.mobiles(Some(id)).any(|e| places.contains(e.id));
        let pose = |(id, r): &(String, Rect)| {
            let n = self.noeuds.get(id.as_str())?;
            let vers = Rect::new(r.left + x, r.top + y, r.width, r.height);
            Some(Pose {
                id: id.clone(),
                de: n.boite,
                vers,
                sorte: n.sorte,
                rangee: n.sorte == Sorte::Membrane && rangee(id),
                encre: encre_de(vers, n.titre),
            })
        };
        boites.iter().filter_map(pose).collect()
    }

    /// **L'ensemble descend sous les murs qu'il toucherait** ; rend de combien.
    pub(super) fn sous_les_murs(&self, dans: Option<&str>, poses: &mut [Pose]) -> f64 {
        let Some(mut zone) = poses.iter().map(|p| p.encre).reduce(|a, b| a.union(b)) else {
            return 0.0;
        };
        let haut = zone.top;
        let mut murs: Vec<Rect> = (self.murs(dans))
            .map(|n| encre_de(n.boite, n.titre))
            .collect();
        murs.sort_by(|a, b| a.top.total_cmp(&b.top));
        // De haut en bas : descendre sous l'un ne ramène jamais sur un mur déjà passé.
        for mur in murs {
            let large = Rect::new(
                mur.left - MARGE_DE_MEMBRANE,
                mur.top - MARGE_DE_MEMBRANE,
                mur.width + 2.0 * MARGE_DE_MEMBRANE,
                mur.height + 2.0 * MARGE_DE_MEMBRANE,
            );
            if zone.overlaps(large) {
                zone.top = zone.top.max(large.bottom());
            }
        }
        let descend = zone.top - haut;
        for p in poses {
            p.vers.top += descend;
            p.encre.top += descend;
        }
        descend
    }
}

fn feuille(n: &Noeud<'_>) -> Bloc {
    Bloc {
        id: n.id.to_string(),
        largeur: n.boite.width,
        hauteur: n.boite.height,
        enfants: Vec::new(),
        titree: crate::membrane_titre::porte_un_titre(n.titre),
    }
}
