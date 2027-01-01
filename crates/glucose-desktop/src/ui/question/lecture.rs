//! **Lire avant d'accorder** (LIRE-1, fiches 568 et 569) : une réponse qui donne un accès, installe ou détruit ne
//! s'allume pas tant que le texte de sa question n'a pas pu être vu jusqu'au bout. Un téléphone couché montrait
//! « Autoriser » sans une ligne de ce qu'on autorisait.

use super::{Famille, Placee, Question, Reponse, Suite};

impl Suite {
    /// **Cette réponse engage-t-elle ?** Chaque suite est nommée, exprès : une question neuve ne compile pas sans le dire.
    pub fn engage(&self, reponse: Reponse) -> bool {
        let oui = reponse == Reponse::Oui;
        let choisie = matches!(reponse, Reponse::Choix(_));
        match self {
            Suite::AccordPublic(e) => e.donne(reponse),
            Suite::PorteDuCanevas(page) => page.donne(reponse),
            Suite::Agent(_) => oui || choisie,
            // Un rang pair autorise un agent remis à plus tard, un impair le refuse.
            Suite::OublierLesAgents => matches!(reponse, Reponse::Choix(n) if n % 2 == 0),
            Suite::OuvrirMonRideau(_) => choisie,
            Suite::Collaborer => oui || donne_un_acces(reponse),
            Suite::PortePublique
            | Suite::Telemetrie
            | Suite::Certificats
            | Suite::ViderLesJetes
            | Suite::EmporterUnRideau(_)
            | Suite::Reparer
            | Suite::Script(_)
            | Suite::PremierContour(_)
            | Suite::Plugin(_) => oui,
            Suite::NouveauDocument
            | Suite::InterfaceNeuve
            | Suite::CEstMoi { .. }
            | Suite::Oublier(_)
            | Suite::OuvrirLeRecu(_)
            | Suite::Rouvrir(_)
            | Suite::Gerer(_)
            | Suite::Jetes(_)
            | Suite::Renommer(_)
            | Suite::Fermer(_)
            | Suite::Laisser(_)
            // Les notes d'une version peuvent être longues, et Glucose l'a déjà vérifiée.
            | Suite::MiseAJour(_)
            | Suite::CopieMd
            | Suite::MisesAJour
            | Suite::Minicarte
            | Suite::Essais
            | Suite::Grain
            | Suite::Teinte
            | Suite::Reglages
            | Suite::TexteDeloge(_)
            | Suite::Canevas
            | Suite::Sujets
            | Suite::CopieDeSecours(_)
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

/// Permettre une IA, rouvrir un appareil : c'est lui donner un accès.
fn donne_un_acces(reponse: Reponse) -> bool {
    matches!(
        reponse,
        Reponse::De(Famille::IaPermise | Famille::AppareilARouvrir, _)
    )
}

impl Question {
    /// Retient ce qui engage, et si ce texte a déjà été lu jusqu'au bout : un réglage changé ne le fait pas relire.
    pub fn a_lire_d_abord(&mut self, suite: &Suite, deja_lu: &str) {
        let engagent = self.choix.iter().map(|(_, r)| *r);
        self.apres_lecture = engagent.filter(|r| suite.engage(*r)).collect();
        self.lu = self.texte == deja_lu;
    }
}

impl Placee {
    /// Ce qui est à l'écran va jusqu'à la fin du texte. Les pages se lisent dans l'ordre : le début a été vu avant.
    pub fn montre_la_fin(&self) -> bool {
        match self.suite {
            Some((_, suite)) => suite == Reponse::LireLaSuite(0),
            None => !self.cache,
        }
    }
}
