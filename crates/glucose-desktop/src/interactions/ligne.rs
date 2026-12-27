//! **Le champ d'une ligne qu'on tape** : le nom d'un onglet, d'un domaine, d'un jalon, la note d'un geste, le code d'une
//! couleur, un nombre d'un panneau.
//!
//! # LIGNE-1 — tant qu'un champ a le clavier, aucune touche ne va au tableau
//!
//! Chaque champ lisait ses touches à sa façon, et laissait passer celles qu'il ne connaissait pas : `Ctrl+A` pendant
//! qu'on renommait un onglet choisissait tous les nœuds, et `Suppr` ensuite les effaçait (🐞 390). Ils n'ont plus qu'une
//! porte, [`GlucoseApp::frapper_dans_un_champ`], et qu'une loi, celle du texte d'un nœud : choisir, copier, couper,
//! coller, aller d'un mot à l'autre. Une touche dont le champ n'a que faire s'arrête là.
//!
//! Seul sort ce qui sort aussi d'un nœud qu'on écrit ([`sort_de_la_saisie`]) — enregistrer, ouvrir, exporter, chercher,
//! la palette —, et ce qui est tapé se valide d'abord.

use crate::app::GlucoseApp;
use crate::dock::champ::Saisie;
use crate::interactions::clipboard::collage::place::Valider;
use crate::interactions::question::frappe::OuEcrire;
use crate::interactions::text_edit::keys::sort_de_la_saisie;
use crate::interactions::text_edit::miroir::champs::Frappe;
use crate::interactions::text_entry::TextEntry;
use glucose_core::text::Selection;
use winit::keyboard::{Key, NamedKey};

/// Les chiffres d'une couleur, sans son « # ».
const CHIFFRES_D_UNE_COULEUR: usize = 6;

impl GlucoseApp {
    /// La ligne qu'on tape ; la discussion, plus haute qu'une ligne, est à part.
    pub(crate) fn la_ligne(&self) -> Option<Frappe> {
        let quoi = self.champ_tape().map(|(quoi, ..)| quoi);
        quoi.filter(|q| *q != Frappe::Discussion)
    }

    /// **Une touche pendant qu'un champ a le clavier** (LIGNE-1) ; `texte`, ce que la composition du clavier a produit.
    /// Rend `false` quand aucun champ n'est ouvert, ou quand la touche en sort.
    pub(crate) fn frapper_dans_un_champ(&mut self, key: &Key, texte: Option<&str>) -> bool {
        self.dock_manager.oublier_le_champ_ferme();
        let sort = sort_de_la_saisie(&self.modifiers, key);
        let Some(quoi) = self.la_ligne() else {
            let ecrit = self.frapper_dans_la_discussion(key, texte);
            return ecrit || (self.un_champ_est_ouvert() && !sort);
        };
        if sort {
            self.valider_la_ligne();
            return false;
        }
        match key {
            Key::Named(NamedKey::Enter) => {
                let cible = self.le_champ(OuEcrire::Ligne);
                if !self.valider_attend(cible, Valider::Ligne) {
                    self.valider_la_ligne();
                }
            }
            Key::Named(NamedKey::Escape | NamedKey::BrowserBack) => self.renoncer_a_la_ligne(),
            _ if matches!(quoi, Frappe::Nombre(_)) && self.dock_manager.touche_du_nombre(key) => {
                self.pousser_les_durees();
            }
            _ => {
                // Une touche rejouée (le clavier du téléphone) n'a pas de texte composé : c'est elle qui s'écrit.
                let elle = match key {
                    Key::Character(c) => Some(c.as_str()),
                    _ => None,
                };
                self.frapper_le_champ(OuEcrire::Ligne, key, texte.or(elle));
            }
        }
        self.sonder();
        true
    }

    /// **Ce qui est tapé se pose**, et le champ se ferme ; un nom de domaine déjà pris le garde ouvert (DOM-4).
    pub(crate) fn valider_la_ligne(&mut self) {
        match self.la_ligne() {
            Some(Frappe::Onglet(_)) => self.valider_le_renommage(),
            Some(Frappe::Domaine(_)) => self.commit_domain_rename(),
            Some(Frappe::Jalon) => self.poser_la_saisie(),
            Some(Frappe::Nombre(_)) => {
                self.dock_manager.valider_le_champ();
                self.pousser_les_durees();
            }
            // La couleur a suivi son code à chaque touche.
            Some(Frappe::Code) => self.renoncer_a_la_ligne(),
            Some(Frappe::Discussion) | None => {}
        }
        self.sonder();
    }

