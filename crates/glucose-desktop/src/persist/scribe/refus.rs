//! **Ce que le disque a refusé attend son tour** (🐞 278, fiche 530 § 8) : plein, retiré, coupé un instant, il refuse une
//! écriture ; elle reste ici avec tout ce qui la suit, dans l'ordre, et repart dès qu'il accepte de nouveau.
//!
//! Rien ne manque donc jamais au milieu du fichier. Une entrée sautée faisait passer la suivante, intacte, pour abîmée : à
//! la réouverture, tout ce qui la suivait ne se montrait plus. **Et tant que quelque chose attend, rien n'est
//! « enregistré »** : `synchroniser` le dit à chaque fois, le texte en cours de frappe garde son fichier à côté, et un canevas
//! partagé ne promet pas à sa salle ce que le fichier n'a pas (🐞 270).
//!
//! **Une image n'arrête pas les autres** : trop grosse pour la place qui reste, elle attend seule, et le texte passe. Son
//! geste ne porte que sa clé ; ses octets se lisent où qu'ils soient dans le fichier.

use super::octets::{lire_les_octets, Octets};
use super::{Ordre, Plume};
use crate::persist::objets::Objets;
use crate::plateforme::Reveil;
use glucose_core::persist::histoire::{self, nature};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::OnceLock;
use std::time::Duration;

/// De quoi réveiller la boucle quand le disque refuse, puis quand il accepte : l'écran le dit tant que cela dure.
static REVEIL: OnceLock<Reveil> = OnceLock::new();

pub fn brancher(reveil: Reveil) {
    let _ = REVEIL.set(reveil);
}

pub(super) fn reveiller() {
    if let Some(reveil) = REVEIL.get() {
        reveil();
    }
}

/// Entre deux essais, quand personne n'écrit plus rien : le temps qu'on libère de la place ou qu'on rebranche une clé.
const RESSAI: Duration = Duration::from_secs(1);

/// Pourquoi un ordre ne s'est pas écrit.
pub(super) enum Refus {
    /// Le disque : le même ordre s'y écrira plus tard.
    Disque(String),
    /// Lui-même : une image vide, illisible, jamais arrivée. L'attendre n'y changerait rien.
    Lui(String),
}

/// Ce que la file du scribe donne.
pub(super) enum Venu {
    Ordre(Ordre),
    /// Rien, mais il y a de quoi réessayer.
    Rien,
    /// Plus personne n'écrira.
    Fin,
}

impl Plume {
    /// Le prochain ordre. Ce qui a été refusé se réessaie de lui-même : sans cela, le scribe dormait jusqu'au geste
    /// suivant, et Glucose tué entre-temps perdait ce que le disque aurait pris.
    pub(super) fn attendre(&self, recu: &Receiver<Ordre>) -> Venu {
        if self.en_attente() == 0 {
            return recu.recv().map_or(Venu::Fin, Venu::Ordre);
        }
        match recu.recv_timeout(RESSAI) {
            Ok(ordre) => Venu::Ordre(ordre),
            Err(RecvTimeoutError::Timeout) => Venu::Rien,
            Err(RecvTimeoutError::Disconnected) => Venu::Fin,
        }
    }

    /// Combien d'écritures attendent le disque, la dernière poussée et la frappe à garder comprises.
    pub(super) fn en_attente(&self) -> usize {
        let saisie = usize::from(self.saisie_due.is_some());
        self.refuses.len() + usize::from(self.a_repousser) + saisie
    }

    /// **Écrit cet ordre, après ceux qui attendent déjà.**
    pub(super) fn a_la_suite(&mut self, ordre: Ordre, objets: &Objets) -> Result<(), String> {
        // De deux frappes à garder, la dernière dit tout.
        if let (Ordre::Saisie(_), Some(Ordre::Saisie(_))) = (&ordre, self.refuses.back()) {
            self.refuses.pop_back();
            if let Some(abri) = &mut self.abri {
                abri.tenus = abri.tenus.min(self.refuses.len());
            }
        }
        let d_autres = !self.refuses.is_empty();
        self.refuses.push_back(ordre);
        if d_autres {
            // Le tour réessaiera une fois pour tous.
            return Ok(());
        }
        self.reessayer(objets)
    }

    /// **Écrit ce qui attend, dans l'ordre**, jusqu'au premier refus du disque : il reste en tête, et ce qui le suit avec lui.
    /// Rend ce qu'il y a à dire — un même refus ne se dit qu'une fois, jusqu'à ce que le disque accepte de nouveau.
    pub(super) fn reessayer(&mut self, objets: &Objets) -> Result<(), String> {
        let (mut restent, mut refus, mut a_dire) = (VecDeque::new(), None, None);
        while let Some(ordre) = self.refuses.pop_front() {
            let image = matches!(ordre, Ordre::Sceller { .. });
            match self.ecrire(ordre, objets).map_err(|e| *e) {
                Ok(()) => {}
                Err((_, Refus::Lui(e))) => a_dire = Some(e),
                Err((ordre, Refus::Disque(e))) => {
                    refus.get_or_insert(e);
                    restent.extend(ordre);
                    if !image {
                        break;
                    }
                }
            }
        }
        restent.append(&mut self.refuses);
        self.refuses = restent;
        let deja_dit = self.refus.is_some();
        self.refus = refus;
        if !deja_dit {
            a_dire = self.refus.clone().or(a_dire);
        }
        a_dire.map_or(Ok(()), Err)
    }

    /// Écrit un ordre ; refusé par le disque, il revient tel qu'il pourra se réécrire.
    fn ecrire(&mut self, ordre: Ordre, objets: &Objets) -> Result<(), Box<(Option<Ordre>, Refus)>> {
        let disque = |ordre, e| Box::new((Some(ordre), Refus::Disque(e)));
        match ordre {
            Ordre::Entree { nature, contenu } => self
                .entree(nature, &contenu)
                .map_err(|e| disque(Ordre::Entree { nature, contenu }, e)),
            Ordre::Geste(g) => self
                .entree(nature::GESTE, &histoire::contenu_geste(&g))
                .map_err(|e| disque(Ordre::Geste(g), e)),
            // Accrochée ici, au dernier geste écrit avant elle : elle a pu attendre avec lui.
            Ordre::Saisie(s) => {
                self.saisie_due = Some(s.map(|s| (self.dernier_geste, s)));
                Ok(())
            }
            Ordre::Sceller { cle, octets } => {
                let lui = |e| Box::new((None, Refus::Lui(e)));
                let octets = lire_les_octets(&cle, octets).map_err(lui)?;
                self.sceller(&cle, &octets, objets).map_err(|r| {
                    // Lus une fois : une promesse ne se tient pas deux.
                    let octets = Octets::Memoire(octets);
                    Box::new((Some(Ordre::Sceller { cle, octets }), r))
                })
            }
            _ => Ok(()),
        }
    }
}
