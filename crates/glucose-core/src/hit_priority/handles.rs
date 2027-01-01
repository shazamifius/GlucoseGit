//! PICK-1 — poignees de redimensionnement : leur geometrie et leur collecte.
//!
//! Une poignee prime sur tout le reste (`PICK_RANK_HANDLE` = 0) : c'est la cible la plus
//! petite a l'ecran, donc la plus couteuse a rater.
//!
//! Chaque noeud selectionne expose les huit poignees de [`Handle::ALL`] — quatre coins,
//! quatre milieux de cote. La carte de texte n'en offrait que six : sa hauteur suivait
//! son texte, donc ses bords haut et bas ne se tiraient pas. Ils se tirent desormais, et
//! le texte en est le plancher. Le nom range dans `PickCandidate::corner` est celui de
//! [`Handle::as_str`].

use super::*;
use crate::resize::Handle;
use crate::smart_align::AlignRect;

/// Pousse dans `out` les poignees de `handles` posees sur `rect` qui sont a portee du curseur.
fn push_rect_handles(
    out: &mut Vec<PickCandidate>,
    owner: PickOwner,
    id: &str,
    z: usize,
    rect: AlignRect,
    handles: &[Handle],
    input: &PickInput,
) {
    let Some(slop) = handle_slop_world(input.scale, rect.width, rect.height) else {
        return;
    };
    let positions = handles.iter().map(|h| (*h, h.position_on(rect)));
    push_handles(out, owner, id, z, positions, (input.wx, input.wy), slop);
}

fn push_handles(
    out: &mut Vec<PickCandidate>,
    owner: PickOwner,
    id: &str,
    z: usize,
    positions: impl Iterator<Item = (Handle, (f64, f64))>,
    (wx, wy): (f64, f64),
    slop: f64,
) {
    for (handle, (cx, cy)) in positions {
        let d = f64::hypot(wx - cx, wy - cy);
        if d <= slop {
            out.push(PickCandidate {
                owner,
                id: id.to_string(),
                kind: PickKind::Handle,
                rank: PICK_RANK_HANDLE,
                z,
                corner: Some(handle.as_str().to_string()),
                dist: d,
                area: 0.0,
            });
        }
    }
}

/// Les poignees d'une image tournent avec elle : posees sur sa boite locale, centree,
/// puis ramenees dans le monde par sa rotation.
fn push_image_handles(out: &mut Vec<PickCandidate>, img: &BoardImage, z: usize, input: &PickInput) {
    let Some(slop) = handle_slop_world(input.scale, img.width, img.height) else {
        return;
    };
    let local = AlignRect::new(-img.width / 2.0, -img.height / 2.0, img.width, img.height);
    let positions = Handle::ALL.iter().map(|h| {
        let offset = h.position_on(local);
        (
            *h,
            crate::rotate::place((img.x, img.y), offset, img.rotation),
        )
    });
    push_handles(
        out,
        PickOwner::Image,
        &img.id,
        z,
        positions,
        (input.wx, input.wy),
        slop,
    );
    let corps = Corps {
        centre: (img.x, img.y),
        taille: (img.width, img.height),
        rotation: img.rotation,
    };
    push_rotation_band(out, (PickOwner::Image, &img.id, z), corps, input, slop);
}

/// Un nœud qui tourne, vu par la bande de rotation : son centre, sa taille, son angle.
#[derive(Clone, Copy)]
struct Corps {
    centre: (f64, f64),
    taille: (f64, f64),
    rotation: f64,
}

