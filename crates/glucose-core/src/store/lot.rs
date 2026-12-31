//! **Le lot** : ce que `Ctrl+C` emporte de la sélection, et ce que `Ctrl+V` en pose (fiche 51
//! § 2).
//!
//! # Un lot est un document
//!
//! Ce que la sélection emporte s'écrit comme un [`Project`] d'un seul tableau : ses nœuds tels
//! quels, coordonnées comprises, et les domaines qu'ils portent. Le bureau l'enveloppe ensuite
//! dans un vrai `.glucose` ([`crate::persist::encode`]), images comprises. Il n'y a donc pas de
//! « format du presse-papiers » à maintenir à côté du format du fichier : c'est le même, avec
//! ses sommes de contrôle, et ce qui sait relire un document sait relire un lot.
//!
//! # Ce que la sélection emporte
//!
//! Ce qu'un glisser emporterait ([`Emport`]) : la sélection, et tout ce que ses membranes
//! possèdent. Plus **les flèches qui relient deux nœuds emportés**, même non sélectionnées — sans
//! elles, copier deux nœuds reliés en ferait deux nœuds sans lien. Une flèche sélectionnée dont
//! un bout reste dehors part aussi : ce bout devient libre, à la place qu'il avait.
//!
//! # Coller, c'est importer un document dans le tableau
//!
//! Chaque nœud reçoit un identifiant neuf et chaque référence suit, par le renommage de l'import
//! (BOARDS-2) : une référence vers ce que le lot ne porte pas **disparaît**, au lieu de viser par
//! hasard un nœud d'ici qui porterait le même nom. Deux exceptions, et elles ont une raison :
//!
//! * **un lot de ce document** garde ses liens vers les tableaux et les domaines qui existent
//!   encore ici — un portail vers un autre onglet, une assignation de domaine ;
//! * **un lot venu d'ailleurs** retrouve un domaine d'ici quand il lui est identique en tout ;
//!   sinon c'est la règle de l'import : la même naissance se réunit sans rien demander, un même
//!   nom né deux fois refuse le collage et rend ce nom, tout autre domaine entre.
//!
//! Le lot est posé **centré sur le curseur**, ses places relatives intactes, en un seul geste :
//! un `Ctrl+Z` le retire en entier. Ce qui tombe dans une membrane lui appartient, comme
//! n'importe quel nœud qui naît là (MEMB-1).

use super::domains::for_each_assignment_list;
use super::importer::sujets::{ranger, Accueil};
use super::importer::{suivre_dans_le_tableau, Homonyme, Renommage, Reponses};
use super::journal::{Edit, Slot};
use super::membranes::Emport;
use super::Store;
use crate::geometry::Rect;
use crate::membrane_reduite::cadre_vu_du_dedans;
use crate::membrane_space::{
    items_of_board, reconcile_membership, resolve_items, translations_au_depot, ResolveOptions,
};
use crate::types::{Annotation, Board, Domain, Id, Project};
use std::collections::HashSet;

/// D'où vient le lot qu'on colle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// De ce document même : ses tableaux et ses domaines sont ceux d'ici.
    CeDocument,
    /// D'un autre document — une autre fenêtre, une autre session.
    Ailleurs,
}

