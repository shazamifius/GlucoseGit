//! **Disposer une membrane en colonnes** (COLONNES-1, fiche 92) : l'arbre de ce qu'elle porte, lu
//! dans le document ; la disposition, pure ([`crate::layout::colonnes`]) ; puis la boîte finale de
//! chaque nœud, posée telle quelle.
//!
//! **L'arbre ne change pas** : l'appartenance est écrite (`membrane_id`, MEMB-1), et chaque nœud
//! reste dans sa membrane, qui le contient toujours. Rien ne se rattache, rien ne se recalcule par
//! la géométrie. Les flèches ne se rangent pas : un bout accroché suit son nœud.
//!
//! **L'ordre de lecture** est celui où les nœuds se trouvent : de haut en bas, puis de gauche à
//! droite — un article posé par un agent, empilé, se lit ainsi dans l'ordre où il a été écrit.
//!
//! **Rien ne gêne les voisins** (fiche 488) : la membrane qui grandit les écarte, et fait grandir les siennes
//! ([`Store::pousser_en_ecrivant`]). **Le tableau entier se range aussi** ([`Store::disposer_le_tableau`]) : ses membranes de
//! premier niveau, entières, et ce qui n'est dans aucune.
//!
//! **Ce qui ne se range pas** : le dedans d'une minimisée, qui se déplace d'un bloc ; une photo verrouillée et la membrane qui
//! en porte une, des murs : le reste descend dessous.
//!
//! **Déjà rangée, rien ne bouge** : lues par colonnes, les places sont celles qu'on calculerait. Sinon un second appui
//! relirait les colonnes par rangées, et mélangerait l'ordre.
//!
//! Le geste n'est pas ouvert ici : l'humain l'enveloppe dans le sien, un agent dans
//! `geste_d_agent` (AGENT-1). Un seul `Ctrl+Z` défait tout.

use super::agents::Maison;
use super::Store;
use crate::geometry::Rect;
use crate::layout::colonnes::{disposer, Marges};
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::types::Annotation;

mod arbre;
use arbre::{Arbre, Ordre, Pose, Sorte};

/// La marge de membrane, une seule (fiche 315) : aux bords comme entre deux blocs.
const MARGES: Marges = Marges {
    ecart: MARGE_DE_MEMBRANE,
    titre: MARGE_DE_MEMBRANE,
};

/// **Ce qu'un « Disposer en colonnes » range**, sur le tableau regardé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ADisposer {
    Rien,
    Membranes(Vec<String>),
    /// Rien n'est choisi : tout.
    Tableau,
}

impl Store {
    /// **Dispose en colonnes ce que porte la membrane**, ses sous-membranes comprises, pour que la
    /// sienne approche `proportion` (largeur sur hauteur, celle de l'écran). Son coin haut-gauche ne
    /// bouge pas ; ses voisins s'écartent. Rend le nombre de nœuds rangés ; zéro si elle ne porte rien, ou n'existe pas.
    pub fn disposer_en_colonnes(
        &mut self,
        board_id: &str,
        membrane: &str,
        proportion: f64,
    ) -> usize {
        let Some((cadre, neuf, poses)) = self.membrane_rangee(board_id, membrane, proportion)
        else {
            return 0;
        };
        let n = poses.len();
        self.poser_tout(board_id, poses);
        if neuf != cadre {
            self.poser_le_cadre(board_id, membrane, neuf);
            let mut origines = vec![(membrane.to_string(), cadre)];
            self.pousser_en_ecrivant(board_id, &mut origines, membrane);
        }
        n
    }

    /// **Dispose en colonnes une membrane qui arrive**, et la met, à sa taille finale, à la place libre la plus proche de la
    /// sienne : ce qui était là ne bouge pas. Rend sa boîte neuve, ou rien si elle ne porte rien.
    pub(super) fn disposer_a_une_place_libre(
        &mut self,
        board_id: &str,
        membrane: &str,
        maison: Maison<'_>,
        proportion: f64,
    ) -> Option<Rect> {
        let (_, voulu, mut poses) = self.membrane_rangee(board_id, membrane, proportion)?;
        let bougent: Vec<&str> = (poses.iter().map(|p| p.id.as_str()))
            .chain([membrane])
            .collect();
        let place = (self.place_libre(board_id, voulu, maison, &bougent)).ok()?;
        let (dx, dy) = (place.x - voulu.left, place.y - voulu.top);
        for p in &mut poses {
            p.vers.left += dx;
            p.vers.top += dy;
        }
        self.poser_tout(board_id, poses);
        let boite = Rect::new(place.x, place.y, voulu.width, voulu.height);
        self.poser_le_cadre(board_id, membrane, boite);
        Some(boite)
    }

