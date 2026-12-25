//! **Un nœud naît là où on le voit** (🐞 341) : ce qui pose — un clic, un collage,
//! un dépôt, un doigt — dit un point du tableau tel qu'il se dessine. Sous une minimisée, ce point
//! n'est pas celui de son contenu : le texte posé y prenait la place du monde, et son échelle
//! l'envoyait ailleurs.
//!
//! Une seule conversion, par la carte même que le rendu dessine et que le clic défait : aucun outil
//! n'a la sienne.

use super::{boite_dessinee, carte_des_reductions, CarteDesReductions};
use crate::geometry::Rect;
use crate::membrane_space::trop_petite;
use crate::types::{Annotation, Board};

/// **Où naît un nœud** posé dans une membrane : elle, et sa boîte vraie, qui se voit exactement là
/// où il est posé.
#[derive(Debug, Clone, PartialEq)]
pub struct Naissance {
    pub membrane: String,
    pub boite: Rect,
}

/// **La membrane qui reçoit la boîte `vue`**, telle qu'elle se dessine quand on est entré dans
/// `focus` : la plus petite dont la boîte dessinée contient son centre — la loi du dépôt (MEMB-1).
/// Rien si elle naît dehors. `sauf` : le nœud lui-même — une membrane qui naît ne se reçoit pas, ni ne
/// tombe dans une de celles qui la nomment déjà, ni dans une plus petite qu'elle (🐞 342).
///
/// **De l'intérieur, on pose chez soi** : la membrane où l'on est entré passe avant celles qui la
/// contiennent, dont la boîte peut paraître plus petite que son cadre agrandi.
pub fn naissance(board: &Board, focus: Option<&str>, sauf: &str, vue: Rect) -> Option<Naissance> {
    let carte = carte_des_reductions(board, focus);
    let centre = vue.center();
    let recoit = |a: &Annotation| {
        let boite = boite_dessinee(carte.as_ref(), a.id(), a.rect()?);
        let dedans = (boite.left..=boite.right()).contains(&centre.x)
            && (boite.top..=boite.bottom()).contains(&centre.y);
        dedans.then_some(boite.width * boite.height)
    };
    let membranes = || {
        (board.annotations.iter())
            .filter(|a| matches!(a, Annotation::Membrane { .. }) && a.id() != sauf)
    };
    let chez_soi = focus.and_then(|f| membranes().find(|a| a.id() == f && recoit(a).is_some()));
    let tracee = board
        .annotation(sauf)
        .filter(|a| matches!(a, Annotation::Membrane { .. }));
    let sienne = tracee.map(|_| (vue.width * vue.height).abs());
    let autour = chez_soi.map_or_else(Vec::new, |f| ancetres(board, f));
    let (_, m) = membranes()
        .filter(|a| !autour.contains(&a.id()))
        .filter_map(|a| Some((recoit(a)?, a)))
        .filter(|(aire, _)| !trop_petite(aire.abs(), sienne))
        .filter(|(_, a)| !ancetres(board, a).contains(&sauf))
        .min_by(|(a, _), (b, _)| a.total_cmp(b))?;
    let dedans = carte.as_ref().and_then(|c| c.dedans(m.id()));
    Some(Naissance {
        membrane: m.id().to_string(),
        boite: dedans.map_or(vue, |r| r.boite_depuis_le_monde(vue)),
    })
}

/// **Le cadre de la minimisée où l'on est entré**, tel qu'on le voit de l'intérieur ; rien si l'on
/// n'est entré nulle part, ou dans une membrane ordinaire.
pub fn cadre_vu_du_dedans<'a>(board: &'a Board, focus: Option<&str>) -> Option<(&'a str, Rect)> {
    let carte = carte_des_reductions(board, Some(focus?))?;
    let (id, _) = carte.cadre_du_focus.as_ref()?;
    let m = board.annotation(id)?;
    Some((m.id(), boite_dessinee(Some(&carte), id, m.rect()?)))
}

/// **Ce que cette membrane contient se dessine-t-il à une autre échelle ?** Elle est minimisée, ou une
/// minimisée la porte : la place vraie d'un de ses nœuds n'est alors pas celle qu'on voit du tableau.
pub(crate) fn reduit_son_contenu(board: &Board, membrane: &str) -> bool {
    carte_des_reductions(board, None).is_some_and(|c| c.dedans(membrane).is_some())
}

/// Les membranes qui contiennent celle-ci, de proche en proche ; une boucle ne tourne pas.
fn ancetres<'a>(board: &'a Board, membrane: &'a Annotation) -> Vec<&'a str> {
    let mut vues: Vec<&str> = Vec::new();
    let mut ici = membrane.membrane_id();
    while let Some(id) = ici.filter(|id| !vues.contains(id) && *id != membrane.id()) {
        vues.push(id);
        ici = board.annotation(id).and_then(Annotation::membrane_id);
    }
    vues
}

impl CarteDesReductions {
    /// La réduction de ce que cette membrane **contient** : la sienne si elle est minimisée, sinon
    /// celle qui la porte.
    fn dedans(&self, membrane: &str) -> Option<&super::Reduction> {
        let sienne = self.reductions.iter().find(|r| r.membrane == membrane);
        sienne.or_else(|| self.de(membrane))
    }
}

#[cfg(test)]
#[path = "naissance_tests.rs"]
mod tests;
