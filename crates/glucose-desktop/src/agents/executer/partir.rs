//! **AGENT-8 — ce que l'agent ne dit pas ne change pas** (fiche 98).
//!
//! Poser un nœud sous un identifiant qui existe déjà le met à jour (AGENT-4). La pose bâtissait
//! pourtant un nœud **neuf** et le mettait à la place de l'ancien : tout ce que l'appel ne
//! redisait pas retombait à vide. Recolorer une membrane effaçait son titre — et ses rideaux, son
//! mode, son ancrage dans le temps ; réécrire un texte effaçait la couleur, la taille de lettre ou
//! l'opérateur que l'humain y avait mis. Seuls l'appartenance et les domaines étaient gardés,
//! chacun par une ligne à lui (MEMB-8, fiche 88) : la règle était juste, mais partielle.
//!
//! Elle devient générale, et dans le bon sens : une mise à jour **part du nœud tel qu'il est**,
//! et l'outil n'y écrit que ce que l'appel nomme. Un champ qu'on ajoutera au modèle demain sera
//! gardé sans que personne ait à y penser — l'inverse d'une liste de champs à recopier.

use glucose_core::geometry::Rect;
use glucose_core::store::agents::Refus;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode, StickyOperator};

/// **Le nœud qu'une pose d'agent écrit** : celui qui porte déjà cet identifiant s'il est de la
/// même sorte — l'appel n'y changera que ce qu'il nomme —, sinon le neuf. Un nœud d'une autre
/// sorte part du neuf, et la pose le refusera (« autre sorte »).
pub(super) fn partir_de(s: &Store, board: &str, neuf: Annotation) -> Annotation {
    match s.project.annotation(board, neuf.id()) {
        Some(a) if std::mem::discriminant(a) == std::mem::discriminant(&neuf) => a.clone(),
        _ => neuf,
    }
}

/// **Un texte ou un post-it, mis à jour** : sa boîte et son texte. Le
/// reste — sa couleur (que l'appel pose ensuite par la loi du noyau, COULEUR-2), sa taille de
/// lettre, son opérateur, son fond, son miroir, son ancrage dans le temps — est celui du nœud.
pub(super) fn un_texte(s: &Store, board: &str, neuf: Annotation, boite: Rect) -> Annotation {
    let texte = neuf.own_text().unwrap_or_default();
    let mut ann = partir_de(s, board, neuf);
    if let Annotation::Text {
        x,
        y,
        width,
        height,
        text,
        cursor_pos,
        ..
    }
    | Annotation::Sticky {
        x,
        y,
        width,
        height,
        text,
        cursor_pos,
        ..
    } = &mut ann
    {
        (*x, *y) = (boite.left, boite.top);
        (*width, *height) = (Some(boite.width), Some(boite.height));
        // La place d'un curseur ne survit pas au texte qu'on réécrit.
        (*text, *cursor_pos) = (texte, None);
    }
    ann
}

/// **Une membrane, mise à jour** : sa boîte ; son titre et sa couleur, s'il les dit. Le reste —
/// son mode, ses rideaux, son miroir, son ancrage dans le temps — est celui du nœud.
pub(super) fn une_membrane(
    s: &Store,
    board: &str,
    id: &str,
    boite: Rect,
    (titre, couleur): (Option<&str>, Option<&str>),
) -> Annotation {
    let neuve = Annotation::membrane(id, boite.left, boite.top, boite.width, boite.height);
    let mut ann = partir_de(s, board, neuve);
    if let Annotation::Membrane {
        x,
        y,
        width,
        height,
        text,
        color,
        ..
    } = &mut ann
    {
        (*x, *y, *width, *height) = (boite.left, boite.top, boite.width, boite.height);
        if let Some(t) = titre {
            *text = Some(t.to_string());
        }
        if let Some(c) = couleur {
            *color = Some(c.to_string());
        }
    }
    ann
}

/// **OPERATEUR-2 — ce que l'appel dit de l'opérateur** (fiche 98) : rien (`None`), aucun
/// (`Some(None)`), ou l'un des quatre, par l'identifiant du clavier (`et`, `ou`, `mais`,
/// `parce-que`). Un autre mot est refusé, en disant les mots permis.
pub(super) fn operateur_dit(mot: Option<&str>) -> Result<Option<Option<StickyOperator>>, String> {
    match mot {
        None => Ok(None),
        Some("aucun") => Ok(Some(None)),
        Some(m) => StickyOperator::de_l_id(m)
            .map(|o| Some(Some(o)))
            .ok_or_else(|| {
                format!("« {m} » n'est pas un opérateur : et, ou, mais, parce-que, ou aucun")
            }),
    }
}

/// **Pose l'opérateur que l'appel dit**, par la loi du noyau (la pilule à la taille de son mot),
/// dans le geste de la pose ; rend la boîte du nœud tel qu'il est posé. Un opérateur fait de
/// l'appel un post-it : sur un texte existant, la pose est déjà refusée (« autre sorte ») ;
/// « aucun » sur un texte ne change rien.
pub(super) fn l_operateur(
    s: &mut Store,
    board: &str,
    id: &str,
    operateur: Option<Option<StickyOperator>>,
) -> Result<Rect, Refus> {
    if let Some(voulu) = operateur {
        s.poser_l_operateur(board, &[id.to_string()], voulu);
    }
    Ok(s.project
        .annotation(board, id)
        .map_or(Rect::ZERO, Annotation::bounds))
}

/// Ce que dit déjà ce nœud, et s'il est un post-it ; rien si ce n'est ni un texte ni un post-it.
pub(super) fn ce_qu_il_dit(s: &Store, board: &str, id: &str) -> Option<(String, bool)> {
    match s.project.annotation(board, id)? {
        Annotation::Text { text, .. } => Some((text.clone(), false)),
        Annotation::Sticky { text, .. } => Some((text.clone(), true)),
        _ => None,
    }
}

/// Le mode que l'appel demande pour une membrane. Aucune ne redevient classique, sous la main non plus.
pub(super) fn mode_dit(mot: Option<&str>) -> Result<Option<MembraneMode>, String> {
    match mot {
        None => Ok(None),
        Some("minimisee") => Ok(Some(MembraneMode::Minimized)),
        Some("etiree") => Ok(Some(MembraneMode::Stretched)),
        Some(m) => Err(format!("« {m} » n'est pas un mode : minimisee, ou etiree")),
    }
}

/// **Change le mode d'une membrane, comme les languettes de l'humain** : étirée, elle grandit aussitôt pour contenir ce
/// qu'elle porte, et pousse ce qu'elle rencontre.
pub(super) fn le_mode(s: &mut Store, board: &str, id: &str, mode: Option<MembraneMode>) {
    // Le seul refus du noyau est « classique », qu'aucun mot ne demande.
    if mode.is_some_and(|m| s.changer_le_mode(id, m).is_ok()) {
        s.etirer_pour_contenir(board, id, &mut Vec::new());
    }
}
