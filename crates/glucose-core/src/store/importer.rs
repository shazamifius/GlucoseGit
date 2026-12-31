//! **Importer un document dans de nouveaux onglets** (BOARDS-2).
//!
//! # Ce que l'utilisateur a demandé, et les deux conditions
//!
//! Faire entrer un ancien projet dans le document courant, comme un onglet de plus — un geste
//! à part de `Ctrl+O`, qui reste « ouvrir » (demande du 25/09). Deux conditions le rendent
//! compatible avec `Ctrl+Z` et la Time Machine :
//!
//! * **un seul geste** : un seul `Ctrl+Z` défait tout l'import ;
//! * **seul son présent entre**, pas son histoire : la réglette y verrait deux passés
//!   entremêlés. Le fichier d'origine garde la sienne, intacte. C'est ce que fait Figma d'un
//!   `.fig` réimporté — un nouveau fichier sans historique, relié à rien.
//!
//! # Tous les identifiants sont renommés
//!
//! Deux documents numérotent leurs éléments chacun de leur côté : `text-12` peut exister des
//! deux. Glucose Tauri, pour ses greffons, ne renommait que l'identifiant du tableau — deux
//! imports du même document auraient eu des cartes jumelles. Ici, chaque élément reçoit un
//! identifiant neuf du générateur du document, et chaque référence suit : le propriétaire
//! d'un élément, le miroir et sa source, les deux bouts d'une flèche et son portail, le
//! tableau d'un dossier et celui d'un rideau, les domaines assignés. Une référence vers ce
//! que le document importé ne contient pas **disparaît** au lieu de viser, par hasard, un
//! élément du document courant qui porterait le même nom.
//!
//! Chaque type est déstructuré en entier, sans `..` : un champ ajouté un jour fera échouer la
//! compilation ici, au lieu de laisser passer un identifiant non renommé.

use super::boards::racines;
use super::domains::for_each_assignment_list;
use super::journal::{Edit, Slot, Whole};
use super::Store;
use crate::types::{
    Annotation, Board, BoardImage, CanvasFolder, Domain, DomainAssignment, Id, MembraneCurtain,
    Project, StoryboardPanel,
};
use std::collections::HashMap;

pub(super) mod sujets;

use sujets::{ranger, Accueil};
pub use sujets::{Homonyme, Reponses, Sujet};

/// L'ancien identifiant de chaque élément importé, et le nouveau.
///
/// Partagé avec le collage d'un lot (fiche 51 § 2), qui renomme de la même façon ce qu'il
/// pose.
#[derive(Default)]
pub(super) struct Renommage(pub(super) HashMap<Id, Id>);

impl Renommage {
    /// Donne un nouvel identifiant à `id`, et le retient.
    pub(super) fn nommer(&mut self, store: &mut Store, prefixe: &str, id: &mut Id) {
        let neuf = store.generate_id(prefixe);
        self.0.insert(std::mem::replace(id, neuf.clone()), neuf);
    }

    /// Une référence suit l'élément qu'elle vise ; vers un absent, elle disparaît.
    fn suivre(&self, r: &mut Option<Id>) {
        *r = r.as_ref().and_then(|id| self.0.get(id).cloned());
    }

    /// Les domaines assignés suivent les leurs ; une assignation vers un domaine absent part.
    fn suivre_les_domaines(&self, domaines: &mut Vec<DomainAssignment>) {
        domaines.retain_mut(|d| {
            let Some(neuf) = self.0.get(&d.domain_id) else {
                return false;
            };
            d.domain_id = neuf.clone();
            true
        });
    }
}

/// Le préfixe d'une annotation, selon sa sorte — celui que le document lui donnerait.
fn prefixe(a: &Annotation) -> &'static str {
    match a {
        Annotation::Text { .. } => "text",
        Annotation::Sticky { .. } => "sticky",
        Annotation::Arrow { .. } => "arrow",
        Annotation::Membrane { .. } => "membrane",
    }
}

