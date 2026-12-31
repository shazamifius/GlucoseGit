//! **POUSSER-145, lettre à lettre** (fiche 145) : pendant qu'on écrit, le nœud grandit dans le
//! document et ce qui était dessous s'écarte — à chaque ligne gagnée ou perdue, pas à chaque lettre.
//!
//! Chaque changement de hauteur est un pas court, fermé aussitôt sous le numéro de la saisie : aucun
//! geste ne reste ouvert pendant qu'on tape, les agents et les pairs écrivent entre deux pas, et le
//! journal fond les pas d'une même saisie, validation comprise, en un seul `Ctrl+Z` (FONDRE-145).
//! La loi étant une fonction pure de la boîte neuve (`Store::pousser_en_ecrivant`), effacer fait revenir.

use crate::app::GlucoseApp;
use crate::persist::frappe::texte_porte;
use crate::renderer::card::hauteur_poussee;
use crate::renderer::card::libre::largeur_libre;
use crate::renderer::richtext::TextMode;
use glucose_core::geometry::Rect;
use glucose_core::store::journal::Etiquette;
use glucose_core::store::pousser::plafond_de_page;
use glucose_core::text::Selection;
use glucose_core::types::Annotation;

#[cfg(test)]
mod banc_mur_tests;
mod papier;
#[cfg(test)]
mod tests;

/// Ce qu'une saisie a poussé depuis son ouverture. Il vit à côté de la session, comme l'historique
/// du texte : la session est copiée à chaque frappe (COMPOSANT-2).
#[derive(Debug, Default)]
pub struct Poussee {
    /// Le numéro de la saisie, l'étiquette de ses pas : il ne revient jamais en arrière.
    numero: u64,
    /// Le tableau où la saisie s'est ouverte : elle y écrit, même quand on en regarde un autre.
    pub(super) tableau: String,
    /// Ce que le document disait du nœud à l'ouverture, et où il était : si un autre le supprime, on sait s'il y avait
    /// quelque chose de tapé, et où le rendre.
    pub(super) depart: String,
    /// Cette saisie a déjà mis ses mots dans le document, sans se fermer.
    pub(super) a_ecrit: bool,
    /// Les derniers mots que le document disait de ce nœud quand cette saisie l'a lu ou écrit : d'autres, et une autre main y est
    /// passée.
    pub(super) laisse: String,
    /// Il sait qu'un autre a récrit ce nœud : une saisie ne le dit qu'une fois.
    pub(super) prevenu: bool,
    pub(super) place: Option<(f64, f64)>,
    /// Sa membrane : dans une minimisée, `place` est celle du dedans.
    pub(super) membrane: Option<String>,
    /// Le texte défilait-il déjà quand la saisie s'est ouverte ? Alors écrire n'agrandit pas sa page.
    defilait: bool,
    /// La boîte d'origine de ce que la saisie a touché : le nœud écrit, puis chaque voisin poussé.
    origines: Vec<(String, Rect)>,
    /// Leurs boîtes telles que le dernier pas les a laissées. En retrouver une autre, c'est qu'une
    /// autre main (un agent, un pair, la sienne) l'a prise : la saisie l'oublie.
    laissees: Vec<(String, Rect)>,
    /// La dernière boîte voulue et celle où le mur l'a mise (🐞 182) : tant que le texte veut la
    /// même, rien ne se recalcule — sans elle, un texte qui s'écarte d'un mur relancerait la loi
    /// à chaque lettre.
    ecartee: Option<(Rect, Rect)>,
}

impl GlucoseApp {
    /// Une saisie s'ouvre : un numéro neuf, rien de touché. L'origine du nœud écrit se prend à son
    /// premier pas, telle qu'on la trouve alors.
    pub(super) fn ouvrir_la_poussee(&mut self, id: &str) {
        let noeud = (self.store.project).annotation(&self.store.project.active_board_id, id);
        let place = noeud.and_then(Annotation::rect).map(|r| (r.left, r.top));
        let membrane = noeud.and_then(Annotation::membrane_id).map(str::to_owned);
        let depart = self.texte_au_document(&self.store.project.active_board_id, id);
        let r = &self.renderer;
        let defilait = noeud.is_some_and(|n| r.defile_en_page(n) || r.papier_serre(n));
        let p = &mut self.poussee;
        p.laisse.clone_from(&depart);
        (p.depart, p.place, p.membrane) = (depart, place, membrane);
        (p.a_ecrit, p.prevenu) = (false, false);
        p.numero += 1;
        p.tableau.clone_from(&self.store.project.active_board_id);
        p.origines.clear();
        p.laissees.clear();
        p.ecartee = None;
        p.defilait = defilait;
    }

