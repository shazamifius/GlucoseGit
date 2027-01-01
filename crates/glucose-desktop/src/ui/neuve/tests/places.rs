//! 🐞 591 — **un geste qui détruit ne prend jamais la place d'un geste qui construit.** Dans chaque état de la rangée, sur
//! chaque écran, ce qui supprime est au même endroit, et rien d'autre n'y vient jamais.

use super::*;
use crate::ui::action_bar::ActionBarClick;
use crate::ui::couleurs::sommet_des_barres;
use std::collections::BTreeSet;

/// Ce qu'on peut avoir choisi : rien, un de chaque, plusieurs, des mélanges.
const ETATS: [&[&str]; 10] = [
    &[],
    &["t"],
    &["t", "u"],
    &["i"],
    &["i", "j"],
    &["f"],
    &["m"],
    &["t", "i"],
    &["t", "f"],
    &["t", "u", "m", "f", "i", "j"],
];

/// La rangée de chaque état, le tiroir des couleurs fermé puis ouvert ; et ce que l'écran laisse aux barres du dessus.
fn dans_chaque_etat(
    points: (f32, f32),
    s: f32,
    typo: &Typography,
) -> Vec<(String, Rangee, Store, Visible)> {
    let mut vues = Vec::new();
    let ecran = (points.0 * s, points.1 * s);
    for choisis in ETATS {
        for ouvert in [false, true] {
            let (mut ui, mut store) = (UiState::new(), Store::new("t"));
            avec_un_choix(&mut store, choisis);
            ui.scale_factor = s;
            ui.neuve = Some(Neuve {
                couleurs: ouvert,
                // Tout ce qui peut se montrer se montre.
                refaire: true,
                copiable: true,
                ..Default::default()
            });
            decider(&mut ui, typo, &store, ecran);
            let etat = format!("{points:?} à {s}, {choisis:?}, tiroir {ouvert}");
            let rangee = placer(&store, &ui, typo, ecran).expect("la rangée");
            vues.push((etat, rangee, store, ui.ecran_visible(ecran)));
        }
    }
    vues
}

fn supprime(c: &super::super::rangee::Case) -> bool {
    c.geste == Geste::Choix(ActionBarClick::Delete)
}

#[test]
fn neuve_591_ce_qui_supprime_a_sa_place_a_lui() {
    let typo = Typography::new();
    for (points, _) in ECRANS {
        for s in ECHELLES {
            let vues = dans_chaque_etat(points, s, &typo);
            let mut place = None;
            for (etat, r, store, _) in &vues {
                let siennes: Vec<_> = r.cases.iter().filter(|c| supprime(c)).collect();
                let attendues = usize::from(store.compte_de_la_selection() > 0);
                assert_eq!(siennes.len(), attendues, "{etat}");
                for c in siennes {
                    let la = *place.get_or_insert(c.boite);
                    assert_eq!(c.boite, la, "« Supprimer » a bougé : {etat}");
                }
            }
            let la = place.expect("vue");
            let doigt = crate::theme::CIBLE_DU_DOIGT * s;
            assert!(la.2 >= doigt && la.3 >= doigt, "{points:?} : {la:?}");
            assert!(la.0 >= 0.0 && la.1 >= 0.0 && la.0 + la.2 <= points.0 * s);
            // Au pixel près : la plaque se pose sur la grille de l'écran, et la ligne du choix fait un demi-pixel à certaines échelles.
            let serree = (la.0 + 1.0, la.1 + 1.0, la.2 - 2.0, la.3 - 2.0);
            for (etat, r, store, visible) in &vues {
                for c in r.cases.iter().filter(|c| !supprime(c)) {
                    assert!(
                        !se_touchent(serree, c.boite),
                        "« {} » prend la place de « Supprimer » : {etat}",
                        c.mot
                    );
                }
                let milieu = (la.0 + la.2 / 2.0, la.1 + la.3 / 2.0);
                let dessous = sous(r, milieu).flatten().map(|i| r.cases[i].mot);
                let attendu = (store.compte_de_la_selection() > 0).then_some("Supprimer");
                assert_eq!(dessous, attendu, "{etat}");
                // Les barres qui se posent au-dessus, et la minicarte, n'y viennent pas non plus.
                let barre = crate::ui::options_de_fleche::layout_options_de_fleche(
                    store, &typo, *visible, s,
                );
                let carte = crate::ui::minimap::emprise(*visible, s);
                for boite in barre.map(|b| b.rect).into_iter().chain(carte) {
                    assert!(!se_touchent(serree, boite), "{boite:?} sur {la:?} : {etat}");
                }
                if let Some(sommet) = sommet_des_barres(store, &typo, (*visible, s)) {
                    assert!(sommet <= la.1, "un message se poserait dessus : {etat}");
                }
            }
        }
    }
}

