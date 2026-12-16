//! **La boucle de Glucose sous Android** (🐞 141, fiche 377) : Glucose la pompe lui-même.
//!
//! winit 0.30 jette un réveil reçu pendant que l'appli est en pause (`platform_impl/android`,
//! l. 572-584 : « We also ignore wake ups while suspended » ; inchangé en 0.31 bêta, et la seule
//! PR qui y touche, rust-windowing/winit#3897, en brouillon, dit ne pas régler les réveils par
//! proxy). Or tout ce qui vient des autres réveille la boucle — un outil appelé par l'IA à qui on
//! a ouvert sa porte, une lettre de la salle : derrière l'appli Claude, Glucose ne servait rien,
//! et la porte gardée par la notification restait muette (essayé au téléphone virtuel : 50 s
//! d'attente, puis « Glucose n'est pas ouvert »).
//!
//! `pump_events` rend la main après chaque attente, réveil jeté compris. En arrière-plan, Glucose
//! demande alors aussitôt un tour (une attente nulle : winit en fait un tour entier, pause ou
//! non) — le chemin ordinaire, sans liste à part de ce qui se sert en pause, ni minuteur. Au
//! premier plan, rien ne change : la boucle est celle de `run_app`.

use std::time::Duration;
use winit::error::EventLoopError;
use winit::platform::pump_events::PumpStatus;

/// Une boucle qu'on pompe : celle de winit, ou celle d'une épreuve.
pub(crate) trait Pompe<A> {
    fn pomper(&mut self, attente: Option<Duration>, app: &mut A) -> PumpStatus;
}

/// **Tourne jusqu'à la fin** : chaque attente ; puis, en arrière-plan, un tour tout de suite.
pub(crate) fn tourner<A>(
    pompe: &mut impl Pompe<A>,
    app: &mut A,
    en_arriere_plan: fn(&A) -> bool,
) -> Result<(), EventLoopError> {
    loop {
        let mut statut = pompe.pomper(None, app);
        if matches!(statut, PumpStatus::Continue) && en_arriere_plan(app) {
            statut = pompe.pomper(Some(Duration::ZERO), app);
        }
        match statut {
            PumpStatus::Continue => {}
            PumpStatus::Exit(0) => return Ok(()),
            PumpStatus::Exit(code) => return Err(EventLoopError::ExitFailure(code)),
        }
    }
}

#[cfg(target_os = "android")]
impl Pompe<crate::app::GlucoseApp> for winit::event_loop::EventLoop<()> {
    fn pomper(
        &mut self,
        attente: Option<Duration>,
        app: &mut crate::app::GlucoseApp,
    ) -> PumpStatus {
        use winit::platform::pump_events::EventLoopExtPumpEvents;
        self.pump_app_events(attente, app)
    }
}

#[cfg(test)]
mod tests;
