//! **L'index d'un document** : ce que `Ctrl+F` et un agent cherchent, sans relire les textes.
//!
//! # INDEX-1 — une touche lit les mots différents, pas les textes
//!
//! Un document de 30 000 textes n'a que quelques milliers de mots différents. Chacun sait quels textes le portent ([`Lexique`]) :
//! chercher « version », c'est trouver les mots qui contiennent ces lettres, puis les textes de ces mots. Seul un groupe de lettres
//! que presque tout porte (« e ») se cherche dans les textes : il s'y lit dès les premiers signes.
//!
//! # INDEX-2 — il se fait par morceaux
//!
//! [`Index::avancer`] lit le document tant que l'appelant lui en laisse le temps, et reprend où il en était. Un texte qui n'a pas
//! changé ne se relit pas ; un document qui change en route se reprend du début, sans relire ce qui l'est déjà.

use super::lexique::{mots_situes, Lexique, Lu};
use super::{mots_de, regrouper_par_membrane, repond, texte_d_une_annotation, texte_d_une_photo};
use super::{Genre, Trouve};
use crate::store::agents::Sorte;
use crate::store::Store;
use crate::types::{Board, Project};
use std::cmp::Reverse;
use std::collections::HashMap;

/// Un nœud, un dossier ou un tableau, à sa place dans l'index.
#[derive(Debug, Clone)]
pub(super) struct Entree {
    tableau: usize,
    id: Option<String>,
    genre: Genre,
    /// Sa membrane ; les plus lointaines se retrouvent de l'une à l'autre.
    membrane: Option<String>,
    pub(super) lu: Lu,
    /// Le rang à égalité : les mots d'une IA passent après, puis l'ordre du document.
    ordre: (bool, u32),
    /// Le tour où elle a été vue pour la dernière fois ; un tour d'avant : elle n'est plus dans le document.
    tour: u32,
}

/// Où en est la lecture du document.
#[derive(Debug, Clone, Copy, Default)]
struct Chantier {
    tableau: usize,
    noeud: usize,
    lus: u32,
}

/// **L'index d'un document**. Chaque texte se plie une fois (PLI-1) et garde sa place tant qu'il est là.
#[derive(Debug, Clone, Default)]
pub struct Index {
    tableaux: Vec<String>,
    pub(super) entrees: Vec<Entree>,
    /// Les places que des textes partis ont laissées.
    libres: Vec<u32>,
    /// La place de chaque nœud, par tableau ; celle du tableau lui-même a un nom vide.
    places: HashMap<String, HashMap<String, u32>>,
    pub(super) lexique: Lexique,
    tour: u32,
    chantier: Chantier,
}

/// Combien de nœuds se lisent entre deux regards à l'heure.
const D_UN_TRAIT: u32 = 64;

/// Ce qu'une place porte de lettres cherchées : rien, elles au milieu d'un mot, ou au début d'un mot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Porte {
    Rien,
    Dedans,
    Debut,
}

/// Un nœud du document, tel que l'index le lit.
struct Vu<'a> {
    id: Option<&'a str>,
    genre: Genre,
    membrane: Option<&'a str>,
    texte: std::borrow::Cow<'a, str>,
}

/// Le nœud de ce rang : le tableau lui-même d'abord, puis ses photos, ses annotations, ses dossiers.
fn noeud(b: &Board, rang: usize) -> Option<Vu<'_>> {
    let Some(rang) = rang.checked_sub(1) else {
        return Some(Vu {
            id: None,
            genre: Genre::Tableau,
            membrane: None,
            texte: b.name.as_str().into(),
        });
    };
    if let Some(i) = b.images.get(rang) {
        return Some(Vu {
            id: Some(&i.id),
            genre: Genre::Noeud(Sorte::Photo),
            membrane: i.membrane_id.as_deref(),
            texte: texte_d_une_photo(i).into(),
        });
    }
    let rang = rang - b.images.len();
    if let Some(a) = b.annotations.get(rang) {
        let (sorte, texte) = texte_d_une_annotation(a);
        return Some(Vu {
            id: Some(a.id()),
            genre: Genre::Noeud(sorte),
            membrane: a.membrane_id(),
            texte: texte.into(),
        });
    }
    let d = b.folders.get(rang - b.annotations.len())?;
    Some(Vu {
        id: Some(&d.id),
        genre: Genre::Dossier,
        membrane: None,
        texte: d.name.as_str().into(),
    })
}

