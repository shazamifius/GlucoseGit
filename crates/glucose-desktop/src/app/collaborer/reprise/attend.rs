//! **Ce que les autres n'ont pas encore** (fiche 743) : la question de la fermeture le disait ; la liste des documents le dit à sa
//! place.

use super::{lire, tous, Souvenir, Trace};
use crate::app::GlucoseApp;
use crate::persist::ecriture::Ecriture;
use crate::persist::recents::{PAS_ENVOYE, PAS_SUR};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// **Les documents dont les autres n'ont pas tout**, et ce que la liste en dit : quand on les a fermés, quelque chose attendait
/// encore ; ou Glucose a été tué, et l'on ne sait pas. Ce qui manque partira à leur prochaine ouverture. D'un partage fermé par une
/// version d'avant, rien : elle l'avait demandé en fermant, et tous le diraient ensemble le jour d'une mise à jour.
pub(crate) fn pas_tout_envoyes(fichier: &Path) -> HashMap<PathBuf, &'static str> {
    let dit = |s: Souvenir| match s.attendaient.filter(|_| s.dedans) {
        Some(0) => None,
        Some(_) => Some(PAS_ENVOYE),
        None => (s.dedans && s.ouvert).then_some(PAS_SUR),
    };
    (tous(fichier).iter())
        .filter_map(|(d, s)| Some((PathBuf::from(d), dit(Souvenir::lu(s)?)?)))
        .collect()
}

impl GlucoseApp {
    /// **Ce que le document partagé laisse en se fermant**, tout consigné : son code, et le dernier
    /// numéro de la salle qu'il contient — retenu une fois le fichier synchronisé.
    ///
    /// Pas encore revenu dans la salle, rien ne se calcule : celui du disque reste, et redit ce qu'on savait en la quittant.
    pub(crate) fn souvenir_du_canevas(&self) -> Option<(String, Souvenir)> {
        // Hors de sa salle, ce document n'a rien de neuf à en dire.
        self.lancement.agents.partage.as_ref()?;
        let document = self.document_du_canevas()?;
        let trace = self.disque.ecriture.as_ref().map(Ecriture::trace);
        let attendaient = self.ce_qui_attend(trace);
        // Une lettre refusée arrête la borne avant elle (🐞 133), pas ce que l'histoire d'ici contient.
        let s = match (self.store.borne_sure(), self.vu_maintenant()) {
            (Some(retenu), Some(vu)) => self.souvenir_dedans(retenu, vu, trace)?,
            _ => lire(&self.disque.canevas, &document)?,
        };
        Some((
            document,
            Souvenir {
                attendaient,
                ouvert: attendaient.is_none(),
                ..s
            },
        ))
    }

    /// **Combien de mes gestes la salle n'a pas encore.** Pas revenu dans la salle, on sait ce qu'on savait en la quittant, si rien ne
    /// s'est écrit depuis ; sinon, on ne sait plus.
    fn ce_qui_attend(&self, trace: Option<Trace>) -> Option<usize> {
        if let Some(p) = self.store.partage.as_ref() {
            return Some(p.en_attente());
        }
        let (combien, ou) = self.lancement.agents.partage.as_ref()?.borne.su?;
        (trace == Some(ou)).then_some(combien)
    }
}
