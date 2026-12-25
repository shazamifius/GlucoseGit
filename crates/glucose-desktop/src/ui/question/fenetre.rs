//! **Les réponses qui tiennent à l'écran** (LIRE-1) : toutes, quand elles tiennent ; sinon la page de celle qui est en
//! évidence, et de quoi aller aux autres. Aucune ne passe sous le clavier d'un téléphone. La page se déduit de
//! l'évidence : les flèches du clavier tournent les pages sans rien de plus.

use super::{Question, Reponse, BOUTON};

/// Une rangée montrée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Montree {
    /// La réponse de ce rang.
    Choix(usize),
    /// « 4 plus bas » : ce qu'elle dit, et la page qu'elle montre.
    Aller(String, Reponse),
}

/// **Les rangées à montrer** dans `place`, chaque réponse prenant `hauteur(rang)`, une rangée nue `BOUTON * s`.
pub(super) fn montrees(
    q: &Question,
    place: f32,
    s: f32,
    hauteur: impl Fn(usize) -> f32,
) -> Vec<Montree> {
    let n = q.choix.len();
    let rangee = BOUTON * s;
    if (0..n).map(&hauteur).sum::<f32>() <= place {
        return (0..n).map(Montree::Choix).collect();
    }
    // La sortie reste sous les yeux, tant qu'elle laisse une réponse et de quoi en changer.
    let sortie = (q.choix.last())
        .filter(|(_, r)| *r == Reponse::Annuler && n > 1 && place >= 4.0 * rangee)
        .map(|_| n - 1);
    let fin = sortie.unwrap_or(n);
    let libre = place - sortie.map_or(0.0, &hauteur);
    let (mut debut, mut avant) = (0, 0);
    loop {
        let monter = if debut > 0 { rangee } else { 0.0 };
        let tiennent = |place: f32| {
            let mut prise = monter;
            let rangs = (debut..fin).take_while(|i| {
                prise += hauteur(*i);
                prise <= place
            });
            rangs.count().max(1)
        };
        // « Plus bas » ne prend sa rangée que s'il reste quelque chose dessous.
        let mut apres = debut + tiennent(libre);
        if apres < fin {
            apres = debut + tiennent(libre - rangee);
        }
        if q.focus < apres || apres >= fin {
            let aller = |dit, rang| Montree::Aller(dit, Reponse::Montrer(rang));
            let haut = (debut > 0).then(|| aller(format!("↑  {debut} plus haut"), avant));
            let bas = (apres < fin).then(|| aller(format!("↓  {} plus bas", fin - apres), apres));
            let page = (debut..apres).map(Montree::Choix);
            let sortie = sortie.map(Montree::Choix);
            return haut
                .into_iter()
                .chain(page)
                .chain(bas)
                .chain(sortie)
                .collect();
        }
        (avant, debut) = (debut, apres);
    }
}
