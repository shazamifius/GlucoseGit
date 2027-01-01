//! **Ce qu'une image coûte, dit au système qui règle la vitesse du processeur** (60 ; fiche 748 § 9). Un téléphone ralentit ses cœurs dès
//! qu'il peut : une image qui demande 12 ms y est peut-être une image de 7 ms servie trop lentement, et lui seul peut y répondre.
//!
//! Le pont d'Android installe ici qui écoute ; ailleurs, personne, et rien ne se dit. Ne se disent que les images où la vue bouge : au
//! repos, demander de la vitesse userait la batterie pour une image que personne n'attend.

use std::cell::RefCell;
use std::time::Duration;

/// Qui écoute : le travail de l'image, et la période de l'écran où elle devait tenir.
pub type Ecoute = Box<dyn FnMut(Duration, Duration)>;

// Le fil de Glucose dessine et lui seul : ce qu'on y installe ne change jamais de fil.
thread_local!(static ECOUTE: RefCell<Option<Ecoute>> = const { RefCell::new(None) });

/// À appeler sur le fil de Glucose, celui qui dessine.
pub fn installer(ecoute: Ecoute) {
    ECOUTE.with_borrow_mut(|e| *e = Some(ecoute));
}

/// Une image où la vue bougeait a demandé ce travail, attentes déduites.
pub fn dire(travail: Duration, periode: Duration) {
    if travail.is_zero() {
        return;
    }
    ECOUTE.with_borrow_mut(|e| {
        if let Some(ecoute) = e {
            ecoute(travail, periode);
        }
    });
}