impl Index {
    /// **Lit le document** : les noms des tableaux et des dossiers, le texte des nœuds (textes, post-it, titres de membranes, ce que
    /// disent les flèches), les étiquettes et l'adresse des photos.
    pub fn du(project: &Project) -> Self {
        let mut index = Index::default();
        index.suivre(project, |_, _| false);
        index
    }

    /// **Rejoint ce document-là**, et ce que son histoire dit de qui l'a écrit.
    pub fn rejoindre(&mut self, store: &Store) {
        self.recommencer();
        self.avancer(store, || true);
    }

    /// Le document a changé : sa lecture reprend du début.
    pub fn recommencer(&mut self) {
        self.tour += 1;
        self.chantier = Chantier::default();
        self.tableaux.clear();
    }

    /// **Lit encore un peu du document**, tant que `encore` le permet. Vrai : il est lu en entier, on peut y chercher.
    pub fn avancer(&mut self, store: &Store, encore: impl FnMut() -> bool) -> bool {
        let ecrits = &store.journal.provenances;
        let d_une_ia = |tableau: &str, id: &str| {
            (ecrits.get(tableau).and_then(|t| t.get(id)))
                .is_some_and(|p| p.derniere_main().is_some_and(|a| a.agent))
        };
        self.lire_le_document(&store.project, d_une_ia, encore)
    }

    /// **Rejoint le document tel qu'il est**, d'un coup. `d_une_ia` dit, d'un tableau et d'un nœud, que ses mots sont ceux
    /// d'une IA : **à égalité, ce que la personne a écrit passe devant**.
    pub(super) fn suivre(&mut self, project: &Project, d_une_ia: impl Fn(&str, &str) -> bool) {
        self.recommencer();
        self.lire_le_document(project, d_une_ia, || true);
    }

    fn lire_le_document(
        &mut self,
        project: &Project,
        d_une_ia: impl Fn(&str, &str) -> bool,
        mut encore: impl FnMut() -> bool,
    ) -> bool {
        while let Some(tableau) = project.boards.get(self.chantier.tableau) {
            if self.chantier.noeud == 0 {
                self.tableaux.push(tableau.id.clone());
            }
            while let Some(vu) = noeud(tableau, self.chantier.noeud) {
                let ia = vu.id.is_some_and(|id| d_une_ia(&tableau.id, id));
                self.garder(vu, ia);
                self.chantier.noeud += 1;
                self.chantier.lus += 1;
                if self.chantier.lus.is_multiple_of(D_UN_TRAIT) && !encore() {
                    return false;
                }
            }
            self.chantier.tableau += 1;
            self.chantier.noeud = 0;
        }
        self.oublier_les_partis();
        true
    }

    /// Met ce nœud à sa place ; son texte ne se relit que s'il a changé. Une membrane sans titre garde la sienne : elle mène à
    /// celle qui la contient.
    fn garder(&mut self, vu: Vu, d_une_ia: bool) {
        let muet = vu.texte.trim().is_empty();
        if muet && vu.genre != Genre::Noeud(Sorte::Membrane) {
            return;
        }
        let nom = vu.id.unwrap_or_default();
        let tableau = self.chantier.tableau;
        let deja = (self.places.get(&self.tableaux[tableau])).and_then(|p| p.get(nom));
        // Deux nœuds du même nom, dans un document abîmé : le second a une place sans nom, et se trouve aussi.
        let double = deja.is_some_and(|p| self.entrees[*p as usize].tour == self.tour);
        let place = deja.copied().filter(|_| !double);
        let place = place.unwrap_or_else(|| self.une_place(nom, double));
        let e = &mut self.entrees[place as usize];
        if e.lu.dit != vu.texte {
            self.lexique.oublier(place, &e.lu);
            e.lu = self.lexique.lire(place, &vu.texte);
        }
        if e.id.as_deref() != vu.id {
            e.id = vu.id.map(str::to_string);
        }
        if e.membrane.as_deref() != vu.membrane {
            e.membrane = vu.membrane.map(str::to_string);
        }
        (e.tableau, e.genre, e.tour) = (tableau, vu.genre, self.tour);
        e.ordre = (d_une_ia, self.chantier.lus);
    }

