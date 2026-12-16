//! La boucle de Glucose sous Android (fiche 377), sur une pompe d'épreuve.

use super::{tourner, Pompe};
use std::time::Duration;
use winit::error::EventLoopError;
use winit::platform::pump_events::PumpStatus;

/// Une appli d'épreuve : seulement au premier plan ou non.
struct Appli {
    arriere: bool,
}

/// Une pompe qui note chaque attente demandée, et pose l'appli au plan que dit son scénario ;
/// le scénario fini, elle rend `fin`.
struct Scenario {
    plans: std::vec::IntoIter<bool>,
    attentes: Vec<Option<Duration>>,
    fin: i32,
}

impl Pompe<Appli> for Scenario {
    fn pomper(&mut self, attente: Option<Duration>, app: &mut Appli) -> PumpStatus {
        self.attentes.push(attente);
        match self.plans.next() {
            Some(arriere) => {
                app.arriere = arriere;
                PumpStatus::Continue
            }
            None => PumpStatus::Exit(self.fin),
        }
    }
}

fn jouer(plans: Vec<bool>, fin: i32) -> (Vec<Option<Duration>>, Result<(), EventLoopError>) {
    let mut pompe = Scenario {
        plans: plans.into_iter(),
        attentes: Vec::new(),
        fin,
    };
    let mut app = Appli { arriere: false };
    let issue = tourner(&mut pompe, &mut app, |a| a.arriere);
    (pompe.attentes, issue)
}

/// **En arrière-plan, chaque attente est suivie d'un tour tout de suite** (le réveil que winit a
/// pu jeter) ; au premier plan, jamais — la boucle y est celle de `run_app`.
#[test]
fn boucle_377_en_arriere_plan_un_tour_suit_chaque_attente() {
    let zero = Some(Duration::ZERO);
    // Premier plan, puis arrière-plan (l'attente rendue, puis le tour), puis premier plan.
    let (attentes, issue) = jouer(vec![false, true, true, false], 0);
    assert_eq!(attentes, [None, None, zero, None, None]);
    assert!(issue.is_ok());
    let (attentes, _) = jouer(vec![false, false], 0);
    assert_eq!(
        attentes,
        [None, None, None],
        "au premier plan, aucun tour de plus"
    );
}

/// La fin que demande la boucle sort telle quelle, même au tour d'arrière-plan.
#[test]
fn boucle_377_la_fin_sort_telle_quelle() {
    let (_, issue) = jouer(vec![], 3);
    assert!(matches!(issue, Err(EventLoopError::ExitFailure(3))));
    let (attentes, issue) = jouer(vec![true], 0);
    assert_eq!(attentes, [None, Some(Duration::ZERO)]);
    assert!(issue.is_ok());
}
