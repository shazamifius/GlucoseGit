//! PICK-1 — collecte et classement des cibles sous le curseur.

use super::handles::collect_handles;
use super::*;

pub fn collect_candidates(input: &PickInput) -> Vec<PickCandidate> {
    let band = pick_consts::EDGE_BAND_PX / crate::types::Viewport::echelle_admise(input.scale);
    let mut out = Vec::new();

    collect_handles(input, &mut out);
    for (z, img) in input.images.iter().enumerate() {
        push_image(input, z, img, &mut out);
    }
    for (z, ann) in input.annotations.iter().enumerate() {
        push_annotation(input, band, z, ann, &mut out);
    }
    for (z, f) in input.folders.iter().enumerate() {
        push_folder(input, band, z, f, &mut out);
    }
    // Une flèche se désigne par sa **géométrie** (ARROW-1) et non par un nom reçu tout
    // fait. Tauri le tenait du DOM — une bande invisible que le navigateur savait toucher —
    // et le portage avait gardé le champ sans le navigateur : personne ne le remplissait,
    // donc aucune flèche n'était jamais sélectionnable.
    // Une flèche ancrée se vise **là où elle se dessine**, sur le bord du nœud qu'elle touche
    // et à la hauteur du passage qu'elle désigne. L'arbitre n'a pas à savoir comment une ancre
    // se calcule : il demande à qui sait mesurer, ou, à défaut, aux boîtes du tableau.
    let point = (input.wx, input.wy);
    let visee = match input.noeuds {
        Some(noeuds) => {
            crate::arrow::at(input.annotations, noeuds, point, (input.scale, input.ecran))
        }
        None => crate::arrow::at(
            input.annotations,
            |id: &str| node_rect_of(input, id),
            point,
            (input.scale, input.ecran),
        ),
    };
    if let Some((fleche, dist)) = visee {
        out.push(PickCandidate {
            owner: PickOwner::Arrow,
            id: fleche.id().to_string(),
            kind: PickKind::Arrow,
            rank: PICK_RANK_ARROW,
            z: 0,
            corner: None,
            // La distance au trait départage deux flèches qui se croisent, comme elle
            // départage deux poignées voisines.
            dist,
            area: 0.0,
        });
    }

    le_bord_cache_passe_apres(&mut out);
    sort_candidates(&mut out);
    out
}

/// **PICK-3 — le bord d'une membrane ne se prend que là où il se voit** (fiche 134 § 12 ; sa
/// note du 23/11 au soir, `text-kpll-356` : *« trop de click box »*). Sa bande de saisie, 14 px
/// de l'écran, passait devant tout : dézoomé, elle couvrait les petits textes posés près du bord,
/// et une membrane de moins de 28 px n'était plus qu'un bord — ce qu'elle porte ne se choisissait
/// plus. Une membrane se peint **sous** ce qu'elle porte : là où une photo, un texte ou une note
/// couvre le point, c'est eux qu'on voit, et le bord passe après eux, avec le corps des
/// conteneurs (PICK-2, ce qu'on voit sous la souris). Le re-clic y descend toujours ; là où rien
/// ne le couvre, le bord garde son rang.
fn le_bord_cache_passe_apres(out: &mut [PickCandidate]) {
    let couvert = out
        .iter()
        .any(|c| matches!(c.kind, PickKind::Image | PickKind::Text | PickKind::Sticky));
    if couvert {
        for bord in out.iter_mut().filter(|c| c.kind == PickKind::MembraneEdge) {
            bord.rank = PICK_RANK_MEMBRANE_BODY;
        }
    }
}

