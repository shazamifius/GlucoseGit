//! **MEMB-2 — le mode Focus**, du côté de l'application : n'avoir plus qu'une membrane.
//!
//! **FOCUS-1 (fiche 95) — on y entre par un geste choisi** : « Entrer dans la membrane », au menu
//! d'une membrane et à la palette — plus jamais en zoomant (demande du 8/11 : *« pas de LOD »*,
//! puis *« je préférais que ce soit un geste choisi »*). On en sort par `Échap`, « Sortir de la
//! membrane », ou en dézoomant et en s'éloignant, que le noyau décide
//! ([`glucose_core::membrane_focus`]), un temps mort empêchant d'osciller. Il ne reste ici qu'à
//! appliquer : caler la caméra sur la membrane — par le vol de `F`, une seule géométrie de vol
//! dans tout le programme — et dire au rendu ce qui se voit.
//!
//! Le noyau raisonne sur un écran qui commence en haut du canevas. Le bandeau du haut le
//! recouvre ici : la vue et le cadrage se décalent de sa hauteur, à l'aller et au retour.

use crate::app::GlucoseApp;
use glucose_core::membrane_focus::{
    decider, entrer, hors_focus, CarteDesMembranes, FocusAction, FocusState, ScreenSize,
};
use glucose_core::types::{Annotation, Board, Viewport};

/// Ce qui fait une carte du focus : le tableau, la version du document, la membrane focalisée.
type CleDeLaCarte = (String, u64, Option<String>);

/// Le mode Focus : son état, et ce qui a servi à le décider la dernière fois.
#[derive(Debug, Default)]
pub struct Focus {
    pub etat: FocusState,
    /// **La membrane où l'on est entré, puis celles qui la portent**, du dedans au dehors. On est dans la première qui existe :
    /// supprimée, on se retrouve dans sa porteuse, où ses nœuds sont passés ; rendue par `Ctrl+Z`, on y est de nouveau.
    chemin: Vec<String>,
    /// Le tableau de ce chemin.
    tableau: String,
    /// Ce que la caméra suit quand une membrane du chemin part ou revient.
    temoin: Option<Temoin>,
    /// Le tableau, la vue, la version du document et la taille de l'écran de la dernière
    /// décision : tant qu'aucun ne change, il n'y a rien à redécider.
    vu: Option<(String, Viewport, u64, (u32, u32))>,
    /// Les membranes du tableau telles que la décision les lit, pour un état du document :
    /// pendant un zoom, seule la vue change, et la décision ne parcourt que les membranes.
    carte: Option<(CleDeLaCarte, CarteDesMembranes)>,
}

impl Focus {
    /// La membrane focalisée, s'il y en a une.
    pub fn membrane(&self) -> Option<&str> {
        self.etat.membrane_id.as_deref()
    }

    /// **Où l'on est, quand une membrane du chemin part ou revient** : l'état neuf, ou rien si l'on n'a pas changé de membrane.
    /// La caméra ne bouge pas ; daté de zéro, l'état se juge aussitôt : revenue loin de la vue, elle ne reprend personne.
    fn sur_le_chemin(&mut self, tableau: &Board, ecran: ScreenSize) -> Option<FocusState> {
        let est_la =
            |id: &String| matches!(tableau.annotation(id), Some(Annotation::Membrane { .. }));
        let rang = self.chemin.iter().position(est_la);
        if let Some(rang) = rang {
            // Celles qui la portent ont pu changer ; celles qui sont parties se gardent, pour leur retour.
            let id = self.chemin[rang].clone();
            self.chemin.truncate(rang);
            self.chemin.extend(porteuses(tableau, &id));
        }
        let ici = rang.map(|r| self.chemin[r].clone());
        if ici.as_deref() == self.membrane() {
            return None;
        }
        let Some(id) = ici else {
            return Some(hors_focus(crate::persist::now_millis()));
        };
        let carte = carte_vue_du_focus(tableau, Some(&id));
        match entrer(&carte, &id, ecran, 0)? {
            FocusAction::Enter { state, .. } => Some(state),
            FocusAction::Stay(_) | FocusAction::Exit(_) => None,
        }
    }
}

