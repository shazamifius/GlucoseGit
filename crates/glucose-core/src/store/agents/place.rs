//! **PLACE-1 — poser et déplacer sans chevaucher** (fiche 185 ; plan du relais, point 3 ; demande
//! du 26/11, « c'est ma priorité »). Une seule loi pour tout ce qu'une IA met
//! quelque part : répondre (fiche 183), poser un texte, une membrane, une page, déplacer un nœud.
//!
//! Avant elle, seule la réponse cherchait sa place ; un texte posé à des coordonnées tombait où on
//! le disait, sur un voisin ou à cheval sur une membrane, et le contrôleur (fiche 184) le
//! constatait après coup. Désormais, la place demandée est **un départ** : si elle est libre, le
//! nœud y va ; sinon il glisse dans les quatre directions au-delà de ce qu'il chevauche, et la
//! plus proche des quatre places libres gagne. « Libre » se dit comme le contrôleur le juge : ni
//! chevauchement, ni membrane à cheval, ni membrane qui le contiendrait à l'œil sans être la
//! sienne, ni membrane qui grandirait pour lui sur un voisin.

use super::cadres::Cadres;
use super::reperes::Repere;
use super::rester::{sans_debord, Deja};
use super::{Refus, Sorte, ECART};
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::store::membranes::Emport;
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// **Où le nœud habitera** — ce qui décide quelles membranes il peut avoir autour de lui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maison<'a> {
    /// Cette membrane, nommée : elle et celles qui la contiennent grandiront pour lui ; aucune
    /// autre ne doit le contenir à l'œil.
    Dite(&'a str),
    /// Aucune : il reste hors de toute membrane (la réponse à un nœud libre).
    Aucune,
    /// Celle où il tombe, comme la main qui lâche (MEMB-1) : une membrane qui le contient tout
    /// entier devient la sienne ; une membrane à cheval, non.
    OuIlTombe,
}

/// **La place trouvée** : le coin haut gauche, et si elle est libre. Quand aucune des quatre
/// directions ne l'est, la plus proche quand même — et l'IA le sait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub libre: bool,
}

/// Les quatre directions d'un glissement, dans l'ordre qui tranche l'égalité : on lit de gauche à
/// droite, de haut en bas.
#[derive(Debug, Clone, Copy)]
pub(super) enum Voie {
    Droite,
    Dessous,
    Gauche,
    Dessus,
}

impl Voie {
    pub(super) const TOUTES: [Voie; 4] = [Voie::Droite, Voie::Dessous, Voie::Gauche, Voie::Dessus];

    /// Pousse `r` juste au-delà de `o`, dans cette direction.
    fn passer(self, o: Rect, r: &mut Rect) {
        match self {
            Voie::Droite => r.left = o.right() + ECART,
            Voie::Dessous => r.top = o.bottom() + ECART,
            Voie::Gauche => r.left = o.left - ECART - r.width,
            Voie::Dessus => r.top = o.top - ECART - r.height,
        }
    }
}

/// Un nœud qui peut gêner : ce que l'œil en voit (sa boîte, et le titre d'une membrane : 🐞 94),
/// son cadre (le trait d'une membrane, qui seul accueille), et s'il est une membrane.
#[derive(Debug, Clone, Copy)]
struct Obstacle {
    boite: Rect,
    cadre: Rect,
    membrane: bool,
    /// La surface que le nœud en recouvrait déjà : il peut en recouvrir autant, jamais plus.
    deja: f64,
}

/// **Le bord du monde, pour la place** (🐞 182, fiche 418) : ce qui sort du monde est occupé. Une
/// boîte qu'une IA pose au bord, dans le monde par sa coordonnée mais pas par sa taille, glisse donc
/// dedans par la loi de toute place (PLACE-1), et l'IA reçoit la boîte où le nœud est vraiment.
fn murs_du_monde() -> [Obstacle; 4] {
    crate::monde::murs_du_monde().map(|boite| Obstacle {
        boite,
        cadre: boite,
        membrane: false,
        deja: 0.0,
    })
}