impl Store {
    /// **Le lot que la sélection emporte** sur ce tableau, ou `None` si elle n'emporte rien.
    pub fn extraire_la_selection(&self, board_id: &str) -> Option<Project> {
        let board = self.project.boards.iter().find(|b| b.id == board_id)?;
        let emport = Emport::de(
            board,
            &self.selected_image_ids,
            &self.selected_annotation_ids,
        );
        let mut contenu = Board::new(board.id.clone(), board.name.clone());
        contenu.images = board
            .images
            .iter()
            .filter(|i| emport.images.contains(&i.id))
            .cloned()
            .collect();
        contenu.annotations = board
            .annotations
            .iter()
            .filter(|a| emport.annotations.contains(a.id()) || relie_deux_du_lot(a, &emport))
            .cloned()
            .collect();
        if contenu.images.is_empty() && contenu.annotations.is_empty() {
            return None;
        }
        let portes: HashSet<&str> = contenu
            .images
            .iter()
            .flat_map(|i| &i.domains)
            .chain(contenu.annotations.iter().flat_map(Annotation::domains))
            .map(|d| d.domain_id.as_str())
            .collect();
        let mut lot = Project::new(self.project.name.clone());
        lot.domains = self
            .project
            .domains
            .iter()
            .filter(|d| portes.contains(d.id.as_str()))
            .cloned()
            .collect();
        lot.active_board_id = contenu.id.clone();
        lot.boards = vec![contenu];
        Some(lot)
    }

    /// **Pose ce lot sur ce tableau**, centré sur `centre`, en un seul geste, et rend les
    /// identifiants posés — qui deviennent la sélection. **Rien n'entre** tant qu'un de ses
    /// domaines porte un nom d'ici sans qu'on ait répondu : ces noms sont l'erreur.
    pub fn coller_un_lot(
        &mut self,
        board_id: &str,
        mut lot: Project,
        centre: (f64, f64),
        provenance: Provenance,
        reponses: &Reponses,
    ) -> Result<Vec<String>, Vec<Homonyme>> {
        if !self.project.boards.iter().any(|b| b.id == board_id) {
            return Ok(Vec::new());
        }
        lot.boards.truncate(1);
        let Some(contenu) = lot.boards.first_mut() else {
            return Ok(Vec::new());
        };
        let sorts = self.accueillir_du_lot(&lot.domains, provenance, reponses)?;
        // Un lot ne porte que des nœuds : un dossier y mènerait à un tableau qu'il n'apporte pas.
        contenu.folders.clear();
        contenu.panels.clear();
        // Ni le rideau d'une membrane (fiche 277) : son tableau reste où il est, et une copie le
        // mettrait sous deux membranes. Le rideau de notes seules (Tauri) voyage avec elle.
        for a in &mut contenu.annotations {
            if let Annotation::Membrane { curtains, .. } = a {
                curtains.retain(|c| c.board_id.is_none());
            }
        }
        let mut edits = Vec::new();
        let mut r = Renommage::default();
        if provenance == Provenance::CeDocument {
            for b in &self.project.boards {
                r.0.insert(b.id.clone(), b.id.clone());
            }
        }
        self.faire_entrer_les_domaines(&mut r, &lot.domains, sorts, &mut edits);
        self.nommer_le_contenu(&mut r, contenu);
        suivre_dans_le_tableau(&r, contenu);
        if let Some(boite) = boite_du_contenu(contenu) {
            let c = boite.center();
            let (dx, dy) = (centre.0 - c.x, centre.1 - c.y);
            for i in &mut contenu.images {
                i.x += dx;
                i.y += dy;
            }
            for a in &mut contenu.annotations {
                a.translate(dx, dy);
            }
        }
        let catalogue: Vec<Id> = self.project.domains.iter().map(|d| d.id.clone()).collect();
        for_each_assignment_list(&mut lot, |portes| ranger(portes, &catalogue));
        let mut poses = Vec::new();
        for contenu in lot.boards {
            poses = self.poser_le_contenu(board_id, contenu, &mut edits);
        }
        self.record_as_one_gesture(edits);
        Ok(poses)
    }

    /// **Les noms à régler avant de coller ces domaines**, une fois ces réponses données.
    pub fn homonymes_au_collage(
        &self,
        domaines: &[Domain],
        provenance: Provenance,
        reponses: &Reponses,
    ) -> Vec<Homonyme> {
        self.accueillir_du_lot(domaines, provenance, reponses)
            .err()
            .unwrap_or_default()
    }

