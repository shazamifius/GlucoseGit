//! **Écrire dans le champ d'une question, au clavier** (CHAMP-QUESTION-1, fiche 65).
//!
//! Le champ n'était rempli que par le clavier du téléphone (le miroir, CLAVIER-1) : au PC, la
//! question jetait toute touche autre que Tab, les flèches, Entrée et Échap — *« le bouton
//! Décrire ne fonctionne absolument pas, la zone de texte n'écrit rien »* (retour du
//! 13/10). Et l'épreuve qui la gardait écrivait dans le champ à la main, sans passer par une
//! seule touche.
//!
//! Une frappe s'y traduit désormais par **la même loi que dans un nœud**
//! ([`Command::of`](crate::interactions::text_edit::keys::Command::of)) — une seule traduction
//! du clavier, accents des touches mortes compris (le texte composé, pas la touche). Entrée,
//! Échap, Tab et les flèches verticales restent à la question : répondre, renoncer, passer
//! d'une réponse à l'autre.
//!
//! **Le champ de la discussion** (fiche 129) frappe par la même loi : un « ê » d'un clavier
//! AZERTY est une touche morte, qu'une saisie à part n'aurait pas composée.

use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::ui::question::Champ;
use glucose_core::text::selection::{replace, Selection};
use winit::keyboard::{Key, NamedKey};

/// **Où vit le champ qu'on frappe** : la question posée, la discussion (fiche 129), ou la ligne ouverte
/// ([`crate::interactions::ligne`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OuEcrire {
    Question,
    Discussion,
    Ligne,
}

impl GlucoseApp {
    /// **Une frappe pour le champ de la question posée** ; `texte`, ce que la composition du
    /// clavier a produit. Rend vrai si le champ l'a prise.
    pub(crate) fn frapper_dans_la_question(&mut self, key: &Key, texte: Option<&str>) -> bool {
        let a_la_question = matches!(
            key,
            Key::Named(
                NamedKey::Enter
                    | NamedKey::Escape
                    | NamedKey::BrowserBack
                    | NamedKey::Tab
                    | NamedKey::ArrowUp
                    | NamedKey::ArrowDown
            )
        );
        let a_un_champ = self
            .ui
            .question
            .as_ref()
            .is_some_and(|(q, _)| q.champ.is_some());
        if a_la_question || !a_un_champ {
            return false;
        }
        self.frapper_le_champ(OuEcrire::Question, key, texte)
    }

    /// **Une frappe pour un champ**, par la loi de l'édition d'un nœud. Rend vrai si elle est
    /// prise ; une touche que la loi ne connaît pas descend.
    pub(crate) fn frapper_le_champ(
        &mut self,
        ou: OuEcrire,
        key: &Key,
        texte: Option<&str>,
    ) -> bool {
        let Some((commande, etendre)) = Command::of(key, &self.modifiers, texte) else {
            return false;
        };
        match commande {
            Command::Copy | Command::Cut => self.copier_le_champ(ou, commande == Command::Cut),
            Command::Paste => {
                let cible = self.le_champ(ou);
                self.coller_le_texte_dans(cible);
            }
            Command::Insert(t) => {
                let remplace = self
                    .champ_ecrit(ou)
                    .map_or(Selection::default(), |c| c.selection);
                let admis = self.ce_que_le_champ_admet(ou, remplace, &t);
                if !admis.is_empty() {
                    self.modifier_le_champ(ou, |c| c.appliquer(Command::Insert(admis), etendre));
                }
            }
            autre => self.modifier_le_champ(ou, |c| c.appliquer(autre, etendre)),
        }
        self.sonder();
        true
    }

    /// Ce que le champ devient ; ce qui s'y colle encore garde sa place (COLLER-5).
    fn modifier_le_champ(&mut self, ou: OuEcrire, f: impl FnOnce(&mut Champ)) {
        let cible = self.le_champ(ou);
        self.en_suivant_les_places(Some(cible), |app| app.retoucher_le_champ(ou, f));
    }

    /// Le champ, tel qu'on l'y écrit.
    pub(crate) fn champ_ecrit(&self, ou: OuEcrire) -> Option<&Champ> {
        match ou {
            OuEcrire::Question => (self.ui.question.as_ref()).and_then(|(q, _)| q.champ.as_ref()),
            OuEcrire::Discussion => Some(&self.dock_manager.discussion.entree),
            OuEcrire::Ligne => self.ligne_ecrite(),
        }
    }

    /// Change le champ, sans regarder ce qui s'y colle.
    pub(crate) fn retoucher_le_champ(&mut self, ou: OuEcrire, f: impl FnOnce(&mut Champ)) {
        let champ = match ou {
            OuEcrire::Ligne => return self.retoucher_la_ligne(f),
            OuEcrire::Question => return self.retoucher_la_question(f),
            OuEcrire::Discussion => Some(&mut self.dock_manager.discussion.entree),
        };
        if let Some(champ) = champ {
            f(champ);
        }
    }

    /// Change le champ de la question ; celui qui n'attend que des chiffres ne garde qu'eux.
    pub(crate) fn retoucher_la_question(&mut self, f: impl FnOnce(&mut Champ)) {
        let Some((question, _)) = &mut self.ui.question else {
            return;
        };
        if let Some(champ) = question.champ.as_mut() {
            f(champ);
            question.suivre_les_chiffres();
        }
    }

    /// Copie ce qui est choisi dans le champ ; `couper` l'efface, une fois la copie faite.
    fn copier_le_champ(&mut self, ou: OuEcrire, couper: bool) {
        let Some(champ) = self.champ_ecrit(ou) else {
            return;
        };
        let pris = champ.selection.slice(&champ.texte).to_string();
        if pris.is_empty() || !self.ecrire_presse_papiers(pris) {
            return;
        }
        if couper {
            self.modifier_le_champ(ou, |c| c.selection = replace(&mut c.texte, c.selection, ""));
        }
    }
}