/// **Ce qui gêne une place** : les nœuds du tableau (sans les flèches, ni ce qui bouge avec le
/// nœud), et la chaîne des membranes qui grandiront pour lui.
struct Terrain {
    obstacles: Vec<Obstacle>,
    chaine: Vec<Rect>,
    /// Une membrane qui contient la place tout entière l'accueille (`Maison::OuIlTombe`).
    accueille: bool,
    /// Rien ne se pose à gauche ni au-dessus de ce coin : une membrane qui pousse ne grandit qu'à droite et en bas.
    coin: (f64, f64),
    /// D'où le nœud part, et de combien il y débordait de sa membrane (DEPLACER-4).
    ici: Option<(f64, f64)>,
    debord: Option<[f64; 4]>,
}

/// Aucun coin : on se pose partout.
const PARTOUT: (f64, f64) = (f64::NEG_INFINITY, f64::NEG_INFINITY);

impl Terrain {
    /// `o` gêne-t-il `r` ? Tout ce qu'il chevauche ; une membrane, sauf celle qui l'accueille.
    fn gene(&self, o: &Obstacle, r: Rect) -> bool {
        o.boite.overlaps(r)
            && o.boite.commun(r) > o.deja
            && !(o.membrane && self.accueille && o.cadre.contains_rect(r))
    }

    /// Glisse `r` dans la direction `voie` au-delà de chaque obstacle qu'il chevauche : il n'y
    /// revient jamais, et s'arrête au plus tard après les avoir tous passés.
    fn glisser(&self, mut r: Rect, voie: Voie) -> Rect {
        for _ in 0..=self.obstacles.len() {
            match self.obstacles.iter().find(|o| self.gene(o, r)) {
                Some(o) => voie.passer(o.boite, &mut r),
                None => break,
            }
        }
        r
    }

    /// **Les membranes peuvent-elles grandir pour `r` sans rien recouvrir de neuf ?** Chacune
    /// grandit comme `agrandir_la_membrane_pour` le fera (la loi du cadre, `cadre_autour`) ; un
    /// obstacle qu'elle ne touchait pas et que son cadre grandi toucherait la ferme. Ceux qu'elle
    /// touchait déjà — son contenu, ou un désordre d'avant — ne comptent pas : on ne juge que ce
    /// que la pose change.
    fn croissance_libre(&self, r: Rect) -> bool {
        let mut boite = match (self.debord, self.chaine.first()) {
            (Some(deja), Some(cadre)) => sans_debord(r, *cadre, deja),
            _ => r,
        };
        for cadre in &self.chaine {
            let neuf = cadre.union(Store::cadre_autour(boite));
            if neuf == *cadre {
                return true;
            }
            let touche = |o: &Obstacle| neuf.overlaps(o.boite) && !cadre.overlaps(o.boite);
            if self.obstacles.iter().any(touche) {
                return false;
            }
            boite = neuf;
        }
        true
    }

    fn libre(&self, r: Rect) -> bool {
        r.left >= self.coin.0
            && r.top >= self.coin.1
            && !self.obstacles.iter().any(|o| self.gene(o, r))
            && self.croissance_libre(r)
    }

    /// **La place libre la plus proche de `voulue`**, dans toutes les directions (🐞 39 : la seule
    /// recherche). Une place la plus proche s'appuie, sur chaque axe, ou sur la coordonnée
    /// demandée, ou sur le bord d'un obstacle : seuls ces croisements s'essaient, du plus proche au
    /// plus lointain — les glissements en ligne droite en font partie. À égalité, l'ordre de
    /// lecture ([`sens_de_lecture`]) : à droite, dessous, à gauche, au-dessus, puis en biais.
    fn plus_pres(&self, voulue: Rect) -> Option<Rect> {
        if self.libre(voulue) {
            return Some(voulue);
        }
        let abscisses = |o: &Obstacle| (o.boite.left, o.boite.right());
        let ordonnees = |o: &Obstacle| (o.boite.top, o.boite.bottom());
        let mut xs = self.appuis(
            (voulue.left, self.ici.map(|p| p.0)),
            voulue.width,
            abscisses,
        );
        let mut ys = self.appuis(
            (voulue.top, self.ici.map(|p| p.1)),
            voulue.height,
            ordonnees,
        );
        let mut trouvee: Option<(f64, u8, Rect)> = None;
        let borne = |t: &Option<(f64, u8, Rect)>| t.map_or(f64::INFINITY, |t| t.0);
        for i in 0.. {
            let Some(x) = xs.le(i) else { break };
            let dx = x - voulue.left;
            if dx.abs() > borne(&trouvee) {
                break;
            }
            for j in 0.. {
                let Some(y) = ys.le(j) else { break };
                let dy = y - voulue.top;
                let d = dx.abs() + dy.abs();
                if d > borne(&trouvee) {
                    break;
                }
                let sens = sens_de_lecture(dx, dy);
                let mieux = trouvee.is_none_or(|t| d < t.0 || sens < t.1);
                let r = Rect::new(x, y, voulue.width, voulue.height);
                if mieux && self.libre(r) {
                    trouvee = Some((d, sens, r));
                }
            }
        }
        trouvee.map(|t| t.2)
    }

