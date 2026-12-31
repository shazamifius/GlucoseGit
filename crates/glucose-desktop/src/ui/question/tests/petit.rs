//! LIRE-1 (fiches 568 et 569) — une question sur un petit écran : tout s'y lit, tout s'y touche, rien ne s'y accorde
//! sans avoir été vu.

use super::*;

/// Six réponses, celles de la question d'une IA, et un texte de tant de mots ; la première engage.
fn a_six(mots: usize) -> Question {
    let mots: Vec<String> = (0..mots).map(|i| format!("mot{i}")).collect();
    let mut q = Question {
        choix: vec![("Autoriser".into(), Reponse::Oui)],
        apres_lecture: vec![Reponse::Oui],
        ..question(&mots.join(" "))
    };
    (q.choix).extend((0..4).map(|i| (format!("Réglage {i}"), Reponse::Choix(i))));
    q.choix.push(("Refuser".into(), Reponse::Annuler));
    q
}

/// Chaque rangée est à l'écran, et aucune n'est sur le texte.
fn tout_tient(p: &Placee, (w, h): (f32, f32)) {
    for ((x, y, l, t), dit, _) in &p.boutons {
        let dedans = *x >= 0.0 && *y >= 0.0 && x + l <= w && y + t <= h;
        assert!(dedans, "« {dit} » sort de {w} × {h}");
        let a_cote = p.gauche + 1.0 < *x;
        assert!((p.texte.iter()).all(|(_, haut)| a_cote || haut + p.corps.1 <= *y));
    }
}

/// **Un texte coupé se lit jusqu'au bout**, chaque mot une fois ; « Autoriser » ne s'allume qu'à la fin.
#[test]
fn lire_1_un_texte_coupe_se_lit_jusqu_au_bout() {
    let typo = Typography::new();
    let mut q = a_six(160);
    for (ecran, scale, coupe) in [
        ((720.0, 1200.0), 2.0, true),
        ((1504.0, 672.0), 2.0, true),
        ((720.0, 1456.0), 2.6, true),
        ((720.0, 960.0), 2.0, true),
        ((1280.0, 2000.0), 1.0, false),
    ] {
        q.lues = 0;
        let mut lus = Vec::new();
        for page in 0.. {
            assert!(page < 200, "{ecran:?} : la lecture ne finit pas");
            let p = placer(&q, &typo, ecran, scale);
            assert_eq!(p.suite.is_some(), coupe, "{ecran:?}");
            tout_tient(&p, ecran);
            let lignes = p.texte.iter().map(|(l, _)| l.clone());
            lus.extend(lignes.filter(|l| l.starts_with("mot")));
            let Some(((x, y, l, h), Reponse::LireLaSuite(lues))) = p.suite else {
                assert!(p.eteintes.is_empty(), "tout est vu d'un coup");
                break;
            };
            assert_eq!(p.eteintes.contains(&Reponse::Oui), lues != 0, "{ecran:?}");
            let sous = reponse_sous(&p, x + l / 2.0, y + h / 2.0);
            assert_eq!(sous, Some(Reponse::LireLaSuite(lues)));
            if lues == 0 {
                break;
            }
            q.lues = lues;
        }
        assert_eq!(lus.join(" "), q.texte, "{ecran:?}");
    }
}

/// **Tourner l'écran pendant qu'on lit** ne fait sauter aucun mot.
#[test]
fn lire_1_tourner_l_ecran_ne_saute_rien() {
    let typo = Typography::new();
    let mut q = a_six(300);
    let mut vus = std::collections::HashSet::new();
    for page in 0.. {
        assert!(page < 400, "la lecture ne finit pas");
        let ecran = [(720.0, 1200.0), (1504.0, 672.0), (900.0, 1300.0)][page % 3];
        let p = placer(&q, &typo, ecran, 2.0);
        vus.extend((p.texte.iter()).flat_map(|(l, _)| l.split(' ').map(str::to_string)));
        match p.suite {
            Some((_, Reponse::LireLaSuite(lues))) if lues > 0 => q.lues = lues,
            _ => break,
        }
    }
    let manque: Vec<&str> = q.texte.split(' ').filter(|m| !vus.contains(*m)).collect();
    assert!(manque.is_empty(), "{manque:?}");
}

