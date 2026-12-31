//! 🐞 399 : Glucose fermé entre les deux, ce que ma suppression avait emporté se retrouve dans ma Time Machine.

use super::*;
use crate::store::journal::{Ecrit, Main};
use crate::store::participation::emportes::y_est;
use crate::store::participation::partager_tests::a_alice;
use crate::store::participation::retour_tests::{ferme, rentrer};
use crate::types::{BoardImage, Project};

/// Ce que l'histoire de Bob a gagné, et le document après chacun de ces gestes, celui d'avant d'abord.
fn son_histoire(bob: &mut Store, avant: Project) -> (Vec<Ecrit>, Vec<Project>) {
    let ecrits = bob.journal.prendre_les_ecrits_signes();
    let mut etats = vec![avant];
    for e in &ecrits {
        let mut etat = etats[etats.len() - 1].clone();
        assert!(e.transaction.apply(&mut etat), "l'histoire se rejoue");
        etats.push(etat);
    }
    let dit = |p: &Project| format!("{:?}", p.boards);
    assert_eq!(
        dit(&etats[etats.len() - 1]),
        dit(&bob.project),
        "elle finit où il en est"
    );
    (ecrits, etats)
}

/// Alice écrit, Bob supprime sans l'avoir reçu. `avant` : la salle l'a numérotée avant lui. `ferme` : il a quitté Glucose aussitôt, et
/// ne l'apprend qu'en revenant.
#[derive(Debug, Clone, Copy)]
struct Quand {
    avant: bool,
    ferme: bool,
}

const TOUS_LES_QUANDS: [Quand; 4] = [
    quand(false, false),
    quand(true, false),
    quand(false, true),
    quand(true, true),
];

const fn quand(avant: bool, ferme: bool) -> Quand {
    Quand { avant, ferme }
}

/// Rend ce que l'histoire de Bob a gagné, et ce qu'elle montre après chacun de ces gestes.
fn croiser(
    (salle, alice, bob): (&mut Salle, &mut Store, &mut Store),
    quand: Quand,
    ecrit: Joue,
    supprime: Joue,
) -> (Vec<Ecrit>, Vec<Project>) {
    bob.partager_les_gestes();
    salle.poster(bob);
    deux_tours(salle, &mut [alice, bob]);
    bob.journal.prendre_les_ecrits();
    let (depart, vu) = (bob.project.clone(), salle.lettres.len());
    ecrit(alice);
    if quand.avant {
        salle.poster(alice);
    }
    supprime(bob);
    salle.poster(bob);
    if !quand.ferme {
        salle.poster(alice);
        deux_tours(salle, &mut [alice, bob]);
        return son_histoire(bob, depart);
    }
    let (mut ecrits, mut etats) = son_histoire(bob, depart);
    salle.poster(alice);
    *bob = ferme(bob);
    let revenu = bob.project.clone();
    rentrer(salle, bob, vu, "k8");
    let (au_retour, montres) = son_histoire(bob, revenu);
    ecrits.extend(au_retour);
    etats.extend(montres.into_iter().skip(1));
    deux_tours(salle, &mut [alice, bob]);
    (ecrits, etats)
}

/// Bob ferme Glucose, revient, et rend ce moment de son passé.
fn fermer_et_rendre(salle: &mut Salle, alice: &mut Store, bob: &Store, passe: &Project) -> Store {
    let mut bob = ferme(bob);
    let vu = salle.lettres.len();
    rentrer(salle, &mut bob, vu, "k9");
    remonter(&mut bob, passe);
    salle.poster(&mut bob);
    deux_tours(salle, &mut [alice, &mut bob]);
    bob
}

