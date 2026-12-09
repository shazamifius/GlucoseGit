//! **Le contenu des membranes minimisées, dessiné à leur échelle** (fiche 278, tranche 3).
//!
//! Le noyau dit quelle minimisée porte chaque nœud et la vue qu'elle lui prête
//! ([`glucose_core::membrane_reduite`]) ; ici, le cadrage d'une image en tire ses **sous-vues** :
//! la vue de la scène perd le contenu des minimisées, et chaque minimisée visible reçoit sa
//! propre vue — celle de l'écran composée de son échelle — et ses seuls rangs. Les passes ne le
//! savent pas : elles dessinent ce qu'on leur donne avec la vue qu'on leur donne, comme elles le
//! font pour une tuile.
//!
//! Le clic lit la même carte, pour viser ce qu'il voit.

use crate::params::ViewPass;
use glucose_core::membrane_reduite::{carte_des_reductions_figee, CarteDesReductions, Reduction};
use glucose_core::store::Store;
use glucose_core::types::Viewport;

/// Une vue prêtée par une minimisée : l'écran, composé de son échelle, et ce qu'elle porte.
#[derive(Debug, Clone, PartialEq)]
pub struct SousVue {
    pub vp: Viewport,
    pub rangs: Vec<u32>,
    /// La réduction qui la prête : ce qu'elle porte en `p` se voit en `decalage + echelle · p`.
    pub decalage: (f64, f64),
    pub echelle: f64,
    /// Son rang dans la carte des réductions.
    pub cadre: u32,
}

impl SousVue {
    /// Une autre vue de l'écran — celle du repos d'un mouvement —, composée de la même réduction.
    pub fn composer(&self, vp: &Viewport) -> Viewport {
        composee(vp, self.decalage, self.echelle)
    }
}

/// La carte des réductions telle que le rendu la tient, et l'état qui l'a produite.
#[derive(Debug, Default)]
pub struct ReduitesDuRendu {
    /// (tableau, membrane focalisée, version du document).
    cle: Option<(String, Option<String>, u64, bool)>,
    carte: Option<CarteDesReductions>,
    /// Les sous-vues de l'image en cours, du dernier cadrage.
    pub sous_vues: Vec<SousVue>,
}

impl ReduitesDuRendu {
    /// La carte de l'état présent, recalculée seulement si le tableau, le focus ou le document
    /// ont changé.
    pub fn regler(
        &mut self,
        (store, board): (&Store, Option<&glucose_core::types::Board>),
        focus: Option<&str>,
    ) {
        let tableau = board.map_or("", |b| b.id.as_str());
        let a_jour = self.cle.as_ref().is_some_and(|(t, f, v, g)| {
            t == tableau
                && f.as_deref() == focus
                && *v == store.version
                && *g == store.k_fige.is_some()
        });
        if a_jour {
            return;
        }
        self.carte =
            board.and_then(|b| carte_des_reductions_figee(b, focus, store.k_fige.as_ref()));
        self.cle = Some((
            tableau.to_string(),
            focus.map(str::to_string),
            store.version,
            store.k_fige.is_some(),
        ));
    }

    /// Oublie la carte : le prochain cadrage la refait. Un dépôt écrit en plein glisser ne fait pas
    /// avancer la version du document (le geste n'est pas clos) ; la clé ne le verrait pas.
    pub fn invalider(&mut self) {
        self.cle = None;
    }

    pub fn carte(&self) -> Option<&CarteDesReductions> {
        self.carte.as_ref()
    }

    /// La réduction qui porte ce nœud, s'il est dans une minimisée.
    pub fn de(&self, id: &str) -> Option<&Reduction> {
        self.carte.as_ref()?.de(id)
    }

    /// **Le point vrai que la main vise dans ce nœud** : sous `p` du monde dessiné, le point de son
    /// contenu, s'il est dans une minimisée — `p` lui-même sinon. La seule conversion des gestes qui
    /// le touchent (écrire, ses poignées) : ils raisonnent ensuite à sa place vraie.
    pub fn sous(&self, id: &str, p: (f64, f64)) -> (f64, f64) {
        self.de(id).map_or(p, |r| r.depuis_le_monde(p))
    }

    /// **Où se voit, dans le monde, la boîte `r` de ce nœud** : à l'échelle de sa minimisée, s'il
    /// est dans une — `r` elle-même sinon. L'inverse de [`Self::sous`].
    pub fn montree(
        &self,
        id: &str,
        r: glucose_core::geometry::Rect,
    ) -> glucose_core::geometry::Rect {
        boite_dessinee(self.carte(), id, r)
    }

    /// Retire de la vue de la scène ce qu'une minimisée porte.
    pub fn retirer_le_reduit(&self, rangs: &mut Vec<u32>) {
        if let Some(c) = &self.carte {
            rangs.retain(|&r| c.par_rang.get(r as usize).copied().flatten().is_none());
        }
    }
}

