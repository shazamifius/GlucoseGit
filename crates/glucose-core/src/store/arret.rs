//! **La membrane arrêtée par un mur** (l'avertissement ; fiches 314 et 315 :
//! l'étirée, puis toute membrane qui grandit). Une membrane grandit pour contenir son contenu, mais
//! **bute sur une photo verrouillée** comme la poignée (🐞 78) : elle ne passe jamais par-dessus. Arrêtée, elle le dit — et dit **quel** mur
//! ([`Store::membranes_arretees`]) ; l'écran l'entoure. Quand plus rien ne l'arrête (la photo
//! déverrouillée, déplacée, effacée, ou le voisin qui gênait), elle **finit de grandir, dans un geste
//! à part** ([`Store::geste_ecrit`]) : un Ctrl+Z du déverrouillage ne défait pas, sans que
//! personne ne comprenne pourquoi, l'étirement qui l'a suivi.

use super::cadre::marge_du_cadre;
use super::Store;
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::types::Annotation;
use std::collections::HashMap;

/// Une étirée qui ne contient pas son contenu, et les photos verrouillées qui l'en empêchent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arret {
    pub membrane: String,
    pub murs: Vec<String>,
}

impl Store {
    /// **Les membranes du tableau plus petites que leur contenu et sa marge**, en un seul passage
    /// sur ses nœuds (la même mesure que `boite_qui_contient`, pour toutes à la fois).
    fn membranes_trop_courtes(&self, board_id: &str) -> Vec<String> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        // Toute membrane qui grandit pour contenir (fiche 315) : celles qui ont une marge.
        let mut membranes: HashMap<&str, (Rect, f64, f64)> = (b.annotations.iter())
            .filter(|a| matches!(a, Annotation::Membrane { mode, .. } if marge_du_cadre(*mode).is_some()))
            .filter_map(|a| Some((a.id(), (a.rect()?, f64::MIN, f64::MIN))))
            .collect();
        if membranes.is_empty() {
            return Vec::new();
        }
        let annotations =
            (b.annotations.iter()).filter_map(|a| Some((a.membrane_id()?, a.rect()?)));
        let images = (b.images.iter()).filter_map(|i| Some((i.membrane_id.as_deref()?, i.rect())));
        for (m, r) in annotations.chain(images) {
            if let Some((_, droite, bas)) = membranes.get_mut(m) {
                (*droite, *bas) = (droite.max(r.right()), bas.max(r.bottom()));
            }
        }
        let mut trop_courtes: Vec<String> = (membranes.into_iter())
            .filter(|(_, (boite, droite, bas))| {
                boite.right() < droite + MARGE_DE_MEMBRANE
                    || boite.bottom() < bas + MARGE_DE_MEMBRANE
            })
            .map(|(id, _)| id.to_string())
            .collect();
        trop_courtes.sort_unstable();
        trop_courtes
    }

    /// **Les membranes arrêtées par un mur**, et lequel (l'avertissement) : l'étirée comme
    /// la classique (fiche 315 : même loi, même avertissement) ; ce que
    /// l'écran entoure. Vide sur un tableau sans membrane trop courte.
    pub fn membranes_arretees(&self, board_id: &str) -> Vec<Arret> {
        (self.membranes_trop_courtes(board_id).into_iter())
            .filter_map(|membrane| {
                let murs = self.murs_d_une_membrane(board_id, &membrane);
                (!murs.is_empty()).then_some(Arret { membrane, murs })
            })
            .collect()
    }

    /// Les étirées arrêtées de tous les tableaux, `(tableau, membrane)`.
    fn toutes_les_arretees(&self) -> Vec<(String, String)> {
        (self.project.boards.iter())
            .flat_map(|b| {
                (self.membranes_arretees(&b.id).into_iter()).map(|a| (b.id.clone(), a.membrane))
            })
            .collect()
    }

    /// **Retient les étirées arrêtées à cette version**, si ce n'est déjà fait : au début d'un geste
    /// (après un chargement, ou un geste venu d'ailleurs), et après un pas d'annulation.
    pub(super) fn retenir_les_arretees(&mut self) {
        if self
            .arretees
            .as_ref()
            .is_some_and(|(v, _)| *v == self.version)
        {
            return;
        }
        self.arretees = Some((self.version, self.toutes_les_arretees()));
    }

    /// **Les étirées que le geste vient de libérer finissent de grandir, dans un geste à part**
    /// (« l'étirée qui finit de grandir est un geste à part, avec son propre Ctrl+Z »).
    /// **Un événement, pas un état** : seule une étirée arrêtée avant le geste
    /// (`avant`) et libre après reprend — une croissance défaite par Ctrl+Z ne revient pas au geste
    /// suivant. Libre tout entière, jamais par bouts. Rend vrai si une boîte a changé.
    fn reprendre_les_arretees(&mut self, avant: &[(String, String)]) -> bool {
        let liberees: Vec<(String, String)> = (avant.iter())
            .filter(|(b, m)| self.boite_qui_contient(b, m).is_some())
            .filter(|(b, m)| self.murs_d_une_membrane(b, m).is_empty())
            .cloned()
            .collect();
        if liberees.is_empty() || self.journal.is_open() {
            return false;
        }
        self.journal.begin();
        let mut fait = false;
        for (board, membrane) in liberees {
            fait |= self.contenir(&board, &membrane, &mut Vec::new());
        }
        self.retirer_les_perimes();
        if self.journal.end() {
            self.bump_version();
        }
        fait
    }

    /// **Ce geste-ci n'aura pas de suite** : aucune membrane qu'il libère ne finit de grandir. Pour le
    /// geste d'une IA qui ne voit pas tout (ENCLOS-2) — la suite viendrait après son juge, et pousserait
    /// ce qu'elle ne voit pas. À dire dans le geste, une fois qu'il est sûr de s'écrire.
    pub(super) fn sans_suite(&mut self) {
        self.arretees = Some((self.version, Vec::new()));
        self.poussees.se_taire();
    }

    /// **Un geste vient de s'écrire** : la version avance, les étirées qu'il a libérées reprennent,
    /// et celles qui restent arrêtées sont retenues pour le geste suivant.
    pub(super) fn geste_ecrit(&mut self) {
        self.suivre_les_poussees();
        let avant = self.arretees.take().map(|(_, a)| a).unwrap_or_default();
        self.bump_version();
        self.reprendre_les_arretees(&avant);
        self.retenir_les_arretees();
    }
}

#[cfg(test)]
#[path = "arret_tests.rs"]
mod tests;
