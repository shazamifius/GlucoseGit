//! **Ce que montre chaque texte d'un tableau, pour ce qui le décrit ou le sort** (🐞 203, fiche 442 ;
//! 🐞 204, fiche 444) : la hauteur du dessin ([`hauteur_montree`]), et non celle du document, qui
//! n'est qu'un plancher. Une seule mesure, trois lecteurs : la porte des agents, l'export (image,
//! page web, planches, ombre du glisser) et la carte de la copie de secours.

use super::boite_montree;
use crate::renderer::{Renderer, TextEditSession};
use glucose_core::geometry::Rect;
use glucose_core::store::pousser::{hauteur_montree, murs_du_tableau, plafond_de_page};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, Project};
use std::borrow::Cow;
use std::collections::HashMap;

impl Renderer {
    /// **Les hauteurs que montrent les textes de `tableau`**, pour ceux seulement qui ne montrent
    /// pas leur boîte. Celui qu'on écrit se mesure sur sa saisie ; les autres, par leur hauteur
    /// retenue ([`super::MisesEnPage::besoin`]).
    pub(crate) fn hauteurs_montrees(
        &self,
        tableau: &Board,
        edition: Option<&TextEditSession>,
    ) -> HashMap<String, f64> {
        let polices @ (typo, math, memoire) = (&self.typography, &self.math, &self.mises_en_page);
        let murs = murs_du_tableau(tableau);
        (tableau.annotations_avec_rang())
            .filter_map(|(_, a)| {
                let Annotation::Text { text, .. } = a else {
                    return None;
                };
                let ecrite = a.rect()?;
                let montree = match edition.filter(|e| e.ann_id == a.id()) {
                    Some(_) => boite_montree(polices, a, edition, &murs)?.height,
                    None => {
                        let besoin = memoire.besoin((typo, math), a.id(), text, ecrite.width);
                        hauteur_montree(ecrite, besoin, &murs)
                    }
                };
                (montree != ecrite.height).then(|| (a.id().to_string(), montree))
            })
            .collect()
    }

    /// La hauteur que demande ce texte, comme on le lit ; `None` si ce n'est pas un texte.
    pub(crate) fn besoin_d_un_texte(&self, texte: &Annotation) -> Option<f64> {
        let Annotation::Text { text, .. } = texte else {
            return None;
        };
        let polices = (&self.typography, &self.math);
        let largeur = texte.rect()?.width;
        Some((self.mises_en_page).besoin(polices, texte.id(), text, largeur))
    }

    /// **Ce texte est-il plus long que sa page ?** Il y défile alors.
    pub(crate) fn defile_en_page(&self, texte: &Annotation) -> bool {
        let boite = texte.rect().unwrap_or(Rect::ZERO);
        (self.besoin_d_un_texte(texte)).is_some_and(|besoin| besoin > plafond_de_page(boite))
    }

    /// **La copie d'un document pour un export, ses textes à la hauteur qu'ils y montrent** : la
    /// hauteur s'écrit dans la copie, que l'on jette ensuite ; le document n'est jamais touché. Le
    /// cadre, l'index qui choisit ce qu'une bande dessine et les flèches lisent alors tous la même
    /// boîte. Les murs sont ceux de la copie : une photo qui n'est pas exportée n'arrête plus rien.
    pub(crate) fn telle_que_montree(&self, mut copie: Store) -> Store {
        if let Some(tableau) = copie.active_board_mut() {
            let montrees = self.hauteurs_montrees(tableau, None);
            tableau.poser_les_hauteurs(&montrees);
        }
        copie
    }

    /// **Tout le document, ses textes à la hauteur qu'ils montrent** — lui-même quand chacun montre
    /// déjà sa boîte.
    pub(crate) fn projet_tel_que_montre<'a>(&self, projet: &'a Project) -> Cow<'a, Project> {
        projet.avec_les_hauteurs(|tableau| self.hauteurs_montrees(tableau, None))
    }
}

/// **Le cadre `region`, descendu jusqu'au bas de ce que montre `copie`** : son coin ne bouge pas,
/// la main tient les nœuds là (l'ombre du glisser).
pub(crate) fn descendu_jusqu_au_montre(region: Rect, copie: &Store) -> Rect {
    let textes = copie.active_board().and_then(Board::bas_des_textes);
    let bas = textes.map_or(region.bottom(), |b| b.max(region.bottom()));
    Rect {
        height: bas - region.top,
        ..region
    }
}
