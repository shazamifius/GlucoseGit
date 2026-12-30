//! **Ce que l'écrivain tient d'un geste à l'autre** : qui signe, combien de gestes le fichier porte, le nom de chacun, jusqu'où il va.
//!
//! Elle ne connaît ni le disque ni le scribe : un geste y entre, elle ajoute à une liste les ordres qu'il demande. Des milliers de
//! gestes venus d'un coup, au retour d'une longue absence, se confient ainsi en un seul ordre (🐞 407, fiche 610).

use super::noms::Noms;
use super::trace::Trace;
use super::Ouvert;
use crate::persist::scribe::Ordre;
use glucose_core::persist::histoire::{self, nature, Auteur, Geste};
use glucose_core::store::journal::{Main, Transaction};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(super) struct Tenue {
    /// Qui écrit : un identifiant par lancement — l'humain (MAIN-1).
    auteur: u64,
    /// Les auteurs que ce fichier déclare déjà (MAIN-1).
    declares: HashSet<u64>,
    /// Le rang du dernier geste de chaque auteur : ce qu'un écrit commente par défaut (NOTE-1).
    derniers: HashMap<u64, usize>,
    /// Combien de gestes le fichier porte.
    pub(super) gestes: usize,
    /// Les gestes écrits que la réglette de la Time Machine ne compte pas encore.
    pub(super) a_noter: usize,
    /// Le nom de chaque geste partagé écrit pendant ce lancement, et son rang (fiche 269).
    pub(super) noms: Noms,
    /// De quoi reconnaître ce document, et jusqu'où il va ([`super::trace`]).
    pub(super) trace: Trace,
}

impl Tenue {
    pub(super) fn neuve(auteur: u64, trace: Trace) -> Self {
        Self {
            auteur,
            declares: HashSet::new(),
            derniers: HashMap::new(),
            gestes: 0,
            a_noter: 0,
            noms: Noms::default(),
            trace,
        }
    }

    /// Continue ce fichier, tel qu'on vient de le lire.
    pub(super) fn reprendre(&mut self, ouvert: &Ouvert) {
        self.gestes = ouvert.gestes.len();
        self.declares = ouvert.auteurs.keys().copied().collect();
        let gestes = ouvert.gestes.iter().enumerate();
        self.derniers = gestes.map(|(rang, g)| (g.auteur, rang)).collect();
    }

    /// **L'identifiant dont cette main signe** (MAIN-1) : celui du lancement pour l'humain ; pour un agent ou un participant
    /// (CLIENT-1), le sien, déclaré une fois par fichier, avant son premier geste.
    pub(super) fn signer(&mut self, main: &Main, ordres: &mut Vec<Ordre>) -> u64 {
        let Some(auteur) = Auteur::d_une_main(main) else {
            return self.auteur;
        };
        self.declarer(&auteur, ordres);
        auteur.id
    }

    pub(super) fn declarer(&mut self, auteur: &Auteur, ordres: &mut Vec<Ordre>) {
        if self.declares.insert(auteur.id) {
            ordres.push(Ordre::Entree {
                nature: nature::AUTEUR,
                contenu: histoire::contenu_auteur(auteur),
            });
        }
    }

    pub(super) fn combien_d_auteurs(&self) -> usize {
        self.declares.len()
    }

    /// Le rang du dernier geste que cette main a fait.
    pub(super) fn dernier_de(&self, main: &Main) -> Option<usize> {
        let qui = Auteur::d_une_main(main).map_or(self.auteur, |a| a.id);
        self.derniers.get(&qui).copied()
    }

    /// **Un geste de plus** : ce qu'il faut en écrire s'ajoute à `ordres`, que le scribe encodera (fiche 326). Rend son rang.
    pub(super) fn geste(
        &mut self,
        (main, transaction, nom): (&Main, Transaction, Option<String>),
        instant: i64,
        ordres: &mut Vec<Ordre>,
    ) -> usize {
        let auteur = self.signer(main, ordres);
        let rang = self.gestes;
        self.derniers.insert(auteur, rang);
        if let Some(nom) = nom {
            self.noms.retenir(nom, rang);
            self.noms.retenir_ce_qu_il_touche(rang, &transaction);
        }
        self.gestes += 1;
        self.trace = self.trace.apres(self.gestes, instant, auteur);
        self.a_noter += 1;
        ordres.push(Ordre::Geste(Geste {
            instant,
            auteur,
            transaction,
        }));
        rang
    }
}
