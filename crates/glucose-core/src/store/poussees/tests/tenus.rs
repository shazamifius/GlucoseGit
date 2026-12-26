//! Celui qui ne peut pas revenir tout de suite : il attend sa place, et rien ne dérive à force.

use super::hasard::{serre, Tirage};
use super::*;

/// Trois textes, `f` sous le deuxième, et `n` sous les trois. À la fin de l'écriture, `f` est si près de `n` que la loi
/// voudrait l'écarter davantage.
fn trois_textes() -> (Store, Vec<(String, Rect)>) {
    let (mut s, _) = tableau(&[
        ("t", r(0.0, 0.0, 140.0, 50.0)),
        ("u", r(160.0, 0.0, 140.0, 50.0)),
        ("v", r(320.0, 0.0, 140.0, 50.0)),
        ("f", r(160.0, 80.0, 140.0, 50.0)),
        ("n", r(0.0, 160.0, 460.0, 50.0)),
    ]);
    let depart = boites(&s)[3..].to_vec();
    ecrire(&mut s, "v", &[200.0]);
    ecrire(&mut s, "t", &[260.0]);
    ecrire(&mut s, "u", &[140.0]);
    (s, depart)
}

/// **Qui est resté revient quand la place se libère** : tenu là même où il est par un voisin qui n'est pas encore revenu, il
/// le suit quand celui-ci s'en va.
#[test]
fn poussees_25_celui_qui_est_reste_revient_quand_la_place_se_libere() {
    let (mut s, depart) = trois_textes();
    retirer(&mut s, "t");
    let la = boite(&s, "n");
    let bas = boite(&s, "f").bottom();
    assert!(
        la.top > bas && la.top < bas + 30.0,
        "le cas n'est pas exercé"
    );
    retirer(&mut s, "v");
    assert!(
        meme_boite(boite(&s, "n"), la),
        "sa place est prise : il reste"
    );
    retirer(&mut s, "u");
    assert!(memes(&boites(&s), &depart), "{:?}", boites(&s));
}

/// Les six ordres de départ finissent pareil.
#[test]
fn poussees_26_les_six_ordres_finissent_pareil() {
    for ordre in ["tuv", "tvu", "utv", "uvt", "vtu", "vut"] {
        let (mut s, depart) = trois_textes();
        for k in 0..3 {
            retirer(&mut s, &ordre[k..=k]);
        }
        assert!(memes(&boites(&s), &depart), "{ordre} : {:?}", boites(&s));
    }
}

/// **Dix fois de suite, rien ne dérive** : écrire puis effacer ; écrire, emporter le texte, le rapporter, effacer.
#[test]
fn poussees_27_dix_fois_de_suite_rien_ne_derive() {
    for graine in 1..=60 {
        let mut d = Tirage::new(graine);
        let mut s = serre(&mut d, 1);
        let depart = boites(&s);
        let h = depart[0].1.height;
        for tour in 0..10 {
            let haut = h + 60.0 + d.n(500);
            ecrire(&mut s, "t0", &[h + 20.0, haut, h + 40.0, h]);
            assert!(memes(&boites(&s), &depart), "graine {graine}, tour {tour}");
            ecrire(&mut s, "t0", &[haut]);
            glisser(&mut s, &["t0"], (5000.0, 0.0));
            let voisins = &boites(&s)[1..];
            assert!(memes(voisins, &depart[1..]), "graine {graine}, tour {tour}");
            glisser(&mut s, &["t0"], (-5000.0, 0.0));
            ecrire(&mut s, "t0", &[h]);
            assert!(memes(&boites(&s), &depart), "graine {graine}, tour {tour}");
        }
    }
}
