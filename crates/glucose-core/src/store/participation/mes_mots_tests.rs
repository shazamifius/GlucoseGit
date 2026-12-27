//! 🐞 410 : ce qu'un autre retire sans avoir lu mes mots revient, une fois, et rien d'autre.

use super::{mots, mots_de_la_case};
use crate::store::journal::Main;
use crate::store::participation::tests::{depart, Salle};
use crate::store::storyboard::rejouer::en_suite;
use crate::store::storyboard::Texte;
use crate::store::Store;
use crate::types::{Annotation, Format, Grille};

const T: &str = "main";

/// Dans quel ordre la salle met le retrait de Bob et les mots d'Alice, que chacun a faits sans voir l'autre.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ordre {
    RetraitDAbord,
    MotsDAbord,
}

const TOUS: [Ordre; 2] = [Ordre::RetraitDAbord, Ordre::MotsDAbord];

/// Alice et Bob voient la note « n », dans la membrane « m ».
fn une_note() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::membrane("m", 0.0, 400.0, 600.0, 600.0));
    let mut n = Annotation::text("n", 50.0, 500.0, "avant");
    n.set_membrane_id(Some("m".into()));
    alice.add_annotation(T, n);
    tout_livrer(&mut salle, [&mut alice, &mut bob]);
    (salle, alice, bob)
}

/// Tout part et tout arrive, jusqu'à ce que plus rien ne se réponde.
fn tout_livrer(salle: &mut Salle, tous: [&mut Store; 2]) {
    let [a, b] = tous;
    loop {
        salle.poster(a);
        salle.poster(b);
        salle.livrer(a);
        salle.livrer(b);
        // Ce qui vient d'arriver a-t-il fait répondre quelqu'un ?
        let avant = salle.lettres.len();
        salle.poster(a);
        salle.poster(b);
        if salle.lettres.len() == avant {
            return;
        }
    }
}

fn poster(salle: &mut Salle, ordre: Ordre, alice: &mut Store, bob: &mut Store) {
    if ordre == Ordre::RetraitDAbord {
        salle.poster(bob);
        salle.poster(alice);
    } else {
        salle.poster(alice);
        salle.poster(bob);
    }
}

fn notes(s: &Store) -> Vec<(String, String, String)> {
    let mut vues: Vec<_> = (s.project.boards.iter())
        .flat_map(|b| b.annotations.iter().map(move |a| (b, a)))
        .filter_map(|(b, a)| Some((b.id.clone(), a.id().to_string(), a.own_text()?)))
        .collect();
    vues.sort();
    vues
}

fn n_dit(s: &Store) -> Vec<String> {
    let siennes = notes(s).into_iter().filter(|n| n.1 == "n");
    siennes.map(|n| n.2).collect()
}

/// Ce qu'Alice doit apprendre, une fois.
fn a_dire(s: &mut Store) -> Vec<(String, Main)> {
    std::mem::take(&mut s.partage.as_mut().unwrap().mots_reposes)
}

/// **Retirée sans avoir été lue, la note revient avec mes mots**, chez les deux, à sa place, et moi seule l'apprends.
#[test]
fn mots_410_retires_sans_etre_lus_ils_reviennent() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "mes mots");
        bob.remove_annotations(T, &["n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(n_dit(s), ["mes mots"], "{ordre:?}");
            let n = s.project.boards[0].annotation("n").expect("elle");
            assert_eq!((n.bounds().left, n.membrane_id()), (50.0, Some("m")));
        }
        assert_eq!(notes(&alice), notes(&bob));
        let dit = a_dire(&mut alice);
        assert!(
            matches!(&dit[..], [(id, Main::Participant { .. })] if id == "n"),
            "{dit:?}"
        );
        assert!(a_dire(&mut bob).is_empty());
    }
}

