//! Les membranes : ce qui a grandi autour du texte reprend sa boîte, et rend ce qu'il poussait.

use super::*;

fn dans(mut a: Annotation, m: &str) -> Annotation {
    a.set_membrane_id(Some(m.to_string()));
    a
}

/// Une membrane, un texte et un nœud dedans, un voisin dessous.
fn membrane() -> (Store, String) {
    let (mut s, b) = tableau(&[("dehors", r(0.0, 330.0, 400.0, 50.0))]);
    let m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    let t = dans(texte("t", r(50.0, 50.0, 300.0, 50.0)), "m");
    let n = dans(texte("n", r(50.0, 130.0, 300.0, 50.0)), "m");
    if let Some(board) = s.active_board_mut() {
        board.annotations.extend([m, t, n]);
    }
    (s, b)
}

/// **Le texte sort de sa membrane** : son voisin remonte, elle reprend sa boîte, et ce qu'elle poussait revient.
#[test]
fn poussees_10_la_membrane_reprend_sa_boite() {
    let (mut s, _) = membrane();
    let depart = boites(&s);
    ecrire(&mut s, "t", &[200.0, 400.0]);
    assert!(boite(&s, "m").height > 300.0 && boite(&s, "dehors").top > 330.0);
    let ecarte = boites(&s);
    retirer(&mut s, "t");
    for id in ["m", "n", "dehors"] {
        let avant = depart.iter().find(|d| d.0 == id).expect("là").1;
        assert!(
            meme_boite(boite(&s, id), avant),
            "{id} : {:?}",
            boite(&s, id)
        );
    }
    assert!(s.undo());
    assert!(memes(&boites(&s), &ecarte));
}

/// **Un nœud posé dedans depuis l'en empêche** : elle ne se referme que jusqu'à lui.
#[test]
fn poussees_11_un_noeud_pose_dedans_garde_sa_place() {
    let (mut s, b) = membrane();
    ecrire(&mut s, "t", &[400.0]);
    let bas = boite(&s, "m").bottom();
    s.add_annotation(&b, dans(texte("neuf", r(360.0, 420.0, 20.0, 20.0)), "m"));
    retirer(&mut s, "t");
    let m = boite(&s, "m");
    assert!(m.bottom() < bas && m.bottom() >= 440.0, "{m:?}");
    assert!(m.contains_rect(boite(&s, "neuf")));
    assert!(boite(&s, "dehors").top >= m.bottom());
}

/// **La membrane glissée tout entière** garde ses liens : le texte parti ensuite, tout revient dedans.
#[test]
fn poussees_12_la_membrane_glissee_garde_ses_liens() {
    let (mut s, _) = membrane();
    ecrire(&mut s, "t", &[400.0]);
    glisser(&mut s, &["m"], (1000.0, 0.0));
    assert!(
        meme_place(boite(&s, "dehors"), r(0.0, 330.0, 0.0, 0.0)),
        "elle est partie"
    );
    retirer(&mut s, "t");
    assert!(
        meme_boite(boite(&s, "m"), r(1000.0, 0.0, 400.0, 300.0)),
        "{:?}",
        boite(&s, "m")
    );
    assert!(meme_place(boite(&s, "n"), r(1050.0, 130.0, 0.0, 0.0)));
}

/// **Rangé dans une autre membrane sans bouger**, un nœud n'est plus à rendre : il en sortirait.
#[test]
fn poussees_13_range_ailleurs_il_reste() {
    let (mut s, b) = tableau(&[
        ("t", r(0.0, 0.0, 300.0, 50.0)),
        ("a", r(0.0, 80.0, 300.0, 50.0)),
    ]);
    ecrire(&mut s, "t", &[260.0]);
    let a = boite(&s, "a");
    s.begin_live_edit();
    s.add_annotation(
        &b,
        Annotation::membrane("g", -40.0, a.top - 40.0, 400.0, 200.0),
    );
    s.selected_annotation_ids = ["a".to_string()].into_iter().collect();
    s.rattacher_la_selection(&b);
    s.end_live_edit();
    let membrane = (s.project.annotation(&b, "a")).and_then(Annotation::membrane_id);
    assert_eq!(membrane, Some("g"));
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(meme_boite(boite(&s, "a"), a));
}

