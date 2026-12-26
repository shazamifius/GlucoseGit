//! **Réduire une partie qui tombe** aux gestes qui suffisent : le *delta debugging* de Zeller
//! (« Simplifying and Isolating Failure-Inducing Input », 2002), par ses compléments — on
//! retire un morceau ; si la même règle casse encore, il n'était pas nécessaire. Les morceaux
//! rétrécissent jusqu'au geste seul : ce qui reste, chaque geste y compte.

use super::gestes_tests::Geste;
use super::{jouer, Chute};
use std::time::{Duration, Instant};

/// Le temps d'une réduction. Comptée en parties rejouées, elle durait vingt minutes quand chaque geste peint une image, et la
/// nuit l'arrêtait en la prenant pour un gel : la règle cassée ne se disait jamais.
pub(super) const TEMPS: Duration = Duration::from_secs(90);

/// Les gestes de `gestes` qui suffisent à casser la règle de `chute`, ou ce qu'il en reste au bout de `temps`.
pub(super) fn reduire(gestes: &[Geste], chute: &Chute, temps: Duration) -> Vec<Geste> {
    let debut_de_la_reduction = Instant::now();
    // La même chute, c'est la même règle : son détail change avec les gestes retirés.
    let tombe = |g: &[Geste]| jouer(g).is_some_and(|c| c.regle == chute.regle);
    let mut courant = match chute.rang {
        Some(r) => gestes[..=r].to_vec(),
        None => gestes.to_vec(),
    };
    let mut morceaux = 2;
    let reste_du_temps = || debut_de_la_reduction.elapsed() < temps;
    while courant.len() >= 2 && reste_du_temps() {
        let taille = courant.len().div_ceil(morceaux);
        let mut retire = false;
        for debut in (0..courant.len()).step_by(taille) {
            let fin = (debut + taille).min(courant.len());
            let reste: Vec<Geste> = courant[..debut]
                .iter()
                .chain(&courant[fin..])
                .cloned()
                .collect();
            if !reste_du_temps() {
                return courant;
            }
            if tombe(&reste) {
                courant = reste;
                morceaux = (morceaux - 1).max(2);
                retire = true;
                break;
            }
        }
        if !retire {
            if morceaux >= courant.len() {
                break;
            }
            morceaux = (2 * morceaux).min(courant.len());
        }
    }
    courant
}
