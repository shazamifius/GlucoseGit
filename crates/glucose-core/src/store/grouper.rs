//! **GROUPER-1 — grouper la sélection dans une membrane neuve** (fiche 98).
//!
//! La spécification d'origine l'annonçait (« Grouper dans une nouvelle membrane », au menu du clic
//! droit) ; Glucose Tauri ne l'a jamais écrit, et le menu de Glucose Rust le taisait faute de
//! geste. C'est pourtant le geste qui fait une région : choisir des nœuds, les entourer, nommer.
//!
//! # La loi
//!
//! * **Le cadre** est celui qu'un agent obtient en posant « dans » une membrane (MEMB-7) : la boîte
//!   de ce qui est choisi, un écart autour, et la place d'un titre au-dessus — une seule loi
//!   ([`Store::cadre_autour`]).
//! * **Les racines de la sélection** entrent dans la membrane neuve ; ce qu'une membrane choisie
//!   contient la suit sans changer d'appartenance (on emballe un pays avec ses villes).
//! * **La membrane neuve naît dans la plus proche membrane qui contient toutes les racines** — leur
//!   ancêtre commun —, qui grandit s'il le faut, ses parentes avec elle (MEMB-7). Sans ancêtre
//!   commun, elle est à la racine du tableau.
//! * **Ce que son cadre entoure sans avoir été choisi y entre aussi** — la plus petite membrane qui
//!   contient son centre, la loi du dépôt et de l'outil membrane ([`Store::adopter_ce_qu_elle_entoure`]) :
//!   demande du 27/11, « la position est le seul facteur » (fiche 187).
//! * Elle est choisie, et rien d'autre ne bouge. L'appelant en fait **un** geste.

use super::membranes::Accueil;
use super::Store;
use crate::geometry::Rect;
use crate::membrane_space::MembershipChange;
use crate::types::{Annotation, Board};

impl Store {
    /// **Le cadre d'une membrane qui contient `boite`** : la marge de membrane, une seule, des
    /// quatre côtés (fiche 315 ; le titre se dessine au-dessus du cadre). La loi de MEMB-7 et de
    /// GROUPER-1.
    pub(super) fn cadre_autour(boite: Rect) -> Rect {
        let m = crate::membrane_space::MARGE_DE_MEMBRANE;
        Rect::new(
            boite.left - m,
            boite.top - m,
            boite.width + 2.0 * m,
            boite.height + 2.0 * m,
        )
    }

    /// **Groupe la sélection dans une membrane neuve** ; rend son identifiant, ou rien si rien de
    /// ce qui est choisi n'a de boîte (une flèche seule, un dossier, rien).
    pub fn grouper_dans_une_membrane(&mut self) -> Option<String> {
        let board_id = self.project.active_board_id.clone();
        let choisis = self.choisis_a_grouper();
        self.grouper(&board_id, &choisis)
    }

    /// **APPLIQUE-1 : la sélection se grouperait-elle ?** L'une de ses racines au moins a une boîte
    /// — ce que [`Self::grouper`] demande : la palette, le menu et la barre d'action n'offrent
    /// « Grouper » que là où il fait quelque chose.
    ///
    /// Sans remonter les ancêtres : un nœud choisi qui a une boîte est une racine, ou il est sous
    /// une membrane choisie, qui en a une. La barre le demande à chaque image, et une remontée par
    /// nœud choisi coûterait mille parcours du tableau pour mille photos (fiche 666).
    pub fn peut_grouper_la_selection(&self) -> bool {
        let Some(board) = self.active_board() else {
            return false;
        };
        (board.images.iter()).any(|i| self.selected_image_ids.contains(&i.id))
            || (board.annotations.iter())
                .any(|a| a.rect().is_some() && self.selected_annotation_ids.contains(a.id()))
    }

    /// Ce que l'humain a choisi, nœuds et images : ce que `Ctrl+G` groupe.
    fn choisis_a_grouper(&self) -> Vec<String> {
        self.selected_image_ids
            .iter()
            .chain(&self.selected_annotation_ids)
            .cloned()
            .collect()
    }