    /// Sur un axe, où un côté de `taille` peut s'appuyer : `depart`, juste avant ou juste après
    /// chaque obstacle (à l'écart d'un nœud, ou à la marge de sa membrane qui grandit), et à la
    /// marge du bord dans une membrane qui l'accueillerait ; du plus proche
    /// de `depart` au plus lointain. Et là où il est (`ici`) : ne pas bouger est une place.
    fn appuis(
        &self,
        (depart, ici): (f64, Option<f64>),
        taille: f64,
        bords: impl Fn(&Obstacle) -> (f64, f64),
    ) -> Appuis {
        let mut places = vec![depart];
        places.extend(ici);
        for o in &self.obstacles {
            let (debut, fin) = bords(o);
            places.extend([fin + ECART, debut - ECART - taille]);
            // Sa membrane grandit jusqu'à la marge (fiche 315) : elle s'arrête au ras de l'obstacle.
            if !self.chaine.is_empty() {
                places.extend([fin + MARGE_DE_MEMBRANE, debut - MARGE_DE_MEMBRANE - taille]);
            }
            // Dans la membrane qui l'accueille, à sa marge, jamais contre son trait.
            if o.membrane && self.accueille {
                let (debut, fin) = bords(&Obstacle {
                    boite: o.cadre,
                    ..*o
                });
                places.extend([debut + MARGE_DE_MEMBRANE, fin - MARGE_DE_MEMBRANE - taille]);
            }
        }
        Appuis::de(places, depart)
    }
}

/// **Des appuis, du plus proche au plus lointain, rangés à mesure qu'on les demande** : une place se trouve presque
/// toujours parmi les premiers, et ranger ceux de dix mille nœuds prenait plus de temps que la chercher.
struct Appuis {
    /// Ceux qui restent : l'écart, puis l'ordre où ils sont nés, qui tranche l'égalité.
    reste: BinaryHeap<Reverse<(u64, usize)>>,
    places: Vec<f64>,
    ranges: Vec<f64>,
}

impl Appuis {
    fn de(places: Vec<f64>, depart: f64) -> Self {
        // Un écart n'est jamais négatif : ses bits se rangent comme lui.
        let cle = |(n, p): (usize, &f64)| Reverse(((p - depart).abs().to_bits(), n));
        Self {
            reste: places.iter().enumerate().map(cle).collect(),
            places,
            ranges: Vec::new(),
        }
    }

    /// Le `rang`-ième, à compter de zéro ; aucun quand tous sont passés.
    fn le(&mut self, rang: usize) -> Option<f64> {
        while self.ranges.len() <= rang {
            let Reverse((_, n)) = self.reste.pop()?;
            let place = self.places[n];
            if self.ranges.last() != Some(&place) {
                self.ranges.push(place);
            }
        }
        Some(self.ranges[rang])
    }
}

/// **Le sens d'un déplacement, dans l'ordre qui tranche l'égalité** (celui de [`Voie::TOUTES`]) :
/// sur place, à droite, dessous, à gauche, au-dessus, puis en biais.
fn sens_de_lecture(dx: f64, dy: f64) -> u8 {
    match (dx == 0.0, dy == 0.0) {
        (true, true) => 0,
        (false, true) if dx > 0.0 => 1,
        (true, false) if dy > 0.0 => 2,
        (false, true) => 3,
        (true, false) => 4,
        (false, false) => 5,
    }
}

