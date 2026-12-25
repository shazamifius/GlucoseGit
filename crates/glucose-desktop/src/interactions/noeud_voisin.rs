//! **D'UN NŒUD À L'AUTRE, AU CLAVIER** (fiche 538) : `Tab` choisit le nœud suivant, `Maj+Tab` le
//! précédent, dans l'ordre de l'arbre des membranes ([`Store::noeud_voisin`]). Rien ne s'écrit dans
//! le document : c'est un choix, comme un clic.
//!
//! **Son anneau est celui de la sélection**, et il se voit : la vue ne bouge pas tant que le nœud
//! est tout entier à l'écran et assez grand pour porter ses poignées (POIGNEE-1) ; sinon elle vole
//! jusqu'à lui. Elle garde son échelle — celui qui a grossi l'image pour lire ne la perd pas —, sauf
//! si le nœud n'y tient pas, ou s'il y est trop petit : il se montre alors à sa taille de lecture.
//!
//! **Des appuis plus vifs que le vol** : c'est là où la vue va qui compte, pas là où elle est.
//!
//! [`Store::noeud_voisin`]: glucose_core::store::Store::noeud_voisin

use super::vol::{ecart_max_en_pixels, vue_a};
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::hit_priority::handle_side_px;
use glucose_core::membrane_focus::ScreenSize;
use glucose_core::store::arbre::{NoeudLu, SorteDeLigne};
use glucose_core::store::Voisine;
use glucose_core::types::Viewport;

/// Un pas d'un nœud à l'autre : lequel choisir, et où la vue doit aller pour qu'il se voie.
struct Pas {
    id: String,
    sorte: SorteDeLigne,
    vue: Option<Viewport>,
}

/// **Ce que l'écran montrera** : la vue où l'on va, ou celle où l'on est.
struct Cadre {
    vue: Viewport,
    ecran: ScreenSize,
    bandeau: f64,
    /// Pixels physiques par pixel logique (DPI-1).
    densite: f64,
}

impl Cadre {
    /// **L'anneau de ce nœud se voit-il ?** Oui tant que le nœud porte ses poignées ; et toujours à
    /// la taille de lecture ou au-dessus, où l'on ne grossit plus pour montrer.
    fn anneau_visible(&self, boite: Rect) -> bool {
        let vue = self.vue.boite_a_l_ecran(boite);
        let petit_cote = vue.width.abs().min(vue.height.abs()) / self.densite;
        self.vue.scale >= 1.0 || handle_side_px(petit_cote).is_some()
    }

    /// Tout entier sous le bandeau, son anneau visible : la vue n'a pas à bouger.
    fn montre(&self, boite: Rect) -> bool {
        let hauteur = self.ecran.height - self.bandeau;
        let canevas = Rect::new(0.0, self.bandeau, self.ecran.width, hauteur);
        canevas.contains_rect(self.vue.boite_a_l_ecran(boite)) && self.anneau_visible(boite)
    }

    /// La vue centrée sur `emprise` qui montrera ce nœud.
    fn vue_vers(&self, boite: Rect, emprise: Rect) -> Viewport {
        let echelle = if self.anneau_visible(boite) {
            self.vue.scale
        } else {
            1.0
        };
        vue_a(emprise, echelle, self.ecran, self.bandeau)
    }
}

impl GlucoseApp {
    /// **Y a-t-il un nœud où aller ?** (APPLIQUE-1) Pas sur un tableau vide, ni quand le seul nœud
    /// est déjà choisi sous les yeux, ni pendant qu'un geste est ouvert : la main tient ce qu'elle a
    /// choisi.
    pub(crate) fn peut_aller_au_voisin(&self, vers: Voisine) -> bool {
        self.pas_vers(vers).is_some()
    }

    /// **Va au nœud voisin** : il devient le seul choisi, et la vue le suit s'il ne se voyait pas —
    /// d'un coup, sans vol, quand le système demande moins de mouvement.
    pub(crate) fn aller_au_voisin(&mut self, vers: Voisine) {
        let Some(pas) = self.pas_vers(vers) else {
            return;
        };
        self.choisir_la_ligne(pas.id, pas.sorte);
        self.porter_la_vue(pas.vue);
        self.sonder();
    }

    /// **Montre ce nœud du tableau actif** : la vue ne bouge que s'il ne se voyait pas.
    pub(crate) fn montrer_ce_noeud(&mut self, id: &str) {
        let Some(boite) = self.emprise_vue(id) else {
            return;
        };
        self.porter_la_vue(self.vue_qui_montre(&self.cadre_montre(), id, boite));
        self.sonder();
    }

    fn porter_la_vue(&mut self, vue: Option<Viewport>) {
        match vue {
            Some(vue) if self.renderer.magasin.mouvement_reduit() => self.vol.arriver(vue),
            Some(vue) => self.vol.voler_vers(vue),
            None => {}
        }
    }

    fn cadre_montre(&self) -> Cadre {
        let (ecran, bandeau) = self.ecran_du_vol();
        Cadre {
            vue: self.vol.cible().unwrap_or_else(|| self.store.viewport()),
            ecran,
            bandeau,
            densite: f64::from(self.ui.scale()),
        }
    }

    /// Où aller pour voir ce nœud ; nulle part s'il se voit déjà, ou si c'est déjà sa meilleure vue.
    fn vue_qui_montre(&self, cadre: &Cadre, id: &str, boite: Rect) -> Option<Viewport> {
        if cadre.montre(boite) {
            return None;
        }
        let emprise = self.emprise_vue(id).unwrap_or(boite);
        let cible = cadre.vue_vers(boite, emprise);
        (ecart_max_en_pixels(cadre.vue, cible, cadre.ecran) >= 0.5).then_some(cible)
    }

    fn pas_vers(&self, vers: Voisine) -> Option<Pas> {
        if self.store.in_live_edit() {
            return None;
        }
        let cadre = self.cadre_montre();
        // Un nœud d'une minimisée se voit dans sa boîte (fiche 278).
        let montree = |n: &NoeudLu<'_>| self.renderer.reduites.montree(n.id, n.boite);
        let voisin = self
            .store
            .noeud_voisin(vers, |n| cadre.montre(montree(n)))?;
        let boite = montree(&voisin);
        let vue = self.vue_qui_montre(&cadre, voisin.id, boite);
        let deja = self.store.compte_de_la_selection() == 1 && self.store.est_choisi(voisin.id);
        (!deja || vue.is_some()).then(|| Pas {
            id: voisin.id.to_string(),
            sorte: voisin.sorte,
            vue,
        })
    }
}

#[cfg(test)]
mod tests;