/// **Lue, puis retirée : elle reste retirée.** Une seconde fois aussi, après être revenue.
#[test]
fn mots_410_lus_ils_partent() {
    let (mut salle, mut alice, mut bob) = une_note();
    alice.ecrire_le_texte(T, "n", "mes mots");
    tout_livrer(&mut salle, [&mut alice, &mut bob]);
    bob.remove_annotations(T, &["n"]);
    tout_livrer(&mut salle, [&mut alice, &mut bob]);
    assert!(n_dit(&alice).is_empty() && n_dit(&bob).is_empty());
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "mes mots");
        bob.remove_annotations(T, &["n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        bob.remove_annotations(T, &["n"]);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        assert!(n_dit(&alice).is_empty() && n_dit(&bob).is_empty());
    }
}

/// **Seulement déplacée, elle part** : ce sont les mots qui comptent, et ceux-là, il les avait lus.
#[test]
fn mots_410_deplacer_ne_fait_rien_revenir() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.update_annotation(T, "n", |a| a.translate(90.0, 0.0));
        bob.remove_annotations(T, &["n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        assert!(
            n_dit(&alice).is_empty() && n_dit(&bob).is_empty(),
            "{ordre:?}"
        );
        assert!(a_dire(&mut alice).is_empty());
    }
}

/// Où en est la note qui revient quand Bob fait `Ctrl+Z` : chez lui ; pas encore repartie ; ou en route, et numérotée avant ce `Ctrl+Z`.
const REVENUE: [&str; 3] = ["chez lui", "pas encore", "en route"];

fn ramener(salle: &mut Salle, ou: &str, alice: &mut Store, bob: &mut Store) {
    match ou {
        "chez lui" => tout_livrer(salle, [alice, bob]),
        "en route" => {
            salle.livrer(alice);
            salle.poster(alice);
        }
        _ => {}
    }
}

/// **`Ctrl+Z` de celui qui l'a retirée ne la met pas en double**, qu'elle soit déjà revenue chez lui ou non.
#[test]
fn mots_410_celui_qui_se_reprend_n_en_a_qu_une() {
    for (ordre, ou) in TOUS.into_iter().flat_map(|o| REVENUE.map(|r| (o, r))) {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "mes mots");
        bob.remove_annotations(T, &["n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        ramener(&mut salle, ou, &mut alice, &mut bob);
        bob.undo();
        if ou == "chez lui" {
            assert_eq!(n_dit(&bob), ["mes mots"], "pas un instant sans eux");
        }
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        assert_eq!(n_dit(&alice), ["mes mots"], "chez elle non plus, {ou}");
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(n_dit(s), ["mes mots"], "{ordre:?}, {ou}");
        }
        assert_eq!(notes(&alice), notes(&bob));
    }
}

/// **Rangée dans un dossier telle qu'il la lisait** : mes mots l'y rejoignent.
#[test]
fn mots_410_rangee_ailleurs_elle_garde_mes_mots() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "mes mots");
        (bob.ranger_dans_un_dossier_neuf(T, "rangé", &["n"])).expect("rangée");
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(n_dit(s), ["mes mots"], "{ordre:?}");
            assert_ne!(notes(s).iter().find(|n| n.1 == "n").unwrap().0, T);
        }
        assert!(a_dire(&mut alice).is_empty(), "elle n'a pas été supprimée");
    }
}

/// **Un troisième a récrit après moi** : ce sont ses mots, je ne repose pas les miens.
#[test]
fn mots_410_recrits_par_un_autre_ce_ne_sont_plus_les_miens() {
    let (mut salle, mut alice, mut bob) = une_note();
    alice.ecrire_le_texte(T, "n", "mes mots");
    tout_livrer(&mut salle, [&mut alice, &mut bob]);
    let mut carol = salle.rejoindre("c5", true);
    carol.ecrire_le_texte(T, "n", "ceux de Carol");
    bob.remove_annotations(T, &["n"]);
    salle.poster(&mut carol);
    salle.poster(&mut bob);
    for _ in 0..3 {
        for s in [&mut alice, &mut bob, &mut carol] {
            salle.livrer(s);
            salle.poster(s);
        }
    }
    for s in [&mut alice, &mut bob, &mut carol] {
        salle.livrer(s);
        assert_eq!(n_dit(s), ["ceux de Carol"]);
    }
    assert!(a_dire(&mut alice).is_empty());
    assert_eq!(a_dire(&mut carol).len(), 1);
}

