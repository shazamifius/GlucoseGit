//! **Le contrôleur du tableau** (VERIFIER-1, fiche 184 ; le point 4 de `relais-rep-tableau-aveugle`,
//! 26/11) : ce qu'une IA aveugle ne voit pas, mesuré sur ce que l'œil voit. Le 26/11, la mesure se
//! faisait à la main, sur des rectangles : 33 flèches sur 89 traversaient un nœud, 4 textes se
//! chevauchaient, 2 membranes étaient « dedans à l'œil, dehors pour l'IA » — tous de Claude. Le
//! 27/11, trois réponses de Claude ont encore fait déborder leurs membranes, vues seulement par un
//! script écrit pour l'occasion.
//!
//! Trois constats, aucun seuil :
//! * **les chevauchements** : deux nœuds qui se recouvrent sans que l'un contienne l'autre — un
//!   nœud « à cheval » sur une membrane en est un ;
//! * **les appartenances contredites** : la plus petite membrane qui contient un nœud à l'œil n'est
//!   pas celle où l'IA le lit ;
//! * **les flèches qui traversent** un nœud qu'elles ne relient pas, sur leur tracé dessiné
//!   ([`crate::arrow::morceaux_in`], le contournement compris), pas sur la droite de leurs bouts ;
//! * **les flèches superposées** (🐞 146) : deux tracés qui partagent un trait, que l'œil prend
//!   pour une seule flèche.
//!
//! **Un seul chemin** (🐞 146, fiche 382) : le tracé jugé est celui que l'écran dessine, chaque
//! flèche sur sa voie — la répartition du noyau ([`voies::repartir`]), celle que le rendu appelle,
//! pas une copie de son calcul. Il lui faut tous les chemins à la fois : deux passes.

use super::cadres::{Cadre, Cadres};
use super::{Decrit, Refus, Sorte};
use crate::arrow::contour::voies::{self, Chemin, Repartition, Retenu};
use crate::arrow::{self, trace, Itineraire, Noeuds};
use crate::geometry::Rect;
use crate::quadtree::Noeud;
use crate::store::Store;
use crate::types::{Annotation, Board};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Ce que le contrôleur a trouvé sur un tableau ; vide, le tableau est propre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Constat {
    /// Deux nœuds qui se recouvrent sans que l'un contienne l'autre.
    pub chevauchements: Vec<(String, String)>,
    /// Un nœud que l'œil voit dans une membrane, et l'IA dans une autre (ou dans aucune).
    pub appartenances: Vec<Appartenance>,
    /// Une flèche, et les nœuds qu'elle traverse sans les relier.
    pub traversees: Vec<(String, Vec<String>)>,
    /// Deux flèches dont les tracés partagent un trait (🐞 146).
    pub superpositions: Vec<(String, String)>,
}

impl Constat {
    pub fn est_propre(&self) -> bool {
        self.chevauchements.is_empty()
            && self.appartenances.is_empty()
            && self.traversees.is_empty()
            && self.superpositions.is_empty()
    }
}

/// Où un nœud est, pour l'œil et pour l'IA.
#[derive(Debug, Clone, PartialEq)]
pub struct Appartenance {
    pub id: String,
    /// La plus petite membrane qui contient sa boîte entière.
    pub a_l_oeil: Option<String>,
    /// Celle que le document lui donne.
    pub pour_l_ia: Option<String>,
}

/// La précision du tracé d'une courbe remplacée par une ligne brisée, en unités du monde : bien
/// sous l'écart que tout ce qu'une IA pose garde avec ses voisins.
pub const TOLERANCE: f64 = 1.0;

impl Store {
    /// **Contrôle le tableau `board_id`** : ses chevauchements, ses appartenances contredites, ses
    /// flèches qui traversent, ses flèches superposées. Chaque cadre se juge à part (🐞 231) : ce qu'une minimisée porte
    /// n'est, à l'œil, ni sorti d'elle, ni sur les nœuds du monde qui sont à la même place.
    pub fn verifier_le_tableau(&self, board_id: &str) -> Result<Constat, Refus> {
        let decrits = self.decrire_pour_un_agent(board_id)?;
        let noeuds: Vec<&Decrit> = (decrits.iter())
            .filter(|d| d.sorte != Sorte::Fleche)
            .collect();
        let board = self.tableau_a_verifier(board_id)?;
        let cadres = Cadres::de(board);
        let mut constat = Constat::default();
        for cadre in cadres.tous() {
            let siens: Vec<&Decrit> = (noeuds.iter().copied())
                .filter(|d| cadres.du_noeud(&d.id) == cadre)
                .collect();
            let brisees = traces_du_cadre(board, &cadres, cadre);
            constat.chevauchements.extend(chevauchements(&siens));
            let porteuse = cadres.membrane(cadre);
            constat
                .appartenances
                .extend(appartenances(&siens, porteuse));
            constat.superpositions.extend(superpositions(&brisees));
            for (id, brisee) in &brisees {
                let traverses = traverses(brisee, &siens);
                if !traverses.is_empty() {
                    constat.traversees.push((id.clone(), traverses));
                }
            }
        }
        Ok(constat)
    }

