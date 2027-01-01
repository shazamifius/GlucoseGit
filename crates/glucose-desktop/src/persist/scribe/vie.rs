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
    recu: &Receiver<Vec<Ordre>>,
    objets: &Arc<Objets>,
    (erreur, attente, a_l_abri): (&Mutex<Option<String>>, &AtomicUsize, &AtomicBool),
) {
    let mut attentes = Attentes::new();
    let (mut venus, mut presse) = (None, false);
    loop {
        let mut ordres = match venus.take() {
            Some(o) => Some(o),
            None => match plume.attendre(recu, presse) {
                Venu::Ordres(o) => Some(o),
                Venu::Rien => None,
                Venu::Fin => break,
            },
        };
        while let Some(suite) = ordres.take() {
            for o in suite {
                if let Err(e) = tenter(|| plume.traiter(o, objets, &mut attentes))
                    .unwrap_or_else(|_| Err(SANS_SUITE.to_string()))
                {
                    signaler(erreur, &e);
                }
            }
            ordres = recu.try_recv().ok();
        }
        // À qui les images qui le précèdent ont toutes eu leur tour, on répond au bout de celui-ci.
        let mures = attentes
            .extract_if(.., |d| plume.attente.mure(d))
            .collect::<Attentes>();
        // Il demande si tout y est : ce qui pèse se réessaie maintenant, et une faute aussi.
        let maintenant = mures.iter().any(|d| d.quoi != Attendu::Textes);
        if !mures.is_empty() {
            plume.attente.lever_le_repos();
        }
        let textes = plume.finir_sous_filet(objets, |e| signaler(erreur, e), maintenant);
        // L'abri ne retente ses images qu'après le document : la place revenue, il les copierait toutes pour rien.
        let lourd = std::mem::take(&mut plume.attente.essayees);
        let abri = plume.s_abriter(lourd);
        let combien = plume.attente.combien();
        let change = a_l_abri.swap(abri, Ordering::Release) != abri;
        if attente.swap(combien, Ordering::Release) != combien || change {
            refus::reveiller();
        }
        repondre(&plume, mures, &textes);
        // Les mots et la frappe y sont : aux images, jusqu'à ce que quelque chose arrive.
        (venus, presse) = plume.entre_deux(recu, &attentes, |e| signaler(erreur, e));
    }
    // Une dernière chance, avant que Glucose ne se ferme.
    plume.attente.lever_le_repos();
    if !plume.attente.photos.is_empty() {
        // Les textes d'abord sur le disque : une photo qui ferait rater la poussée ne les emporte pas.
        let _ = plume.finir_sous_filet(objets, |_| {}, true);
    }
    plume.sceller_toutes();
    let textes = plume.finir_sous_filet(objets, |_| {}, true);
    plume.s_abriter(true);
    repondre(&plume, attentes, &textes);
}

fn repondre(plume: &Plume, a: Attentes, textes: &Result<(), String>) {
    if textes.is_ok() && !a.is_empty() {
        plume.dire_jusqu_ou_lire();
    }
    // Qui demande une synchronisation sans l'attendre dort peut-être : derrière une autre application, aucun tour ne viendrait lire la
    // réponse, et Glucose tué là ne saurait pas ce qu'il avait reçu (🐞 582).
    let sans_attendre = a.iter().any(|d| d.quoi == Attendu::Tout);
    for d in a {
        let _ = d.reponse.send(plume.attente.repondre(d.quoi, textes));
    }
    if sans_attendre {
        refus::reveiller();
    }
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
