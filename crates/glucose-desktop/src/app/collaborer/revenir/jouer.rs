//! **Le retour se joue sur un autre fil** (🐞 407, fiche 610) : sur une copie du document, qu'il ramène dans la salle, et dont il
//! verse les gestes dans l'histoire. À l'écran, il ne reste qu'à échanger l'ancien contre le neuf ([`super::poser`]).
//!
//! On travaille pendant ce temps. Un geste fait ici, et ce qu'il a joué ne vaut plus : il recommence, tant qu'il le faut. Rien ne
//! presse, et il finit dès qu'on s'arrête le temps d'un tour.

use super::relire::Relue;
use super::Retour;
use crate::app::collaborer::reprise::absence::OuJEnEtais;
use crate::app::lancement::Mandataire;
use crate::app::GlucoseApp;
use crate::persist::ecriture::versement::{Plume, Versement};
use crate::persist::now_millis;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::Ecrit;
use glucose_core::store::{CeQueLaSalleGarde, Manquee, Relecture, Revenu, Store, Touches};
use glucose_core::types::Project;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;

/// **Tout ce qu'il faut pour jouer un retour**, sans rien demander à l'écran.
pub(super) struct Demande {
    pub store: Store,
    /// `None` : ce document n'a pas de fichier.
    pub plume: Option<Plume>,
    pub base: Arc<Project>,
    pub gestes: Arc<Vec<(u64, GestePartage)>>,
    pub lettres: Arc<Vec<Manquee>>,
    pub relue: Option<Arc<Relecture>>,
    pub touches: Option<Touches>,
    pub etais: OuJEnEtais,
    pub sur: Sur,
}

/// Où il mène, et sous quel nom.
#[derive(Clone)]
pub(super) struct Sur {
    /// Le numéro où en est la salle.
    pub n: u64,
    pub marque: String,
    pub ecrivain: bool,
    /// La salle a refusé que j'écrive.
    pub refuse: bool,
    /// La salle trouvée est celle qu'on a connue.
    pub commun: bool,
    /// C'est au contenu de dire si ce document en vient.
    pub a_reconnaitre: bool,
}

/// Les gestes du retour : versés, ou à verser quand ce document n'a pas de fichier.
pub(in crate::app::collaborer) enum Gestes {
    Verses(Box<Versement>),
    AVerser(Vec<Ecrit>),
}

pub(super) struct Fait {
    pub store: Store,
    /// `None` : on n'a pas pu entrer.
    pub revenu: Option<Revenu>,
    pub gestes: Gestes,
}

pub(super) enum Joue {
    /// Ce document ne vient pas de cette salle.
    PasLaSienne,
    Fait(Box<Fait>),
}

/// Un tour parti sur son fil.
pub(super) struct Tour {
    pub recu: mpsc::Receiver<Joue>,
    pub sur: Sur,
    /// La version du document qu'il joue.
    pub version: u64,
}

impl Demande {
    /// **Joue ce retour**, sur le fil où l'on est.
    pub(super) fn jouer(self) -> Joue {
        let (mut store, sur) = (self.store, self.sur);
        let manque = self.etais.ce_qui_manque(&self.lettres);
        let mut salle = CeQueLaSalleGarde {
            base: &self.base,
            gestes: &self.gestes,
            n: sur.n,
            manquees: &manque.manquees,
            deja: &manque.deja,
            miennes: &manque.miennes,
        };
        let retenu = self.etais.retenu;
        if sur.a_reconnaitre && !store.vient_de_cette_salle(&salle, retenu) {
            return Joue::PasLaSienne;
        }
        if !sur.commun {
            // Sans passé commun, rien ne dit ce qui manque.
            (salle.manquees, salle.deja, salle.miennes) = (&[], &[], &[]);
        }
        if sur.refuse {
            store.quitter_le_partage();
        }
        let revenu = match self.relue.map(Arc::unwrap_or_clone) {
            Some(mut relue) => {
                let ensemble = relue.touches.zip(self.touches);
                relue.touches = ensemble.map(|(mut lus, depuis)| {
                    lus.joindre(depuis);
                    lus
                });
                store.revenir_avec(salle, relue, &sur.marque, sur.ecrivain)
            }
            None => {
                let retenu = sur.commun.then_some(retenu);
                store.revenir_dans_la_salle(salle, retenu, &sur.marque, sur.ecrivain)
            }
        };
        let ecrits = store.ecrits_a_consigner();
        let gestes = match self.plume {
            Some(plume) => Gestes::Verses(Box::new(plume.verser(ecrits, &mut store, now_millis()))),
            None => Gestes::AVerser(ecrits),
        };
        Joue::Fait(Box::new(Fait {
            store,
            revenu,
            gestes,
        }))
    }