    /// Ce que devient chaque domaine du lot, dans leur ordre. Celui qu'on reconnaît est déjà ici ;
    /// les autres suivent la règle de l'import.
    fn accueillir_du_lot(
        &self,
        domaines: &[Domain],
        provenance: Provenance,
        reponses: &Reponses,
    ) -> Result<Vec<Accueil>, Vec<Homonyme>> {
        let reconnu = |d: &Domain| {
            let mut ici = self.project.domains.iter();
            let meme = ici.find(|ici| match provenance {
                Provenance::CeDocument => ici.id == d.id,
                Provenance::Ailleurs => **ici == *d,
            });
            meme.map(|ici| Accueil::Rejoint(ici.id.clone()))
        };
        let connus: Vec<Option<Accueil>> = domaines.iter().map(reconnu).collect();
        let inconnus = domaines.iter().zip(&connus).filter(|(_, c)| c.is_none());
        let inconnus: Vec<Domain> = inconnus.map(|(d, _)| d.clone()).collect();
        let mut sorts = self.accueillir(&inconnus, reponses)?.into_iter();
        let tous = connus.into_iter().map(|c| c.or_else(|| sorts.next()));
        Ok(tous.flatten().collect())
    }

    /// Les domaines neufs entrent au catalogue, et chaque nœud du lot suit les siens : une fois
    /// chacun, dans l'ordre du catalogue.
    fn faire_entrer_les_domaines(
        &mut self,
        r: &mut Renommage,
        domaines: &[Domain],
        sorts: Vec<Accueil>,
        edits: &mut Vec<Edit>,
    ) {
        for (d, sort) in domaines.iter().zip(sorts) {
            let id = match sort {
                Accueil::Rejoint(id) => id,
                Accueil::Entre(entrant) => {
                    let id = entrant.id.clone();
                    edits.push(Edit::Domain {
                        slot: Slot::inserted(self.project.domains.len(), entrant.clone()),
                    });
                    self.project.domains.push(entrant);
                    id
                }
            };
            r.0.insert(d.id.clone(), id);
        }
    }

    /// Ajoute le contenu au tableau, donne une membrane d'accueil à ce qui n'en a pas, et
    /// consigne chaque nœud posé.
    fn poser_le_contenu(
        &mut self,
        board_id: &str,
        contenu: Board,
        edits: &mut Vec<Edit>,
    ) -> Vec<String> {
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        let (premiere_image, premiere_annotation) = (b.images.len(), b.annotations.len());
        let racines: Vec<String> = contenu
            .images
            .iter()
            .filter(|i| i.membrane_id.is_none())
            .map(|i| i.id.clone())
            .chain(
                contenu
                    .annotations
                    .iter()
                    .filter(|a| a.membrane_id().is_none() && !matches!(a, Annotation::Arrow { .. }))
                    .map(|a| a.id().to_string()),
            )
            .collect();
        b.images.extend(contenu.images);
        b.annotations.extend(contenu.annotations);
        // MEMB-1 : ce qui tombe dans une membrane lui appartient, comme à sa naissance.
        if b.annotations
            .iter()
            .any(|a| matches!(a, Annotation::Membrane { .. }))
        {
            accueillir_le_lot(
                b,
                self.focus.as_deref(),
                (premiere_image, premiere_annotation),
                &racines,
            );
        }
        let mut images = Vec::new();
        for (index, img) in b.images.iter().enumerate().skip(premiere_image) {
            images.push(img.id.clone());
            edits.push(Edit::Image {
                board: board_id.to_string(),
                slot: Slot::inserted(index, img.clone()),
            });
        }
        let mut annotations = Vec::new();
        for (index, ann) in b.annotations.iter().enumerate().skip(premiere_annotation) {
            annotations.push(ann.id().to_string());
            edits.push(Edit::Annotation {
                board: board_id.to_string(),
                slot: Slot::inserted(index, ann.clone()),
            });
        }
        // Ce qu'on vient de poser devient la sélection : c'est ce qu'on déplace ensuite.
        self.clear_selection();
        self.selected_image_ids = (images.clone()).into();
        self.selected_annotation_ids = (annotations.clone()).into();
        let mut poses = images;
        poses.extend(annotations);
        poses
    }
}