    /// **Dispose en colonnes tout le tableau** : ce qui n'est dans aucune membrane, et les membranes de premier niveau, leur
    /// dedans intact. Le coin haut-gauche de l'ensemble ne bouge pas. Rend le nombre de nœuds rangés.
    ///
    /// **De gauche à droite, comme la main l'a posé** : lu par rangées, un tableau perd ses repères — sur un vrai document, ce
    /// qui était tout à droite partait tout à gauche, parce que c'était un peu plus haut.
    pub fn disposer_le_tableau(&mut self, board_id: &str, proportion: f64) -> usize {
        let poses = self.tableau_range(board_id, proportion).unwrap_or_default();
        let n = poses.len();
        self.poser_tout(board_id, poses);
        n
    }

    /// Y a-t-il de quoi ranger sur ce tableau ? Au moins deux nœuds de premier niveau qui bougent. Le menu le demande à chaque
    /// image : l'arbre ne se lit que si une photo est verrouillée.
    pub fn tableau_a_ranger(&self, board_id: &str) -> bool {
        let Some(b) = self.board(board_id) else {
            return false;
        };
        if b.images.iter().any(|i| i.locked) {
            return Arbre::de(b).mobiles(None).nth(1).is_some();
        }
        let notes = (b.annotations.iter()).filter(|a| !matches!(a, Annotation::Arrow { .. }));
        let libres = (notes.map(Annotation::membrane_id))
            .chain(b.images.iter().map(|i| i.membrane_id.as_deref()))
            .filter(Option::is_none);
        libres.count() + b.folders.len() > 1
    }

    /// Le cadre de la membrane, celui qu'elle prend, et la place de ce qu'elle porte.
    fn membrane_rangee(
        &self,
        board_id: &str,
        membrane: &str,
        proportion: f64,
    ) -> Option<(Rect, Rect, Vec<Pose>)> {
        let arbre = Arbre::de(self.board(board_id)?);
        let racine = arbre.noeud(membrane)?;
        if racine.sorte != Sorte::Membrane && racine.sorte != Sorte::Minimisee {
            return None;
        }
        let cadre = racine.boite;
        let calcul = |ordre| {
            let bloc = arbre.bloc_racine(Some(membrane), ordre, proportion)?;
            let mut boites = disposer(&bloc, proportion, MARGES).into_iter();
            let (_, tout) = boites.next()?;
            let mut poses = arbre.poses(boites, (cadre.left, cadre.top));
            let descend = arbre.sous_les_murs(Some(membrane), &mut poses);
            let mut neuf = Rect {
                height: tout.height + descend,
                ..Rect::new(cadre.left, cadre.top, tout.width, tout.height)
            };
            for mur in arbre.murs(Some(membrane)) {
                neuf.width = (neuf.width).max(mur.boite.right() + MARGE_DE_MEMBRANE - cadre.left);
                neuf.height = (neuf.height).max(mur.boite.bottom() + MARGE_DE_MEMBRANE - cadre.top);
            }
            // Une minimisée garde sa taille : son contenu se réduit pour y tenir.
            let neuf = match racine.sorte {
                Sorte::Minimisee => cadre,
                _ => neuf,
            };
            Some((cadre, neuf, poses))
        };
        let par_colonnes = calcul(Ordre::Colonnes)?;
        match arbre::proches(cadre, par_colonnes.1) && par_colonnes.2.iter().all(Pose::sur_place) {
            true => Some((cadre, cadre, par_colonnes.2)),
            false => calcul(Ordre::Lecture),
        }
    }

