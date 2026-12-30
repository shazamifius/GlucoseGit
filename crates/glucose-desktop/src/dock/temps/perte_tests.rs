//! « Retire aussi 12 gestes de Bob » (🐞 420) : la phrase, sa place, et ce que chaque clic demande.

use super::super::*;
use super::{en_mots, CORPS, MARGE};
use crate::typography::{Face, Typography};
use glucose_core::persist::histoire::{Perdus, Qui};

fn bob(nom: &str) -> Qui {
    Qui::Personne(nom.into())
}

fn ia(nom: &str) -> Qui {
    Qui::Ia(nom.into())
}

fn perdus(gestes: &[(Qui, usize)]) -> Perdus {
    Perdus {
        gestes: gestes.iter().cloned().collect(),
        noeuds: ["a".to_string()].into(),
    }
}

fn bloc() -> Option<BlocSeul> {
    Some(BlocSeul {
        id: "a".into(),
        libelle: "Rendre « Les courses » seulement".into(),
    })
}

/// La réglette sur le cinquième geste, et cette réponse.
fn ui(perte: Option<PerteVue>) -> TempsUi {
    TempsUi {
        gestes: vec![0; 10],
        regarde: Some(5),
        perte,
        ..TempsUi::default()
    }
}

fn cadre(scale: f32) -> ScaledRect {
    ScaledRect {
        x: 100.0,
        y: 60.0,
        w: crate::dock::TabId::Temps.default_width() * scale,
        h: 800.0 * scale,
        scale,
    }
}

fn au_milieu(ui: &TempsUi, r: WidgetRect) -> Option<TempsIntent> {
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    click_temps_panel(ui, &layout_temps_panel(cadre(1.0), ui), Pointer { x, y })
}

/// **Chaque compte est à ceux qui le suivent**, et qui y perd le plus vient d'abord.
#[test]
fn bug_420_la_phrase_nomme_ceux_qui_y_perdent() {
    let cas: [(&[(Qui, usize)], &str); 8] = [
        (&[(bob("Bob"), 1)], "1 geste de Bob"),
        (&[(bob("Alice"), 3)], "3 gestes d'Alice"),
        (
            &[(bob("Bob"), 2), (bob("Nina"), 10)],
            "12 gestes de Nina et de Bob",
        ),
        (
            &[(bob("A"), 9), (bob("Bob"), 5), (bob("Zoé"), 1)],
            "15 gestes d'A, de Bob et d'un autre",
        ),
        (
            &[
                (bob("Bob"), 9),
                (bob("Nina"), 5),
                (bob("Luc"), 1),
                (bob("Zoé"), 1),
            ],
            "16 gestes de Bob, de Nina et de 2 autres",
        ),
        (
            &[(bob("Bob"), 8), (ia("claude-code"), 4)],
            "8 gestes de Bob, et 4 de l'IA claude-code",
        ),
        (&[(ia("a"), 1), (ia("b"), 2)], "3 gestes de 2 IA"),
        (
            &[(bob("Bob"), 8), (ia("codex"), 4), (Qui::Inconnu, 5)],
            "8 gestes de Bob, 4 de l'IA codex, et 5 dont l'auteur n'est pas connu",
        ),
    ];
    for (gestes, attendu) in cas {
        assert_eq!(en_mots(&perdus(gestes)), format!("Retire aussi {attendu}"));
    }
    let long = en_mots(&perdus(&[(bob(&"é".repeat(60)), 1)]));
    assert!(long.contains(&format!("{}…", "é".repeat(23))), "{long}");
}

/// **Rien ne se chevauche, et chaque ligne tient entière**, à la taille d'un téléphone aussi : la phrase est sous les boutons, le
/// bouton du bloc sous elle, le détail et la liste plus bas.
#[test]
fn bug_420_la_ligne_tient_a_sa_place() {
    let typo = Typography::new();
    let tous = perdus(&[
        (bob(&"W".repeat(40)), 1200),
        (bob("Nina"), 300),
        (bob("Luc"), 1),
        (ia("claude-code (claude.ai)"), 45),
        (Qui::Inconnu, 5),
    ]);
    for s in [1.0, 1.5, 2.75] {
        for bloc in [None, bloc()] {
            let u = ui(Some(PerteVue::lue(
                (5, 10),
                (tous.clone(), 9, true),
                bloc,
                &typo,
            )));
            let l = layout_temps_panel(cadre(s), &u);
            let (_, restaurer) = l.boutons.unwrap();
            let ligne = l.perte.expect("la ligne");
            let vue = u.perte.as_ref().unwrap();
            assert!(ligne.phrase.y >= restaurer.y + restaurer.h);
            let mut bas = ligne.phrase.y + ligne.phrase.h;
            assert_eq!(ligne.bloc.is_some(), vue.bloc.is_some());
            if let Some(b) = ligne.bloc {
                assert!(b.y >= bas, "le bouton sous la phrase");
                bas = b.y + b.h;
            }
            assert!(l.detail_y >= bas, "{} puis {bas}", l.detail_y);
            assert!(l.liste_y >= l.detail_y);
            for texte in &vue.lignes {
                let (large, _) = typo.measure_text(texte, CORPS * s, Face::Regular);
                assert!(
                    large <= ligne.phrase.w + 0.5,
                    "« {texte} » : {large}, à {s}"
                );
            }
            assert!(ligne.phrase.x + ligne.phrase.w <= 100.0 + (l_largeur() - MARGE) * s + 0.01);
        }
    }
}

