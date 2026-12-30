//! **Le fil d'écriture de la boîte noire.** Il dort tant que rien n'arrive ; réveillé, il écrit tout ce qui attend, l'état de la
//! machine s'il a changé, puis synchronise le disque. Pendant que des images partent vers la carte, il fait aussi sa ronde
//! ([`Guet`]) : lui seul tourne encore quand le fil de la fenêtre est retenu.

use super::enregistrement::Enregistrement;
use super::guet::{Guet, Ronde};
use super::{sondes, Ordre};
use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Instant;

/// Le prochain ordre, ou `Ok(None)` quand c'est l'heure de la ronde.
fn attendre(recu: &Receiver<Ordre>, ronde: Option<&Ronde>) -> Result<Option<Ordre>, ()> {
    let Some(ronde) = ronde else {
        return recu.recv().map(Some).map_err(drop);
    };
    match recu.recv_timeout(ronde.reste(Instant::now())) {
        Ok(ordre) => Ok(Some(ordre)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(()),
    }
}

pub(super) fn ecrire(
    mut fichier: crate::persist::verrou::Tenu,
    recu: Receiver<Ordre>,
    depart: Instant,
    guet: &Guet,
) {
    let instant_ms = || depart.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
    let mut machine = None;
    let mut ronde = None;
    guet.dormir();
    while let Ok(premier) = attendre(&recu, ronde.as_ref()) {
        let mut lot = String::new();
        let mut attendent = Vec::new();
        for ordre in premier.into_iter().chain(recu.try_iter()) {
            match ordre {
                Ordre::Ligne(l) => lot.push_str(&l),
                Ordre::Synchroniser(r) => attendent.push(r),
                Ordre::Guetter => ronde = Some(guet.commencer(Instant::now())),
            }
        }
        if let Some(r) = ronde.take() {
            let (suite, bloque) = guet.passer(r, Instant::now());
            ronde = suite;
            if let Some(quoi) = bloque {
                let instant_ms = instant_ms();
                lot.push_str(&Enregistrement::Travail { instant_ms, quoi }.ligne());
            }
        }
        if lot.is_empty() && attendent.is_empty() {
            continue;
        }
        let etat = sondes::etat_de_la_machine();
        if machine != Some(etat) {
            machine = Some(etat);
            lot.push_str(
                &Enregistrement::Machine {
                    instant_ms: instant_ms(),
                    batterie_pct: etat.batterie_pct,
                    en_charge: etat.en_charge,
                }
                .ligne(),
            );
        }
        if fichier.write_all(lot.as_bytes()).is_err() {
            return;
        }
        let _ = crate::persist::pousser::son_contenu(&fichier);
        for r in attendent {
            let _ = r.send(());
        }
    }
}