    /// Le champ se ferme, ce qui y est tapé s'oublie.
    fn renoncer_a_la_ligne(&mut self) {
        match self.la_ligne() {
            Some(Frappe::Onglet(_)) => self.ui.onglets.renomme = None,
            Some(Frappe::Domaine(_)) => self.dock_manager.domains.rename = None,
            Some(Frappe::Jalon) => self.dock_manager.temps.nom = None,
            Some(Frappe::Nombre(_)) => self.dock_manager.champ = None,
            Some(Frappe::Code) => {
                if let Some(roue) = self.ui.roue.as_mut() {
                    roue.code = None;
                }
            }
            Some(Frappe::Discussion) | None => {}
        }
    }

    /// Le texte de la ligne ouverte.
    pub(crate) fn ligne_ecrite(&self) -> Option<&TextEntry> {
        let dock = &self.dock_manager;
        match self.la_ligne()? {
            Frappe::Onglet(_) => self.ui.onglets.renomme.as_ref().map(|(_, e)| e),
            Frappe::Domaine(_) => dock.domains.rename.as_ref().map(|r| &r.entry),
            Frappe::Jalon => dock.temps.nom.as_ref(),
            Frappe::Code => self.ui.roue.as_ref()?.code.as_ref(),
            Frappe::Nombre(_) => match &dock.champ {
                Some(Saisie::Frappe { entree, .. }) => Some(entree),
                _ => None,
            },
            Frappe::Discussion => None,
        }
    }

    /// Change le texte de la ligne ouverte ; la couleur suit son code.
    pub(crate) fn retoucher_la_ligne(&mut self, f: impl FnOnce(&mut TextEntry)) {
        let Some(quoi) = self.la_ligne() else {
            return;
        };
        let dock = &mut self.dock_manager;
        let entree = match quoi {
            Frappe::Onglet(_) => self.ui.onglets.renomme.as_mut().map(|(_, e)| e),
            Frappe::Domaine(_) => dock.domains.rename.as_mut().map(|r| &mut r.entry),
            Frappe::Jalon => dock.temps.nom.as_mut(),
            Frappe::Code => self.ui.roue.as_mut().and_then(|r| r.code.as_mut()),
            Frappe::Nombre(_) => match &mut dock.champ {
                Some(Saisie::Frappe { entree, .. }) => Some(entree),
                _ => None,
            },
            Frappe::Discussion => None,
        };
        if let Some(entree) = entree {
            f(entree);
        }
        if quoi == Frappe::Code {
            self.poser_le_code();
        }
    }

    /// **Ce que ce champ prend d'un texte**, tapé ou collé : un nombre ses chiffres, une couleur les siens, autant qu'il
    /// y a de place une fois parti ce qu'il remplace ; les autres, tout, sur une seule ligne.
    pub(crate) fn ce_que_le_champ_admet(
        &self,
        ou: OuEcrire,
        remplace: Selection,
        texte: &str,
    ) -> String {
        let quoi = self.la_ligne().filter(|_| ou == OuEcrire::Ligne);
        match quoi {
            None => texte.to_string(),
            Some(Frappe::Nombre(n)) => texte.chars().filter(|c| n.admet(*c)).collect(),
            Some(Frappe::Code) => {
                let reste = |e: &TextEntry| e.texte.len() - remplace.slice(&e.texte).len();
                let pris = self.ligne_ecrite().map_or(0, reste);
                (texte.chars().filter(char::is_ascii_hexdigit))
                    .map(|c| c.to_ascii_lowercase())
                    .take(CHIFFRES_D_UNE_COULEUR.saturating_sub(pris))
                    .collect()
            }
            Some(_) => texte.split(['\r', '\n']).collect::<Vec<_>>().join(" "),
        }
    }
}

#[cfg(test)]
mod tests;