/// **Un pas en arrière, l'onglet est là avec les mots d'Alice**, sous son nom à elle ; rendu, tous les ont.
#[test]
fn emporte_18_l_onglet_rendu_apres_avoir_ferme_porte_ses_mots() {
    for quand in TOUS_LES_QUANDS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        let combien = salle.lettres.len();
        let (ecrits, etats) = croiser(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| {
                poser(s, &b, "neuf", "neuf");
                recrire(s, &b, "un", "un d'Alice");
            },
            &|s| assert!(s.try_remove_board(&b).is_ok()),
        );
        let la = |p: &Project| p.boards.iter().any(|x| x.id == b);
        assert!(!la(&bob.project));
        // Là, retiré ; puis là un seul instant, quel que soit le nombre de ses gestes.
        let fois = etats.windows(2).filter(|w| !la(&w[0]) && la(&w[1]));
        assert_eq!(fois.count(), 1, "{quand:?}");
        assert_eq!(salle.lettres.len(), combien + 3, "rien d'autre ne part");
        let mains: Vec<bool> = ecrits.iter().map(|e| e.main == Main::Humain).collect();
        let fin = mains.len();
        assert!(mains[fin - 1] && !mains[fin - 2], "d'Alice, puis de lui");
        let bob = fermer_et_rendre(&mut salle, &mut alice, &bob, &etats[etats.len() - 2]);
        for s in [&alice, &bob] {
            assert_eq!(dits(s, "neuf"), ["neuf"], "{quand:?}");
            assert_eq!(dits(s, "un"), ["un d'Alice"], "{quand:?}");
            assert_eq!(dits(s, "deux"), ["deux"], "{quand:?}");
        }
    }
}

/// Personne n'y écrivait : l'histoire n'a que la suppression.
#[test]
fn emporte_19_sans_rien_d_emporte_l_histoire_ne_montre_rien_de_plus() {
    for quand in TOUS_LES_QUANDS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        let ailleurs = alice.project.boards[0].id.clone();
        let (_, etats) = croiser(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| poser(s, &ailleurs, "loin", "loin"),
            &|s| assert!(s.try_remove_board(&b).is_ok()),
        );
        let la = |p: &Project| p.boards.iter().any(|x| x.id == b);
        let vu: Vec<bool> = etats.iter().map(la).collect();
        assert_eq!(vu, [true, false, false], "{quand:?}");
    }
}

/// **Aucun mot du rideau personnel d'Alice** dans cet instant : ni ses notes, ni sa fiche.
#[test]
fn emporte_21_l_instant_ne_dit_rien_d_un_rideau_personnel() {
    for quand in TOUS_LES_QUANDS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        alice.proprietaire = Some("Alice".into());
        alice.add_annotation(&b, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
        let (_, etats) = croiser(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| {
                let rideau = s.creer_un_rideau("m", a_alice(), 2).expect("un rideau");
                poser(s, &rideau, "secret", "secret");
                poser(s, &b, "neuf", "neuf");
            },
            &|s| assert!(s.try_remove_board(&b).is_ok()),
        );
        let dit = |mot: &str| {
            etats
                .iter()
                .any(|p| format!("{:?}", p.boards).contains(mot))
        };
        assert!(dit("neuf"), "aveugle, {quand:?}");
        assert!(!dit("secret") && !dit("Alice"), "{quand:?}");
    }
}

/// Alice a remis la case que Bob a retirée, puis en retire une autre et écrit dans la sienne : ses mots se voient déjà, rien ne se
/// repose ni ne repart.
#[test]
fn emporte_22_remis_par_un_autre_il_n_y_a_rien_a_montrer() {
    let (mut salle, mut alice, mut bob, (b, _, cases)) = avec_un_storyboard();
    let avant = alice.project.clone();
    bob.journal.prendre_les_ecrits();
    let depart = bob.project.clone();
    bob.retirer_la_case(&b, &cases[1]);
    salle.poster(&mut bob);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    remonter(&mut alice, &avant);
    alice.retirer_la_case(&b, &cases[0]);
    alice.ecrire_dans_la_case(&b, &cases[1], Texte::Description, "d'Alice");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let (ecrits, etats) = son_histoire(&mut bob, depart);
    let de_bob = ecrits.iter().filter(|e| e.main == Main::Humain).count();
    assert_eq!(de_bob, 1, "son retrait, et rien d'autre");
    assert!(format!("{:?}", etats[etats.len() - 1].boards).contains("d'Alice"));
}

