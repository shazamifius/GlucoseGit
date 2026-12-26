//! Les règles du retour, sur des boîtes nues.

use super::super::tests::{qui_finit, Tirage};
use super::*;

fn r(x: f64, y: f64, l: f64, h: f64) -> Rect {
    Rect::new(x, y, l, h)
}

fn noeud(id: &str, boite: Rect) -> Noeud<'_> {
    Noeud {
        id,
        boite,
        membrane: None,
        titre: None,
        marge: None,
        mur: false,
    }
}

/// Un poussé, parti d'`origine` au premier geste.
fn pousse(id: &str, origine: Rect, ici: Rect) -> Place<'_> {
    Place {
        noeud: noeud(id, ici),
        origine: Some((origine, 1)),
        depuis: Some(1),
        pose: false,
    }
}

/// Un nœud que sa main a posé là, à ce geste ; rien : il y a toujours été.
fn reste(id: &str, ici: Rect, pose: Option<u64>) -> Place<'_> {
    Place {
        noeud: noeud(id, ici),
        origine: None,
        depuis: pose,
        pose: pose.is_some(),
    }
}

fn vers(rendus: &[Rendu], rang: usize) -> Option<Rect> {
    rendus.iter().find(|r| r.rang == rang).map(|r| r.vers)
}

/// **Ce qu'on a posé contre un poussé le suit**, du même pas ; posé avant la poussée, ou trop loin, il reste.
#[test]
fn regles_1_ce_qui_est_pose_contre_suit() {
    let base = [
        pousse("n", r(0.0, 80.0, 300.0, 50.0), r(0.0, 400.0, 300.0, 50.0)),
        reste("m", r(320.0, 400.0, 100.0, 50.0), Some(2)),
    ];
    assert_eq!(vers(&rendre(&base), 1), Some(r(320.0, 80.0, 100.0, 50.0)));
    let avant = [base[0], reste("m", r(320.0, 400.0, 100.0, 50.0), Some(1))];
    assert_eq!(vers(&rendre(&avant), 1), None);
    let loin = [base[0], reste("m", r(340.0, 400.0, 100.0, 50.0), Some(2))];
    assert_eq!(vers(&rendre(&loin), 1), None);
    let coin = [base[0], reste("m", r(310.0, 460.0, 100.0, 50.0), Some(2))];
    assert_eq!(vers(&rendre(&coin), 1), None, "un coin ne fait face à rien");
}

/// **Contre un resté en place aussi, il reste avec lui.**
#[test]
fn regles_2_le_reste_en_place_gagne() {
    let places = [
        pousse("n", r(0.0, 80.0, 300.0, 50.0), r(0.0, 400.0, 300.0, 50.0)),
        reste("m", r(320.0, 400.0, 100.0, 50.0), Some(2)),
        reste("f", r(440.0, 400.0, 100.0, 50.0), None),
    ];
    let rendus = rendre(&places);
    assert_eq!(vers(&rendus, 0), Some(r(0.0, 80.0, 300.0, 50.0)));
    assert_eq!(vers(&rendus, 1), None);
}

/// **Un suivant n'en double pas un autre** : il suit de loin un nœud, un second dans sa colonne revient de moins loin.
#[test]
fn regles_3_un_suivant_ne_double_personne() {
    let places = [
        pousse("n", r(0.0, 0.0, 100.0, 50.0), r(0.0, 400.0, 100.0, 50.0)),
        pousse(
            "au-dessus",
            r(120.0, 200.0, 100.0, 50.0),
            r(120.0, 300.0, 100.0, 50.0),
        ),
        reste("m", r(120.0, 400.0, 100.0, 50.0), Some(2)),
    ];
    let rendus = rendre(&places);
    assert!(vers(&rendus, 0).is_some() && vers(&rendus, 1).is_some());
    assert_eq!(vers(&rendus, 2), None);
}

/// **Une place prise repousse la colonne**, dans son ordre, et dit qui l'a arrêtée.
#[test]
fn regles_4_une_place_prise_repousse() {
    let places = [
        pousse("a", r(0.0, 80.0, 300.0, 50.0), r(0.0, 400.0, 300.0, 50.0)),
        pousse("b", r(0.0, 160.0, 300.0, 50.0), r(0.0, 480.0, 300.0, 50.0)),
        reste("f", r(0.0, 60.0, 300.0, 60.0), Some(2)),
    ];
    let rendus = rendre(&places);
    let (a, b) = (vers(&rendus, 0).expect("a"), vers(&rendus, 1).expect("b"));
    assert!(
        a.top >= 120.0 && a.top < 400.0 && b.top >= a.bottom(),
        "{a:?} {b:?}"
    );
    assert_eq!(rendus[0].obstacle, Some(2));
    // Il était déjà là quand la poussée est venue : ils se recouvraient, ils se recouvrent encore.
    let deja = [
        places[0],
        places[1],
        reste("f", r(0.0, 60.0, 300.0, 60.0), None),
    ];
    assert_eq!(vers(&rendre(&deja), 0), Some(r(0.0, 80.0, 300.0, 50.0)));
}

