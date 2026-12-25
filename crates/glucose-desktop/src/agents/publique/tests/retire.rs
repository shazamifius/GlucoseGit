//! ACCES-2 (fiche 559) — **la clé se redemande quand la réponse quitte Glucose** : entre le moment où un fil
//! l'a faite et celui où le lien l'envoie, l'utilisateur a pu retirer l'accès.

use super::super::http::Reponse;
use super::super::lien::rendre;
use super::*;
use crate::agents::outils::Portee;
use crate::plateforme::websocket::Canal;
use std::time::Duration;

/// Un relais qui garde ce qui part.
#[derive(Default)]
struct Note(Vec<String>);

impl Canal for Note {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        self.0.push(texte.into());
        Ok(())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(None)
    }
}

#[test]
fn acces_559_une_reponse_prete_ne_part_plus_sans_acces() {
    let b = Banc::nouveau("retire-559");
    b.obtenir_une_cle(Droits::partout(true));
    let (client, cle) = {
        let g = b.guichet.lock().expect("guichet");
        let a = &g.etat.accords[0];
        (a.client_id.clone(), a.empreinte.clone())
    };
    let prete = Reponse {
        statut: 200,
        entetes: Vec::new(),
        corps: "ce qu'elle a lu".into(),
        cle: Some((cle, Portee::publique(true), 0)),
    };
    let (envoi, reponses) = std::sync::mpsc::channel();
    let mut relais = Note::default();
    envoi.send((1.0, prete.clone())).expect("en file");
    rendre(&mut relais, &reponses, &b.guichet).expect("parti");
    assert!(relais.0[0].contains("ce qu'elle a lu"));
    envoi.send((2.0, prete)).expect("en file");
    b.guichet.lock().expect("guichet").retirer(&client);
    rendre(&mut relais, &reponses, &b.guichet).expect("parti");
    let dit = &relais.0[1];
    assert!(
        dit.contains("401") && !dit.contains("ce qu'elle a lu"),
        "{dit}"
    );
}