/// **Supprimé sans réseau, puis fermé** : Alice y a écrit pendant ce temps, la salle l'emporte et l'onglet revient, complet.
#[test]
fn emporte_24_supprime_sans_reseau_l_onglet_ou_l_autre_ecrit_revient() {
    let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
    let vu = salle.lettres.len();
    bob = ferme(&bob);
    assert!(bob.try_remove_board(&b).is_ok());
    poser(&mut alice, &b, "neuf", "neuf");
    salle.poster(&mut alice);
    rentrer(&salle, &mut bob, vu, "k8");
    salle.poster(&mut bob);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for s in [&alice, &bob] {
        assert_eq!(dits(s, "neuf"), ["neuf"]);
        assert_eq!(dits(s, "un"), ["un"]);
    }
}

/// Alice et Carol y écrivaient toutes les deux : chacune ses mots, sous son nom.
#[test]
fn emporte_23_chacun_apporte_ses_mots_sous_son_nom() {
    for ferme_avant in [false, true] {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        let mut carol = salle.rejoindre("c4", true);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut carol]);
        bob.journal.prendre_les_ecrits();
        let (mut depart, vu) = (bob.project.clone(), salle.lettres.len());
        poser(&mut alice, &b, "d-alice", "d-alice");
        poser(&mut carol, &b, "de-carol", "de-carol");
        assert!(bob.try_remove_board(&b).is_ok());
        for s in [&mut bob, &mut alice, &mut carol] {
            salle.poster(s);
        }
        if ferme_avant {
            bob = ferme(&bob);
            depart = bob.project.clone();
            rentrer(&salle, &mut bob, vu, "k8");
        }
        deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut carol]);
        let (ecrits, etats) = son_histoire(&mut bob, depart);
        let de = |marque: &str, mot: &str| {
            let siens = ecrits.iter().zip(&etats[1..]).filter(
                |(e, _)| matches!(&e.main, Main::Participant { marque: m, .. } if m == marque),
            );
            let montre = |p: &Project| p.boards.iter().any(|x| x.annotation(mot).is_some());
            siens.filter(|(_, p)| montre(p)).count()
        };
        assert_eq!((de("a7", "d-alice"), de("a7", "de-carol")), (1, 0));
        assert_eq!((de("c4", "d-alice"), de("c4", "de-carol")), (1, 1));
    }
}

/// **Alice déplace le voisin, et rien de ce que Bob a retiré ne se repose** (🐞 429) : son histoire dit le retrait, puis ce
/// déplacement. Chez lui, un même texte s'était posé et retiré cinquante fois en deux heures.
#[test]
fn emporte_25_deplacer_le_voisin_ne_repose_rien() {
    for quand in TOUS_LES_QUANDS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        let (_, etats) = croiser(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| {
                s.select_annotation("deux".into(), false);
                s.move_selected(&b, 10.0, 5.0);
            },
            &|s| s.remove_annotations(&b, &["un"]),
        );
        assert_eq!(departs(&etats, &b), 1, "{quand:?}");
        assert_eq!(
            etats.len(),
            3,
            "le retrait, le déplacement, et rien d'autre, {quand:?}"
        );
    }
}

/// **Le nœud retiré, déplacé là-bas pendant ce temps, reste parti** (🐞 429) : seuls des mots le montrent un instant. Trois retours de
/// suite n'ajoutent rien non plus ; avec un mot, il se montre une fois, et une seule.
#[test]
fn emporte_26_deplace_la_bas_un_noeud_retire_n_ajoute_rien_a_l_histoire() {
    for quand in TOUS_LES_QUANDS {
        for des_mots in [false, true] {
            let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
            let (_, etats) = croiser(
                (&mut salle, &mut alice, &mut bob),
                quand,
                &|s| {
                    s.select_annotation("un".into(), false);
                    s.move_selected(&b, 10.0, 5.0);
                    if des_mots {
                        recrire(s, &b, "un", "un d'Alice");
                    }
                },
                &|s| s.remove_annotations(&b, &["un"]),
            );
            assert_eq!(departs(&etats, &b), 1 + usize::from(des_mots), "{quand:?}");
            for cle in ["k9", "k10", "k11"] {
                let vu = salle.lettres.len();
                bob = ferme(&bob);
                let revenu = bob.project.clone();
                poser(&mut alice, &b, cle, cle);
                salle.poster(&mut alice);
                rentrer(&salle, &mut bob, vu, cle);
                let (_, etats) = son_histoire(&mut bob, revenu);
                assert_eq!(departs(&etats, &b), 0, "{quand:?}");
            }
        }
    }
}