/// Ce qui gêne sur un terrain : ces nœuds, sauf ceux qu'on emporte, et les murs du monde.
fn obstacles_de<'a>(
    reperes: impl Iterator<Item = &'a Repere<'a>>,
    emportes: &Emport,
    deja: &Deja,
) -> Vec<Obstacle> {
    (reperes.filter(|d| !emportes.contient(d.id)))
        .map(|d| Obstacle {
            boite: d.vue(),
            cadre: d.boite,
            membrane: d.sorte == Sorte::Membrane,
            deja: deja.aire(d.id),
        })
        .chain(murs_du_monde())
        .collect()
}

impl Store {
    /// **La place libre la plus proche de `voulue`** pour un nœud qui habitera `maison` : elle-même
    /// si elle est libre ; sinon la libre la plus proche, en ligne droite ou en biais (une seule
    /// recherche, `plus_pres`) ; aucune libre, la plus proche des quatre glissements. `bougent` : les nœuds qui ne gênent pas, parce
    /// qu'ils sont celui qu'on place — et, pour une membrane, ce qu'elle emporte.
    pub fn place_libre(
        &self,
        board_id: &str,
        voulue: Rect,
        maison: Maison<'_>,
        bougent: &[&str],
    ) -> Result<Place, Refus> {
        self.place_libre_depuis(board_id, voulue, maison, (bougent, &Deja::default()))
    }

    /// [`place_libre`](Self::place_libre), pour un nœud qui part d'une place : ce qu'il y recouvrait `deja` ne le chasse pas,
    /// tant qu'il ne le recouvre pas davantage (DEPLACER-4).
    pub(super) fn place_libre_depuis(
        &self,
        board_id: &str,
        voulue: Rect,
        maison: Maison<'_>,
        (bougent, deja): (&[&str], &Deja),
    ) -> Result<Place, Refus> {
        let terrain = self.terrain(board_id, maison, (bougent, deja))?;
        if let Some(r) = terrain.plus_pres(voulue) {
            return Ok(Place {
                x: r.left,
                y: r.top,
                libre: true,
            });
        }
        // Aucune libre : la plus proche quand même, en ligne droite — et l'IA le sait.
        let departs = Voie::TOUTES.map(|v| (voulue, v));
        self.meilleure_place(board_id, departs, maison, bougent)
    }

