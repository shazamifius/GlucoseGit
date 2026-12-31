//! **Écrire dans le nœud choisi, ou y entrer** (fiche 654) : ce que fait un double-clic, sans la
//! souris. `Entrée`, le menu et la palette y mènent ; au doigt, « Écrire » se lit au lieu de se
//! deviner. Un seul nœud choisi : à plusieurs, rien ne dit lequel.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::store::Store;
use glucose_core::types::Annotation;

/// Ce que le nœud choisi offre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AOuvrir {
    /// Un texte, un post-it, une flèche : on y écrit.
    Texte(String),
    Membrane(String),
    Dossier(String),
}

/// **Ce qu'on ouvrirait**, ou rien : une photo n'a rien à écrire, et une tuile de fichier mène à son
/// fichier, ce que « Écrire » ne dirait pas.
pub(crate) fn a_ouvrir(store: &Store) -> Option<AOuvrir> {
    if store.compte_de_la_selection() != 1 {
        return None;
    }
    if let Some((id, _)) = store.dossier_choisi_et_son_nom() {
        return Some(AOuvrir::Dossier(id.to_string()));
    }
    let id = store.selected_annotation_ids.first()?.clone();
    match store.active_board()?.annotation(&id)? {
        Annotation::Membrane { .. } => Some(AOuvrir::Membrane(id)),
        _ if store.launcher_target(&id).is_some() => None,
        _ => Some(AOuvrir::Texte(id)),
    }
}

/// **La membrane qu'on nommerait** : la seule choisie, sur un tableau où l'on écrit.
pub(crate) fn a_nommer(store: &Store) -> Option<String> {
    match a_ouvrir(store) {
        Some(AOuvrir::Membrane(id)) if !store.lecteur() => Some(id),
        _ => None,
    }
}

impl GlucoseApp {
    /// Le nœud choisi, ou le nom de la membrane choisie, selon la commande.
    pub(crate) fn ouvrir(&mut self, commande: Commande) -> bool {
        if commande != Commande::NommerLaMembrane {
            return self.ouvrir_le_choisi();
        }
        let ouverte = a_nommer(&self.store).is_some_and(|id| self.nommer_la_membrane(&id));
        self.sonder();
        ouverte
    }

    /// Ouvre le nœud choisi. Rend faux s'il n'y a rien à ouvrir : la touche passe à la suivante.
    pub(crate) fn ouvrir_le_choisi(&mut self) -> bool {
        match a_ouvrir(&self.store) {
            Some(AOuvrir::Texte(id)) => {
                let texte = self.editable_text_of(&id).unwrap_or_default();
                self.start_text_edit(id, texte);
            }
            Some(AOuvrir::Membrane(id)) => self.entrer_dans(&id),
            Some(AOuvrir::Dossier(id)) => {
                let (largeur, hauteur) = self.taille_de_la_fenetre();
                let ecran = glucose_core::membrane_focus::ScreenSize {
                    width: f64::from(largeur),
                    height: f64::from(hauteur),
                };
                self.plonger_dans(&id, ecran);
            }
            None => return false,
        }
        self.sonder();
        true
    }
}

#[cfg(test)]
mod tests;