    /// Le tableau de la saisie en cours, et de sa validation, sous le nom qu'il porte aujourd'hui : un rideau en change
    /// quand il s'ouvre ou se ferme pendant qu'on y tape.
    pub(crate) fn tableau_de_la_saisie(&self) -> String {
        let alors = &self.poussee.tableau;
        (self.store.nom_d_aujourd_hui(alors)).unwrap_or_else(|| alors.clone())
    }

    /// **Quitter le tableau où l'on écrit valide ce qu'on y a tapé**, comme cliquer ailleurs. Un
    /// onglet, un dossier, un rideau, « Revenir », une recherche : le chemin importe peu, c'est
    /// l'arrivée qui se regarde, avant que l'image s'écrive.
    pub(crate) fn valider_la_saisie_d_un_autre_tableau(&mut self) {
        if self.editing_session.is_none() || self.store.in_live_edit() {
            return;
        }
        if self.tableau_de_la_saisie() != self.store.project.active_board_id {
            self.commit_editing();
        }
    }

    /// L'étiquette des pas de la saisie en cours, et de sa validation.
    pub(super) fn etiquette_de_la_saisie(&self) -> Etiquette {
        Etiquette::Saisie(self.poussee.numero)
    }

    /// **Le nœud qu'on vient de poser s'ouvre pour qu'on y écrive** (🐞 250) : sa pose, le geste d'avant,
    /// et la saisie se défont ensemble. `texte` est là pour être remplacé : il naît choisi.
    pub(crate) fn ecrire_dans_le_noeud_neuf(&mut self, id: String, texte: &str) {
        // Une saisie encore ouverte tiendrait le dernier geste : elle garde le sien.
        if self.editing_session.is_none() {
            // Le numéro que la saisie prendra en s'ouvrant.
            let naissance = Etiquette::Naissance(self.poussee.numero + 1);
            self.store.journal.etiqueter_le_dernier_geste(naissance);
        }
        self.start_text_edit_at(id, texte.to_string(), Selection::all(texte));
    }

    /// À chaque changement du tampon : un pas, s'il change la hauteur.
    pub(crate) fn suivre_la_hauteur(&mut self) {
        let Some(id) = self.editing_session.as_ref().map(|s| s.ann_id.clone()) else {
            return;
        };
        // Un geste déjà ouvert (un glisser) n'est pas le nôtre : le pas suivant, ou la validation,
        // rattrapera la hauteur. Un lecteur n'écrit rien : sa hauteur est celle qu'il lit
        // (LECTEUR-1), et un refus qu'il n'a pas demandé ne doit pas lui être dit.
        let tableau = self.tableau_de_la_saisie();
        if self.store.in_live_edit() || self.store.lecteur_de(&tableau) {
            return;
        }
        self.store.begin_live_edit();
        self.pas_de_la_saisie(&id);
        self.store
            .end_live_edit_etiquete(self.etiquette_de_la_saisie());
    }

    /// **Un pas, dans le geste ouvert** : ce qu'une autre main a pris depuis le précédent est
    /// oublié (le nœud écrit, lui, reprend son origine là où on le trouve), puis la hauteur s'écrit.
    pub(super) fn pas_de_la_saisie(&mut self, id: &str) {
        let tableau = self.tableau_de_la_saisie();
        let laissees = std::mem::take(&mut self.poussee.laissees);
        let mut origines = std::mem::take(&mut self.poussee.origines);
        origines.retain(|(qui, _)| {
            let laissee = laissees.iter().find(|l| &l.0 == qui).map(|l| l.1);
            laissee.is_none() || laissee == self.boite_de(&tableau, qui)
        });
        // 🐞 373 : validé, il rend ce que la frappe lui avait donné. Pendant qu'on tape, rien ne descend sous l'œil (🐞 83).
        // Refermé sans rien écrire, rien ne bouge.
        let plancher = match self.editing_session {
            None if self.a_change(&tableau, id) => self.store.plancher_du_texte(&tableau, id),
            _ => None,
        };
        let tenue = (self.poussee.defilait, plancher);
        if !self.allonger_le_papier(&tableau, id, &mut origines, tenue) {
            self.ecrire_la_hauteur(&tableau, id, &mut origines, tenue);
        }
        let laissees = (origines.iter())
            .filter_map(|(qui, _)| Some((qui.clone(), self.boite_de(&tableau, qui)?)))
            .collect();
        self.poussee.origines = origines;
        self.poussee.laissees = laissees;
    }

    /// Le document dit-il autre chose que ce que la saisie a trouvé en s'ouvrant ?
    fn a_change(&self, tableau: &str, id: &str) -> bool {
        self.texte_au_document(tableau, id) != self.poussee.depart
    }

