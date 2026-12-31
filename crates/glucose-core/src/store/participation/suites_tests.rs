//! **Deux appareils rangent le même storyboard** (🐞 384) : aucune case ne se perd ni ne se double, chacune a sa place à elle, et ce qu'on y
//! a écrit y reste.

use super::super::sautees::perdre;
use super::super::tests::{depart, Salle};
use crate::hasard::Hasard;
use crate::store::journal::partage::EditionPartagee;
use crate::store::participation::Envoi;
use crate::store::storyboard::rejouer::en_suite;
use crate::store::storyboard::Texte;
use crate::store::Store;
use crate::types::{BoardImage, Format, Grille, StoryboardPanel};

const T: &str = "main";

fn grille(colonnes: usize) -> Grille {
    Grille {
        format: Format::Cinema,
        largeur: 100.0,
        colonnes,
        ecart: 20.0,
    }
}

/// Huit cases, dont chacune porte sa description, chez `combien` appareils. Loin des photos du départ.
fn scene(combien: usize) -> (Salle, Vec<Store>, String) {
    let (mut salle, mut alice, bob) = depart();
    alice.poser_le_storyboard(T, grille(4), (5000.0, 0.0));
    let sb = alice.storyboards(T)[0].id.clone();
    for (k, c) in noms(&alice, &sb).iter().enumerate() {
        alice.ecrire_dans_la_case(T, c, Texte::Description, &format!("case {k}"));
    }
    let mut tous = vec![alice, bob];
    finir(&mut salle, &mut tous);
    if combien > 2 {
        tous.push(salle.rejoindre("c9", true));
    }
    finir(&mut salle, &mut tous);
    (salle, tous, sb)
}

fn finir(salle: &mut Salle, tous: &mut [Store]) {
    for _ in 0..8 {
        tous.iter_mut().for_each(|s| salle.poster(s));
        tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
    }
    for s in &tous[1..] {
        assert_eq!(cases(s), cases(&tous[0]), "les écrans diffèrent");
        assert_eq!(s.project.boards[0].images, tous[0].project.boards[0].images);
    }
    let vide = |e: &EditionPartagee| matches!(e, EditionPartagee::Telle(e) if e.is_noop());
    for (n, l) in &salle.lettres {
        let Envoi::Geste(g) = &l.envoi else { continue };
        assert!(!g.editions.iter().all(vide), "la lettre {n} ne dit rien");
    }
}

fn cases(s: &Store) -> Vec<StoryboardPanel> {
    s.toutes_les_cases(T).to_vec()
}

fn noms(s: &Store, sb: &str) -> Vec<String> {
    s.cases(T, sb).iter().map(|c| c.id.clone()).collect()
}

/// Glisse la case de ce rang à un autre, comme la main la lâche.
fn glisser(s: &mut Store, sb: &str, (de, vers): (usize, usize)) {
    let suite = s.cases(T, sb);
    let (id, origine) = (suite[de].id.clone(), (suite[0].x, suite[0].y));
    let portees = s.images_de_la_case(T, &id);
    s.deplacer_la_case(T, (&id, &portees), vers, origine);
}

fn droit(s: &Store, sb: &str, quoi: &str) {
    let place = |c: &&StoryboardPanel| (c.order, c.x, c.y);
    let suite: Vec<_> = s.cases(T, sb).iter().map(place).collect();
    assert!(
        en_suite(&s.project, &(T.into(), sb.into())),
        "{quoi} : {suite:?}"
    );
}

/// **Vingt-quatre couples de glissers au même moment** : chacun va où sa main l'a mis, le second sur la suite du premier.
#[test]
fn storyboard_384_deux_glissers() {
    for a in [(0, 5), (0, 1), (5, 0), (2, 3)] {
        for b in [(0, 5), (5, 0), (3, 1), (0, 2), (2, 3), (4, 5)] {
            let (mut salle, mut tous, sb) = scene(2);
            let mut voulu = noms(&tous[0], &sb);
            let prise = voulu[b.0].clone();
            glisser(&mut tous[0], &sb, a);
            glisser(&mut tous[1], &sb, b);
            finir(&mut salle, &mut tous);
            let c = voulu.remove(a.0);
            voulu.insert(a.1, c);
            let ici = noms(&tous[0], &sb);
            droit(&tous[0], &sb, &format!("{a:?} {b:?}"));
            // Deux voisines échangées : prendre l'une ou l'autre se dit pareil.
            if b.0.abs_diff(b.1) > 1 {
                voulu.retain(|c| *c != prise);
                voulu.insert(b.1, prise);
                assert_eq!(ici, voulu, "{a:?} {b:?}");
            }
            assert_eq!((ici.len(), tous[0].cases(T, &sb).len()), (8, 8));
        }
    }
}

