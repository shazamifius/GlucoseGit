//! **Servir une IA branchée sur une seule membrane** (fiche 559) : retrouver son accès, s'assurer que c'est
//! bien ce document, et ne rien écrire ni rendre qu'il ne permette encore.
//!
//! # ACCES-2 — l'accès se relit, il ne se retient pas
//!
//! L'appel n'apporte que l'empreinte de sa clé. L'accès se relit au guichet au moment de s'en servir, puis
//! juste avant que le juge n'écrive ; la réponse, elle, redemande si la clé vaut encore en quittant Glucose
//! ([`crate::agents::publique::http::Reponse::laisser_partir`]).
//!
//! # ACCES-3 — un document se reconnaît à son fichier
//!
//! Un accès vaut pour le fichier que Glucose tient ouvert, par ce qui le reconnaît
//! ([`crate::persist::ecriture::Ecriture::document_tenu`]) : renommé ou déplacé, il le garde ; une copie, ou un autre fichier posé au
//! même endroit, en a un autre. Ce qu'on ne sait pas reconnaître est fermé.

use crate::agents::json::Json;
use crate::agents::publique::accords::{self, Droits, Etat};
use crate::agents::{outils, protocole, Demande};
use crate::app::GlucoseApp;
use crate::ui::question::Suite;
use glucose_core::store::enclos::Acces;
use std::sync::PoisonError;

/// L'utilisateur a repris l'accès pendant l'appel. La réponse part en refus de clé : ceci ne se lit que si
/// elle n'en avait pas.
const RETIRE: &str = "l'utilisateur t'a retiré cet accès";
/// Un autre document est ouvert, ou aucun fichier ne le tient : l'accès dort.
const PAS_OUVERT: &str =
    "l'accès que l'utilisateur t'a donné vaut pour un document qui n'est pas ouvert : réessayer seul n'y changera rien. \
     Dis-le-lui : qu'il le rouvre, ou, s'il a rejoint ce canevas avec son code, qu'il regarde dans son Glucose ce qui \
     t'attend. Puis réessaie, pas en boucle";
/// Le canevas ne se modifie plus sur cet appareil, ou n'y laisse entrer aucune IA. Pas la raison : elle
/// dirait avec qui il est partagé.
const FERME: &str = "ta membrane est fermée pour l'instant : demande à l'utilisateur";

/// Un accès d'avant, qui ne dit pas pour quel document.
const D_AVANT: &str =
    "l'utilisateur doit dire ce que tu gardes de cet accès ; la question est dans son Glucose : \
     réessaie après sa réponse, pas en boucle";
/// L'utilisateur vient de changer ce que cet accès atteint.
const CHANGE: &str =
    "l'utilisateur vient de changer ton accès : relis la liste de tes outils, puis recommence";

impl GlucoseApp {
    /// **L'accès de cette clé, tel qu'il est maintenant** — s'il vaut pour le document ouvert.
    pub(crate) fn l_acces_de(&self, cle: Option<&str>) -> Result<Acces, String> {
        if let Some(issue) = cle.and_then(|cle| self.l_acces_du_canevas(cle)) {
            return issue;
        }
        let etat = self.etat_de_la_porte()?;
        let accord = cle.and_then(|cle| etat.accord_de(cle));
        let accord = accord.map(|a| (&a.droits, a.signature()));
        let Some((Droits::Membrane(chez), signature)) = accord else {
            return Err(RETIRE.into());
        };
        let tenu = self
            .disque
            .ecriture
            .as_ref()
            .and_then(|e| e.document_tenu());
        match tenu.as_ref() == Some(&chez.document) {
            true => Ok(chez.acces(signature)),
            false => Err(PAS_OUVERT.into()),
        }
    }

    /// Ce que fait `geste` porte le nom de cet agent.
    pub(crate) fn signer_du_nom_de<R>(
        &mut self,
        client: &str,
        geste: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let main = glucose_core::store::journal::Main::Agent(client.to_string());
        let avant = std::mem::replace(&mut self.store.journal.main, main);
        let fait = geste(self);
        self.store.journal.main = avant;
        fait
    }