/// **La note choisie le reste** : on y tape peut-être encore.
#[test]
fn mots_410_la_note_choisie_le_reste() {
    let (mut salle, mut alice, mut bob) = une_note();
    alice.ecrire_le_texte(T, "n", "mes mots");
    alice.select_annotation("n".into(), false);
    bob.remove_annotations(T, &["n"]);
    poster(&mut salle, Ordre::MotsDAbord, &mut alice, &mut bob);
    tout_livrer(&mut salle, [&mut alice, &mut bob]);
    assert!(alice.selected_annotation_ids.contains("n"));
}

/// **Un pense-bête, le titre d'une membrane, le mot d'une flèche** : tout ce qui se tape revient. La flèche dont Bob a aussi supprimé
/// un bout reste où elle était, sans lui.
#[test]
fn mots_410_tout_ce_qui_se_tape_revient() {
    for (ordre, id) in TOUS
        .into_iter()
        .flat_map(|o| ["s", "m", "f"].map(|id| (o, id)))
    {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.add_annotation(T, Annotation::sticky("s", 900.0, 0.0, "avant"));
        alice.add_annotation(T, Annotation::text("bout", 900.0, 900.0, "bout"));
        let mut f = Annotation::arrow("f", 0.0, 0.0, 900.0, 900.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            text,
            ..
        } = &mut f
        {
            *source_id = Some("n".into());
            *target_id = Some("bout".into());
            *text = Some("avant".into());
        }
        alice.add_annotation(T, f);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        alice.ecrire_le_texte(T, id, "mes mots");
        // La flèche part avec le nœud qu'elle visait.
        bob.remove_annotations(T, &[if id == "f" { "bout" } else { id }]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            let a = s.project.boards[0].annotation(id);
            let a = a.unwrap_or_else(|| panic!("{ordre:?} : {id} n'est pas revenu"));
            assert_eq!(mots(a).as_deref(), Some("mes mots"), "{ordre:?}, {id}");
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            {
                assert_eq!((source_id.as_deref(), target_id), (Some("n"), &None));
            }
        }
        assert_eq!(alice.project.boards[0].annotations.len(), {
            bob.project.boards[0].annotations.len()
        });
        assert_eq!(a_dire(&mut alice).len(), 1, "{ordre:?}, {id}");
    }
}

/// **La membrane supprimée avec tout ce qu'elle porte** : le texte où j'écrivais revient à sa place, dehors, où il se voit.
#[test]
fn mots_410_sa_membrane_partie_il_revient_ou_il_se_voit() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "mes mots");
        bob.remove_annotations(T, &["m", "n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            let b = &s.project.boards[0];
            assert!(b.annotation("m").is_none(), "{ordre:?}");
            let n = b.annotation("n").expect("elle");
            assert_eq!((n.membrane_id(), n.bounds().left), (None, 50.0));
            assert_eq!(n_dit(s), ["mes mots"], "{ordre:?}");
        }
    }
}

/// **Vidée de ma main, puis supprimée** : il n'y a rien à rendre.
#[test]
fn mots_410_videe_elle_part() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.ecrire_le_texte(T, "n", "");
        bob.remove_annotations(T, &["n"]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        assert!(n_dit(&alice).is_empty() && n_dit(&bob).is_empty());
    }
}