    fn tableau_a_verifier(&self, board_id: &str) -> Result<&Board, Refus> {
        (self.project.boards.iter())
            .find(|b| b.id == board_id)
            .ok_or_else(|| Refus::TableauInconnu(board_id.to_string()))
    }

    /// **Les tracés que le contrôleur juge** : chaque flèche du tableau en ligne brisée, sur sa
    /// voie — ceux que l'écran dessine quand il les a toutes vues. Chacune dans le cadre où elle se dessine.
    pub fn traces_juges(&self, board_id: &str) -> Result<Vec<(String, Vec<trace::Point>)>, Refus> {
        let board = self.tableau_a_verifier(board_id)?;
        let cadres = Cadres::de(board);
        Ok((cadres.tous())
            .flat_map(|cadre| traces_du_cadre(board, &cadres, cadre))
            .collect())
    }
}

/// Les tracés des flèches de ce cadre.
fn traces_du_cadre(
    board: &Board,
    cadres: &Cadres,
    cadre: Cadre,
) -> Vec<(String, Vec<trace::Point>)> {
    let fleches: Vec<&Annotation> = (board.fleches())
        .filter(|f| cadres.du_noeud(f.id()) == cadre)
        .collect();
    Regard::de(board, cadres, cadre).brisees(&fleches)
}

/// Les paires de flèches dont les tracés partagent un trait, chacune une fois.
fn superpositions(brisees: &[(String, Vec<trace::Point>)]) -> Vec<(String, String)> {
    let chemins: Vec<Chemin<'_>> = (brisees.iter())
        .map(|(_, b)| Chemin {
            points: b,
            coudes: &[],
        })
        .collect();
    (voies::superposes(&chemins).into_iter())
        .map(|(i, j)| (brisees[i].0.to_string(), brisees[j].0.to_string()))
        .collect()
}

/// **Un cadre du tableau tel que le dessin le voit** pour tracer une flèche : les boîtes de ses nœuds, et
/// ce qu'elle contourne ([`arrow::obstacle`], la règle du dessin). Sans obstacles, le tracé du
/// noyau allait droit là où l'écran contourne, et le contrôleur aurait compté des traversées que
/// personne ne voit. Une flèche ancrée à un passage d'un texte part, ici, de son bord : la
/// hauteur du passage demande la typographie, qui vit au bureau.
struct Regard<'a> {
    board: &'a Board,
    cadres: &'a Cadres,
    cadre: Cadre,
    obstacles: Vec<Rect>,
    /// Chaque chemin cherché à la première passe, par flèche.
    cherches: RefCell<BTreeMap<String, Cherche>>,
    /// La répartition de tous ces chemins : la seconde passe les rend sur leur voie.
    voies: Option<Repartition>,
}

/// Un chemin tel que la recherche l'a rendu ([`Retenu`], possédé).
struct Cherche {
    depart: trace::Point,
    etapes: Vec<trace::Point>,
    arrivee: trace::Point,
    coudes: Vec<trace::Point>,
    courbe: bool,
}

impl<'a> Regard<'a> {
    fn de(board: &'a Board, cadres: &'a Cadres, cadre: Cadre) -> Self {
        let noeuds = (board.images.iter().map(Noeud::Image))
            .chain(board.annotations.iter().map(Noeud::Annotation))
            .chain(board.folders.iter().map(Noeud::Dossier));
        Self {
            board,
            cadres,
            cadre,
            obstacles: (noeuds.filter(|n| cadres.du_noeud(n.id()) == cadre))
                .filter_map(arrow::barre_le_chemin)
                .collect(),
            cherches: RefCell::default(),
            voies: None,
        }
    }

    /// **Les tracés dessinés** de ces flèches, en lignes brisées, chacune sur sa voie : une
    /// première passe cherche tous les chemins, la répartition les écarte, la seconde trace.
    fn brisees(mut self, fleches: &[&Annotation]) -> Vec<(String, Vec<trace::Point>)> {
        for ann in fleches {
            arrow::morceaux_with(ann, &self as &dyn Noeuds);
        }
        let cherches = self.cherches.take();
        let retenus = (cherches.iter())
            .map(|(fleche, c)| Retenu {
                fleche,
                depart: c.depart,
                etapes: &c.etapes,
                arrivee: c.arrivee,
                coudes: &c.coudes,
                courbe: c.courbe,
            })
            .collect();
        self.voies = Some(voies::repartir(retenus));
        (fleches.iter())
            .filter_map(|ann| {
                let morceaux = arrow::morceaux_with(ann, &self as &dyn Noeuds)?;
                Some((ann.id().to_string(), trace::aplatir(&morceaux, TOLERANCE)))
            })
            .collect()
    }
}