    /// **Ce que son accès permet, relu maintenant** : un appel d'une seule membrane se sert à part ; un accès
    /// d'avant attend sa réponse (ACCES-4) ; un accès à d'autres documents n'ouvre pas celui-ci (ACCES-6) ; un accès restreint pendant que l'appel attendait ne le sert plus.
    /// Rend l'appel s'il peut suivre le chemin de tous.
    pub(crate) fn selon_son_acces(&mut self, d: Demande) -> Option<Demande> {
        if d.appel.portee.membrane {
            self.servir_dans_sa_membrane(d);
            return None;
        }
        let Some(cle) = d.cle.as_deref() else {
            return Some(d);
        };
        let etat = self.etat_de_la_porte().ok();
        let accord = etat.as_ref().and_then(|e| e.accord_de(cle));
        let pourquoi = match accord {
            None => RETIRE,
            Some(a) if a.attend_sa_reponse() => {
                self.demander_pour_un_acces_d_avant(a);
                D_AVANT
            }
            Some(a) if a.portee() != d.appel.portee => CHANGE,
            Some(a) if self.ouvre_ce_document(a) => return Some(d),
            // Ni le nom de celui qui est ouvert, ni même qu'il y en a un.
            Some(_) => PAS_OUVERT,
        };
        rendre(d, Err(pourquoi.into()));
        None
    }

    /// **Sert un appel fait dans une seule membrane.** Aucun de ses refus ne dit rien du reste.
    pub(crate) fn servir_dans_sa_membrane(&mut self, d: Demande) {
        let lit = outils::lit_seulement(&d.appel.nom);
        let ferme = self.les_ia_sont_refusees_ici() || (self.store.lecteur() && !lit);
        let acces = match ferme {
            true => Err(FERME.to_string()),
            false => self.l_acces_de(d.cle.as_deref()),
        };
        let acces = match acces {
            Ok(acces) => acces,
            Err(pourquoi) => {
                if !ferme {
                    self.dire_qu_elle_attend(d.cle.as_deref());
                }
                return rendre(d, Err(pourquoi));
            }
        };
        self.temoigner(&d.appel.client, &acces.tableau);
        if d.appel.nom == "glucose_voir" {
            return match self.photo_d_un_enclos(&acces, &d.appel.arguments) {
                Ok(photo) => self.montrer_a_part(d, photo),
                Err(pourquoi) => rendre(d, Err(pourquoi)),
            };
        }
        let cle = d.cle.clone();
        let encore = |app: &Self| app.l_acces_de(cle.as_deref());
        let joue = self.jouer_ou_mesurer(d, |app, d| {
            app.signer_du_nom_de(&d.appel.client, |app| {
                app.executer_dans_un_enclos(&acces, &encore, &d.appel.nom, &d.appel.arguments)
            })
        });
        if let Some((d, issue)) = joue {
            if !lit {
                self.confier_ce_que_l_ia_a_fait(cle.as_deref());
            }
            if let (Ok(_), Some(cle)) = (&issue, cle.as_deref()) {
                self.finir_le_passage(cle);
            }
            rendre(d, issue);
        }
    }

    /// **Le document a changé de fichier sous la main de Glucose** : allégé, nommé, renommé. Ses accès le
    /// suivent. Une copie n'en est pas un changement ([`crate::persist::ecriture::Ecriture::son_fichier_a_change`]).
    pub(crate) fn les_acces_suivent_le_document(&mut self) {
        if let Some(e) = self.disque.ecriture.as_mut() {
            let change = e.son_fichier_a_change();
            self.les_acces_suivent(change);
        }
    }

    /// `change` : à quoi le document se reconnaissait, et à quoi il se reconnaît.
    pub(crate) fn les_acces_suivent(&mut self, change: Option<(String, String)>) {
        let Some((avant, apres)) = change else {
            return;
        };
        self.lancement.agents.acces.tues.suivre(&avant, &apres);
        // La question ouverte nomme toujours ce document-là.
        if let Some((_, Suite::AccordPublic(e))) = &mut self.ui.question {
            if e.ici.tenu.as_ref() == Some(&avant) {
                e.ici.tenu = Some(apres.clone());
            }
        }
        let chemin = &self.disque.porte_publique;
        let suivre = |etat: &mut Etat| match etat.suivre_le_document(&avant, &apres) {
            true => accords::enregistrer(chemin, etat),
            false => Ok(()),
        };
        let fait = match &self.lancement.agents.publique {
            Some(l) => suivre(
                &mut l
                    .guichet
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .etat,
            ),
            // Aucune IA n'a jamais eu la porte : rien à lire, rien à écrire.
            None if !chemin.exists() => Ok(()),
            None => accords::charger(chemin).and_then(|mut etat| suivre(&mut etat)),
        };
        if let Err(e) = fait {
            crate::dire_erreur!("[Glucose] porte publique, le document change de fichier : {e}");
        }
    }
}

fn rendre(d: Demande, issue: Result<Json, String>) {
    // L'IA est peut-être partie : sa réponse n'a plus personne à qui aller.
    let _ = d.reponse.send(protocole::reponse_d_outil(&d.appel, issue));
}

#[cfg(test)]
mod tests;