    /// Ce que le document dit de ce nœud, le mot d'une flèche compris.
    pub(super) fn texte_au_document(&self, tableau: &str, id: &str) -> String {
        let porte = texte_porte(&self.store.project, tableau, id);
        porte.unwrap_or_default().to_string()
    }

    /// **Rien n'est tapé, et un autre a récrit ce nœud** : ses mots (🐞 450). En se fermant, la saisie remettait sinon les anciens
    /// par-dessus. Un curseur bougé, une lettre tapée puis effacée ne sont pas des mots.
    pub(super) fn mots_d_un_autre(&self) -> Option<String> {
        let s = self.editing_session.as_ref()?;
        if self.poussee.a_ecrit || s.buffer != self.poussee.depart {
            return None;
        }
        let dit = texte_porte(&self.store.project, &self.tableau_de_la_saisie(), &s.ann_id)?;
        (dit != s.buffer).then(|| dit.to_string())
    }

    /// La saisie les prend pour siens.
    pub(super) fn prendre_les_mots_d_un_autre(&mut self, dit: String) {
        if let Some(s) = self.editing_session.as_mut() {
            s.selection = s.selection.clamped(&dit);
            s.buffer.clone_from(&dit);
            self.poussee.laisse.clone_from(&dit);
            self.poussee.depart = dit;
            self.sonder();
        }
    }

    /// TEXT-FIT-1 hors d'une saisie : la hauteur que son texte pousse, depuis sa boîte d'aujourd'hui.
    pub fn fit_text_card_height(&mut self, ann_id: &str) {
        let tableau = self.store.project.active_board_id.clone();
        self.tenir_son_texte(&tableau, ann_id);
    }

    /// Le même, sur ce tableau, dans le geste ouvert. Un texte plus long qu'une page n'en prend pas plus.
    pub(crate) fn tenir_son_texte(&mut self, tableau: &str, id: &str) {
        self.ecrire_la_hauteur(tableau, id, &mut Vec::new(), (true, None));
    }

    /// **TEXT-FIT-1 et POUSSER-145** : écrit la hauteur que pousse le texte de `ann_id` — celui
    /// qu'on écrit s'il est en saisie, coupé comme on l'édite, comme le dessin le montre —, jamais
    /// sous sa boîte d'origine : une hauteur tirée à la main est un plancher qu'une saisie ne
    /// reprend pas ; pour la faire redescendre, on tire, et le geste s'arrête au texte. `plancher` dit jusqu'où
    /// descendre quand la hauteur d'origine vient, elle, de ce qu'on avait écrit (🐞 373). Ses
    /// membranes le suivent, ce qui était dessous s'écarte, ou revient quand il raccourcit. `en_page` : au-delà d'une
    /// page, il défile au lieu de grandir.
    fn ecrire_la_hauteur(
        &mut self,
        board: &str,
        ann_id: &str,
        origines: &mut Vec<(String, Rect)>,
        (en_page, plancher): (bool, Option<f64>),
    ) {
        let Some((rect, texte, libre)) =
            (self.store.project.annotation(board, ann_id)).and_then(|a| match a {
                Annotation::Text { text, libre, .. } => Some((a.rect()?, text.clone(), *libre)),
                _ => None,
            })
        else {
            return;
        };
        let (texte, mode) = self.texte_mesure(ann_id, texte);
        if !origines.iter().any(|o| o.0 == ann_id) {
            origines.push((ann_id.to_string(), rect));
        }
        let origine = (origines.iter().find(|o| o.0 == ann_id)).map_or(rect, |o| o.1);
        let plancher = plancher.map_or(origine.height, |p| p.min(origine.height));
        let r = &self.renderer;
        let mesure = (&r.typography, &r.math, &r.mises_en_page);
        // TEXT-FIT-3 : un texte libre prend d'abord la largeur de sa plus longue ligne. 🐞 83 (fiche 349) :
        // pendant la saisie, jamais moins que sa largeur d'origine — le même plancher que la
        // hauteur ; sans lui, la première lettre qui remplace « Nouveau texte » effondrait la
        // boîte en cercle, et les dix suivantes la déformaient. À la validation (la session
        // fermée), il prend la largeur de son texte : un seul mouvement, l'œil a quitté la frappe.
        // Le texte se mesure tel qu'on l'édite exactement quand la saisie est ouverte.
        let en_saisie = mode == TextMode::Source;
        // 🐞 363 : une feuille garde sa largeur. Plus long que sa page, un texte libre changeait de largeur à chaque lettre
        // de sa plus longue ligne, et de hauteur avec elle : toute la page bougeait, et se repeignait. Ouvert en feuille, il
        // la garde jusqu'à la validation, même réduit à quelques mots.
        let besoin = hauteur_poussee(mesure, &texte, origine.width, mode, plancher);
        let ouvert_en_feuille = en_saisie && self.poussee.defilait;
        let feuille = en_page && (ouvert_en_feuille || besoin > plafond_de_page(origine));
        let width = match (libre && !feuille, en_saisie) {
            (true, true) => largeur_libre(mesure, &texte, mode).max(origine.width),
            (true, false) => largeur_libre(mesure, &texte, mode),
            // 🐞 192 B (fiche 435) : sa largeur d'origine — serré, le mur a pu l'élargir, et il
            // la retrouve quand il raccourcit.
            (false, _) => origine.width,
        };
        let borne = |l: f64, h: f64| match en_page {
            true => h.min(plafond_de_page(Rect {
                width: l,
                ..origine
            })),
            false => h,
        };
        let height = borne(
            width,
            hauteur_poussee(mesure, &texte, width, mode, plancher),
        );
        // 🐞 182 (fiche 424) : depuis sa place d'origine — contre un mur il a pu monter, et il
        // redescend quand il raccourcit : la boîte reste une fonction de son texte.
        let voulue = Rect {
            width,
            height,
            ..origine
        };
        if height < origine.height {
            self.reprendre_les_departs(board, ann_id, origines);
        }
        if voulue != rect && self.poussee.ecartee != Some((voulue, rect)) {
            self.en_glissant(board, |app| {
                let r = &app.renderer;
                let mesure = (&r.typography, &r.math, &r.mises_en_page);
                let hauteur_a =
                    |l: f64| borne(l, hauteur_poussee(mesure, &texte, l, mode, plancher));
                let boite =
                    (app.store).grandir_en_ecrivant(board, origines, ann_id, voulue, &hauteur_a);
                app.poussee.ecartee = Some((voulue, boite));
            });
        }
    }

