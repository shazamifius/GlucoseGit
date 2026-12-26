//! Le déplacement d'une IA finit toujours, le nœud garde la maison où il est tombé (🐞 343), et sorti d'une minimisée il va
//! où l'IA l'a dit (🐞 358).

use crate::geometry::Rect;
use crate::hasard::Hasard;
use crate::store::agents::Refus;
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

const NOEUDS: [&str; 7] = ["m0", "m1", "m2", "t0", "t1", "t2", "t3"];

fn membrane(id: &str, r: Rect, minimisee: bool) -> Annotation {
    let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { mode, .. } = &mut m {
        if minimisee {
            *mode = MembraneMode::Minimized;
        }
    }
    m
}

fn texte(id: &str, r: Rect, chez: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, r.left, r.top, "un mot");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    t.set_membrane_id(chez.map(str::to_string));
    t
}

fn boite(s: &Store, b: &str, id: &str) -> Rect {
    s.boite_d_un_noeud(b, id).expect("le nœud")
}

/// **Une membrane lâchée au bord d'une minimisée habitée, un voisin à côté** : elle y entre et y reste, à côté de qui s'y
/// trouve. Elle en ressortait, la place libre du monde l'y ramenait, et Glucose tombait, sa pile débordée.
#[test]
fn bug_343_tombe_dans_une_minimisee_il_y_reste() {
    let mut s = Store::new("343");
    let b = s.project.active_board_id.clone();
    let noeuds = [
        membrane("pleine", Rect::new(783.0, 659.0, 326.0, 329.0), true),
        membrane("m", Rect::new(440.0, 156.0, 276.0, 210.0), false),
        texte(
            "dedans",
            Rect::new(659.0, 749.0, 322.0, 234.0),
            Some("pleine"),
        ),
        texte("voisin", Rect::new(606.0, 327.0, 497.0, 288.0), None),
    ];
    let ici = s.project.boards.iter_mut().find(|t| t.id == b);
    ici.expect("le tableau").annotations.extend(noeuds);
    let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "m", (724.0, 485.0)));
    let p = p.expect("déplacée");
    let la = boite(&s, &b, "m");
    assert_eq!((p.x, p.y, p.libre), (la.left, la.top, true));
    let chez = s.project.annotation(&b, "m").and_then(|a| a.membrane_id());
    assert_eq!(chez, Some("pleine"));
    assert!(!la.overlaps(boite(&s, &b, "dedans")), "{la:?}");
    let constat = s.verifier_le_tableau(&b).expect("le tableau");
    assert!(constat.chevauchements.is_empty(), "{constat:?}");
    // Un seul geste, qu'un seul retour défait.
    s.undo();
    assert_eq!(boite(&s, &b, "m"), Rect::new(440.0, 156.0, 276.0, 210.0));
}

/// **Il cherche sa place chez lui, et non dans la membrane d'à côté** : lâché sur un texte de la minimisée, il se pose près de
/// lui. La membrane ouverte rangée à côté a de la place, plus près ; il n'y habite pas, il ne s'y pose donc pas.
#[test]
fn bug_343_il_ne_se_pose_pas_chez_un_autre() {
    let mut s = Store::new("343");
    let b = s.project.active_board_id.clone();
    let mut autre = membrane("autre", Rect::new(430.0, -1000.0, 1000.0, 2400.0), false);
    autre.set_membrane_id(Some("pleine".to_string()));
    let noeuds = [
        membrane("pleine", Rect::new(0.0, 0.0, 600.0, 400.0), true),
        texte("dedans", Rect::new(0.0, 0.0, 400.0, 400.0), Some("pleine")),
        autre,
        texte("p", Rect::new(-900.0, 0.0, 60.0, 40.0), None),
    ];
    let ici = s.project.boards.iter_mut().find(|t| t.id == b);
    ici.expect("le tableau").annotations.extend(noeuds);
    // Près du bord droit de « dedans », tel qu'on le voit.
    let cadres = s.cadres(&b).expect("les cadres");
    let vu = cadres.vue_de(None, "dedans", boite(&s, &b, "dedans"));
    let sous_la_main = (
        vu.left + vu.width * 0.95 - 30.0,
        vu.top + vu.height / 2.0 - 20.0,
    );
    let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "p", sous_la_main));
    assert!(p.expect("déplacé").libre);
    let chez = s.project.annotation(&b, "p").and_then(|a| a.membrane_id());
    assert_eq!(chez, Some("pleine"));
    let la = boite(&s, &b, "p");
    for voisin in ["dedans", "autre"] {
        assert!(!la.overlaps(boite(&s, &b, voisin)), "{voisin} : {la:?}");
    }
}