    /// **La meilleure des quatre places**, chacune partant de son départ et glissant dans sa
    /// direction : la plus proche de son départ parmi les libres, la première à égalité ; aucune
    /// libre, la plus proche quand même.
    pub(super) fn meilleure_place(
        &self,
        board_id: &str,
        departs: [(Rect, Voie); 4],
        maison: Maison<'_>,
        bougent: &[&str],
    ) -> Result<Place, Refus> {
        let terrain = self.terrain(board_id, maison, (bougent, &Deja::default()))?;
        let places = departs.map(|(d, v)| (d, terrain.glisser(d, v)));
        let distance = |(d, r): &(Rect, Rect)| (r.left - d.left).abs() + (r.top - d.top).abs();
        let plus_proche = |candidates: Vec<(Rect, Rect)>| {
            // `min_by` rend la première des plus proches : l'ordre des voies tranche l'égalité.
            (candidates.into_iter()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
        };
        let libres: Vec<_> = (places.iter().copied())
            .filter(|(_, r)| terrain.libre(*r))
            .collect();
        let libre = !libres.is_empty();
        let choisie = if libre {
            plus_proche(libres)
        } else {
            plus_proche(places.to_vec())
        };
        let r = choisie.map_or(departs[0].0, |(_, r)| r);
        Ok(Place {
            x: r.left,
            y: r.top,
            libre,
        })
    }

    /// **`vue` peut-elle rester où elle est ?** Rien ne la gêne de neuf, et ses membranes peuvent grandir pour elle.
    pub(super) fn tient_la(
        &self,
        board_id: &str,
        vue: Rect,
        maison: Maison<'_>,
        (bougent, deja): (&[&str], &Deja),
    ) -> Result<bool, Refus> {
        Ok((self.terrain(board_id, maison, (bougent, deja))?).libre(vue))
    }

    /// Le terrain d'une pose sur ce tableau. `bougent` part avec tout ce qu'il emporte ; `deja` : ce que le nœud faisait d'où il
    /// part.
    fn terrain(
        &self,
        board_id: &str,
        maison: Maison<'_>,
        (bougent, deja): (&[&str], &Deja),
    ) -> Result<Terrain, Refus> {
        let reperes = self.reperes(board_id)?;
        let cadres = self.cadres(board_id)?;
        // Une place se cherche dans le cadre où le nœud vivra : ce qui a sa place ailleurs n'y gêne pas (🐞 231).
        let le_sien = match maison {
            Maison::Dite(m) => cadres.du_contenu(m),
            Maison::Aucune | Maison::OuIlTombe => {
                bougent.first().and_then(|id| cadres.du_noeud(id))
            }
        };
        let chaine = match maison {
            Maison::Dite(m) => self.cadres_autour_de(board_id, Some(m)),
            Maison::Aucune | Maison::OuIlTombe => Vec::new(),
        };
        let emportes = self.ce_que_bougent(board_id, bougent);
        let obstacles = (reperes.iter())
            .filter(|d| cadres.du_rang(d.rang) == le_sien)
            .filter(|d| !chaine.iter().any(|(id, _)| id == d.id));
        Ok(Terrain {
            obstacles: obstacles_de(obstacles, &emportes, deja),
            chaine: chaine.into_iter().map(|(_, cadre)| cadre).collect(),
            accueille: maison == Maison::OuIlTombe,
            coin: PARTOUT,
            ici: deja.ici,
            debord: deja.debord,
        })
    }

    /// **La place libre la plus proche dans `membrane`**, qui poussera ses voisins pour lui faire la place : seul ce qu'elle
    /// contient gêne, un dossier posé sur elle compris. Dans sa marge, et vers la droite ou le bas : c'est de là qu'elle grandit.
    pub(in crate::store) fn place_dedans(
        &self,
        board_id: &str,
        membrane: &str,
        voulue: Rect,
        bougent: &[&str],
    ) -> Result<Rect, Refus> {
        let cadre = self.boite_d_un_noeud(board_id, membrane)?;
        let emportes = self.ce_que_bougent(board_id, bougent);
        let reperes = self.reperes(board_id)?;
        let obstacles = (reperes.iter())
            .filter(|d| match d.membrane {
                Some(m) => m == membrane,
                None => d.sorte == Sorte::Dossier && cadre.contains_center(d.boite),
            })
            .filter(|d| !bougent.contains(&d.id));
        let (dx, dy) = self.dans_la_marge(board_id, membrane, voulue);
        let voulue = Rect::new(
            voulue.left + dx,
            voulue.top + dy,
            voulue.width,
            voulue.height,
        );
        let coin = match self.est_minimisee(board_id, membrane) {
            true => PARTOUT,
            false => (
                cadre.left + MARGE_DE_MEMBRANE,
                cadre.top + MARGE_DE_MEMBRANE,
            ),
        };
        let terrain = Terrain {
            obstacles: obstacles_de(obstacles, &emportes, &Deja::default()),
            chaine: Vec::new(),
            accueille: false,
            coin,
            ici: None,
            debord: None,
        };
        Ok(terrain.plus_pres(voulue).unwrap_or(voulue))
    }

    /// Les cadres de ce tableau (🐞 231).
    pub(super) fn cadres(&self, board_id: &str) -> Result<Cadres, Refus> {
        (self.project.boards.iter())
            .find(|b| b.id == board_id)
            .map(Cadres::de)
            .ok_or_else(|| Refus::TableauInconnu(board_id.to_string()))
    }

    pub(super) fn est_minimisee(&self, board_id: &str, membrane: &str) -> bool {
        let mode = self.project.annotation(board_id, membrane);
        matches!(mode, Some(Annotation::Membrane { mode, .. }) if *mode == MembraneMode::Minimized)
    }

    /// Ces nœuds, et tout ce que leurs membranes emportent.
    fn ce_que_bougent(&self, board_id: &str, bougent: &[&str]) -> Emport {
        let ids: Vec<String> = bougent.iter().map(|s| s.to_string()).collect();
        (self.project.boards.iter())
            .find(|b| b.id == board_id)
            .map(|b| Emport::de(b, &ids, &ids))
            .unwrap_or_default()
    }

    /// **Un cadre jamais plus serré que son contenu** (fiche 184 § 6, fiche 185 § 4) : la boîte
    /// `voulue` pour la membrane `membrane`, agrandie de ce qu'il faut pour contenir chacun de ses
    /// nœuds selon la loi du cadre (`cadre_autour` : la marge de membrane, des quatre côtés),
    /// mesurée sur ce que l'œil en voit, titres compris (🐞 94).
    /// Le 27/11, un cadre posé à la main avec 15 d'écart au lieu de 30 a fait grandir la bulle sur
    /// ses voisines à la pose suivante : un cadre trop serré se paie plus tard.
    /// Une minimisée garde la boîte voulue : son contenu s'y montre plus petit.
    pub fn cadre_tenu(&self, board_id: &str, membrane: &str, voulue: Rect) -> Result<Rect, Refus> {
        if self.est_minimisee(board_id, membrane) {
            return Ok(voulue);
        }
        let contenu = (self.reperes(board_id)?.iter())
            .filter(|d| d.membrane == Some(membrane))
            .map(|d| d.vue())
            .reduce(|a, b| a.union(b));
        Ok(contenu.map_or(voulue, |c| voulue.union(Store::cadre_autour(c))))
    }

    /// Les cadres de `membrane` et de chacune de celles qui la contiennent, de la plus proche à
    /// la plus large : ceux qu'`agrandir_la_membrane_pour` fera grandir.
    pub(super) fn cadres_autour_de(
        &self,
        board_id: &str,
        membrane: Option<&str>,
    ) -> Vec<(String, Rect)> {
        let mut cadres: Vec<(String, Rect)> = Vec::new();
        let mut suivante = membrane.map(str::to_string);
        while let Some(m) = suivante.filter(|m| !cadres.iter().any(|(id, _)| id == m)) {
            let Ok(cadre) = self.boite_d_un_noeud(board_id, &m) else {
                break;
            };
            // Une minimisée ne grandit pas, donc celles qui la portent non plus.
            if self.est_minimisee(board_id, &m) {
                break;
            }
            suivante = (self.project.annotation(board_id, &m))
                .and_then(crate::types::Annotation::membrane_id)
                .map(str::to_string);
            cadres.push((m, cadre));
        }
        cadres
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;

impl Store {
    /// **Un texte prend la taille de son contenu** (TEXT-FIT-1 ; TEXT-FIT-3 pour la largeur d'un
    /// texte libre, fiche 198) — que l'application mesure, le noyau ne connaissant pas les polices —
    /// et **pousse comme sous la main de l'humain** (POUSSER-145, fiche 145) : ses voisins de
    /// dessous descendent, ceux de droite s'écartent, sa membrane grandit jusqu'à eux et pousse les
    /// siens, étage après étage. Le 27/11, le plan du relais allongé a fait grandir sa bulle sur une
    /// note de l'humain : une seule loi pour les deux mains (fiche 185 § 7).
    /// Contre un mur (une photo verrouillée, le bord du monde), il s'en écarte comme sous la main
    /// (🐞 182, fiche 424) : `hauteur_a` donne la hauteur de son contenu à une largeur.
    pub fn tenir_la_taille_pour_un_agent(
        &mut self,
        board_id: &str,
        id: &str,
        largeur: f64,
        hauteur_a: &dyn Fn(f64) -> f64,
    ) -> Result<(), Refus> {
        let Some(a) = self.project.annotation(board_id, id) else {
            return Err(Refus::NoeudInconnu(id.to_string()));
        };
        let (Annotation::Text { .. }, Some(boite)) = (a, a.rect()) else {
            return Ok(());
        };
        let voulue = Rect {
            width: largeur,
            height: hauteur_a(largeur),
            ..boite
        };
        let mut origines = vec![(id.to_string(), boite)];
        self.grandir_en_ecrivant(board_id, &mut origines, id, voulue, hauteur_a);
        Ok(())
    }
}