impl Store {
    /// **Fait entrer ce document dans des onglets neufs**, en un seul geste, et rend les
    /// identifiants de ses onglets. Le premier devient l'onglet actif.
    ///
    /// Un document d'un seul onglet prend le nom `nom` ; ceux d'un document qui en a plusieurs
    /// s'appellent « `nom` — leur nom ».
    ///
    /// `preparer` reçoit ses tableaux sous leurs noms définitifs, avant que le geste ne les scelle.
    ///
    /// **Rien n'entre tant qu'un nom de domaine attend une réponse** ([`sujets`]) : ces noms sont
    /// rendus, et le document n'a pas changé.
    pub fn importer_un_document(
        &mut self,
        mut doc: Project,
        nom: &str,
        reponses: &Reponses,
        preparer: impl FnOnce(&mut [Board]),
    ) -> Result<Vec<String>, Vec<Homonyme>> {
        let sorts = self.accueillir(&doc.domains, reponses)?;
        let onglets_du_doc = racines(&doc.boards);
        let (renommage, entrants) = self.renommer_le_document(&mut doc, sorts);
        preparer(&mut doc.boards);
        let onglets: Vec<String> = onglets_du_doc
            .iter()
            .filter_map(|id| renommage.0.get(id).cloned())
            .collect();
        for b in &mut doc.boards {
            if onglets.contains(&b.id) {
                b.name = if onglets.len() == 1 {
                    nom.to_string()
                } else {
                    format!("{nom} — {}", b.name)
                };
            }
        }
        let mut edits = Vec::new();
        for domaine in entrants {
            edits.push(Edit::Domain {
                slot: Slot::inserted(self.project.domains.len(), domaine.clone()),
            });
            self.project.domains.push(domaine);
        }
        for board in doc.boards {
            edits.push(Edit::Board {
                slot: Slot::inserted(self.project.boards.len(), board.clone()),
            });
            self.project.boards.push(board);
        }
        if let Some(premier) = onglets.first() {
            let before = std::mem::replace(&mut self.project.active_board_id, premier.clone());
            edits.push(Edit::ActiveBoard {
                whole: Whole::new(before, premier.clone()),
            });
        }
        self.record_as_one_gesture(edits);
        Ok(onglets)
    }

    /// Renomme tout ce que le document porte, puis fait suivre chaque référence. Rend aussi ceux de
    /// ses domaines qui entrent ici.
    fn renommer_le_document(
        &mut self,
        doc: &mut Project,
        sorts: Vec<Accueil>,
    ) -> (Renommage, Vec<Domain>) {
        let mut r = Renommage::default();
        let mut entrants = Vec::new();
        for (d, sort) in doc.domains.iter().zip(sorts) {
            let ici = match sort {
                Accueil::Rejoint(id) => id,
                Accueil::Entre(entrant) => {
                    let id = entrant.id.clone();
                    entrants.push(entrant);
                    id
                }
            };
            r.0.insert(d.id.clone(), ici);
        }
        let personnels = super::noms_de_tableaux::derriere_un_rideau_personnel(doc);
        for b in &mut doc.boards {
            let prefixe = match personnels.contains(&b.id) {
                true => "ici",
                false => "board",
            };
            r.nommer(self, prefixe, &mut b.id);
            self.nommer_le_contenu(&mut r, b);
        }
        for b in &mut doc.boards {
            suivre_dans_le_tableau(&r, b);
        }
        let catalogue = self.project.domains.iter().chain(&entrants);
        let catalogue: Vec<Id> = catalogue.map(|d| d.id.clone()).collect();
        for_each_assignment_list(doc, |portes| ranger(portes, &catalogue));
        (r, entrants)
    }

    /// Un nom neuf pour chaque élément du tableau — le tableau lui-même garde le sien : un lot
    /// collé n'apporte que son contenu. Une copie laisse ce qu'une autre version y a écrit et qui tenait à tout, nom compris.
    pub(super) fn nommer_le_contenu(&mut self, r: &mut Renommage, b: &mut Board) {
        for i in &mut b.images {
            r.nommer(self, "img", &mut i.id);
            i.reserve = i.reserve.d_une_copie();
        }
        for a in &mut b.annotations {
            *a.reserve_mut() = a.reserve().d_une_copie();
            let p = prefixe(a);
            let (id, rideaux) = match a {
                Annotation::Membrane { id, curtains, .. } => (id, Some(curtains)),
                Annotation::Text { id, .. }
                | Annotation::Sticky { id, .. }
                | Annotation::Arrow { id, .. } => (id, None),
            };
            r.nommer(self, p, id);
            for rideau in rideaux.into_iter().flatten() {
                r.nommer(self, "curtain", &mut rideau.id);
                for note in &mut rideau.notes {
                    r.nommer(self, "note", &mut note.id);
                }
            }
        }
        for f in &mut b.folders {
            r.nommer(self, "folder", &mut f.id);
        }
        for p in &mut b.panels {
            r.nommer(self, "panel", &mut p.id);
        }
    }
}

/// Second passage : chaque référence du tableau suit l'élément qu'elle vise.
pub(super) fn suivre_dans_le_tableau(r: &Renommage, b: &mut Board) {
    let Board {
        id: _,
        name: _,
        images,
        annotations,
        folders,
        panels,
        // Un storyboard n'est nommé que dans son tableau, où ses cases le désignent : il
        // voyage avec elles sans changer de nom (fiche 68).
        storyboards: _,
        zones: _,
        viewport: _,
        bookmarks: _,
        created_at: _,
        updated_at: _,
    } = b;
    images.iter_mut().for_each(|i| suivre_dans_l_image(r, i));
    annotations
        .iter_mut()
        .for_each(|a| suivre_dans_l_annotation(r, a));
    folders
        .iter_mut()
        .for_each(|f| suivre_dans_le_dossier(r, f));
    panels.iter_mut().for_each(|p| {
        let StoryboardPanel {
            id: _,
            storyboard: _,
            order: _,
            description: _,
            x: _,
            y: _,
            width: _,
            height: _,
            duree_ms: _,
            plan: _,
            textes: _,
        } = p;
    });
}