/// Ce tableau porte ce nœud, dans ce document.
fn le_porte(p: &Project, b: &str, id: &str) -> bool {
    p.boards.iter().any(|x| x.id == b && y_est(x, id))
}

/// **Un nœud neuf sans un mot, posé dans un onglet que Bob supprime, se montre une fois** (🐞 429) : il n'existerait plus nulle part.
/// Trois retours de suite n'ajoutent rien.
#[test]
fn emporte_27_un_noeud_neuf_sans_mots_se_montre_une_fois() {
    let poses: [fn(&mut Store, &str); 2] = [
        |s, b| s.add_annotation(b, Annotation::membrane("vide", 900.0, 900.0, 400.0, 300.0)),
        |s, b| s.add_image(b, BoardImage::new("vide", 900.0, 900.0, 40.0, 30.0)),
    ];
    for quand in TOUS_LES_QUANDS {
        for pose in poses {
            let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
            let (_, etats) = croiser(
                (&mut salle, &mut alice, &mut bob),
                quand,
                &|s| pose(s, &b),
                &|s| assert!(s.try_remove_board(&b).is_ok()),
            );
            let combien =
                |etats: &[Project]| etats.iter().filter(|p| le_porte(p, &b, "vide")).count();
            assert_eq!(combien(&etats), 1, "{quand:?}");
            let ailleurs = alice.project.boards[0].id.clone();
            for cle in ["k9", "k10", "k11"] {
                let vu = salle.lettres.len();
                bob = ferme(&bob);
                let revenu = bob.project.clone();
                poser(&mut alice, &ailleurs, cle, cle);
                salle.poster(&mut alice);
                rentrer(&salle, &mut bob, vu, cle);
                let (_, etats) = son_histoire(&mut bob, revenu);
                assert_eq!(combien(&etats), 0, "{quand:?}, {cle}");
            }
        }
    }
}

/// **Rangé dans l'onglet que Bob supprime, un nœud n'est pas neuf** : l'histoire l'a montré d'où il venait. Récrit là, il l'est.
#[test]
fn emporte_28_un_noeud_qui_change_d_onglet_n_est_pas_neuf() {
    for quand in TOUS_LES_QUANDS {
        for des_mots in [false, true] {
            let (mut salle, mut alice, mut bob) = depart();
            let ici = alice.project.boards[0].id.clone();
            poser(&mut alice, &ici, "range", "range");
            // Loin du texte : un dossier prend ce qu'il couvre en naissant.
            let mut dossier = CanvasFolder::new("d".to_string(), "D", "");
            dossier.x = 5000.0;
            alice.create_folder(&ici, dossier);
            let b = alice.project.boards[0].folders[0].child_board_id.clone();
            let (_, etats) = croiser(
                (&mut salle, &mut alice, &mut bob),
                quand,
                &|s| {
                    assert!(s.ranger_dans_un_dossier(&ici, "d", &["range"]).is_ok());
                    if des_mots {
                        recrire(s, &b, "range", "range, et des mots");
                    }
                },
                &|s| s.remove_folders(&ici, &["d"]),
            );
            assert!(!le_porte(&bob.project, &b, "range"), "{quand:?}");
            assert!(etats.iter().any(|p| le_porte(p, &ici, "range")));
            let la = etats.iter().filter(|p| le_porte(p, &b, "range")).count();
            assert_eq!(la, usize::from(des_mots), "{quand:?}");
        }
    }
}

/// Combien de fois « un » s'en va d'un geste à l'autre : son retrait, puis chaque instant où il s'est montré. S'il revient à la fin,
/// c'est qu'Alice y rend ses mots (🐞 410).
fn departs(etats: &[Project], b: &str) -> usize {
    let la = |p: &Project| {
        let b = p.boards.iter().find(|x| x.id == b);
        b.is_some_and(|b| b.annotation("un").is_some())
    };
    etats.windows(2).filter(|w| la(&w[0]) && !la(&w[1])).count()
}