/// Ce qu'un lot porte, pour qui le prépare : les identifiants de ses images et de ses
/// annotations — ce que couper retirera —, et les clés de ses images, sans doublon — les
/// octets à joindre.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Inventaire {
    pub images: Vec<String>,
    pub annotations: Vec<String>,
    pub cles: Vec<String>,
}

/// L'inventaire d'un lot que [`Store::extraire_la_selection`] a rendu.
pub fn inventaire(lot: &Project) -> Inventaire {
    let mut inv = Inventaire::default();
    for b in &lot.boards {
        inv.images.extend(b.images.iter().map(|i| i.id.clone()));
        inv.annotations
            .extend(b.annotations.iter().map(|a| a.id().to_string()));
        inv.cles
            .extend(b.images.iter().filter_map(|i| i.src.clone()));
    }
    inv.cles.sort();
    inv.cles.dedup();
    inv
}

/// Une flèche dont les deux bouts sont emportés : elle relie deux nœuds du lot.
pub(super) fn relie_deux_du_lot(a: &Annotation, e: &Emport) -> bool {
    let Annotation::Arrow {
        source_id: Some(s),
        target_id: Some(t),
        ..
    } = a
    else {
        return false;
    };
    e.contient(s) && e.contient(t)
}

/// La boîte de tout ce que le contenu porte, flèches comprises.
fn boite_du_contenu(b: &Board) -> Option<Rect> {
    b.images
        .iter()
        .map(|i| i.rect())
        .chain(b.annotations.iter().map(Annotation::bounds))
        .reduce(|a, b| a.union(b))
}

/// **Les nœuds d'un lot, posés là où on les voit, entrent dans la membrane où ils tombent** — ceux
/// d'après ces rangs : `racines` nomme ceux que rien du lot ne contient.
fn accueillir_le_lot(
    b: &mut Board,
    focused_membrane_id: Option<&str>,
    (premiere_image, premiere_annotation): (usize, usize),
    racines: &[String],
) {
    let items = items_of_board(b);
    let vus = resolve_items(
        &items,
        ResolveOptions {
            focused_membrane_id,
        },
    );
    // Entré dans une minimisée, on colle dans le cadre qu'on lui voit (🐞 341).
    let mut cadres = vus.clone();
    if let Some((m, r)) = cadre_vu_du_dedans(b, focused_membrane_id) {
        if let Some(vu) = cadres.get_mut(m) {
            (vu.x, vu.y, vu.width, vu.height) = (r.left, r.top, r.width, r.height);
        }
    }
    let changements = reconcile_membership(&items, &cadres, racines);
    // Dans une minimisée, le lot reste sous la main : le centre qu'on voit ne bouge pas.
    let deplacements = translations_au_depot(&items, &vus, &changements);
    for (id, dx, dy) in deplacements {
        if let Some(i) = b.images[premiere_image..].iter_mut().find(|i| i.id == id) {
            (i.x, i.y) = (i.x + dx, i.y + dy);
        } else if let Some(a) =
            (b.annotations[premiere_annotation..].iter_mut()).find(|a| a.id() == id)
        {
            a.translate(dx, dy);
        }
    }
    for change in changements {
        if let Some(i) = b.images[premiere_image..]
            .iter_mut()
            .find(|i| i.id == change.id)
        {
            i.membrane_id = change.membrane_id;
        } else if let Some(a) = b.annotations[premiere_annotation..]
            .iter_mut()
            .find(|a| a.id() == change.id)
        {
            a.set_membrane_id(change.membrane_id);
        }
    }
}

#[cfg(test)]
mod tests;
