//! **Ce qui se montre d'un nœud, champ par champ** (ENCLOS-1).
//!
//! Chaque sorte est défaite en entier, sans « .. » : un champ de plus au modèle ne compile pas tant
//! qu'on n'a pas dit ici s'il se montre. Ce qui ne se montre pas prend la valeur d'un nœud neuf.

use super::noms::Noms;
use super::ICI;
use crate::types::{Annotation, Board, BoardImage, Id, Project, Reserve};
use std::collections::HashSet;

/// **Une flèche ne se montre que si chacun de ses bouts se montre** : sinon, ni elle, ni son texte, ni
/// la phrase qu'elle cite. Une flèche peut viser une flèche : on recommence tant qu'une se découvre. On part des nœuds
/// montrés.
pub(super) fn cacher_les_fleches_du_dehors(b: &Board, visibles: &mut HashSet<Id>) {
    // Une flèche tendue entre deux nœuds visibles se montre, quelle que soit la membrane qu'elle dit.
    let fleches: Vec<(&str, [Option<&str>; 2], bool)> = (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Arrow {
                id,
                source_id,
                target_id,
                target_board_id,
                ..
            } => Some((
                id.as_str(),
                [source_id.as_deref(), target_id.as_deref()],
                target_board_id.is_some(),
            )),
            _ => None,
        })
        .collect();
    for (id, bouts, ailleurs) in &fleches {
        // Sans aucun bout, elle est là où sa membrane la met.
        if *ailleurs || bouts.iter().any(Option::is_some) {
            visibles.remove(*id);
        }
    }
    loop {
        let avant = visibles.len();
        for (id, bouts, ailleurs) in &fleches {
            let tendue = bouts.iter().any(Option::is_some);
            if tendue && !ailleurs && bouts.iter().flatten().all(|n| visibles.contains(*n)) {
                visibles.insert(id.to_string());
            }
        }
        if visibles.len() == avant {
            return;
        }
    }
}

/// **Le petit projet** : un seul tableau, nommé comme sa membrane, ses nœuds, et les domaines qu'ils
/// portent. Ni les autres tableaux, ni les dossiers, ni les réglages.
pub(super) fn projet(vrai: &Project, tableau: &Board, noms: &Noms, membrane: &str) -> Project {
    let titre = (tableau.annotation(membrane)).and_then(Annotation::own_text);
    let mut ici = Board::new(ICI, titre.unwrap_or_default());
    ici.images = (tableau.images.iter())
        .filter_map(|i| image(i, noms))
        .collect();
    ici.annotations = (tableau.annotations.iter())
        .filter_map(|a| annotation(a, noms))
        .collect();
    let portes: HashSet<&str> = (ici.images.iter().flat_map(|i| &i.domains))
        .chain(ici.annotations.iter().flat_map(Annotation::domains))
        .map(|d| d.domain_id.as_str())
        .collect();
    let mut petit = Project::new("");
    petit.domains = (vrai.domains.iter())
        .filter(|d| portes.contains(d.id.as_str()))
        .cloned()
        .collect();
    petit.active_board_id = ICI.to_string();
    petit.boards = vec![ici];
    petit
}

/// Cette photo telle qu'elle la lit : jamais l'adresse d'un fichier, qui dit un nom et des dossiers.
fn image(i: &BoardImage, noms: &Noms) -> Option<BoardImage> {
    let BoardImage {
        id,
        membrane_id,
        asset: _,
        src: _,
        x,
        y,
        width,
        height,
        rotation,
        miroir,
        pixels_nets,
        gris,
        opacite,
        locked,
        tags,
        slot_id: _,
        source_url: _,
        original_width,
        original_height,
        is_video,
        video,
        affiche: _,
        crop,
        fit,
        domains,
        mirror_of,
        temporal_anchor,
        // Rien ne dit ce que c'est : cela ne se montre pas.
        reserve: _,
    } = i;
    Some(BoardImage {
        membrane_id: lien(membrane_id, noms),
        rotation: *rotation,
        miroir: *miroir,
        pixels_nets: *pixels_nets,
        gris: *gris,
        opacite: *opacite,
        locked: *locked,
        tags: tags.clone(),
        original_width: *original_width,
        original_height: *original_height,
        is_video: *is_video,
        video: *video,
        crop: *crop,
        fit: fit.clone(),
        domains: domains.clone(),
        mirror_of: lien(mirror_of, noms),
        temporal_anchor: temporal_anchor.clone(),
        ..BoardImage::new(noms.vu(id)?.clone(), *x, *y, *width, *height)
    })
}

