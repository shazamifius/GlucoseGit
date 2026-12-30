//! Des liens d'épreuve : reliés, sans fil derrière eux.

use super::en_route::EnRoute;
use super::{EtatDuLien, Lien, Nouvelle, Ordre};
use std::sync::{mpsc, Arc, Mutex};

/// **Un lien d'épreuve, relié** : ce que la salle apporte, l'épreuve l'envoie par la file rendue.
pub fn d_epreuve() -> (Lien, mpsc::Sender<Nouvelle>) {
    let (lien, envoi, _) = a_l_ecoute();
    (lien, envoi)
}

/// **Un lien d'épreuve qui laisse lire ce qu'on lui confie** : la troisième file rend ses ordres.
pub fn a_l_ecoute() -> (Lien, mpsc::Sender<Nouvelle>, mpsc::Receiver<Ordre>) {
    let (envoi, nouvelles) = mpsc::channel();
    let (ordres, confies) = mpsc::channel();
    let lien = Lien {
        signaux: Arc::default(),
        ordres,
        passes: mpsc::sync_channel(1).0,
        nouvelles,
        etat: Arc::new(Mutex::new(EtatDuLien::Relie)),
        marque: Arc::default(),
        registre: None,
        en_route: EnRoute::default(),
    };
    (lien, envoi, confies)
}