    fn tableau_range(&self, board_id: &str, proportion: f64) -> Option<Vec<Pose>> {
        let arbre = Arbre::de(self.board(board_id)?);
        let coin = arbre::coin(arbre.mobiles(None).map(|n| n.boite))?;
        let bloc = arbre.bloc_racine(None, Ordre::Colonnes, proportion)?;
        let boites = disposer(&bloc, proportion, MARGES).split_off(1);
        let (x, y) = arbre::coin(boites.iter().map(|b| b.1))?;
        let mut poses = arbre.poses(boites, (coin.0 - x, coin.1 - y));
        arbre.sous_les_murs(None, &mut poses);
        Some(poses)
    }

    /// **Ce qui se range** : les membranes de la sélection ; rien de choisi, celle où l'on est entré, sinon le tableau, s'il
    /// a au moins deux nœuds à ranger. La fenêtre des liens se ferme avant tout geste sur le document, et son choix avec elle :
    /// il ne compte pas.
    pub fn a_disposer(&self) -> ADisposer {
        let choisi = self.fenetre_des_liens().is_none()
            && !(self.selected_annotation_ids.is_empty()
                && self.selected_image_ids.is_empty()
                && self.selected_folder_ids.is_empty());
        let membranes = match (choisi, &self.focus) {
            (true, _) => self.membranes_de_la_selection(),
            (false, Some(m)) => vec![m.clone()],
            (false, None) if self.tableau_a_ranger(&self.project.active_board_id) => {
                return ADisposer::Tableau;
            }
            (false, None) => Vec::new(),
        };
        match membranes.is_empty() {
            true => ADisposer::Rien,
            false => ADisposer::Membranes(membranes),
        }
    }

    /// **Les membranes qu'un « Disposer en colonnes » range**, sur le tableau regardé : celles qui
    /// sont choisies, sinon celles qui portent les nœuds choisis — comme `F` cadre ce qu'on désigne.
    /// Vide si rien de choisi n'est ni une membrane ni dans une membrane.
    pub fn membranes_de_la_selection(&self) -> Vec<String> {
        let board = &self.project.active_board_id;
        let annotation = |id: &String| self.project.annotation(board, id);
        let choisies: Vec<String> = self
            .selected_annotation_ids
            .iter()
            .filter(|id| matches!(annotation(id), Some(Annotation::Membrane { .. })))
            .cloned()
            .collect();
        if !choisies.is_empty() {
            return choisies;
        }
        let mut porteuses: Vec<String> = Vec::new();
        let des_annotations = self
            .selected_annotation_ids
            .iter()
            .filter_map(|id| annotation(id).and_then(Annotation::membrane_id));
        let des_images = self
            .selected_image_ids
            .iter()
            .filter_map(|id| self.image(board, id).and_then(|i| i.membrane_id.as_deref()));
        for m in des_annotations.chain(des_images) {
            if !porteuses.iter().any(|p| p == m) {
                porteuses.push(m.to_string());
            }
        }
        porteuses
    }

    /// Pose chaque nœud à sa place ; ce qui y est déjà ne s'écrit pas.
    fn poser_tout(&mut self, board_id: &str, poses: Vec<Pose>) {
        for p in poses.into_iter().filter(|p| !p.sur_place()) {
            let (dx, dy) = (p.vers.left - p.de.left, p.vers.top - p.de.top);
            match p.sorte {
                Sorte::Photo => self.update_image(board_id, &p.id, |i| {
                    i.x += dx;
                    i.y += dy;
                }),
                Sorte::Dossier => self.update_folder(board_id, &p.id, |d| {
                    d.x += dx;
                    d.y += dy;
                }),
                Sorte::Autre => self.update_annotation(board_id, &p.id, |a| a.translate(dx, dy)),
                Sorte::Membrane if p.rangee => self.poser_le_cadre(board_id, &p.id, p.vers),
                Sorte::Membrane | Sorte::Minimisee => {
                    self.translater_ensemble(board_id, std::slice::from_ref(&p.id), (dx, dy));
                }
            }
        }
    }

    /// Le cadre d'une membrane, son contenu laissé où il est.
    fn poser_le_cadre(&mut self, board_id: &str, id: &str, r: Rect) {
        self.update_annotation(board_id, id, |a| {
            if let Annotation::Membrane {
                x,
                y,
                width,
                height,
                ..
            } = a
            {
                (*x, *y, *width, *height) = (r.left, r.top, r.width, r.height);
            }
        });
    }
}

#[cfg(test)]
mod tests;
