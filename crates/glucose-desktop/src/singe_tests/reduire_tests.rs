//! **Réduire une partie qui tombe** aux gestes qui suffisent : le *delta debugging* de Zeller
//! (« Simplifying and Isolating Failure-Inducing Input », 2002), par ses compléments — on
//! retire un morceau ; si la même règle casse encore, il n'était pas nécessaire. Les morceaux
//! rétrécissent jusqu'au geste seul : ce qui reste, chaque geste y compte.

use super::gestes_tests::Geste;
use super::{jouer, Chute};

/// Au plus tant de parties rejouées : une réduction ne doit pas durer plus que la partie.
const REJEUX: usize = 1500;

/// Les gestes de `gestes` qui suffisent à casser la règle de `chute`.
pub(super) fn reduire(gestes: &[Geste], chute: &Chute) -> Vec<Geste> {
    // La même chute, c'est la même règle : son détail change avec les gestes retirés.
    let tombe = |g: &[Geste]| jouer(g).is_some_and(|c| c.regle == chute.regle);
    let mut courant = match chute.rang {
        Some(r) => gestes[..=r].to_vec(),
        None => gestes.to_vec(),
    };
    let (mut morceaux, mut rejeux) = (2, 0);
    while courant.len() >= 2 && rejeux < REJEUX {
        let taille = courant.len().div_ceil(morceaux);
        let mut retire = false;
        for debut in (0..courant.len()).step_by(taille) {
            let fin = (debut + taille).min(courant.len());
            let reste: Vec<Geste> = courant[..debut]
                .iter()
                .chain(&courant[fin..])
                .cloned()
                .collect();
            rejeux += 1;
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
