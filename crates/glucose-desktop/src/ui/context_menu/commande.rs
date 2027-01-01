//! **Ce que lance chaque entrée du menu** : une commande de la table, jamais un geste à elle.

use super::MenuAction;
use crate::commandes::Commande;
use crate::interactions::echelle::Vers;
use crate::interactions::video::Choix;
use crate::ui::ActiveTool;
use glucose_core::types::{Affichage, Remise, Retournement};

impl MenuAction {
    /// **La commande de cette entrée** (P4, fiche 72) — toutes, sauf les gestes d'un onglet,
    /// qui portent son nom.
    pub fn commande(self) -> Option<Commande> {
        use MenuAction as M;
        Some(match self {
            MenuAction::Ecrire => Commande::Outil(ActiveTool::Text),
            MenuAction::Relier => Commande::Outil(ActiveTool::Arrow),
            MenuAction::Entourer => Commande::Outil(ActiveTool::Membrane),
            MenuAction::AjouterDesImages => Commande::ImporterDesImages,
            MenuAction::AjouterDesFichiers => Commande::ImporterDesFichiers,
            MenuAction::DossierDuDisque => Commande::DossierDuDisque,
            MenuAction::Copier => Commande::Copier,
            MenuAction::NouveauDocument => Commande::NouveauDocument,
            MenuAction::OuvrirUnDocument => Commande::OuvrirUnDocument,
            MenuAction::ModeReference => Commande::ModeReference,
            MenuAction::PleinEcran => Commande::PleinEcran,
            MenuAction::BarreDuSysteme => Commande::BarreDuSysteme,
            MenuAction::RenommerLeDossier => Commande::RenommerLeDossier,
            MenuAction::GarderLesPhotos => Commande::GarderLesPhotos,
            MenuAction::ModeZen => Commande::ModeZen,
            MenuAction::AgrandirLInterface => Commande::Echelle(Vers::PlusGrand),
            MenuAction::ReduireLInterface => Commande::Echelle(Vers::PlusPetit),
            MenuAction::Couper => Commande::Couper,
            MenuAction::Duplicate => Commande::Dupliquer,
            MenuAction::EnregistrerLImage => Commande::EnregistrerLImage,
            MenuAction::RetrouverLeFichier => Commande::RetrouverLeFichier,
            MenuAction::EnregistrerLeScript => Commande::EnregistrerLeScript,
            MenuAction::EnregistrerLeScriptSous => Commande::EnregistrerLeScriptSous,
            MenuAction::MontrerLAncienScript => Commande::MontrerLAncienScript,
            MenuAction::RemplacerParLImage => Commande::RemplacerParLImage,
            MenuAction::Dater => Commande::Dater,
            MenuAction::Repondre => Commande::Repondre,
            MenuAction::ToggleLock => Commande::Verrouiller,
            M::TrimBorders | M::RetournerH | M::RetournerV => return self.sur_une_image(),
            M::Origine | M::CadreDOrigine | M::RendreOpaque => return self.sur_une_image(),
            M::TournerDUnQuart | M::ArmerLaPhoto(_) => return self.sur_une_image(),
            M::PixelsNets | M::Gris | M::LectureAutomatique => return self.sur_une_image(),
            M::MettreDansLeDocument | M::Detourer | M::RetirerLeFondUni => {
                return self.sur_une_image()
            }
            MenuAction::StoryboardDeLaSelection => Commande::StoryboardDeLaSelection,
            MenuAction::LireLeStoryboard => Commande::LireLeStoryboard,
            MenuAction::ExporterLesPlanches => Commande::ExporterLesPlanches,
            MenuAction::ToFront => Commande::PremierPlan,
            MenuAction::ToBack => Commande::ArrierePlan,
            MenuAction::Delete => Commande::Supprimer,
            MenuAction::Paste => Commande::Coller,
            MenuAction::SelectAll => Commande::ToutChoisir,
            MenuAction::ChoisirLesRelies => Commande::ChoisirLesRelies,
            MenuAction::NouvelOnglet => Commande::NouvelOnglet,
            MenuAction::AjouterUnDocument => Commande::ImporterUnDocument,
            MenuAction::JournalTechnique => Commande::JournalTechnique,
            MenuAction::VoirCeQuiPart => Commande::VoirCeQuiPart,
            MenuAction::Annuler => Commande::Annuler,
            MenuAction::Retablir => Commande::Retablir,
            MenuAction::ToutCadrer => Commande::ToutCadrer,
            MenuAction::VuePrecedente => Commande::VuePrecedente,
            MenuAction::CadrerLaSelection => Commande::CadrerLaSelection,
            MenuAction::SuivreLeLien => Commande::SuivreLeLien,
            MenuAction::RedresserLaFleche => Commande::RedresserLaFleche,
            MenuAction::MontrerLesLiens => Commande::MontrerLesLiens,
            MenuAction::AllerAuNoeud => Commande::AllerAuNoeud,
            MenuAction::FermerLaFenetre => Commande::Echap,
            MenuAction::DisposerEnColonnes => Commande::DisposerEnColonnes,
            MenuAction::Ranger => Commande::Ranger,
            MenuAction::DefaireLeRangement => Commande::DefaireLeRangement,
            MenuAction::Grouper => Commande::Grouper,
            MenuAction::EntrerDansLaMembrane => Commande::EntrerDansLaMembrane,
            MenuAction::OuvrirLeChoisi => Commande::OuvrirLeChoisi,
            MenuAction::Operateur(voulu) => Commande::Operateur(voulu),
            MenuAction::Signets => Commande::Signets,
            MenuAction::Enregistrer => Commande::Enregistrer,
            MenuAction::EnregistrerSous => Commande::EnregistrerSous,
            MenuAction::Exporter => Commande::Exporter,
            M::Passe | M::Reglages | M::InterfaceNeuve => return self.du_nom(),
            M::Collaborer | M::Palette | M::Chercher | M::JeterLeDocument => return self.du_nom(),
            M::RenommerOnglet | M::SupprimerOnglet | M::AllerALOnglet(_) => return None,
            M::MiseAJour | M::RetirerLeCoude => return None,
            M::Tableaux | M::TousLesTableaux | M::Partager => return None,
            M::Inviter(_) | M::Partage(_) => return None,
        })
    }