/// Une image sous le curseur.
///
/// Une image **verrouillée reste désignable**. Ce que le verrou retire, c'est le geste : pas
/// de poignées ([`super::handles`]), pas de déplacement (`Store::move_selected`). La retirer
/// aussi de la pile des candidats la rendait inatteignable — donc impossible à déverrouiller
/// autrement que par `Ctrl+Z`, ce que la fiche 08 § 1.3 ne demande nulle part.
fn push_image(input: &PickInput, z: usize, img: &BoardImage, out: &mut Vec<PickCandidate>) {
    if !in_rotated_box(
        input.wx,
        input.wy,
        img.x,
        img.y,
        img.width,
        img.height,
        img.rotation,
    ) {
        return;
    }
    out.push(PickCandidate {
        owner: PickOwner::Image,
        id: img.id.clone(),
        kind: PickKind::Image,
        rank: PICK_RANK_IMAGE,
        z,
        corner: None,
        dist: 0.0,
        area: 0.0,
    });
}

/// Une annotation sous le curseur : le bord ou le corps d'une membrane, une carte, une note.
///
/// Une carte et un pense-bête se prennent dans toute leur boîte — celle du modèle, taille de
/// naissance comprise. Une flèche ne passe pas par ici : sa géométrie la désigne (ARROW-1).
fn push_annotation(
    input: &PickInput,
    band: f64,
    z: usize,
    ann: &Annotation,
    out: &mut Vec<PickCandidate>,
) {
    let (wx, wy) = (input.wx, input.wy);
    match ann {
        Annotation::Arrow { .. } => {}
        Annotation::Membrane {
            id,
            x,
            y,
            width,
            height,
            text,
            ..
        } => {
            let (w, h) = (*width, *height);
            let area = (w * h).abs();
            // La bande du titre grandit avec lui (TITRE-1) : on saisit une membrane par son nom,
            // **là où il est dessiné** — la bande de son encre, celle que l'index connaît. Elle
            // valait trente unités fois `√(A/A₀)` ici et dix-huit dans l'encre : au-dessus du nom,
            // un clic prenait la membrane ou non selon la case de l'index où il tombait (fiche 106).
            let bande = crate::membrane_titre::elevation(w, h);
            let on_label = crate::membrane_titre::porte_un_titre(text.as_deref())
                && wx >= *x
                && wx <= *x + w
                && wy >= *y - bande
                && wy <= *y;

            let (kind, rank) = if on_label || on_rect_edge(wx, wy, *x, *y, w, h, band) {
                (PickKind::MembraneEdge, PICK_RANK_MEMBRANE_EDGE)
            } else if in_rect(wx, wy, *x, *y, w, h) {
                (PickKind::MembraneBody, PICK_RANK_MEMBRANE_BODY)
            } else {
                return;
            };
            out.push(PickCandidate {
                owner: PickOwner::Membrane,
                id: id.clone(),
                kind,
                rank,
                z,
                corner: None,
                dist: 0.0,
                area,
            });
        }
        Annotation::Text { id, .. } | Annotation::Sticky { id, .. } => {
            let (kind, rank) = if matches!(ann, Annotation::Text { .. }) {
                (PickKind::Text, PICK_RANK_TEXT)
            } else {
                (PickKind::Sticky, PICK_RANK_STICKY)
            };
            // La boîte qu'il montre, s'il la sait (🐞 201) : on touche ce qu'on voit.
            let inside = (input.noeuds.and_then(|n| n.boite_montree(ann)))
                .or_else(|| ann.rect())
                .is_some_and(|r| in_rect(wx, wy, r.left, r.top, r.width, r.height));
            if inside {
                out.push(PickCandidate {
                    owner: PickOwner::Annotation,
                    id: id.clone(),
                    kind,
                    rank,
                    z,
                    corner: None,
                    dist: 0.0,
                    area: 0.0,
                });
            }
        }
    }
}

/// Un dossier sous le curseur : son en-tête et son bord prennent le pas sur son corps.
fn push_folder(
    input: &PickInput,
    band: f64,
    z: usize,
    f: &CanvasFolder,
    out: &mut Vec<PickCandidate>,
) {
    let (wx, wy) = (input.wx, input.wy);
    let on_header =
        wx >= f.x && wx <= f.x + f.width && wy >= f.y && wy <= f.y + pick_consts::FOLDER_HEADER;

    let (kind, rank) = if on_header || on_rect_edge(wx, wy, f.x, f.y, f.width, f.height, band) {
        (PickKind::FolderEdge, PICK_RANK_FOLDER_EDGE)
    } else if in_rect(wx, wy, f.x, f.y, f.width, f.height) {
        (PickKind::FolderBody, PICK_RANK_FOLDER_BODY)
    } else {
        return;
    };
    out.push(PickCandidate {
        owner: PickOwner::Folder,
        id: f.id.clone(),
        kind,
        rank,
        z,
        corner: None,
        dist: 0.0,
        area: (f.width * f.height).abs(),
    });
}

