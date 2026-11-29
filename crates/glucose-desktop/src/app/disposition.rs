//! **Sa disposition des tiroirs** (DISPOSITION-1, fiche 219) : `disposition.txt` dans le dossier
//! de l'application, posé sur la couche de Glucose au lancement, écrit quand il glisse un tiroir
//! de l'autre côté de l'écran — comme ses raccourcis (fiche 74), protection comprise : un fichier
//! qui ne se lit pas, ou porte une ligne fausse écrite à la main, ne se réécrit pas ; le
//! changement vaut pour la session, et le message le dit.

use super::GlucoseApp;
use crate::dock::disposition::{Disposition, EN_TETE, FICHIER};
use crate::theme::Faute;

impl GlucoseApp {
    /// **Lit sa disposition** et la pose sur celle de Glucose. Un fichier absent est une couche
    /// vide ; une ligne fausse ne change rien, se dit avec son numéro, et protège le fichier.
    pub(crate) fn charger_la_disposition(&mut self) {
        let mut disposition = self.disposition_du_preset();
        let dit = match std::fs::read_to_string(&self.disque.disposition) {
            Ok(texte) => Faute::dire(&disposition.poser(&texte)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("le fichier ne se lit pas ({e})")),
        };
        self.dock_manager.disposer(disposition);
        self.disque.disposition_protegee = dit.clone();
        if let Some(dit) = dit {
            self.ui
                .ajouter_au_toast(format!("Ta disposition ({FICHIER}) : {dit}"));
        }
    }

    /// **Écrit sa disposition** — sauf si le fichier est à protéger. `message` : ce que le geste
    /// dit de lui-même ; sans message — un tiroir glissé, qui se voit —, seul ce qui ne va pas.
    pub(crate) fn ecrire_la_disposition(&mut self, message: Option<String>) {
        let dessous = self.disposition_du_preset();
        let texte = format!(
            "{EN_TETE}{}",
            self.dock_manager.disposition().ecrire(&dessous)
        );
        let (chemin, protege) = (
            self.disque.disposition.clone(),
            self.disque.disposition_protegee.clone(),
        );
        let muet = message.is_none();
        let message = message.unwrap_or_else(|| "Tiroir déplacé".into());
        self.ecrire_sa_couche(&chemin, protege.as_deref(), &texte, message, muet);
    }

    /// **La disposition sous la sienne** : celle de Glucose, et celle de son preset (PRESET-2).
    pub(crate) fn disposition_du_preset(&self) -> Disposition {
        let mut disposition = Disposition::de_glucose();
        disposition.poser(&self.disque.preset_choisi.disposition);
        disposition
    }

    /// **« Remettre les tiroirs à leur place »** : chacun du côté de son bouton, comme Glucose —
    /// ou son preset — les dispose ; les ouverts y passent tout de suite.
    pub(crate) fn remettre_les_tiroirs(&mut self) {
        self.dock_manager.disposer(self.disposition_du_preset());
        self.ecrire_la_disposition(Some("Les tiroirs sont à leur place".into()));
        self.mark_dirty();
    }
}

#[cfg(test)]
#[path = "disposition_tests.rs"]
mod tests;