/// **Deux nœuds retenus, chacun dans sa membrane, s'étaient poussés l'un l'autre** quand ils vivaient ensemble. Rangés à part
/// depuis, chacun rappelait l'autre, un étage après l'autre : le calcul ne finissait pas, et Glucose se figeait.
#[test]
fn poussees_14_deux_retenus_ne_se_rappellent_pas_sans_fin() {
    qui_finit(deux_retenus_ne_se_rappellent_pas_sans_fin);
}

fn deux_retenus_ne_se_rappellent_pas_sans_fin() {
    let (mut s, b) = tableau(&[]);
    let mut table = Tableau::default();
    for (m, n, x) in [("ma", "a", 0.0), ("mb", "b", 1_000.0)] {
        let ici = r(x, 400.0, 300.0, 50.0);
        let obstacle = format!("sur-{n}");
        let boite = r(x, 60.0, 300.0, 335.0);
        if let Some(board) = s.active_board_mut() {
            let membrane = Annotation::membrane(m, x - 50.0, 0.0, 400.0, 600.0);
            let retenu = dans(texte(n, ici), m);
            let obstacle = dans(texte(&obstacle, boite), m);
            board.annotations.extend([membrane, retenu, obstacle]);
        }
        let lien = Lien {
            pousseur: "parti".into(),
            pousseur_avant: r(x, 0.0, 10.0, 10.0),
            pousseur_apres: r(x, 0.0, 10.0, 390.0),
            avant: r(x, 80.0, 300.0, 50.0),
            apres: ici,
            membrane: Some(m.into()),
            moment: 1,
            depuis: 1,
            remplace: None,
        };
        table.liens.insert(n.into(), vec![lien]);
        let pose = Pose {
            moment: 5,
            place: boite,
            // Revenu là de lui-même : il retient, il ne suit pas.
            rendu: true,
        };
        table.poses.insert(obstacle, pose);
    }
    for (pousseur, pousse) in [("parti", "a"), ("a", "b"), ("b", "a")] {
        let siens = table.pousses.entry(pousseur.into()).or_default();
        siens.insert(pousse.into());
    }
    let board = s.board(&b).expect("le tableau");
    let partis = ["parti".to_string()];
    let etages = rendre::calculer(&mut vue::Vue::de(board), &table, &partis, &|_| false);
    let retenus: Vec<&str> = etages.iter().flatten().map(|r| r.id.as_str()).collect();
    assert!(retenus.contains(&"a") && retenus.contains(&"b"));
    assert!(etages.iter().flatten().all(|r| r.sur_place), "{etages:#?}");
}

/// 🐞 438 — **une membrane dont la taille a bougé de moins d'un grain n'a pas grandi** : poussée puis rendue, elle remonte
/// avec ce qu'elle porte.
#[test]
fn poussees_438_moins_d_un_grain_n_est_pas_grandir() {
    for retouche in [0.0, 0.003] {
        let (mut s, b) = tableau(&[("t", r(0.0, 0.0, 300.0, 50.0))]);
        let n = dans(texte("n", r(50.0, 130.0, 300.0, 50.0)), "m");
        if let Some(board) = s.active_board_mut() {
            let m = Annotation::membrane("m", 0.0, 80.0, 400.0, 300.0);
            board.annotations.extend([m, n]);
        }
        let porte = |s: &Store| boite(s, "n").top - boite(s, "m").top;
        let (dedans, en_haut) = (porte(&s), boite(&s, "m").top);
        ecrire(&mut s, "t", &[300.0]);
        assert!(boite(&s, "m").top > en_haut + 200.0, "elle est poussée");
        let m = boite(&s, "m");
        s.begin_live_edit();
        let height = m.height + retouche;
        s.set_annotation_rect(&b, "m", Rect { height, ..m });
        s.end_live_edit();
        assert_eq!(boite(&s, "m").height, height, "la retouche est là");
        retirer(&mut s, "t");
        assert!(
            boite(&s, "m").top < en_haut + 1.0,
            "{retouche} : elle remonte"
        );
        let ecart = porte(&s) - dedans;
        assert!(
            ecart.abs() < 0.01,
            "{retouche} : son contenu est à {ecart} de sa place"
        );
    }
}