/// **Deux ont écrit, un troisième supprime** : elle revient une fois, avec les mots que la règle ordinaire garde, et tous finissent
/// pareil.
#[test]
fn mots_410_deux_ont_ecrit_elle_revient_une_fois() {
    // L'ordre où la salle reçoit les trois : Alice, Bob, Carol, qui supprime.
    for ordre in [[0, 1, 2], [0, 2, 1], [2, 0, 1], [1, 0, 2], [2, 1, 0]] {
        let (mut salle, alice, bob) = une_note();
        let carol = salle.rejoindre("c5", true);
        let mut tous = [alice, bob, carol];
        tous[0].ecrire_le_texte(T, "n", "ceux d'Alice");
        tous[1].ecrire_le_texte(T, "n", "ceux de Bob");
        tous[2].remove_annotations(T, &["n"]);
        for i in ordre {
            salle.poster(&mut tous[i]);
        }
        let dernier = ordre.into_iter().rfind(|i| *i != 2).unwrap();
        for _ in 0..6 {
            for s in &mut tous {
                salle.livrer(s);
            }
            for s in &mut tous {
                salle.poster(s);
            }
        }
        let garde = ["ceux d'Alice", "ceux de Bob"][dernier];
        for s in &tous {
            assert_eq!(n_dit(s), [garde], "{ordre:?}");
        }
    }
}

/// **Revenue, lue, puis retirée** : un troisième, hors réseau, reprend son propre retrait. Elle revient comme il la lisait, sans mes
/// mots, que les deux lettres viennent ensemble ou l'une après l'autre.
#[test]
fn mots_410_lus_puis_retires_un_autre_qui_se_reprend_ne_les_rend_pas() {
    for ensemble in [true, false] {
        let (mut salle, mut alice, mut bob) = une_note();
        let mut carol = salle.rejoindre("c5", true);
        alice.ecrire_le_texte(T, "n", "mes mots");
        carol.remove_annotations(T, &["n"]);
        salle.poster(&mut carol);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        assert_eq!(n_dit(&bob), ["mes mots"], "rendus");
        bob.remove_annotations(T, &["n"]);
        salle.poster(&mut bob);
        if !ensemble {
            salle.livrer(&mut alice);
        }
        carol.undo();
        salle.poster(&mut carol);
        for _ in 0..3 {
            for s in [&mut alice, &mut bob, &mut carol] {
                salle.livrer(s);
                salle.poster(s);
            }
        }
        for s in [&alice, &bob, &carol] {
            assert_eq!(n_dit(s), ["avant"], "ensemble : {ensemble}");
        }
    }
}

/// **Une case de storyboard**, sa description ou l'un de ses champs : elle revient à son rang, les suivantes reculent, et `Ctrl+Z` de
/// celui qui l'a retirée n'en fait pas deux.
#[test]
fn mots_410_une_case_revient_a_son_rang() {
    let grille = Grille {
        format: Format::Cinema,
        largeur: 100.0,
        colonnes: 4,
        ecart: 20.0,
    };
    let textes = [Texte::Description, Texte::Champ(0)];
    let reprises = [None, Some(REVENUE[0]), Some(REVENUE[1]), Some(REVENUE[2])];
    for ((ordre, texte), se_reprend) in (TOUS.into_iter())
        .flat_map(|o| textes.map(|t| (o, t)))
        .flat_map(|x| reprises.map(|r| (x, r)))
    {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.poser_le_storyboard(T, grille, (5000.0, 0.0));
        let sb = alice.storyboards(T)[0].id.clone();
        alice.ajouter_un_champ((T, &sb), "son");
        while alice.cases(T, &sb).len() < 3 {
            alice.ajouter_une_case(T, &sb);
        }
        let noms = |s: &Store| -> Vec<String> {
            let cases = s.cases(T, &sb);
            cases.iter().map(|c| c.id.clone()).collect()
        };
        let avant = noms(&alice);
        for (k, c) in avant.iter().enumerate() {
            alice.ecrire_dans_la_case(T, c, Texte::Description, &format!("case {k}"));
        }
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        alice.ecrire_dans_la_case(T, &avant[1], texte, "mes mots");
        bob.retirer_la_case(T, &avant[1]);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        if let Some(ou) = se_reprend {
            ramener(&mut salle, ou, &mut alice, &mut bob);
            bob.undo();
        }
        let quand = format!("{ordre:?}, {texte:?}, se reprend : {se_reprend:?}");
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        assert_eq!(noms(&alice), avant, "chez elle, sans attendre, {quand}");
        let case = alice.cases(T, &sb)[1];
        assert!(mots_de_la_case(case).contains("mes mots"), "{quand}");
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(noms(s), avant, "{quand}");
            let case = s.cases(T, &sb)[1];
            assert!(mots_de_la_case(case).contains("mes mots"), "{quand}");
            assert!(en_suite(&s.project, &(T.into(), sb.clone())), "{quand}");
        }
        assert_eq!(alice.toutes_les_cases(T), bob.toutes_les_cases(T));
        // Remise avant d'avoir manqué à personne, il n'y a rien à dire.
        let dit = usize::from(se_reprend != Some(REVENUE[1]));
        assert_eq!(a_dire(&mut alice).len(), dit, "{quand}");
    }
}

