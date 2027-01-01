//! **Une question que personne n'a demandée** (🐞 433, fiche 622) s'ouvre sans réponse en évidence : elle peut arriver au milieu
//! d'une phrase, et la touche Entrée qui la finit n'y répond pas. Un accord est un geste voulu.

use super::Suite;

impl Suite {
    /// **Glucose pose-t-il celle-ci de lui-même ?** Chaque suite est nommée, exprès : une question neuve ne compile pas sans le
    /// dire. Celle qu'un geste peut poser aussi passe alors par `demander_sur_un_geste`.
    pub fn vient_seule(&self) -> bool {
        match self {
            Suite::Telemetrie
            | Suite::MiseAJour(_)
            | Suite::Certificats
            | Suite::InterfaceNeuve
            | Suite::Agent(_)
            | Suite::AccordPublic(_)
            | Suite::TexteDeloge(_)
            | Suite::CopieDeSecours(_)
            | Suite::Reparer
            | Suite::OuvrirLeRecu(_)
            | Suite::Rouvrir(_) => true,
            Suite::NouveauDocument
            | Suite::OublierLesAgents
            | Suite::OuvrirMonRideau(_)
            | Suite::EmporterUnRideau(_)
            | Suite::Collaborer
            | Suite::PortePublique
            | Suite::PorteDuCanevas(_)
            | Suite::ViderLesJetes
            | Suite::Jetes(_)
            | Suite::Script(_)
            | Suite::Plugin(_)
            | Suite::Oublier(_)
            | Suite::Gerer(_)
            | Suite::Renommer(_)
            | Suite::Fermer(_)
            | Suite::Laisser(_)
            | Suite::CopieMd
            | Suite::MisesAJour
            | Suite::Minicarte
            | Suite::Essais
            | Suite::Grain
            | Suite::Teinte
            | Suite::Reglages
            | Suite::PremierContour(_)
            | Suite::CEstMoi { .. }
            | Suite::Canevas
            | Suite::Sujets
            | Suite::Rejoindre
            | Suite::Retrouver(_)
            | Suite::Identite(_)
            | Suite::ApiPublique
            | Suite::ClefIa(_)
            | Suite::RetirerUneIa
            | Suite::UnAcces(_)
            | Suite::SesDocuments { .. }
            | Suite::Signets
            | Suite::RemplacerUnSignet
            | Suite::Ajouter(_)
            | Suite::Exporter
            | Suite::ExporterEnImage(_)
            | Suite::ExporterLesPhotos(..)
            | Suite::ArreterLExport
            | Suite::FlecheEnDouble { .. }
            | Suite::OuvrirLaTuile(_)
            | Suite::Ailleurs(_)
            | Suite::EcrireLaCase { .. }
            | Suite::Dater { .. }
            | Suite::Palette(_)
            | Suite::Raccourci(_)
            | Suite::RetablirLesRaccourcis
            | Suite::Preset(_)
            | Suite::EnregistrerLePreset
            | Suite::Videos { .. }
            | Suite::RenommerLeDossier { .. }
            | Suite::NommerLeChamp { .. }
            | Suite::Chemin(_) => false,
        }
    }
}