    /// Une place pour ce nœud : une qui s'est libérée, ou une neuve.
    fn une_place(&mut self, nom: &str, double: bool) -> u32 {
        let place = self.libres.pop().unwrap_or_else(|| {
            self.entrees.push(Entree {
                tableau: 0,
                id: None,
                genre: Genre::Tableau,
                membrane: None,
                lu: Lu::default(),
                ordre: (false, 0),
                tour: 0,
            });
            self.entrees.len() as u32 - 1
        });
        if !double {
            let tableau = self.tableaux[self.chantier.tableau].clone();
            let places = self.places.entry(tableau).or_default();
            places.insert(nom.to_string(), place);
        }
        place
    }

    /// Ce que le document ne porte plus rend sa place.
    fn oublier_les_partis(&mut self) {
        let (tour, entrees) = (self.tour, &self.entrees);
        self.places.retain(|_, places| {
            places.retain(|_, p| entrees[*p as usize].tour == tour);
            !places.is_empty()
        });
        for (place, e) in self.entrees.iter_mut().enumerate() {
            // Une place rendue garde un texte vide : elle ne se rend pas deux fois.
            if e.tour != tour && e.tour != RENDUE {
                self.lexique.oublier(place as u32, &e.lu);
                (e.lu, e.tour) = (Lu::default(), RENDUE);
                self.libres.push(place as u32);
            }
        }
    }

    /// **Quelles places portent ces lettres**, au début d'un mot ou au milieu (INDEX-1).
    pub(super) fn portent(&self, lettres: &str) -> Vec<Porte> {
        if !lettres.chars().all(char::is_alphanumeric) {
            return self.portent_des_signes(lettres);
        }
        let Some(mots) = self.lexique.contenant(lettres, self.entrees.len()) else {
            return self.lire_partout(lettres, |_| true);
        };
        let mut portent = vec![Porte::Rien; self.entrees.len()];
        for mot in mots {
            let porte = match self.lexique.mots[mot as usize].plie.starts_with(lettres) {
                true => Porte::Debut,
                false => Porte::Dedans,
            };
            for place in self.lexique.porteurs(mot) {
                let p = &mut portent[*place as usize];
                *p = (*p).max(porte);
            }
        }
        portent
    }

    /// Des signes parmi les lettres (« l'eau », « 3.5 ») : les textes qui portent chaque morceau se relisent.
    fn portent_des_signes(&self, lettres: &str) -> Vec<Porte> {
        let morceaux: Vec<Vec<Porte>> = (mots_situes(lettres))
            .map(|(_, m)| self.portent(m))
            .collect();
        self.lire_partout(lettres, |place| {
            morceaux.iter().all(|m| m[place] != Porte::Rien)
        })
    }

    fn lire_partout(&self, lettres: &str, lire: impl Fn(usize) -> bool) -> Vec<Porte> {
        let lettres = [lettres.to_string()];
        let porte = |(place, e): (usize, &Entree)| match lire(place) {
            false => Porte::Rien,
            true => match repond(&e.lu.plie, &lettres) {
                None => Porte::Rien,
                Some(0) => Porte::Dedans,
                Some(_) => Porte::Debut,
            },
        };
        self.entrees.iter().enumerate().map(porte).collect()
    }

    /// Le rang de cette place, à égalité.
    pub(super) fn ordre(&self, place: usize) -> (bool, u32) {
        self.entrees[place].ordre
    }