impl Noeuds for Regard<'_> {
    fn boite(&self, id: &str) -> Option<Rect> {
        // Un bout dans un autre cadre est là où celui-ci le voit, pas à sa place vraie.
        arrow::node_rect(self.board, id).map(|r| self.cadres.vue_de(self.cadre, id, r))
    }

    fn obstacles(&self, zone: Rect, sortie: &mut Vec<Rect>) {
        // Bords compris, comme le dessin (`renderer/arrow/noeuds.rs`).
        let dans = |b: &&Rect| {
            b.left <= zone.right()
                && zone.left <= b.right()
                && b.top <= zone.bottom()
                && zone.top <= b.bottom()
        };
        sortie.extend(self.obstacles.iter().filter(dans));
    }

    /// Première passe : retient le chemin cherché. Seconde : le rend sur sa voie, si la
    /// répartition l'a vu tel quel — la règle du rendu (`sur_sa_voie`).
    fn itineraire(
        &self,
        cle: &Itineraire<'_>,
        calcul: &mut dyn FnMut() -> Vec<trace::Point>,
    ) -> Vec<trace::Point> {
        let etapes = calcul();
        let Some(voies) = &self.voies else {
            let cherche = Cherche {
                depart: cle.depart.point,
                etapes: etapes.clone(),
                arrivee: cle.arrivee.point,
                coudes: cle.coudes.to_vec(),
                courbe: cle.courbe,
            };
            self.cherches
                .borrow_mut()
                .insert(cle.fleche.to_string(), cherche);
            return etapes;
        };
        match voies.get(cle.fleche) {
            Some((cherchees, ecartees)) if *cherchees == etapes => ecartees.clone(),
            _ => etapes,
        }
    }
}

/// Les paires qui se recouvrent sans que l'une contienne l'autre, chacune une fois.
fn chevauchements(noeuds: &[&Decrit]) -> Vec<(String, String)> {
    let mut paires = Vec::new();
    for (i, a) in noeuds.iter().enumerate() {
        for b in &noeuds[i + 1..] {
            let (p, q) = (a.boite, b.boite);
            if p.overlaps(q) && !p.contains_rect(q) && !q.contains_rect(p) {
                paires.push((a.id.clone(), b.id.clone()));
            }
        }
    }
    paires
}

/// Les nœuds dont la plus petite membrane qui les contient n'est pas celle du document. Dans le dedans d'une minimisée,
/// c'est elle, la `porteuse`, qui contient ce qu'aucune autre ne contient.
fn appartenances(noeuds: &[&Decrit], porteuse: Option<&str>) -> Vec<Appartenance> {
    let membranes: Vec<&&Decrit> = (noeuds.iter())
        .filter(|d| d.sorte == Sorte::Membrane)
        .collect();
    let mut contredites = Vec::new();
    for n in noeuds {
        let a_l_oeil = (membranes.iter())
            .filter(|m| {
                m.id != n.id && m.boite.contains_rect(n.boite) && !n.boite.contains_rect(m.boite)
            })
            .min_by(|a, b| a.boite.area().total_cmp(&b.boite.area()))
            .map(|m| m.id.as_str())
            .or(porteuse)
            .map(str::to_string);
        if a_l_oeil != n.membrane {
            contredites.push(Appartenance {
                id: n.id.clone(),
                a_l_oeil,
                pour_l_ia: n.membrane.clone(),
            });
        }
    }
    contredites
}

/// Les nœuds où entre la ligne brisée d'une flèche — ceux qu'elle aurait dû contourner : un
/// texte, un post-it, une photo, un dossier ; une membrane se traverse pour relier deux domaines.
/// **Aucune exclusion** : une flèche part du bord de ses bouts et ne les traverse donc jamais…
/// sauf quand son tracé revient sur son propre texte, ce que l'œil voit et qu'il faut dire (la
/// boucle de « URGENT IMPORTANT », fiche 152).
fn traverses(brisee: &[trace::Point], noeuds: &[&Decrit]) -> Vec<String> {
    let contourne = |n: &Decrit| {
        matches!(
            n.sorte,
            Sorte::Texte | Sorte::PostIt | Sorte::Photo | Sorte::Dossier
        )
    };
    (noeuds.iter())
        .filter(|n| contourne(n))
        .filter(|n| {
            brisee
                .windows(2)
                .any(|s| segment_traverse(s[0], s[1], n.boite))
        })
        .map(|n| n.id.clone())
        .collect()
}

/// **Le segment `a`–`b` entre-t-il dans l'intérieur de `r` ?** L'algorithme de Liang et Barsky :
/// le segment paramétré `a + t·(b − a)`, `t` dans `[0, 1]`, rogné par les quatre bords ; il reste
/// un morceau de longueur non nulle s'il traverse. Longer un bord n'est pas traverser.
fn segment_traverse(a: trace::Point, b: trace::Point, r: Rect) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.0 - r.left),
        (dx, r.right() - a.0),
        (-dy, a.1 - r.top),
        (dy, r.bottom() - a.1),
    ] {
        if p == 0.0 {
            if q <= 0.0 {
                return false; // parallèle à ce bord, et dehors ou dessus
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    t0 < t1
}

#[cfg(test)]
#[path = "verifier_tests.rs"]
mod tests;