/// **Repoussé plus loin qu'il n'est, il reste où il est**, tenu par l'obstacle ; les autres reviennent.
#[test]
fn regles_5_au_pire_comme_avant() {
    let places = [
        pousse("a", r(0.0, 80.0, 300.0, 50.0), r(0.0, 200.0, 300.0, 50.0)),
        pousse(
            "loin",
            r(900.0, 80.0, 300.0, 50.0),
            r(900.0, 200.0, 300.0, 50.0),
        ),
        Place {
            // Arrivé là par une poussée, il ne suit personne.
            pose: false,
            ..reste("f", r(0.0, 60.0, 100.0, 130.0), Some(2))
        },
    ];
    let rendus = rendre(&places);
    assert_eq!(vers(&rendus, 0), Some(places[0].noeud.boite));
    assert_eq!(rendus[0].obstacle, Some(2));
    assert_eq!(vers(&rendus, 1), Some(r(900.0, 80.0, 300.0, 50.0)));
}

/// **Rien ne revient si deux nœuds devaient se recouvrir** : l'un est arrêté par `f`, l'autre reprend la place qu'il avait
/// en partie sur `f`, et le premier tomberait sur lui.
#[test]
fn regles_6_deux_qui_reviennent_ne_se_recouvrent_pas() {
    let places = [
        pousse("a", r(0.0, 80.0, 300.0, 50.0), r(0.0, 500.0, 300.0, 50.0)),
        Place {
            origine: Some((r(0.0, 180.0, 300.0, 50.0), 3)),
            depuis: Some(3),
            ..pousse("c", r(0.0, 180.0, 300.0, 50.0), r(0.0, 620.0, 300.0, 50.0))
        },
        Place {
            pose: false,
            ..reste("f", r(0.0, 60.0, 300.0, 130.0), Some(2))
        },
    ];
    assert_eq!(rendre(&places[..2]).len(), 2, "sans f, les deux reviennent");
    assert!(rendre(&places).is_empty(), "{:?}", rendre(&places));
}

/// **Deux obstacles se disputent sa place** : une carte le repousse vers le bas, le titre d'une grande membrane vers le haut. Il
/// reste où il est, et le calcul finit ; il ne finissait pas, et Glucose se figeait.
#[test]
fn regles_7_deux_obstacles_ne_se_le_renvoient_pas_sans_fin() {
    qui_finit(deux_obstacles_ne_se_le_renvoient_pas_sans_fin);
}

fn deux_obstacles_ne_se_le_renvoient_pas_sans_fin() {
    let ici = r(0.0, 760.0, 900.0, 51.6);
    let n = pousse("n", r(0.0, 80.0, 900.0, 51.6), ici);
    let carte = reste("carte", r(400.0, -20.0, 200.0, 120.0), Some(9));
    let mut groupe = reste("groupe", r(400.0, 210.0, 700.0, 500.0), Some(9));
    groupe.noeud.titre = Some("Groupe");
    for places in [[n, carte, groupe], [n, groupe, carte]] {
        assert_eq!(vers(&rendre(&places), 0), Some(ici));
    }
}

/// **Quel que soit le désordre, cela finit**, et chacun s'arrête entre la place qu'il avait et celle où il est : des membranes à
/// titre, des obstacles serrés, des nœuds déjà les uns sur les autres.
#[test]
fn regles_8_au_hasard_cela_finit_toujours() {
    qui_finit(au_hasard_cela_finit_toujours);
}

fn au_hasard_cela_finit_toujours() {
    let noms: Vec<String> = (0..12).map(|i| format!("n{i}")).collect();
    let mut bouges = 0;
    for graine in 0..4_000 {
        let mut d = Tirage::new(graine);
        let mut places: Vec<Place<'_>> = Vec::new();
        for (i, id) in noms.iter().enumerate() {
            let taille = (60.0 + d.n(400), 30.0 + d.n(200));
            let ici = r(d.n(500), d.n(600), taille.0, taille.1);
            let mut p = if i < 4 {
                pousse(id, r(ici.left + d.n(60), d.n(600), taille.0, taille.1), ici)
            } else {
                reste(id, ici, Some(d.n(4) as u64))
            };
            p.noeud.titre = (d.n(2) == 0.0).then_some("Groupe");
            places.push(p);
        }
        for rendu in rendre(&places) {
            let p = &places[rendu.rang];
            let Some((la, _)) = p.origine else { continue };
            let (ici, vers) = (p.noeud.boite.top, rendu.vers.top);
            assert!(vers >= la.top.min(ici), "graine {graine} : plus haut");
            assert!(vers <= la.top.max(ici), "graine {graine} : plus loin");
            bouges += 1;
        }
    }
    assert!(
        bouges > 1_000,
        "{bouges} nœuds rendus : l'épreuve ne joue rien"
    );
}