    /// **Groupe ces nœuds de ce tableau dans une membrane neuve**, par la loi plus haut — la
    /// sélection de l'humain, ou ce qu'un agent nomme (`glucose_grouper`). Rend son identifiant,
    /// ou rien si aucun n'a de boîte.
    pub fn grouper(&mut self, board_id: &str, ids: &[String]) -> Option<String> {
        let board = self.project.boards.iter().find(|b| b.id == board_id)?;
        let racines = racines(board, ids);
        let boite = boite_du_groupe(board, &racines)?;
        let parent = ancetre_commun(board, &racines);
        let cadre = Self::cadre_autour(boite);
        let id = self.generate_id("membrane");
        let mut membrane =
            Annotation::membrane(&id, cadre.left, cadre.top, cadre.width, cadre.height);
        membrane.set_membrane_id(parent.clone());
        // Le cadre vient des places vraies de ses nœuds : il est déjà dans leur espace (🐞 341).
        self.faire_naitre_l_annotation(board_id, membrane, Accueil::Dit);
        let changements: Vec<MembershipChange> = racines
            .into_iter()
            .map(|r| MembershipChange {
                id: r,
                membrane_id: Some(id.clone()),
            })
            .collect();
        self.poser_les_appartenances(board_id, &changements);
        if let Some(p) = parent {
            // Une membrane qui grandit fait grandir les siennes (MEMB-7).
            self.faire_grandir(board_id, &p, cadre);
        }
        // **Ce que son cadre entoure sans qu'on l'ait choisi y entre** (fiche 187) : dedans pour
        // l'œil, il l'est pour l'IA — la loi de l'outil membrane, celle du dépôt (son centre).
        self.adopter_ce_qu_elle_entoure(board_id, &id);
        Some(id)
    }
}

impl Store {
    /// **GROUPER-1 pour un agent** (`glucose_grouper`) : chaque identifiant doit nommer un nœud de
    /// ce tableau — sinon le refus le nomme —, et l'un d'eux au moins avoir une boîte.
    pub fn grouper_pour_un_agent(
        &mut self,
        board_id: &str,
        ids: &[String],
    ) -> Result<String, super::agents::Refus> {
        for id in ids {
            self.boite_d_un_noeud(board_id, id)?;
        }
        self.grouper(board_id, ids)
            .ok_or(super::agents::Refus::RienAGrouper)
    }
}

/// La membrane d'un nœud de ce tableau, s'il en a une.
pub(super) fn membrane_de<'a>(board: &'a Board, id: &str) -> Option<&'a str> {
    if let Some(i) = board.images.iter().find(|i| i.id == id) {
        return i.membrane_id.as_deref();
    }
    board
        .annotations
        .iter()
        .find(|a| a.id() == id)
        .and_then(Annotation::membrane_id)
}

/// La chaîne des membranes qui contiennent `id`, de la plus proche à la plus lointaine. Une
/// appartenance en boucle (un document abîmé) s'arrête au premier retour.
fn ancetres<'a>(board: &'a Board, id: &str) -> Vec<&'a str> {
    let mut chaine: Vec<&'a str> = Vec::new();
    let mut courant = membrane_de(board, id);
    while let Some(m) = courant.filter(|m| !chaine.contains(m) && *m != id) {
        chaine.push(m);
        courant = membrane_de(board, m);
    }
    chaine
}

/// **Les racines de la sélection** : ce qui est choisi sans qu'une de ses membranes le soit.
pub(super) fn racines(board: &Board, choisis: &[String]) -> Vec<String> {
    choisis
        .iter()
        .filter(|id| {
            !ancetres(board, id)
                .iter()
                .any(|m| choisis.iter().any(|c| c == m))
        })
        .cloned()
        .collect()
}

/// **La plus proche membrane qui contient toutes les racines**, ou aucune.
fn ancetre_commun(board: &Board, racines: &[String]) -> Option<String> {
    let (premiere, autres) = racines.split_first()?;
    ancetres(board, premiere)
        .into_iter()
        .find(|m| autres.iter().all(|r| ancetres(board, r).contains(m)))
        .map(str::to_string)
}

/// **La boîte de ces racines** : l'union de celles qui en ont une, ou rien si aucune n'en a (une
/// flèche seule, un dossier, rien) — la loi qui dit si un groupe se fait (APPLIQUE-1).
pub(super) fn boite_du_groupe(board: &Board, racines: &[String]) -> Option<Rect> {
    racines
        .iter()
        .filter_map(|id| boite_de(board, id))
        .reduce(|a, b| a.union(b))
}

/// **Ce que l'œil voit d'un nœud de ce tableau** — sa boîte, et le titre d'une membrane (🐞 93) :
/// la loi du cadre se mesure sur elle. Une flèche n'en a pas.
fn boite_de(board: &Board, id: &str) -> Option<Rect> {
    if let Some(i) = board.images.iter().find(|i| i.id == id) {
        return Some(i.rect());
    }
    let a = board.annotations.iter().find(|a| a.id() == id)?;
    a.rect().map(|_| a.encre())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod singe_tests;