fn suivre_dans_l_image(r: &Renommage, i: &mut BoardImage) {
    let BoardImage {
        id: _,
        membrane_id,
        asset: _,
        src: _,
        x: _,
        y: _,
        width: _,
        height: _,
        rotation: _,
        miroir: _,
        pixels_nets: _,
        gris: _,
        opacite: _,
        locked: _,
        tags: _,
        slot_id: _,
        source_url: _,
        original_width: _,
        original_height: _,
        is_video: _,
        video: _,
        affiche: _,
        crop: _,
        fit: _,
        domains,
        mirror_of,
        temporal_anchor: _,
        reserve: _,
    } = i;
    r.suivre(membrane_id);
    r.suivre(mirror_of);
    r.suivre_les_domaines(domains);
}

fn suivre_dans_le_dossier(r: &Renommage, f: &mut CanvasFolder) {
    let CanvasFolder {
        id: _,
        name: _,
        color: _,
        x: _,
        y: _,
        width: _,
        height: _,
        child_board_id,
        mirror_of,
        mirror_source: _,
    } = f;
    // Un dossier dont le tableau manque garde son identifiant : il ne vise rien, ici comme
    // dans le document d'origine.
    if let Some(neuf) = r.0.get(child_board_id.as_str()) {
        *child_board_id = neuf.clone();
    }
    r.suivre(mirror_of);
}

fn suivre_dans_l_annotation(r: &Renommage, a: &mut Annotation) {
    let (membrane_id, domains, mirror_of) = match a {
        Annotation::Text {
            id: _,
            x: _,
            y: _,
            width: _,
            height: _,
            text: _,
            font_size: _,
            color: _,
            cursor_pos: _,
            source_file: _,
            membrane_id,
            domains,
            mirror_of,
            temporal_anchor: _,
            reserve: _,
            libre: _,
        } => (membrane_id, domains, mirror_of),
        Annotation::Sticky {
            id: _,
            x: _,
            y: _,
            width: _,
            height: _,
            text: _,
            font_size: _,
            color: _,
            bg_color: _,
            cursor_pos: _,
            operator: _,
            source_file: _,
            membrane_id,
            domains,
            mirror_of,
            temporal_anchor: _,
            reserve: _,
        } => (membrane_id, domains, mirror_of),
        Annotation::Arrow { .. } => return suivre_dans_la_fleche(r, a),
        Annotation::Membrane {
            id: _,
            x: _,
            y: _,
            width: _,
            height: _,
            color: _,
            text: _,
            mode: _,
            curtains,
            membrane_id,
            domains,
            mirror_of,
            temporal_anchor: _,
            reserve: _,
        } => {
            curtains
                .iter_mut()
                .for_each(|c| suivre_dans_le_rideau(r, c));
            (membrane_id, domains, mirror_of)
        }
    };
    r.suivre(membrane_id);
    r.suivre(mirror_of);
    r.suivre_les_domaines(domains);
}

/// Une flèche : ses deux bouts et son portail, en plus de ce que toute annotation porte. Les
/// blocs et les passages visés sont **dans** un nœud : ils le suivent, sans nom à changer, et partent
/// avec lui.
fn suivre_dans_la_fleche(r: &Renommage, a: &mut Annotation) {
    let Annotation::Arrow {
        id: _,
        x: _,
        y: _,
        x2: _,
        y2: _,
        text: _,
        font_size: _,
        color: _,
        arrow_type: _,
        arrow_bidirectional: _,
        predicate: _,
        stroke_width: _,
        waypoints: _,
        source_id,
        target_id,
        source_block_id,
        target_block_id,
        source_text_sel,
        target_text_sel,
        long_text: _,
        target_board_id,
        membrane_id,
        domains,
        mirror_of,
        temporal_anchor: _,
        reserve: _,
    } = a
    else {
        return;
    };
    // Un bout qui ne suit pas emporte ce qu'il citait : le passage resterait écrit dans la flèche, sans plus se voir (🐞 284).
    for (bout, bloc, passage) in [
        (source_id, source_block_id, source_text_sel),
        (target_id, target_block_id, target_text_sel),
    ] {
        r.suivre(bout);
        if bout.is_none() {
            (*bloc, *passage) = (None, None);
        }
    }
    for reference in [target_board_id, membrane_id, mirror_of] {
        r.suivre(reference);
    }
    r.suivre_les_domaines(domains);
}

fn suivre_dans_le_rideau(r: &Renommage, c: &mut MembraneCurtain) {
    let MembraneCurtain {
        id: _,
        owner_id: _,
        owner_name: _,
        owner_color: _,
        visibility: _,
        editable: _,
        collapsed_ratio: _,
        expanded_ratio: _,
        board_id,
        notes: _,
        created_at: _,
    } = c;
    r.suivre(board_id);
}

#[cfg(test)]
mod tests;