/// **Deux glissers de suite, l'un et l'autre partis avant la réponse** : ils se refont ensemble, dans l'ordre où la main les a faits.
#[test]
fn storyboard_384_deux_glissers_de_suite_se_refont_ensemble() {
    for a in [(0, 5), (5, 0), (2, 6)] {
        for (b, c) in [
            ((1, 6), (3, 0)),
            ((7, 2), (4, 1)),
            ((3, 0), (6, 2)),
            ((1, 4), (4, 7)),
        ] {
            let (mut salle, mut tous, sb) = scene(2);
            let mut voulu = noms(&tous[0], &sb);
            glisser(&mut tous[0], &sb, a);
            let prises = [b, c].map(|g| {
                let prise = noms(&tous[1], &sb)[g.0].clone();
                glisser(&mut tous[1], &sb, g);
                (prise, g.1)
            });
            finir(&mut salle, &mut tous);
            let premiere = voulu.remove(a.0);
            voulu.insert(a.1, premiere);
            for (prise, rang) in prises {
                voulu.retain(|c| *c != prise);
                voulu.insert(rang, prise);
            }
            droit(&tous[0], &sb, &format!("{a:?} {b:?} {c:?}"));
            assert_eq!(noms(&tous[0], &sb), voulu, "{a:?} {b:?} {c:?}");
        }
    }
}

/// **Le mot que l'autre tapait reste dans sa case**, l'image qu'elle portait la suit.
#[test]
fn storyboard_384_ce_que_porte_une_case_la_suit() {
    for premier in [0, 1] {
        let (mut salle, mut tous, sb) = scene(2);
        let ids = noms(&tous[0], &sb);
        let c = tous[0].cases(T, &sb)[3].clone();
        let image = BoardImage::new("vue", c.x + 50.0, c.y + 20.0, 20.0, 10.0);
        tous[0].add_image(T, image);
        finir(&mut salle, &mut tous);
        let gestes: [fn(&mut Store, &str); 2] = [
            |s, sb| glisser(s, sb, (0, 5)),
            |s, sb| {
                let id = s.cases(T, sb)[2].id.clone();
                s.ecrire_dans_la_case(T, &id, Texte::Description, "un mot neuf");
                glisser(s, sb, (3, 7));
            },
        ];
        gestes[premier](&mut tous[0], &sb);
        gestes[1 - premier](&mut tous[1], &sb);
        finir(&mut salle, &mut tous);
        droit(&tous[0], &sb, "image et mot");
        for c in tous[0].cases(T, &sb) {
            let k = ids
                .iter()
                .position(|id| *id == c.id)
                .expect("une case de départ");
            let voulu = match k {
                2 => "un mot neuf".to_string(),
                _ => format!("case {k}"),
            };
            assert_eq!(c.description, voulu, "{premier}");
        }
        let sienne = tous[0].cases(T, &sb).into_iter().find(|c| c.id == ids[3]);
        let vue = tous[0].image(T, "vue").expect("là");
        let sienne = sienne.expect("là");
        assert!(
            sienne.contient((vue.x, vue.y)),
            "{premier} : {:?} loin de {:?}",
            (vue.x, vue.y),
            (sienne.x, sienne.y)
        );
    }
}

/// **Trois glissers au même moment** : le dernier numéroté répare pour tous, et plus rien ne part. Chacun réparait de son côté sur une
/// suite déjà dépassée, et les réparations se croisaient sans fin.
#[test]
fn storyboard_384_trois_glissers_une_seule_reparation() {
    for gestes in [[(4, 0), (3, 0), (2, 5)], [(5, 1), (1, 0), (0, 7)]] {
        let (mut salle, mut tous, sb) = scene(3);
        let avant = salle.lettres.len();
        for (s, g) in tous.iter_mut().zip(gestes) {
            glisser(s, &sb, g);
        }
        finir(&mut salle, &mut tous);
        droit(&tous[0], &sb, &format!("{gestes:?}"));
        assert_eq!(salle.lettres.len() - avant, 4, "{gestes:?}");
    }
}