/// **Tourner sans touche** (🐞 128, la voie A) : juste hors d'un coin d'une image ou d'un
/// groupe choisis, l'appui tourne — comme PureRef, Figma ou Krita ; `Alt` + coin reste. La bande
/// prolonge la prise de la poignée d'autant qu'elle-même (`slop`, déjà mesurée en pixels d'écran
/// puis ramenée au monde) : aucune largeur à elle, elle suit la poignée au zoom comme sur un petit
/// nœud. Dedans, c'est le nœud ; sur le coin, la taille ; seul le dehors tourne.
fn push_rotation_band(
    out: &mut Vec<PickCandidate>,
    (owner, id, z): (PickOwner, &str, usize),
    corps: Corps,
    input: &PickInput,
    slop: f64,
) {
    let (w, h) = corps.taille;
    let dehors = (input.wx - corps.centre.0, input.wy - corps.centre.1);
    let (lx, ly) = crate::rotate::place((0.0, 0.0), dehors, -corps.rotation);
    if lx.abs() <= w.abs() / 2.0 && ly.abs() <= h.abs() / 2.0 {
        return;
    }
    let local = AlignRect::new(-w / 2.0, -h / 2.0, w, h);
    for coin in Handle::ALL.iter().filter(|c| c.is_corner()) {
        let (cx, cy) = coin.position_on(local);
        let d = f64::hypot(lx - cx, ly - cy);
        if d > slop && d <= 2.0 * slop {
            out.push(PickCandidate {
                owner,
                id: id.to_string(),
                kind: PickKind::Rotation,
                rank: PICK_RANK_HANDLE,
                z,
                corner: Some(coin.as_str().to_string()),
                dist: d,
                area: 0.0,
            });
        }
    }
}

/// Boîte et poignées d'une annotation sélectionnée ; `None` pour une flèche, qui n'a pas de
/// boîte. Une carte de texte n'a que des poignées horizontales : sa hauteur suit son texte
/// (TEXT-FIT-1).
fn annotation_handles(
    ann: &Annotation,
    noeuds: Option<&dyn crate::arrow::Noeuds>,
) -> Option<(PickOwner, AlignRect, &'static [Handle])> {
    // Ses poignées se touchent là où elles se dessinent : au bord qu'il montre (🐞 201).
    let rect = (noeuds.and_then(|n| n.boite_montree(ann))).or_else(|| ann.rect())?;
    let (owner, handles) = match ann {
        Annotation::Membrane { .. } => (PickOwner::Membrane, &Handle::ALL[..]),
        Annotation::Text { .. } => (PickOwner::Annotation, &Handle::ALL[..]),
        Annotation::Sticky { .. } => (PickOwner::Annotation, &Handle::ALL[..]),
        Annotation::Arrow { .. } => return None,
    };
    Some((owner, rect, handles))
}

/// Les poignées d'un groupe : ses quatre coins. Un groupe garde toujours son rapport — l'étirer
/// déformerait chaque nœud différemment selon sa place —, donc un côté n'aurait rien à faire
/// qu'un coin ne fasse.
pub const POIGNEES_DU_GROUPE: [Handle; 4] = [
    Handle::TopLeft,
    Handle::TopRight,
    Handle::BottomRight,
    Handle::BottomLeft,
];

/// **Le cadre du groupe** : l'emprise de ce que la sélection transforme, quand elle compte
/// **deux nœuds ou plus** — sinon rien, et chaque nœud garde ses poignées (fiche 53 § 10).
///
/// Une image verrouillée n'en fait pas partie, comme elle ne porte pas de poignée. Le dessin
/// lit la même boîte que le clic : un cadre dessiné est un cadre qu'on attrape (loi L4).
pub fn emprise_du_groupe(input: &PickInput) -> Option<AlignRect> {
    let images = input
        .images
        .iter()
        .filter(|i| !i.locked && input.selected_image_ids.contains(&i.id))
        .map(BoardImage::bounds);
    let annotations = input
        .annotations
        .iter()
        .filter(|a| input.selected_annotation_ids.contains(a.id()))
        .map(|a| boite_vue(input, a));
    let dossier = input
        .folders
        .iter()
        .filter(|f| input.selected_folder_ids.contains(&f.id))
        .map(|f| f.rect());
    let boites: Vec<AlignRect> = images.chain(annotations).chain(dossier).collect();
    if boites.len() < 2 {
        return None;
    }
    crate::smart_align::union_rect(&boites)
}