    /// Celles que seul le menu du nom porte (fiche 708).
    fn du_nom(self) -> Option<Commande> {
        Some(match self {
            MenuAction::Passe => Commande::TimeMachine,
            MenuAction::JeterLeDocument => Commande::JeterLeDocument,
            MenuAction::Reglages => Commande::Reglages,
            MenuAction::Collaborer => Commande::Collaborer,
            MenuAction::Palette => Commande::Palette,
            MenuAction::Chercher => Commande::Chercher,
            _ => Commande::InterfaceNeuve,
        })
    }

    /// Parmi celles qui ne sont pas une commande : changerait-elle le document ? Devant le passé, elle se retire.
    pub(super) fn change_le_document(self) -> bool {
        use MenuAction as M;
        let regarde = matches!(self, M::AllerALOnglet(_) | M::Tableaux | M::TousLesTableaux);
        let partage = matches!(self, M::Partager | M::Inviter(_) | M::Partage(_));
        !regarde && !partage && self != M::MiseAJour
    }

    /// Celles qui changent l'image choisie, ou ce qu'elle montre.
    fn sur_une_image(self) -> Option<Commande> {
        Some(match self {
            MenuAction::TrimBorders => Commande::RetirerLesBordures,
            MenuAction::RetournerH => Commande::Retourner(Retournement::Horizontal),
            MenuAction::RetournerV => Commande::Retourner(Retournement::Vertical),
            MenuAction::Origine => Commande::Remettre(Remise::TailleEtAngle),
            MenuAction::CadreDOrigine => Commande::Remettre(Remise::Cadre),
            MenuAction::RendreOpaque => Commande::Remettre(Remise::Opacite),
            MenuAction::PixelsNets => Commande::Affichage(Affichage::PixelsNets),
            MenuAction::Gris => Commande::Affichage(Affichage::Gris),
            MenuAction::LectureAutomatique => Commande::Video(Choix::LectureAutomatique),
            MenuAction::MettreDansLeDocument => Commande::Video(Choix::DansLeDocument),
            MenuAction::Detourer => Commande::Detourer,
            MenuAction::TournerDUnQuart => Commande::TournerDUnQuart,
            MenuAction::ArmerLaPhoto(geste) => Commande::ArmerLaPhoto(geste),
            MenuAction::RetirerLeFondUni => Commande::RetirerLeFondUni,
            _ => return None,
        })
    }
}