/// **`Ctrl+Z` bien après**, la suite ayant changé : ma case revient à son rang, sans tomber sur une autre ; `Ctrl+Y` rend ce que
/// `Ctrl+Z` a défait.
#[test]
fn storyboard_384_defaire_quand_la_suite_a_change() {
    let (mut salle, mut tous, sb) = scene(2);
    let depart = noms(&tous[0], &sb);
    glisser(&mut tous[0], &sb, (0, 5));
    finir(&mut salle, &mut tous);
    glisser(&mut tous[1], &sb, (6, 1));
    finir(&mut salle, &mut tous);
    let change = noms(&tous[0], &sb);
    tous[0].undo();
    finir(&mut salle, &mut tous);
    droit(&tous[0], &sb, "défait");
    assert_eq!(noms(&tous[0], &sb)[0], depart[0]);
    tous[0].redo();
    finir(&mut salle, &mut tous);
    droit(&tous[0], &sb, "refait");
    assert_eq!(noms(&tous[0], &sb), change);
    tous[1].undo();
    finir(&mut salle, &mut tous);
    droit(&tous[0], &sb, "l'autre défait");
}

/// Un geste au hasard. Rend la case qu'il retire.
fn au_hasard(s: &mut Store, sb: &str, (h, n): (&mut Hasard, usize)) -> Option<String> {
    let combien = s.cases(T, sb).len();
    let rang = h.sous(combien);
    match h.sous(12) {
        0..=5 => glisser(s, sb, (rang, h.sous(combien))),
        6 => drop(s.inserer_une_case(T, sb, rang)),
        7 if combien > 3 => {
            let id = s.cases(T, sb)[rang].id.clone();
            s.retirer_la_case(T, &id);
            return Some(id);
        }
        8 | 9 => drop(s.undo()),
        10 => drop(s.redo()),
        _ => {
            let id = s.cases(T, sb)[rang].id.clone();
            s.ecrire_dans_la_case(T, &id, Texte::Description, &format!("mot {n}"));
        }
    }
    None
}

/// **Trois appareils au hasard**, les lettres en désordre : à la fin, aucun numéro ni aucune place en double, et une case que personne
/// n'a retirée est là.
#[test]
fn storyboard_384_trois_appareils_au_hasard() {
    for graine in 0..400 {
        let mut h = Hasard::de(graine);
        let (mut salle, mut tous, sb) = scene(3);
        let depart = noms(&tous[0], &sb);
        let mut retirees = Vec::new();
        for n in 0..14 {
            let qui = h.sous(3);
            retirees.extend(au_hasard(&mut tous[qui], &sb, (&mut h, n)));
            let qui = h.sous(3);
            match h.sous(3) {
                0 => salle.poster(&mut tous[qui]),
                1 => drop(salle.livrer(&mut tous[qui])),
                _ => {}
            }
        }
        finir(&mut salle, &mut tous);
        droit(&tous[0], &sb, &format!("graine {graine}"));
        let ici = noms(&tous[0], &sb);
        for id in depart.iter().filter(|id| !retirees.contains(id)) {
            assert!(ici.contains(id), "graine {graine} : {id} perdue");
        }
    }
}