/// Ce qui est écrit, sans la place ni la durée.
fn mots_de(s: &Store) -> Vec<String> {
    let mut tout = Vec::new();
    for b in &s.project.boards {
        let notes = b.annotations.iter();
        tout.extend(notes.map(|a| format!("{{ id: \"{}\" {:?}", a.id(), a.own_text())));
        tout.extend(b.panels.iter().map(|c| {
            let mots = (&c.storyboard, &c.description, &c.textes);
            format!("{{ id: \"{}\" {mots:?}", c.id)
        }));
    }
    tout.sort();
    tout
}

/// **Au hasard : supprimer, fermer, puis rendre par la Time Machine ne change rien**, quoi que chacun ait écrit, et quoi que Bob
/// supprime. Le moment rendu est le dernier où c'était encore là.
#[test]
fn emporte_20_au_hasard_ferme_puis_rendu_ne_change_rien() {
    let mut h = Hasard::de(399);
    let combien = std::env::var("PARTIES").map_or(300, |n| n.parse().expect("PARTIES=nombre"));
    let mut montres = 0;
    for _ in 0..combien {
        let mut tirer =
            |n: usize| -> Vec<Geste> { (0..n).map(|n| (h.sous(7), h.sous(6), n)).collect() };
        let (d_alice, de_bob) = (tirer(4), tirer(3));
        let (quoi, ou, quand) = (h.sous(4), h.sous(6), TOUS_LES_QUANDS[h.sous(4)]);
        println!("Alice {d_alice:?}, Bob {de_bob:?}, puis supprime {quoi} {ou}, {quand:?}");
        let (mut salle, mut alice, mut bob, noms) = avec_un_storyboard();
        let (b, sb, cases) = &noms;
        let (case, texte) = (&cases[ou % cases.len()], ["un", "deux"][ou % 2]);
        let tous = |s: &mut Store, gestes: &[Geste], qui: &str| {
            for g in gestes {
                un_geste(s, *g, &noms, qui);
            }
        };
        tous(&mut bob, &de_bob, "b");
        let (_, etats) = croiser(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| tous(s, &d_alice, "a"),
            &|s| match quoi {
                0 => assert!(s.try_remove_board(b).is_ok()),
                1 => s.effacer_le_storyboard(b, sb),
                2 => s.retirer_la_case(b, case),
                _ => s.remove_annotations(b, &[texte]),
            },
        );
        let la = |p: &Project| {
            let onglet = p.boards.iter().find(|x| x.id == *b);
            onglet.is_some_and(|x| match quoi {
                0 => true,
                1 => x.storyboards.iter().any(|s| s.id == *sb),
                2 => x.panels.iter().any(|c| c.id == *case),
                _ => x.annotation(texte).is_some(),
            })
        };
        let dernier = etats.iter().rposition(la).expect("il y était");
        montres += usize::from(dernier > 0);
        let bob = fermer_et_rendre(&mut salle, &mut alice, &bob, &etats[dernier]);

        // Le même monde, sans la suppression.
        let (mut salle, mut alice, mut sans, _) = avec_un_storyboard();
        tous(&mut sans, &de_bob, "b");
        croiser(
            (&mut salle, &mut alice, &mut sans),
            quand,
            &|s| tous(s, &d_alice, "a"),
            &|_| {},
        );
        // Ce qu'il avait retiré revient avec les mots d'Alice. Le reste aussi, dès que cet instant est montré ; sinon le moment
        // rendu est d'avant elle, et il rend tout tel qu'il était.
        let du_retire = |l: &String| match quoi {
            0 => true,
            1 => l.contains(&format!("\"{sb}\"")),
            2 => l.contains(&format!("{{ id: \"{case}\"")),
            _ => l.contains(&format!("{{ id: \"{texte}\"")),
        };
        let compare = |l: &String| dernier > 0 || du_retire(l);
        // Sans mots neufs, aucun instant : seule une place ou une durée a pu changer, et l'histoire garde celle d'avant (🐞 429).
        let garde = |s: &Store| -> Vec<String> {
            let tout = if dernier > 0 {
                contenus(s, false)
            } else {
                mots_de(s)
            };
            tout.into_iter().filter(compare).collect()
        };
        assert!(!garde(&sans).is_empty(), "rien à comparer");
        assert_eq!(garde(&bob), garde(&sans));
    }
    assert!(montres > combien / 4, "aveugle : {montres} sur {combien}");
}