/// **La boîte d'une annotation dans le cadre du groupe** : la sienne, ou pour une flèche
/// l'enveloppe de son tracé ancré — jamais la copie de ses bouts, qu'un glisser pouvait emporter
/// loin d'elle : le cadre devenait une zone de clic invisible (ANCRE-1).
fn boite_vue(input: &PickInput, a: &Annotation) -> AlignRect {
    let trace = match input.noeuds {
        Some(noeuds) => crate::arrow::enveloppe_with(a, noeuds),
        None => {
            crate::arrow::enveloppe_with(a, |id: &str| super::candidates::node_rect_of(input, id))
        }
    };
    trace.unwrap_or_else(|| a.bounds())
}

/// **Les poignées du groupe sous le curseur**, si la sélection forme un groupe — `None` sinon.
///
/// Le cadre se calcule sur **toute** la sélection : la collecte par l'index ne voit que les
/// nœuds proches du curseur, et un coin du groupe peut n'en toucher aucun.
pub(super) fn poignees_du_groupe(input: &PickInput) -> Option<Vec<PickCandidate>> {
    let groupe = emprise_du_groupe(input)?;
    let mut out = Vec::new();
    push_rect_handles(
        &mut out,
        PickOwner::Groupe,
        "groupe",
        usize::MAX,
        groupe,
        &POIGNEES_DU_GROUPE,
        input,
    );
    if let Some(slop) = handle_slop_world(input.scale, groupe.width, groupe.height) {
        let corps = Corps {
            centre: (
                groupe.left + groupe.width / 2.0,
                groupe.top + groupe.height / 2.0,
            ),
            taille: (groupe.width, groupe.height),
            rotation: 0.0,
        };
        push_rotation_band(
            &mut out,
            (PickOwner::Groupe, "groupe", usize::MAX),
            corps,
            input,
            slop,
        );
    }
    Some(out)
}

/// **Ce point tombe-t-il sur une prise de ce qui est choisi ?** Rien d'autre n'est mesuré : demander toute la pile sous un point
/// chercherait le tracé de chaque flèche qui passe là.
pub fn est_sur_une_prise(input: &PickInput) -> bool {
    let mut prises = Vec::new();
    collect_handles(input, &mut prises);
    !prises.is_empty()
}

/// Collecte les poignees sous le curseur. Utilisee aussi par `candidates`.
///
/// Une sélection de deux nœuds ou plus n'a que les poignées de son groupe.
pub(super) fn collect_handles(input: &PickInput, out: &mut Vec<PickCandidate>) {
    if let Some(du_groupe) = poignees_du_groupe(input) {
        out.extend(du_groupe);
        return;
    }
    if !input.selected_image_ids.is_empty() {
        for (z, img) in input.images.iter().enumerate() {
            if img.locked || !input.selected_image_ids.contains(&img.id) {
                continue;
            }
            push_image_handles(out, img, z, input);
        }
    }

    if !input.selected_annotation_ids.is_empty() {
        for (z, ann) in input.annotations.iter().enumerate() {
            if !input.selected_annotation_ids.contains(ann.id()) {
                continue;
            }
            if let Some((owner, rect, handles)) = annotation_handles(ann, input.noeuds) {
                push_rect_handles(out, owner, ann.id(), z, rect, handles, input);
            }
        }
    }

    if !input.selected_folder_ids.is_empty() {
        for (z, f) in input.folders.iter().enumerate() {
            if !input.selected_folder_ids.contains(&f.id) {
                continue;
            }
            let rect = AlignRect::new(f.x, f.y, f.width, f.height);
            push_rect_handles(out, PickOwner::Folder, &f.id, z, rect, &Handle::ALL, input);
        }
    }
}