/// **Un storyboard entier supprimé puis rendu**, pendant que deux autres y glissent des cases : la suite reste droite, et rien ne manque.
#[test]
fn storyboard_384_supprime_puis_rendu_pendant_que_d_autres_glissent() {
    let combien = std::env::var("PARTIES").map_or(400, |n| n.parse().expect("PARTIES=nombre"));
    for graine in 0..combien {
        let mut h = Hasard::de(graine);
        let (mut salle, mut tous, sb) = scene(3);
        let mut depart = noms(&tous[0], &sb);
        for _ in 0..10 {
            let qui = h.sous(3);
            let n = tous[qui].cases(T, &sb).len();
            if qui == 1 && n > 0 && h.sous(2) == 0 {
                tous[1].effacer_le_storyboard(T, &sb);
                salle.poster(&mut tous[1]);
                if h.sous(2) == 0 {
                    salle.livrer(&mut tous[1]);
                }
                assert!(tous[1].undo());
            } else if n > 0 {
                glisser(&mut tous[qui], &sb, (h.sous(n), h.sous(n)));
            }
            let qui = h.sous(3);
            match h.sous(3) {
                0 => salle.poster(&mut tous[qui]),
                1 => drop(salle.livrer(&mut tous[qui])),
                _ => {}
            }
        }
        finir(&mut salle, &mut tous);
        droit(&tous[0], &sb, &format!("graine {graine}"));
        let mut ici = noms(&tous[0], &sb);
        ici.sort();
        depart.sort();
        assert_eq!(ici, depart, "graine {graine}");
    }
}

/// **Personne ne répare** : celui qui le devait est resté sur une version d'avant, ou s'est éteint avant que la salle ait répondu. Rien
/// ne se perd, ni une case ni ce qu'elle porte, et les écrans sont les mêmes ; deux cases se cachent jusqu'à ce que quelqu'un
/// glisse, ajoute ou retire une case de ce storyboard, et tout est droit.
#[test]
fn storyboard_384_personne_ne_repare() {
    let gestes: [fn(&mut Store, &str); 3] = [
        |s, sb| glisser(s, sb, (7, 6)),
        |s, sb| drop(s.inserer_une_case(T, sb, 3)),
        |s, sb| {
            let id = s.cases(T, sb)[4].id.clone();
            s.retirer_la_case(T, &id);
        },
    ];
    let mut de_travers = [0, 0];
    for (eteint, geste) in [false, true]
        .into_iter()
        .flat_map(|e| gestes.map(|g| (e, g)))
    {
        for (a, b) in [
            ((0, 5), (5, 0)),
            ((5, 0), (0, 2)),
            ((2, 3), (3, 1)),
            ((0, 5), (4, 5)),
        ] {
            let (mut salle, mut tous, sb) = scene(2);
            let mots = |s: &Store| {
                let porte = |c: &&StoryboardPanel| (c.id.clone(), c.description.clone());
                let mut m: Vec<_> = s.cases(T, &sb).iter().map(porte).collect();
                m.sort();
                m
            };
            let avant = mots(&tous[0]);
            glisser(&mut tous[0], &sb, a);
            glisser(&mut tous[1], &sb, b);
            if eteint {
                salle.poster(&mut tous[0]);
                salle.poster(&mut tous[1]);
                tous[1] = salle.rejoindre("d4", true);
            } else {
                tous[1].partage.as_mut().expect("partagé").suites.d_avant = true;
            }
            finir(&mut salle, &mut tous);
            assert_eq!(mots(&tous[0]), avant, "rien ne se perd");
            let droite = en_suite(&tous[0].project, &(T.into(), sb.clone()));
            de_travers[usize::from(eteint)] += usize::from(!droite);
            geste(&mut tous[0], &sb);
            finir(&mut salle, &mut tous);
            droit(&tous[0], &sb, "le geste d'après");
        }
    }
    assert!(
        de_travers.iter().all(|n| *n > 0),
        "{de_travers:?} : personne ne devait réparer"
    );
}

/// **Perdue en route, ma lettre repart sous un autre nom** (🐞 421) : croisée, elle se refait encore sur la suite qu'un autre a laissée.
#[test]
fn storyboard_421_un_glisser_perdu_se_refait_sur_la_suite_de_l_autre() {
    let (mut salle, mut tous, sb) = scene(2);
    let mut voulu = noms(&tous[0], &sb);
    glisser(&mut tous[1], &sb, (5, 0));
    perdre(&mut salle, &mut tous[1]);
    glisser(&mut tous[0], &sb, (0, 5));
    salle.poster(&mut tous[0]);
    finir(&mut salle, &mut tous);
    droit(&tous[0], &sb, "perdu puis croisé");
    let (c, prise) = (voulu.remove(0), voulu[4].clone());
    voulu.insert(5, c);
    voulu.retain(|c| *c != prise);
    voulu.insert(0, prise);
    assert_eq!(noms(&tous[0], &sb), voulu);
}