/// Le tri total et stable de l'arbitre : rang, puis distance, puis aire, puis profondeur,
/// puis identité. Aucun ex æquo ne subsiste, donc deux appels rendent le même ordre.
fn sort_candidates(out: &mut [PickCandidate]) {
    out.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| {
                a.dist
                    .partial_cmp(&b.dist)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.area
                    .partial_cmp(&b.area)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| b.z.cmp(&a.z))
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.corner.cmp(&b.corner))
    });
}

/// Version accélérée par index spatial de collect_candidates (Roadmap 1.17).
/// Filtre les images et annotations aux seules entités proches du curseur en O(local)
/// au lieu de scanner l'intégralité du board en O(N).
pub fn collect_candidates_indexed(
    input: &PickInput,
    spatial_index: &crate::quadtree::SpatialHash,
) -> Vec<PickCandidate> {
    collect_candidates_du_cadre(input, spatial_index, &|_| true)
}

/// **Ce qu'un cadre porte, et rien d'autre** (🐞 138, fiche 373) : la même lecture, réduite aux
/// rangs que `porte` garde — le monde, ou le contenu d'une minimisée, chacun dans ses
/// coordonnées. Un nœud qu'un autre cadre porte ne se mesure pas ici : le tracé d'une flèche
/// mesuré dans un cadre qui n'est pas le sien est faux, et il remplaçait dans la mémoire des
/// itinéraires celui que le dessin venait de chercher — la flèche sautait d'un tracé à l'autre
/// au gré de la souris.
pub fn collect_candidates_du_cadre(
    input: &PickInput,
    spatial_index: &crate::quadtree::SpatialHash,
    porte: &dyn Fn(u32) -> bool,
) -> Vec<PickCandidate> {
    let slop =
        (pick_consts::HANDLE_SLOP_PX * 2.0) / crate::types::Viewport::echelle_admise(input.scale);
    // **Le groupe se lit sur toute la sélection** (fiche 53 § 10) : ici, avant que l'index ne
    // retienne que les nœuds proches — un coin du groupe peut n'en toucher aucun.
    let du_groupe = super::handles::poignees_du_groupe(input);
    // SURVOL-1 (fiche 106) : les nœuds proches se lisent **par leur rang**, pas par leur nom.
    // On parcourait tout le tableau en hachant chaque identifiant pour savoir s'il était dans
    // l'ensemble des proches : sur la carte de Wikipédia (1 672 nœuds), un cinquième du temps de
    // Glucose pendant que la souris bougeait. Les rangs viennent triés de l'index, et chacun se
    // vérifie : le nœud à cette place est-il celui que l'index y connaît ? Sinon (une tranche qui
    // n'est pas celle du tableau indexé), le nom fait foi, comme avant.
    let mut rangs = Vec::new();
    spatial_index.query_rect_ranks_into(input.wx, input.wy, input.wx, input.wy, slop, &mut rangs);
    // Un texte qui montre plus bas que sa boîte enregistrée (🐞 201) : l'index ne le voit pas ici.
    if let Some(noeuds) = input.noeuds {
        noeuds.depassent_jusqu_a((input.wx, input.wy), &mut rangs);
        rangs.sort_unstable();
        rangs.dedup();
    }
    rangs.retain(|&r| porte(r));
    if rangs.is_empty() {
        let mut seules = du_groupe.unwrap_or_default();
        sort_candidates(&mut seules);
        return seules;
    }
    let (filtered_images, filtered_annotations) = proches(input, spatial_index, (&rangs, porte));
    let filtered_input = PickInput {
        wx: input.wx,
        wy: input.wy,
        scale: input.scale,
        ecran: input.ecran,
        images: &filtered_images,
        annotations: &filtered_annotations,
        folders: input.folders,
        selected_image_ids: input.selected_image_ids,
        selected_annotation_ids: input.selected_annotation_ids,
        selected_folder_ids: input.selected_folder_ids,
        noeuds: input.noeuds,
    };

    let mut candidats = collect_candidates(&filtered_input);
    if let Some(du_groupe) = du_groupe {
        candidats.retain(|c| !c.kind.est_une_prise());
        candidats.extend(du_groupe);
        sort_candidates(&mut candidats);
    }
    candidats
}