/// **Ce qui engage attend** : éteint tant que le texte continue ou se cache, allumé une fois lu. Le reste répond.
#[test]
fn lire_1_ce_qui_engage_attend_qu_on_ait_lu() {
    let typo = Typography::new();
    let mut q = a_six(160);
    let eteinte = |q: &Question, ecran| {
        let p = placer(q, &typo, ecran, 2.0);
        let (rangee, ..) = &p.boutons[0];
        let touchee = reponse_sous(&p, rangee.0 + 9.0, rangee.1 + 9.0);
        assert_ne!(touchee.is_some(), p.eteintes.contains(&Reponse::Oui));
        let refuser = p.boutons.last().expect("des rangées");
        assert!(!p.eteintes.contains(&refuser.2));
        p.eteintes.contains(&Reponse::Oui)
    };
    let couche = (1504.0, 672.0);
    assert!(eteinte(&q, couche));
    // Un écran si bas qu'aucune ligne n'y tient n'a rien fait lire.
    assert!(eteinte(&q, (1504.0, 200.0)));
    q.lu = true;
    assert!(!eteinte(&q, couche));
    q.lu = false;
    q.apres_lecture.clear();
    assert!(
        !eteinte(&q, couche),
        "ce qui n'engage à rien répond tout de suite"
    );
}

/// **Aucune réponse ne sort de l'écran** : trop nombreuses, elles se tournent par pages, au doigt comme aux flèches, et
/// toutes se trouvent. La sortie reste là tant qu'elle a sa place.
#[test]
fn lire_1_toutes_les_reponses_se_trouvent() {
    let typo = Typography::new();
    let mut q = a_six(40);
    let autres = (4..40).map(|i| (format!("Réglage {i}"), Reponse::Choix(i)));
    let sortie = q.choix.pop().expect("la sortie");
    q.choix.extend(autres);
    q.choix.push(sortie);
    for (champ, ecran) in [
        (false, (720.0, 1456.0)),
        (true, (720.0, 952.0)),
        (true, (1504.0, 672.0)),
        (true, (1504.0, 300.0)),
        (false, (2560.0, 1600.0)),
    ] {
        q.champ = champ.then(Champ::default);
        // Au doigt : de page en page jusqu'en bas, puis jusqu'en haut.
        for sens in ["↓", "↑"] {
            let mut vues = Vec::new();
            loop {
                let p = placer(&q, &typo, ecran, 2.0);
                tout_tient(&p, ecran);
                // Debout, les réponses laissent au texte deux lignes, et celle qui dit qu'il continue.
                let entier = p.suite.is_none() && !p.cache;
                assert!(
                    ecran.0 > ecran.1 || entier || p.texte.len() >= 3,
                    "{ecran:?}"
                );
                let sortie = p.boutons.iter().any(|(_, _, r)| *r == Reponse::Annuler);
                assert!(sortie || ecran.1 < 400.0, "« Refuser » reste : {ecran:?}");
                vues.extend(p.boutons.iter().map(|(_, _, r)| *r));
                let tourner = p.boutons.iter().find(|(_, dit, _)| dit.starts_with(sens));
                let Some((_, _, Reponse::Montrer(rang))) = tourner else {
                    break;
                };
                // Une page qui se rendrait elle-même tournerait sans fin.
                let avance = if sens == "↓" {
                    *rang > q.focus
                } else {
                    *rang < q.focus
                };
                assert!(avance, "{ecran:?}, {sens} : {rang} depuis {}", q.focus);
                q.focus = *rang;
            }
            let manque = q.choix.iter().find(|(_, r)| !vues.contains(r));
            assert_eq!(manque, None, "{ecran:?}, {sens}");
        }
        // Au clavier : l'évidence est toujours à l'écran.
        for _ in 0..q.choix.len() {
            deplacer_le_focus(&mut q, 1);
            let p = placer(&q, &typo, ecran, 2.0);
            assert_eq!(p.boutons[p.focus].2, q.choix[q.focus].1, "{ecran:?}");
        }
        q.focus = 0;
    }
}