/// **« Entourer » garde sa place**, qu'on ait choisi un texte ou dix : la même qu'avec rien.
#[test]
fn neuve_591_entourer_ne_bouge_jamais() {
    let typo = Typography::new();
    for (points, _) in ECRANS {
        let vues = dans_chaque_etat(points, 1.0, &typo);
        let la = |r: &Rangee| {
            let siennes: Vec<_> = r.cases.iter().filter(|c| c.mot == "Entourer").collect();
            assert_eq!(siennes.len(), 1, "une seule fois");
            siennes[0].boite
        };
        let sans_choix = la(&vues[0].1);
        for (etat, r, ..) in &vues {
            assert_eq!(la(r), sans_choix, "{etat}");
        }
    }
}

/// **Chaque place du dessus a un seul sens** (🐞 594) : sous elle, le même mot, ou rien. Celle de « Texte » reste vide, pour toujours : une
/// suppression ou un geste de plus s'y toucherait de mémoire.
#[test]
fn neuve_594_chaque_place_du_dessus_a_un_seul_sens() {
    let typo = Typography::new();
    for (points, etroite) in ECRANS {
        for s in ECHELLES {
            let mut la: [BTreeSet<&str>; 6] = Default::default();
            for (etat, r, ..) in dans_chaque_etat(points, s, &typo) {
                let premiere = r.cases[r.cases.len() - 6].boite;
                let ouvert =
                    etat.ends_with("true") && r.cases.iter().any(|c| c.mot == "Par défaut");
                for (i, mots) in la.iter_mut().enumerate() {
                    let milieu = (
                        premiere.0 + (i as f32 + 0.5) * premiere.2,
                        premiere.1 - premiere.3 / 2.0,
                    );
                    let case = sous(&r, milieu).flatten().map(|i| &r.cases[i]);
                    // Le tiroir qu'on ouvre se pose par-dessus : ses couleurs, et rien d'autre.
                    if let Some(c) = case.filter(|_| !ouvert || i == 0) {
                        mots.insert(c.mot);
                        let doigt = crate::theme::CIBLE_DU_DOIGT * s;
                        let tient = c.boite.2 >= doigt && c.boite.3 >= doigt;
                        assert!(tient || !etroite, "{etat} : « {} »", c.mot);
                    }
                }
            }
            if etroite {
                let attendu = [
                    &["Supprimer"][..],
                    &[],
                    &["Copier"],
                    &["Rétablir"],
                    &["Plusieurs"],
                    &[],
                ];
                let attendu = attendu.map(|m| m.iter().copied().collect::<BTreeSet<_>>());
                assert_eq!(la, attendu, "{points:?} à {s}");
            }
        }
    }
}

/// **Rien de choisi et « Plusieurs » allumé** : le message et la minicarte se posent au-dessus de lui, comme des autres.
#[test]
fn neuve_594_rien_ne_couvre_plusieurs() {
    for (points, etroite) in ECRANS {
        for s in ECHELLES {
            let (mut ui, store, typo, ecran) = allumee(points, s);
            ui.active_tool = crate::ui::ActiveTool::Plusieurs;
            decider(&mut ui, &typo, &store, ecran);
            ui.show_toast("Geste annulé");
            let r = la_rangee(&ui, &store, ecran);
            let Some(c) = r.cases.iter().find(|c| c.mot == "Plusieurs") else {
                assert!(!etroite, "{points:?} : il ne se montre pas");
                continue;
            };
            assert!(c.active && etroite);
            let pilule = ui
                .pose_du_message(ecran, &store, &typo)
                .expect("un message");
            assert!(!se_touchent(pilule.pilule, c.boite), "{points:?} à {s}");
            let carte = crate::ui::minimap::place(ui.ecran_visible(ecran), s).expect("la carte");
            assert!(!se_touchent(carte, c.boite), "{points:?} à {s}");
        }
    }
}