/// Le nom qu'elle lit de ce que ce champ désigne ; rien si c'est caché.
fn lien(id: &Option<Id>, noms: &Noms) -> Option<Id> {
    id.as_deref().and_then(|i| noms.vu(i)).cloned()
}

/// Ce nœud tel qu'elle le lit ; rien s'il lui est caché.
fn annotation(a: &Annotation, noms: &Noms) -> Option<Annotation> {
    let mut vu = a.clone();
    vu.set_id(noms.vu(a.id())?.clone());
    *vu.reserve_mut() = Reserve::default();
    match &mut vu {
        Annotation::Text {
            id: _,
            x: _,
            y: _,
            width: _,
            height: _,
            text: _,
            font_size: _,
            color: _,
            cursor_pos,
            source_file,
            membrane_id,
            domains: _,
            mirror_of,
            temporal_anchor: _,
            reserve: _,
            libre: _,
        }
        | Annotation::Sticky {
            id: _,
            x: _,
            y: _,
            width: _,
            height: _,
            text: _,
            font_size: _,
            color: _,
            bg_color: _,
            cursor_pos,
            operator: _,
            source_file,
            membrane_id,
            domains: _,
            mirror_of,
            temporal_anchor: _,
            reserve: _,
        } => {
            (*cursor_pos, *source_file) = (None, None);
            (*membrane_id, *mirror_of) = (lien(membrane_id, noms), lien(mirror_of, noms));
        }
        Annotation::Arrow { .. } => masquer_la_fleche(&mut vu, noms),
        Annotation::Membrane { .. } => masquer_la_membrane(&mut vu, noms),
    }
    Some(vu)
}

/// Une flèche montrée : ses bouts et ses liens, sous les noms qu'elle lit.
fn masquer_la_fleche(a: &mut Annotation, noms: &Noms) {
    if let Annotation::Arrow {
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
        source_block_id: _,
        target_block_id: _,
        source_text_sel: _,
        target_text_sel: _,
        long_text: _,
        target_board_id: _,
        membrane_id,
        domains: _,
        mirror_of,
        temporal_anchor: _,
        reserve: _,
    } = a
    {
        (*source_id, *target_id) = (lien(source_id, noms), lien(target_id, noms));
        (*membrane_id, *mirror_of) = (lien(membrane_id, noms), lien(mirror_of, noms));
    }
}

/// Une membrane montrée, sans ses rideaux : chacun ouvre sur un autre tableau.
fn masquer_la_membrane(a: &mut Annotation, noms: &Noms) {
    if let Annotation::Membrane {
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
        domains: _,
        mirror_of,
        temporal_anchor: _,
        reserve: _,
    } = a
    {
        curtains.clear();
        (*membrane_id, *mirror_of) = (lien(membrane_id, noms), lien(mirror_of, noms));
    }
}

/// **Un nœud du petit document sous ses vrais noms**, pour le comparer au vrai ou l'y poser. Un lien
/// vers un nœud que le vrai n'a pas tombe : le juge verra la différence.
pub(super) fn sous_ses_vrais_noms(a: &Annotation, noms: &Noms) -> Annotation {
    let vrai = |id: &mut Option<Id>| *id = id.as_deref().and_then(|i| noms.vrai(i)).cloned();
    let mut la = a.clone();
    if let Some(id) = noms.vrai(a.id()) {
        la.set_id(id.clone());
    }
    match &mut la {
        Annotation::Arrow {
            source_id,
            target_id,
            membrane_id,
            mirror_of,
            ..
        } => [source_id, target_id, membrane_id, mirror_of]
            .into_iter()
            .for_each(vrai),
        Annotation::Text {
            membrane_id,
            mirror_of,
            ..
        }
        | Annotation::Sticky {
            membrane_id,
            mirror_of,
            ..
        }
        | Annotation::Membrane {
            membrane_id,
            mirror_of,
            ..
        } => [membrane_id, mirror_of].into_iter().for_each(vrai),
    }
    la
}

/// [`sous_ses_vrais_noms`], pour une photo.
pub(super) fn photo_sous_ses_vrais_noms(i: &BoardImage, noms: &Noms) -> BoardImage {
    let vrai = |id: &Option<Id>| id.as_deref().and_then(|i| noms.vrai(i)).cloned();
    BoardImage {
        id: noms.vrai(&i.id).unwrap_or(&i.id).clone(),
        membrane_id: vrai(&i.membrane_id),
        mirror_of: vrai(&i.mirror_of),
        ..i.clone()
    }
}
