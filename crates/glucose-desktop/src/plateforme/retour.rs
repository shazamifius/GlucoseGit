//! **Le geste retour d'Android** (🐞 249) : la boîte aux lettres entre l'activité et la boucle.
//!
//! Android demande d'avance si Glucose prendra le retour. Oui : il l'appelle, et rien d'autre ne bouge.
//! Non : c'est lui qui quitte, et sous le doigt il montre déjà l'écran d'accueil (« predictive back »,
//! imposé par Android 16 à qui vise l'API 36, où la touche n'arrive plus à l'application). La réponse
//! doit donc être juste *avant* le geste : la boucle la redit chaque fois qu'elle change.

use std::sync::{Mutex, PoisonError};

type Dire = Box<dyn Fn(bool) + Send + Sync>;

struct Boite {
    demandes: u32,
    reveil: Option<super::Reveil>,
}

static BOITE: Mutex<Boite> = Mutex::new(Boite {
    demandes: 0,
    reveil: None,
});
static DIRE: Mutex<Option<Dire>> = Mutex::new(None);

/// **Un retour que Glucose a dit prendre** — depuis le fil de l'interface d'Android.
pub fn recevoir() {
    let mut boite = BOITE.lock().unwrap_or_else(PoisonError::into_inner);
    boite.demandes += 1;
    if let Some(reveil) = &boite.reveil {
        reveil();
    }
}

/// De quoi réveiller la boucle, donné au lancement.
pub fn brancher(reveil: super::Reveil) {
    BOITE.lock().unwrap_or_else(PoisonError::into_inner).reveil = Some(reveil);
}

/// Combien de retours sont venus depuis la dernière fois.
pub fn demandes() -> u32 {
    let mut boite = BOITE.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut boite.demandes)
}

/// Comment dire au système si Glucose prend le retour. Ailleurs qu'au téléphone, personne n'écoute.
pub fn installer(dire: Dire) {
    *DIRE.lock().unwrap_or_else(PoisonError::into_inner) = Some(dire);
}

pub fn dire_s_il_se_prend(oui: bool) {
    if let Some(dire) = &*DIRE.lock().unwrap_or_else(PoisonError::into_inner) {
        dire(oui);
    }
}