fn l_largeur() -> f32 {
    crate::dock::TabId::Temps.default_width()
}

/// **Le bouton attend de savoir**, puis restaure pour tous, sans l'ambre ; le bouton du bloc ne regarde plus que lui. Sans personne
/// d'autre, ou à un nœud, ou au présent : l'écran de toujours.
#[test]
fn bug_420_chaque_bouton_fait_ce_qu_il_dit() {
    let typo = Typography::new();
    let deux = perdus(&[(bob("Bob"), 2)]);
    let une_ia = perdus(&[(ia("claude-code"), 1)]);
    let restaurer = |u: &TempsUi| {
        let r = layout_temps_panel(cadre(1.0), u).boutons.unwrap().1;
        (
            paint::restaurer_quoi(u),
            u.bouton_ambre() && !u.pour_tous(),
            au_milieu(u, r),
        )
    };
    let lit = ui(Some(PerteVue::a_lire((5, 10), &typo)));
    assert_eq!(restaurer(&lit), ("Restaurer cet état", false, None));
    assert!(
        layout_temps_panel(cadre(1.0), &lit).perte.is_some(),
        "il dit qu'il regarde"
    );

    let dite = ui(Some(PerteVue::lue((5, 10), (deux, 9, true), bloc(), &typo)));
    let pour_tous = ("Restaurer pour tous", false, Some(TempsIntent::Restaurer));
    assert_eq!(restaurer(&dite), pour_tous);
    let illisible = ui(Some(PerteVue::illisible((5, 10), true, &typo)));
    assert_eq!(
        restaurer(&illisible),
        pour_tous,
        "ne pas savoir n'est pas « personne »"
    );
    assert_eq!(illisible.annonce(5), None);
    let l = layout_temps_panel(cadre(1.0), &dite).perte.unwrap();
    assert_eq!(
        au_milieu(&dite, l.bloc.unwrap()),
        Some(TempsIntent::UnBlocSeul)
    );

    let toujours = ("Restaurer cet état", true, Some(TempsIntent::Restaurer));
    // Seul avec une IA : la ligne le dit, et le bouton ne parle pas des autres (516).
    let seul = PerteVue::lue((5, 10), (une_ia, 9, false), bloc(), &typo);
    let seul_illisible = PerteVue::illisible((5, 10), false, &typo);
    for u in [ui(Some(seul)), ui(Some(seul_illisible))] {
        assert_eq!(restaurer(&u), toujours);
        assert!(layout_temps_panel(cadre(1.0), &u).perte.is_some());
    }
    let personne = PerteVue::lue((5, 10), (Perdus::default(), 9, true), bloc(), &typo);
    for u in [ui(None), ui(Some(personne))] {
        assert_eq!(restaurer(&u), toujours);
        assert!(layout_temps_panel(cadre(1.0), &u).perte.is_none());
    }
    let mut au_noeud = dite.clone();
    au_noeud.noeud = Some(NoeudVu {
        id: "a".into(),
        seul: true,
        ..NoeudVu::default()
    });
    let mut au_present = dite;
    au_present.regarde = None;
    for u in [au_noeud, au_present] {
        assert!(layout_temps_panel(cadre(1.0), &u).perte.is_none());
        assert!(!u.pour_tous());
    }
}

/// **La ligne n'annonce que l'état qu'elle montre.**
#[test]
fn bug_420_elle_n_annonce_que_l_etat_regarde() {
    let typo = Typography::new();
    let deux = perdus(&[(bob("Bob"), 2)]);
    let mut u = ui(Some(PerteVue::lue(
        (5, 10),
        (deux.clone(), 9, true),
        None,
        &typo,
    )));
    assert_eq!(u.annonce(5), Some((&deux, 9)));
    assert_eq!(u.annonce(4), None);
    u.regarde = Some(4);
    assert_eq!(
        (u.annonce(4), u.annonce(5)),
        (None, None),
        "la ligne est d'un autre état"
    );
}