/// Un nœud de la membrane où l'on est entré, sa place, et les membranes qui le portaient quand on l'a lue.
#[derive(Debug)]
struct Temoin {
    noeud: String,
    place: (f64, f64),
    portent: Vec<String>,
}

impl Focus {
    /// **Quand un autre supprime la membrane où l'on est**, il en laisse les nœuds là où lui les voyait : ils changent de place
    /// d'un bloc. Rend ce pas, que la caméra suit : à l'écran, personne ne saute. Rien tant que les mêmes membranes nous
    /// portent : un nœud qu'on glisse n'emmène pas la vue.
    fn pas_du_temoin(&mut self, tableau: &Board) -> Option<(f64, f64)> {
        let avant = self.temoin.take();
        let ici = self.chemin.first()?;
        let porte = (self.chemin.iter()).find(|m| tableau.annotation(m).is_some());
        let portent = porte.map_or(Vec::new(), |m| porteuses(tableau, m));
        let pas = (avant.as_ref())
            .filter(|t| t.portent != portent)
            .and_then(|t| Some((t, tableau.coin(&t.noeud)?)))
            .map(|(t, place)| (place.0 - t.place.0, place.1 - t.place.1));
        // Elle partie, ses nœuds ne se distinguent plus des autres : on garde le même, qui dira son retour.
        let noeud = match tableau.annotation(ici) {
            Some(_) => tableau.premier_porte_par(ici)?.to_string(),
            None => avant?.noeud,
        };
        self.temoin = Some(Temoin {
            place: tableau.coin(&noeud)?,
            noeud,
            portent,
        });
        pas.filter(|p| *p != (0.0, 0.0))
    }
}

/// Cette membrane, puis celles qui la portent, du dedans au dehors. Une boucle ne se suit pas sans fin.
fn porteuses(tableau: &Board, id: &str) -> Vec<String> {
    let porteuse = |m: &&str| tableau.annotation(m)?.membrane_id();
    let mut chemin: Vec<String> = Vec::new();
    for m in std::iter::successors(Some(id), porteuse) {
        if chemin.iter().any(|c| c == m) {
            break;
        }
        chemin.push(m.to_string());
    }
    chemin
}

impl GlucoseApp {
    /// Demande au noyau s'il faut entrer en focus, y rester ou en sortir — seulement si la
    /// vue, le tableau ou le document ont changé —, puis dit au rendu ce qui se voit.
    pub(super) fn suivre_le_focus(&mut self, (largeur, hauteur): (u32, u32)) {
        self.decider_le_focus((largeur, hauteur));
        self.dire_le_focus();
        crate::ui::rideaux::decider(&mut self.ui, &self.store, self.focus.membrane());
    }

    /// **Dit à tous où l'on est entré** : au regard du document, que la minicarte lit (🐞 229), et au
    /// rendu. Le seul endroit qui le dit : les deux ne peuvent pas se contredire.
    fn dire_le_focus(&mut self) {
        self.store.focus = self.focus.membrane().map(str::to_string);
        self.renderer
            .regler_le_focus(&self.store, self.store.focus.as_deref());
    }

    fn decider_le_focus(&mut self, (largeur, hauteur): (u32, u32)) {
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let vu = (
            tableau.id.clone(),
            tableau.viewport,
            self.store.version,
            (largeur, hauteur),
        );
        if self.focus.vu.as_ref() == Some(&vu) {
            return;
        }
        // Un autre tableau : on n'y est entré nulle part.
        if self.focus.tableau != tableau.id {
            self.focus.chemin.clear();
        }
        if let Some((dx, dy)) = self.focus.pas_du_temoin(tableau) {
            let (id, v) = (tableau.id.clone(), tableau.viewport);
            let suivie = Viewport {
                x: v.x - dx * v.scale,
                y: v.y - dy * v.scale,
                ..v
            };
            self.store.set_viewport(&id, suivie);
        }
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let bandeau = f64::from(self.ui.header_height());
        let ecran = ScreenSize {
            width: f64::from(largeur),
            height: (f64::from(hauteur) - bandeau).max(1.0),
        };
        if let Some(etat) = self.focus.sur_le_chemin(tableau, ecran) {
            self.focus.etat = etat;
        }
        let vue_du_canevas = Viewport {
            y: tableau.viewport.y - bandeau,
            ..tableau.viewport
        };
        // Le focus fait partie de la clé : la minimisée du focus se lit à son cadre vu de l'intérieur.
        let focale = self.focus.membrane().map(str::to_string);
        let cle = (tableau.id.clone(), self.store.version, focale);
        let carte = match self.focus.carte.take() {
            Some((c, carte)) if c == cle => carte,
            _ => carte_vue_du_focus(tableau, cle.2.as_deref()),
        };
        let action = decider(
            &carte,
            vue_du_canevas,
            ecran,
            self.focus.etat.clone(),
            crate::persist::now_millis(),
        );
        self.focus.carte = Some((cle, carte));
        self.focus.vu = Some(vu);
        self.appliquer_le_focus(action, bandeau);
    }