    /// **Ce qu'on rend de cette place**, et les membranes qui la contiennent, de la plus lointaine à la plus proche.
    pub(super) fn trouve(
        &self,
        place: usize,
        (d_un_trait, debuts): (bool, usize),
        lus: Vec<String>,
    ) -> Trouve {
        let e = &self.entrees[place];
        let tableau = &self.tableaux[e.tableau];
        let places = self.places.get(tableau);
        let mut membranes = Vec::new();
        if e.genre == Genre::Noeud(Sorte::Membrane) {
            membranes.extend(e.id.clone());
        }
        let mut dans = e.membrane.as_ref();
        // Deux membranes qui se contiennent (document abîmé) paraissent chacune une fois.
        while let Some(m) = dans.filter(|m| !membranes.contains(m)) {
            membranes.push(m.clone());
            let elle = places.and_then(|p| p.get(m));
            dans = elle.and_then(|p| self.entrees[*p as usize].membrane.as_ref());
        }
        membranes.reverse();
        Trouve {
            tableau: tableau.clone(),
            id: e.id.clone(),
            genre: e.genre,
            d_un_trait,
            debuts,
            membranes,
            lus,
        }
    }

    /// **Les places qui répondent mot pour mot** (TROUVE-1), et combien de ces mots y commencent un mot. Rien à chercher : aucune.
    pub(super) fn places_exactes(&self, mots: &[String]) -> Vec<Option<usize>> {
        let mut debuts = vec![(!mots.is_empty()).then_some(0); self.entrees.len()];
        for mot in mots {
            for (d, porte) in debuts.iter_mut().zip(self.portent(mot)) {
                *d = match porte {
                    Porte::Rien => None,
                    _ => d.map(|d| d + usize::from(porte == Porte::Debut)),
                };
            }
        }
        let ecrit = mots.join(" ");
        for (d, e) in debuts.iter_mut().zip(&self.entrees) {
            // « eau » est dans « Tableau 1 », et personne ne l'y a écrit : ce nom ne se trouve que par son début.
            let d_office = e.genre == Genre::Tableau && Board::est_nom_d_office(&e.lu.plie);
            if d_office && !e.lu.plie.starts_with(&ecrit) {
                *d = None;
            }
        }
        debuts
    }

    /// **Ce qui répond mot pour mot**, les meilleurs d'abord (TROUVE-1) : ce qui dit ces mots d'un trait, puis ce qui en commence le
    /// plus ; à égalité, les mots des personnes, puis l'ordre du document, les nœuds d'une même membrane ensemble. Seuls les textes
    /// qui répondent déjà se relisent ; un mot seul s'y lit toujours d'un trait.
    pub(super) fn exacts(&self, mots: &[String], exactes: &[Option<usize>]) -> Vec<Trouve> {
        let trait_ecrit = (mots.len() > 1).then(|| mots.join(" "));
        let d_un_trait = |place: usize| {
            let lu = &self.entrees[place].lu.plie;
            trait_ecrit.as_ref().is_none_or(|t| lu.contains(t))
        };
        // À égalité, l'ordre du document.
        let mut places: Vec<_> = (exactes.iter().enumerate())
            .filter_map(|(place, debuts)| {
                let debuts = (*debuts)?;
                Some((
                    Reverse((d_un_trait(place), debuts)),
                    self.ordre(place),
                    place,
                ))
            })
            .collect();
        places.sort_unstable();
        let trouve = |(Reverse(d), _, p): &(_, _, usize)| self.trouve(*p, *d, Vec::new());
        (places.chunk_by(|a, b| (a.0, a.1 .0) == (b.0, b.1 .0)))
            .flat_map(|egaux| regrouper_par_membrane(egaux.iter().map(trouve).collect()))
            .collect()
    }

    /// **Ce qui porte ces mots, à la lettre**, sans l'à-peu-près : ce qu'un mot allume (ALLUME-1).
    pub fn chercher_exactement(&self, requete: &str) -> Vec<Trouve> {
        let mots = mots_de(requete);
        self.exacts(&mots, &self.places_exactes(&mots))
    }

    /// **Ce que cette recherche trouve** : ce qui répond mot pour mot, les meilleurs d'abord (TROUVE-1) ; puis, dessous, ce qui y
    /// répond à peu près (PROCHE-2). Une recherche vide ne trouve rien.
    pub fn chercher(&self, requete: &str) -> Vec<Trouve> {
        let mots = mots_de(requete);
        let exactes = self.places_exactes(&mots);
        let mut trouves = self.exacts(&mots, &exactes);
        trouves.extend(self.proches(requete, &exactes));
        trouves
    }
}

/// Le tour d'une place rendue.
const RENDUE: u32 = u32::MAX;

#[cfg(test)]
mod tests;