fn au_hasard(h: &mut Hasard, de: f64, a: f64) -> f64 {
    (de + h.reel() * (a - de)).round()
}

/// Trois membranes, une sur deux minimisée, et quatre textes, posés au hasard : chacun habite où il tombe.
fn tableau_au_hasard(h: &mut Hasard) -> (Store, String) {
    let mut s = Store::new("343");
    let b = s.project.active_board_id.clone();
    for id in NOEUDS {
        let coin = (au_hasard(h, 0.0, 1000.0), au_hasard(h, 0.0, 800.0));
        let taille = (au_hasard(h, 40.0, 700.0), au_hasard(h, 20.0, 500.0));
        let r = Rect::new(coin.0, coin.1, taille.0, taille.1);
        let a = match id.starts_with('m') {
            true => membrane(id, r, h.reel() < 0.5),
            false => texte(id, r, None),
        };
        s.add_annotation(&b, a);
        if id == "m0" {
            // Son titre se voit au-dessus d'elle : la place dite reste celle de sa boîte.
            s.update_annotation(&b, id, |a| {
                if let Annotation::Membrane { text, .. } = a {
                    *text = Some("Un titre".to_string());
                }
            });
        }
    }
    (s, b)
}

/// Rien de ce qu'on voit à moins d'un grand écart de cette boîte.
fn seul(s: &Store, b: &str, id: &str, r: Rect) -> bool {
    let large = Rect::new(
        r.left - 60.0,
        r.top - 60.0,
        r.width + 120.0,
        r.height + 120.0,
    );
    let cadres = s.cadres(b).expect("les cadres");
    let tableau = s
        .project
        .boards
        .iter()
        .find(|t| t.id == b)
        .expect("le tableau");
    (tableau.annotations.iter())
        .filter(|a| a.id() != id)
        .all(|a| !cadres.vue_de(None, a.id(), a.encre()).overlaps(large))
}

/// **Au hasard, un déplacement finit, et rend la boîte où le nœud est vraiment.**
#[test]
fn bug_343_un_deplacement_finit() {
    let mut exacts = 0;
    for graine in 0..4_000 {
        let mut h = Hasard::de(graine);
        let (mut s, b) = tableau_au_hasard(&mut h);
        for _ in 0..4 {
            let id = h.choisir(&NOEUDS).expect("un nœud");
            let xy = (
                au_hasard(&mut h, -200.0, 1400.0),
                au_hasard(&mut h, -200.0, 1100.0),
            );
            let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, id, xy));
            let (p, la) = (p.expect("déplacé"), boite(&s, &b, id));
            assert_eq!((p.x, p.y), (la.left, la.top), "graine {graine}, {id}");
            // Libre au bout du compte, il est exactement où l'IA l'a dit, ou à la place libre qu'on lui a trouvée.
            let libre = s
                .project
                .annotation(&b, id)
                .is_some_and(|a| a.membrane_id().is_none());
            if libre && p.libre && seul(&s, &b, id, Rect::new(xy.0, xy.1, la.width, la.height)) {
                assert_eq!((la.left, la.top), xy, "graine {graine}, {id}");
                exacts += 1;
            }
        }
    }
    assert!(exacts > 1_000, "{exacts} places exactes seulement");
}