    /// **Applique une décision du focus**, d'où qu'elle vienne — l'image qui sort, ou le geste
    /// qui entre. Le cadrage du noyau commence en haut du canevas : il descend de la bande.
    fn appliquer_le_focus(&mut self, action: FocusAction, bandeau: f64) {
        match action {
            FocusAction::Stay(etat) => self.focus.etat = etat,
            FocusAction::Exit(etat) => {
                self.focus.etat = etat;
                self.focus.chemin.clear();
                self.sonder();
            }
            FocusAction::Enter { state, fit, .. } => {
                self.focus.etat = state;
                self.vol.voler_vers(Viewport {
                    y: fit.y + bandeau,
                    ..fit
                });
                self.sonder();
            }
        }
    }

    /// **FOCUS-1 — entrer dans la membrane choisie**, ou dans celle qui porte la sélection : la
    /// caméra vole jusqu'à la montrer entière, et le rendu comme le clic ne voient plus qu'elle.
    pub(crate) fn entrer_dans_la_membrane(&mut self) {
        if let Some(id) = self.store.membranes_de_la_selection().into_iter().next() {
            self.entrer_dans(&id);
        }
    }

    /// **Entrer dans cette membrane-ci** — le double-clic dans son vide (FOCUS-2, sa réponse du
    /// 07/12 à `q-focus-double-clic-0712` : un geste choisi, plus court que le menu).
    pub(crate) fn entrer_dans(&mut self, id: &str) {
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        // Les boîtes telles qu'on les verra une fois dedans : une minimisée, à son cadre vu de
        // l'intérieur — la loi de la boîte dessinée, pas un cas de la caméra.
        let carte = carte_vue_du_focus(tableau, Some(id));
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let bandeau = f64::from(self.ui.header_height());
        let ecran = ScreenSize {
            width: f64::from(largeur),
            height: (f64::from(hauteur) - bandeau).max(1.0),
        };
        if let Some(action) = entrer(&carte, id, ecran, crate::persist::now_millis()) {
            self.focus.chemin = porteuses(tableau, id);
            self.focus.tableau = tableau.id.clone();
            self.appliquer_le_focus(action, bandeau);
            self.dire_le_focus();
        }
    }

    /// **Sortir du focus** — `Échap`, ou « Sortir de la membrane ». Rend vrai s'il y en avait un.
    pub(crate) fn sortir_de_la_membrane(&mut self) -> bool {
        if self.focus.membrane().is_none() {
            return false;
        }
        let sortie = FocusAction::Exit(hors_focus(crate::persist::now_millis()));
        self.appliquer_le_focus(sortie, 0.0);
        self.dire_le_focus();
        true
    }
}

/// **Les membranes du tableau telles que le focus sur `focale` les montre** : chacune à sa boîte
/// dessinée (`membrane_reduite::boite_dessinee`), sous la carte des réductions de ce focus.
fn carte_vue_du_focus(
    tableau: &glucose_core::types::Board,
    focale: Option<&str>,
) -> CarteDesMembranes {
    let reduites = glucose_core::membrane_reduite::carte_des_reductions(tableau, focale);
    CarteDesMembranes::du_tableau_vu(tableau, reduites.as_ref())
}

#[cfg(test)]
mod tests;