    /// **Raccourcir, c'est avoir écrit moins** : ceux qu'une saisie d'avant avait poussés repartent d'où elle les a pris,
    /// comme sous la poignée. Rien ne change si l'une de ces places a été prise depuis.
    fn reprendre_les_departs(&self, board: &str, id: &str, origines: &mut Vec<(String, Rect)>) {
        for (qui, la) in self.store.origines_de_la_poussee(board, id) {
            match origines.iter_mut().find(|o| o.0 == qui) {
                Some(o) => o.1 = la,
                None => origines.push((qui, la)),
            }
        }
    }

    /// **Le texte qu'on mesure** : celui qu'on écrit, coupé comme on l'édite, s'il est en saisie ;
    /// celui du document, rendu, sinon.
    fn texte_mesure(&self, ann_id: &str, du_document: String) -> (String, TextMode) {
        match self.editing_session.as_ref() {
            Some(s) if s.ann_id == ann_id => (s.buffer.clone(), TextMode::Source),
            _ => (du_document, TextMode::Rendered),
        }
    }

    /// **TEXT-FIT-3 — rendre sa largeur libre** (fiche 197) : le double-clic sur le côté d'un
    /// texte, comme dans Figma. Un seul geste : la liberté, puis la boîte que son texte demande —
    /// sa hauteur aussi, qu'une largeur tirée avait pu allonger.
    pub(crate) fn rendre_la_largeur_libre(&mut self, ann_id: &str) {
        let board = self.store.project.active_board_id.clone();
        let Some((rect, texte)) =
            (self.store.project.annotation(&board, ann_id)).and_then(|a| match a {
                Annotation::Text { text, .. } => Some((a.rect()?, text.clone())),
                _ => None,
            })
        else {
            return;
        };
        let (texte, mode) = self.texte_mesure(ann_id, texte);
        let r = &self.renderer;
        let mesure = (&r.typography, &r.math, &r.mises_en_page);
        let width = largeur_libre(mesure, &texte, mode);
        let height = hauteur_poussee(mesure, &texte, width, mode, 0.0);
        self.store.begin_live_edit();
        self.store.poser_libre(&board, ann_id, true);
        let voulue = Rect {
            width,
            height,
            ..rect
        };
        // Plus large, il écarte ce qu'il atteint, comme en écrivant (fiche 198) ; contre un mur, il
        // passe à la ligne (🐞 182, fiche 424).
        let mut origines = vec![(ann_id.to_string(), rect)];
        self.en_glissant(&board, |app| {
            let r = &app.renderer;
            let mesure = (&r.typography, &r.math, &r.mises_en_page);
            let hauteur_a = |l: f64| hauteur_poussee(mesure, &texte, l, mode, 0.0);
            (app.store).grandir_en_ecrivant(&board, &mut origines, ann_id, voulue, &hauteur_a);
        });
        self.store.end_live_edit();
    }

    /// La boîte d'un nœud de ce tableau, telle qu'elle est maintenant.
    fn boite_de(&self, board: &str, id: &str) -> Option<Rect> {
        self.store.project.annotation(board, id)?.rect()
    }
}