    /// Le joue sur un autre fil, qui réveille la boucle ; `None` : cet appareil n'en donne pas.
    fn partir(self, reveil: Option<Mandataire>) -> Option<Tour> {
        let (sur, version) = (self.sur.clone(), self.store.version);
        let (envoi, recu) = mpsc::channel();
        let fil = std::thread::Builder::new().name("glucose-revenir".into());
        fil.spawn(move || {
            let _ = envoi.send(self.jouer());
            if let Some(proxy) = &reveil {
                let _ = proxy.send_event(());
            }
        })
        .ok()?;
        Some(Tour { recu, sur, version })
    }
}

/// **Libère ailleurs** ce dont la longueur figerait l'image.
pub(super) fn liberer<T: Send + 'static>(rien: T) {
    let fil = std::thread::Builder::new().name("glucose-liberer".into());
    let _ = fil.spawn(move || drop(rien));
}

impl GlucoseApp {
    /// De quoi jouer le retour, d'après ce qui est là maintenant.
    fn demande(&mut self, n: u64) -> Option<Demande> {
        self.consigner();
        let partage = self.lancement.agents.partage.as_ref();
        let etais = self.ou_j_en_etais(partage?.retour.as_ref()?)?;
        let cp = self.lancement.agents.partage.as_mut()?;
        let (marque, peut_ecrire) = (cp.qui.marque.clone(), cp.code.peut_ecrire());
        let retour = cp.retour.as_mut()?;
        retour.ranger();
        retour.tours += 1;
        Some(Demande {
            store: self.store.copie_pour_un_retour(),
            plume: self.disque.ecriture.as_mut().map(|e| e.plume()),
            base: retour.base.clone()?,
            gestes: Arc::clone(&retour.gestes),
            lettres: Arc::clone(&retour.lettres),
            relue: match &retour.relue {
                Relue::Faite(relue) => Some(Arc::clone(relue)),
                Relue::Pas | Relue::SurLeFil { .. } => None,
            },
            touches: self.disque.touches.clone(),
            etais,
            sur: Sur {
                n: n.max(retour.dernier()),
                marque,
                ecrivain: peut_ecrire && !retour.refuse,
                refuse: retour.refuse,
                commun: retour.a_un_passe_commun(),
                a_reconnaitre: retour.a_reconnaitre,
            },
        })
    }

    fn son_retour(&mut self) -> Option<&mut Retour> {
        self.lancement
            .agents
            .partage
            .as_mut()?
            .retour
            .as_deref_mut()
    }

    /// **Joue le retour ici**, d'un trait : personne ne regarde, ou aucun autre fil ne le peut.
    pub(super) fn jouer_ici(&mut self, n: u64) -> Option<(Joue, Sur)> {
        let demande = self.demande(n)?;
        let sur = demande.sur.clone();
        Some((demande.jouer(), sur))
    }

    /// **Où en est le retour** : `Some`, il ne reste qu'à le poser. Un geste ouvert ne lance aucun tour : il attend le lâcher.
    pub(super) fn tour_du_retour(&mut self, n: u64) -> Option<(Joue, Sur)> {
        if let Some(tour) = self.son_retour()?.tour.take() {
            match tour.recu.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.son_retour()?.tour = Some(tour);
                    return None;
                }
                Ok(joue) if self.vaut_encore(&joue, tour.version) => return Some((joue, tour.sur)),
                Ok(joue) => liberer(joue),
                Err(TryRecvError::Disconnected) => return self.jouer_ici(n),
            }
        }
        if self.store.in_live_edit() {
            return None;
        }
        // Une fois : aux tours d'après, la saisie qu'on a rouverte ne se ferme pas sous les doigts.
        if self.son_retour()?.tours == 0 {
            self.terminer_les_gestes_en_cours();
        }
        let reveil = self.lancement.reveil.clone();
        let Some(tour) = self.demande(n)?.partir(reveil) else {
            return self.jouer_ici(n);
        };
        self.son_retour()?.tour = Some(tour);
        None
    }

    /// **Rien ne s'est fait ici depuis** que ce tour a pris sa copie : ni geste ouvert, ni document changé, ni histoire allongée.
    fn vaut_encore(&mut self, joue: &Joue, version: u64) -> bool {
        self.consigner();
        if self.store.in_live_edit() || self.store.version != version {
            return false;
        }
        let Joue::Fait(fait) = joue else {
            return true;
        };
        match (&fait.gestes, self.disque.ecriture.as_mut()) {
            (Gestes::Verses(v), Some(e)) => e.attend(v),
            (Gestes::AVerser(_), None) => true,
            _ => false,
        }
    }
}