/// **Sorti d'une minimisée, il va où l'IA l'a dit** (🐞 358), d'un seul appel et d'un seul geste : une minimisée loin de
/// l'origine, puis la même dans une autre. Il arrivait là où la boîte réduite montrait la place demandée.
#[test]
fn bug_358_sorti_d_une_minimisee_il_va_ou_on_l_a_dit() {
    for autour in [None, Some("grande")] {
        let mut s = Store::new("358");
        let b = s.project.active_board_id.clone();
        let mut m = membrane("m", Rect::new(180_000.0, 16_000.0, 600.0, 400.0), true);
        m.set_membrane_id(autour.map(str::to_string));
        let noeuds = [
            membrane("grande", Rect::new(179_000.0, 15_000.0, 900.0, 700.0), true),
            m,
            texte(
                "un",
                Rect::new(180_050.0, 16_050.0, 300.0, 200.0),
                Some("m"),
            ),
            texte(
                "reste",
                Rect::new(182_000.0, 17_500.0, 300.0, 200.0),
                Some("m"),
            ),
        ];
        let ici = s.project.boards.iter_mut().find(|t| t.id == b);
        let ici = ici.expect("le tableau");
        ici.annotations
            .extend(noeuds.into_iter().skip(usize::from(autour.is_none())));
        for ou in [(250_000.0, 0.0), (0.0, 90_000.0)] {
            let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "un", ou));
            let p = p.expect("déplacé");
            assert_eq!((p.x, p.y, p.libre), (ou.0, ou.1, true), "{autour:?}");
            let la = boite(&s, &b, "un");
            assert_eq!(la, Rect::new(ou.0, ou.1, 300.0, 200.0));
            let chez = s.project.annotation(&b, "un").and_then(|a| a.membrane_id());
            assert_eq!(chez, None, "{autour:?}");
            s.undo();
            let la = boite(&s, &b, "un");
            assert_eq!(la, Rect::new(180_050.0, 16_050.0, 300.0, 200.0));
            let chez = s.project.annotation(&b, "un").and_then(|a| a.membrane_id());
            assert_eq!(chez, Some("m"));
        }
    }
}

/// Dit dans une minimisée elle-même dans une autre : le nœud qui en sort va, chez celle qui la porte, à la place dite ; et
/// qui tombe dans une membrane ouverte de la même minimisée n'en est pas sorti.
#[test]
fn bug_358_sorti_ou_non_il_va_a_la_place_dite() {
    for (ou, chez) in [
        ((179_100.0, 15_100.0), "grande"),
        ((181_050.0, 16_550.0), "fille"),
    ] {
        let mut s = Store::new("358");
        let b = s.project.active_board_id.clone();
        let mut m = membrane("m", Rect::new(180_000.0, 16_000.0, 600.0, 400.0), true);
        m.set_membrane_id(Some("grande".to_string()));
        let mut fille = membrane("fille", Rect::new(181_000.0, 16_500.0, 500.0, 400.0), false);
        fille.set_membrane_id(Some("m".to_string()));
        let ici = s.project.boards.iter_mut().find(|t| t.id == b);
        ici.expect("le tableau").annotations.extend([
            membrane("grande", Rect::new(179_000.0, 15_000.0, 900.0, 700.0), true),
            m,
            fille,
            texte(
                "un",
                Rect::new(180_050.0, 16_050.0, 300.0, 200.0),
                Some("m"),
            ),
        ]);
        let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "un", ou));
        let p = p.expect("déplacé");
        assert_eq!((p.x, p.y, p.libre), (ou.0, ou.1, true), "{chez}");
        let la = s.project.annotation(&b, "un").and_then(|a| a.membrane_id());
        assert_eq!(la, Some(chez));
    }
}

/// **Une flèche suit ses nœuds** : dite ailleurs, elle le refuse et rien ne bouge. Dans une minimisée, la déplacer ne finissait
/// pas. Une flèche libre, elle, se déplace.
#[test]
fn deplacer_une_fleche_tenue_se_refuse_et_finit() {
    for minimisee in [false, true] {
        let mut s = Store::new("fleche");
        let b = s.project.active_board_id.clone();
        let mut tenue = Annotation::arrow("tenue", 190.0, 140.0, 1050.0, 800.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut tenue
        {
            (*source_id, *target_id) = (Some("un".into()), Some("deux".into()));
        }
        let noeuds = [
            membrane("m", Rect::new(0.0, 0.0, 400.0, 300.0), minimisee),
            texte("un", Rect::new(40.0, 40.0, 300.0, 200.0), Some("m")),
            texte("deux", Rect::new(900.0, 700.0, 300.0, 200.0), Some("m")),
            tenue,
            Annotation::arrow("libre", 3000.0, 0.0, 3100.0, 50.0),
        ];
        let ici = s.project.boards.iter_mut().find(|t| t.id == b);
        ici.expect("le tableau").annotations.extend(noeuds);
        let avant = s.project.annotation(&b, "tenue").cloned();
        let dit = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "tenue", (2000.0, 100.0)));
        assert_eq!(dit.err(), Some(Refus::FlecheTenue("tenue".to_string())));
        assert_eq!(s.project.annotation(&b, "tenue").cloned(), avant);
        let p = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "libre", (4000.0, 100.0)));
        let p = p.expect("déplacée");
        assert_eq!((p.x, p.y), (4000.0, 100.0));
    }
}
