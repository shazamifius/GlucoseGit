//! **La vie du fil d'écriture** (sortie de [`super`]) : il dort, écrit tout ce qui attend, pousse, répond, se rendort. Chaque
//! pas se joue sous un filet ([`super::chute`]) : une faute ne l'arrête pas.

use super::chute::{tenter, SANS_SUITE};
use super::refus::{self, Attendu, Attentes, Venu};
use super::{Objets, Ordre, Plume};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

impl super::Scribe {
    /// **Le quitte sans l'attendre** (🐞 492) : son fil n'est plus à personne.
    pub(in crate::persist) fn laisser(mut self) {
        self.fil = None;
    }
}

pub(super) fn vie(
    mut plume: Plume,
    recu: &Receiver<Ordre>,
    objets: &Arc<Objets>,
    (erreur, attente, a_l_abri): (&Mutex<Option<String>>, &AtomicUsize, &AtomicBool),
) {
    loop {
        let mut ordre = match plume.attendre(recu) {
            Venu::Ordre(o) => Some(o),
            Venu::Rien => None,
            Venu::Fin => break,
        };
        let mut attentes = Attentes::new();
        while let Some(o) = ordre.take() {
            if let Err(e) = tenter(|| plume.traiter(o, objets, &mut attentes))
                .unwrap_or_else(|_| Err(SANS_SUITE.to_string()))
            {
                signaler(erreur, &e);
            }
            ordre = recu.try_recv().ok();
        }
        // Il demande si tout y est : ce qui pèse se réessaie maintenant, et une faute aussi.
        let maintenant = (attentes.iter()).any(|(_, quoi)| *quoi != Attendu::Textes);
        if !attentes.is_empty() {
            plume.attente.lever_le_repos();
        }
        let lourd = maintenant || plume.attente.c_est_l_heure();
        let textes = plume.finir_sous_filet(objets, |e| signaler(erreur, e), maintenant);
        let abri = plume.s_abriter(lourd);
        let combien = plume.attente.combien();
        let change = a_l_abri.swap(abri, Ordering::Release) != abri;
        if attente.swap(combien, Ordering::Release) != combien || change {
            refus::reveiller();
        }
        for (r, quoi) in attentes {
            let _ = r.send(plume.attente.repondre(quoi, &textes));
        }
    }
    // Une dernière chance, avant que Glucose ne se ferme.
    plume.attente.lever_le_repos();
    let _ = plume.finir_sous_filet(objets, |_| {}, true);
    plume.s_abriter(true);
}

/// La dernière nouvelle du disque, que le fil qui dessine dira.
fn signaler(erreur: &Mutex<Option<String>>, e: &str) {
    if let Ok(mut place) = erreur.lock() {
        *place = Some(match place.take() {
            Some(d_avant) if d_avant != e => format!("{d_avant} ; {e}"),
            _ => e.to_string(),
        });
    }
}