/// **Bob a écrit dans un autre champ de la case, puis l'a retirée** sans avoir lu ma description : elle revient, avec les deux.
#[test]
fn mots_410_chaque_texte_d_une_case_est_a_qui_l_a_ecrit() {
    for ordre in TOUS {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.poser_le_storyboard(T, Grille::default(), (5000.0, 0.0));
        let sb = alice.storyboards(T)[0].id.clone();
        alice.ajouter_un_champ((T, &sb), "son");
        alice.ajouter_une_case(T, &sb);
        let case = alice.cases(T, &sb)[0].id.clone();
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        alice.ecrire_dans_la_case(T, &case, Texte::Description, "mes mots");
        bob.ecrire_dans_la_case(T, &case, Texte::Champ(0), "les siens");
        if ordre == Ordre::MotsDAbord {
            salle.poster(&mut alice);
        }
        salle.poster(&mut bob);
        bob.retirer_la_case(T, &case);
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            let la = s.cases(T, &sb)[0];
            assert_eq!(
                (la.id.as_str(), mots_de_la_case(la)),
                (case.as_str(), "mes mots\nles siens".to_string()),
                "{ordre:?}"
            );
        }
    }
}

/// **Le storyboard entier supprimé** pendant que j'écris dans une de ses cases : il revient, toutes ses cases à leur place, une fois,
/// que Bob se reprenne ou non.
#[test]
fn mots_410_un_storyboard_entier_revient_avec_ses_cases() {
    let reprises = [None, Some(REVENUE[0]), Some(REVENUE[1]), Some(REVENUE[2])];
    for (ordre, se_reprend) in TOUS.into_iter().flat_map(|o| reprises.map(|r| (o, r))) {
        let (mut salle, mut alice, mut bob) = une_note();
        alice.poser_le_storyboard(T, Grille::default(), (5000.0, 0.0));
        let sb = alice.storyboards(T)[0].id.clone();
        while alice.cases(T, &sb).len() < 3 {
            alice.ajouter_une_case(T, &sb);
        }
        let deuxieme = alice.cases(T, &sb)[1].id.clone();
        alice.ecrire_dans_la_case(T, &deuxieme, Texte::Description, "avant");
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        alice.ecrire_dans_la_case(T, &deuxieme, Texte::Description, "mes mots");
        let attendu = alice.toutes_les_cases(T).to_vec();
        bob.effacer_le_storyboard(T, &sb);
        poster(&mut salle, ordre, &mut alice, &mut bob);
        if let Some(ou) = se_reprend {
            ramener(&mut salle, ou, &mut alice, &mut bob);
            bob.undo();
        }
        let quand = format!("{ordre:?}, se reprend : {se_reprend:?}");
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        assert_eq!(
            alice.cases(T, &sb)[1].description,
            "mes mots",
            "chez elle, sans attendre, {quand}"
        );
        tout_livrer(&mut salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(s.storyboards(T).len(), 1, "{quand}");
            let mut la = s.toutes_les_cases(T).to_vec();
            la.sort_by_key(|c| c.order);
            assert_eq!(la, attendu, "{quand}");
        }
        let dit = a_dire(&mut alice);
        match se_reprend == Some(REVENUE[1]) {
            true => assert!(dit.is_empty(), "{quand} : {dit:?}"),
            false => assert!(
                matches!(&dit[..], [(id, _)] if *id == sb),
                "{quand} : {dit:?}"
            ),
        }
    }
}