/// **La boîte dessinée d'un nœud — l'unique définition** (décision du chef, 09/12, fiche 278) : là
/// où l'œil la voit, à l'échelle de sa minimisée s'il est dans une, sa boîte vraie sinon. Ctrl+F,
/// l'écriture, le cadre du groupe et tous les lecteurs de la liste de la fiche 278 passent par
/// elle : ni copie, ni formule refaite ailleurs.
pub fn boite_dessinee(
    carte: Option<&CarteDesReductions>,
    id: &str,
    r: glucose_core::geometry::Rect,
) -> glucose_core::geometry::Rect {
    carte
        .and_then(|c| c.de(id))
        .map_or(r, |x| x.boite_vers_le_monde(r))
}

/// **Le cadre du groupe, tel qu'on le voit** : l'emprise des boîtes dessinées de la sélection
/// (deux nœuds ou plus), `None` sinon. Sans nœud réduit, c'est le cadre du noyau, qui ne sait rien
/// du rendu ; avec un, le bureau le refait **par `boite_dessinee`** — un mélange englobe les
/// boîtes que l'œil voit. Le second rend si ce cadre s'attrape : seulement quand rien n'y est réduit
/// (ses poignées vivent à la place vraie, un coin dessiné qu'aucune souris n'atteindrait serait
/// un mensonge — loi L4).
pub fn emprise_du_groupe_dessinee(
    store: &Store,
    carte: Option<&CarteDesReductions>,
) -> Option<(glucose_core::geometry::Rect, bool)> {
    let board = store.active_board()?;
    // Le cas de presque tous les gestes — aucune minimisée, ou rien de réduit dans la sélection — ne
    // parcourt pas le tableau : le cadre du noyau, gardé d'une image à l'autre, répond.
    let touche = carte.is_some_and(|c| {
        !c.par_id.is_empty()
            && [
                &store.selected_image_ids,
                &store.selected_annotation_ids,
                &store.selected_folder_ids,
            ]
            .iter()
            .any(|choix| choix.iter().any(|id| c.par_id.contains_key(id.as_str())))
    });
    if !touche {
        return store
            .emprise_du_groupe(&board.id)
            .map(|cadre| (cadre, true));
    }
    let noeuds = store.boites_du_groupe(&board.id);
    let boites: Vec<_> = noeuds
        .iter()
        .map(|(id, r)| boite_dessinee(carte, id, *r))
        .collect();
    if boites.len() < 2 {
        return None;
    }
    glucose_core::smart_align::union_rect(&boites).map(|cadre| (cadre, false))
}

/// La passe d'une sous-vue : celle de la scène, avec sa vue et ses rangs.
pub fn passe_de<'a>(pass: ViewPass<'a>, sv: &'a SousVue) -> ViewPass<'a> {
    ViewPass {
        vp: sv.vp,
        visibles: &sv.rangs,
        vues: &[],
        // Ses flèches lisent leurs bouts depuis son contenu.
        contournement: pass.contournement.map(|c| c.dans_le_cadre(sv.cadre)),
        ..pass
    }
}

/// La vue de l'écran, composée d'une réduction : ce qu'elle porte en `p` se voit en
/// `decalage + echelle · p`, puis l'écran fait le reste.
fn composee(vp: &Viewport, decalage: (f64, f64), echelle: f64) -> Viewport {
    Viewport {
        x: vp.x + decalage.0 * vp.scale,
        y: vp.y + decalage.1 * vp.scale,
        scale: vp.scale * echelle,
    }
}

impl super::Renderer {
    /// **Les sous-vues de cette image** : pour chaque minimisée, ce qu'elle porte dans la fenêtre
    /// `rect` (en coordonnées du monde), cherché dans l'index par sa vue défaite.
    pub(super) fn decouper_les_reduites(
        &mut self,
        store: &Store,
        vp: &Viewport,
        (rect, marge): ((f64, f64, f64, f64), f64),
    ) -> Vec<SousVue> {
        self.reduites
            .regler((store, self.cible(store)), self.focus.membrane());
        let Some(carte) = self.reduites.carte.take() else {
            return Vec::new();
        };
        let mut sous_vues = Vec::new();
        for (i, r) in carte.reductions.iter().enumerate() {
            // Son contenu tient dans sa boîte : la fenêtre n'en voit que ce qu'elle en croise —
            // rien, pour une minimisée hors de l'écran.
            let b = &r.boite;
            let vue = (rect.0.max(b.left - marge), rect.1.max(b.top - marge));
            let fin = (
                rect.2.min(b.right() + marge),
                rect.3.min(b.bottom() + marge),
            );
            if vue.0 >= fin.0 || vue.1 >= fin.1 {
                continue;
            }
            let (x0, y0) = r.depuis_le_monde(vue);
            let (x1, y1) = r.depuis_le_monde(fin);
            let mut rangs = self.visibles_du_present(store, (x0, y0, x1, y1), marge / r.echelle);
            self.focus.filtrer(&mut rangs);
            let porte = |&rg: &u32| carte.par_rang.get(rg as usize).copied().flatten();
            rangs.retain(|rg| porte(rg) == Some(i as u32));
            if !rangs.is_empty() {
                sous_vues.push(SousVue {
                    vp: composee(vp, r.decalage, r.echelle),
                    rangs,
                    decalage: r.decalage,
                    echelle: r.echelle,
                    cadre: i as u32,
                });
            }
        }
        self.reduites.carte = Some(carte);
        sous_vues
    }
}

#[cfg(test)]
#[path = "reduites_tests.rs"]
pub(crate) mod tests;
