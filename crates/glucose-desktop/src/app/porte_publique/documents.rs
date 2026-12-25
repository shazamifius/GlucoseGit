//! **Reprendre un document à une IA, et lui laisser les autres** (🐞 317). Celle qui n'en a qu'un se retire d'un
//! seul clic, comme avant.

use super::acces::RETIRER;
use crate::agents::publique::accords::{Accord, Document};
use crate::app::GlucoseApp;
use crate::persist::documents::MONTRES;
use crate::ui::question::{Famille, Precision, Question, Reponse, Suite};

/// Ce que la liste dit des documents qui ne sont plus à leur place.
pub(super) fn dire_les_introuvables(a: &Accord) -> String {
    let nommes = a.lesquels().map_or(&[][..], |ou| ou.nommes());
    let noms: Vec<String> = (nommes.iter().filter(|d| d.introuvable()))
        .map(Document::nom)
        .collect();
    match noms.len() {
        0 => String::new(),
        1 => format!(" ; {} est introuvable à sa place", noms[0]),
        _ => format!(" ; introuvables à leur place : {}", noms.join(", ")),
    }
}

impl GlucoseApp {
    /// **« Retirer »** : l'IA, si elle n'a qu'un document ; sinon, la question demande lequel. Rend ce qui a eu lieu,
    /// ou rien si la question se pose.
    pub(super) fn retirer_ou_demander_lequel(&mut self, client_id: &str) -> Option<String> {
        let accords = self.les_ia_de_la_porte().unwrap_or_default();
        let accord = accords.into_iter().find(|a| a.client_id == client_id);
        let nommes = (accord.as_ref()).and_then(|a| Some(a.lesquels()?.nommes()));
        match (&accord, nommes) {
            (Some(a), Some(docs)) if docs.len() > 1 => {
                self.demander_lequel(a, docs);
                None
            }
            _ => Some(self.retirer_l_ia(client_id)),
        }
    }

    fn demander_lequel(&mut self, a: &Accord, docs: &[Document]) {
        // Le plus récent d'abord ; deux rangées sont prises.
        let docs: Vec<&Document> = docs.iter().rev().take(MONTRES - 2).collect();
        let rangee = |i| Reponse::De(Famille::DocumentDUneIa, i);
        let mut choix: Vec<(String, Reponse)> = (docs.iter().enumerate())
            .map(|(i, d)| (format!("Lui reprendre {}", d.nom()), rangee(i)))
            .collect();
        choix.push(("Lui reprendre tout son accès".into(), RETIRER));
        choix.push(("Revenir".into(), Reponse::Annuler));
        let precisions = (docs.iter().enumerate())
            .map(|(i, d)| {
                let (texte, introuvable) = match (d.introuvable(), d.cette_fois) {
                    (true, _) => ("introuvable", true),
                    (false, true) => ("pour cette fois", false),
                    (false, false) => ("", false),
                };
                let precision = Precision {
                    texte: texte.into(),
                    introuvable,
                    ..Default::default()
                };
                (rangee(i), precision)
            })
            .collect();
        let question = Question {
            titre: format!("Ce que tu reprends à {}", a.hote),
            texte: format!(
                "{} garde les autres. Ce qu'elle a posé dans tes documents y reste.",
                a.signature()
            ),
            focus: choix.len() - 1,
            choix,
            precisions,
            ..Default::default()
        };
        let suite = Suite::SesDocuments {
            client: a.client_id.clone(),
            documents: docs.iter().map(|d| d.tenu.clone()).collect(),
        };
        self.demander(question, suite);
    }

    /// Sa réponse : un document repris, tous, ou aucun. La liste revient, et dit ce qui a eu lieu.
    pub(crate) fn reprendre_un_document(
        &mut self,
        client: &str,
        documents: &[String],
        reponse: Reponse,
    ) {
        let note = match reponse {
            RETIRER => self.retirer_l_ia(client),
            Reponse::De(Famille::DocumentDUneIa, i) => match documents.get(i) {
                Some(tenu) => self.fermer_un_document(client, tenu),
                None => String::new(),
            },
            _ => String::new(),
        };
        self.redire_les_ia(&note);
    }

    fn fermer_un_document(&mut self, client: &str, tenu: &str) -> String {
        let fait = self.sur_l_etat_de_la_porte(|etat| etat.fermer_un_document(client, tenu));
        match fait {
            None => "Ce document n'est plus dans son accès.".into(),
            Some((d, Ok(()))) => format!("{} n'est plus à elle.", d.nom()),
            Some((d, Err(e))) => format!(
                "{} n'est plus à elle, mais le disque ne l'a pas noté ({e}) : au prochain lancement, elle l'aurait \
                 encore.",
                d.nom()
            ),
        }
    }
}