/// **Les images et les annotations proches**, lues à leurs rangs dans les tranches de l'arbitre.
///
/// Les rangs de l'index sont ceux du tableau qu'il a lu : ses images, puis ses annotations, puis
/// ses dossiers. Un rang ne vaut que si le nœud à cette place porte le nom que l'index y connaît ;
/// si une seule place ne correspond pas, les tranches ne sont pas celles du tableau indexé, et la
/// recherche par le nom — un parcours de tout le tableau — fait foi.
fn proches(
    input: &PickInput,
    spatial_index: &crate::quadtree::SpatialHash,
    (rangs, porte): (&[u32], &dyn Fn(u32) -> bool),
) -> (Vec<BoardImage>, Vec<Annotation>) {
    let n_images = input.images.len();
    if spatial_index.longueurs()[..2] != [n_images, input.annotations.len()] {
        return par_le_nom(input, spatial_index, porte);
    }
    let mut images = Vec::new();
    let mut annotations = Vec::new();
    for &r in rangs {
        let r = r as usize;
        let (id, juste) = if r < n_images {
            let img = &input.images[r];
            images.push(img.clone());
            (img.id.as_str(), true)
        } else if let Some(ann) = input.annotations.get(r - n_images) {
            annotations.push(ann.clone());
            (ann.id(), true)
        } else {
            // Un dossier : l'arbitre reçoit déjà tous les dossiers.
            ("", false)
        };
        if juste && spatial_index.rang_de(id) != Some(r as u32) {
            return par_le_nom(input, spatial_index, porte);
        }
    }
    (images, annotations)
}

/// Les mêmes, par le nom : tout le tableau parcouru, chaque identifiant cherché parmi les proches.
/// Le cadre se lit au rang que l'index connaît à chaque nom.
fn par_le_nom(
    input: &PickInput,
    spatial_index: &crate::quadtree::SpatialHash,
    porte: &dyn Fn(u32) -> bool,
) -> (Vec<BoardImage>, Vec<Annotation>) {
    let slop =
        (pick_consts::HANDLE_SLOP_PX * 2.0) / crate::types::Viewport::echelle_admise(input.scale);
    let pres = spatial_index.query_rect_refs(input.wx, input.wy, input.wx, input.wy, slop);
    let ici = |id: &str| pres.contains(id) && spatial_index.rang_de(id).is_none_or(porte);
    let images = input
        .images
        .iter()
        .filter(|img| ici(img.id.as_str()))
        .cloned()
        .collect();
    let annotations = input
        .annotations
        .iter()
        .filter(|ann| ici(ann.id()))
        .cloned()
        .collect();
    (images, annotations)
}

/// La boîte d'un nœud désigné par son identifiant, dans ce qu'on donne à l'arbitre.
///
/// L'arbitre reçoit des tranches et non un tableau : c'est ce qui lui permet de ne voir que
/// le voisinage du curseur. Le résolveur travaille donc sur ces mêmes tranches.
pub(super) fn node_rect_of(input: &PickInput<'_>, id: &str) -> Option<crate::geometry::Rect> {
    if let Some(img) = input.images.iter().find(|i| i.id == id) {
        return Some(img.rect());
    }
    if let Some(ann) = input.annotations.iter().find(|a| a.id() == id) {
        return ann.rect();
    }
    input
        .folders
        .iter()
        .find(|f| f.id == id)
        .map(crate::types::CanvasFolder::rect)
}
