//! **Ce qui s'est fait pendant une absence s'écrit geste par geste** (fiche 582). La salle simulée ramène chacun par les deux
//! chemins, celui-ci, la salle relue en deux fois (🐞 407), et l'ancien, d'un seul bloc : toutes les épreuves et tous les singes qui reviennent les comparent.

use super::partager_tests::{avec_un_rideau_partage, echanger, ouvrir};
use super::retour_tests::ferme;
use super::singe_tests::arrondir;
use super::tests::{depart, Salle};
use super::*;
use crate::store::journal::fusion_projet::rebatir;
use crate::store::journal::par_propriete::Lecture;
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Ecrit, Edit};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::revenir::{CeQueLaSalleGarde, Manquee, Relecture, Revenu};
use crate::store::Ouverture;
use crate::types::Annotation;

const T: &str = "main";

/// Les lettres des autres après le n° `vu`, signées comme la salle les livre.
pub(super) fn manquees(salle: &Salle, vu: u64, miennes: &[(u64, Main)]) -> Vec<Manquee> {
    let mienne = |n| miennes.binary_search_by_key(&n, |m| m.0).is_ok();
    let apres = (salle.lettres.iter()).filter(|(n, _)| *n > vu && !mienne(*n));
    let une = |(n, s): &(u64, Sortant)| {
        let marque = s.id.rsplit_once('-').map_or("", |(m, _)| m).to_string();
        let main = match &s.main {
            Main::Agent(a) => Main::Agent(a.clone()),
            _ => Main::Participant {
                nom: marque.to_uppercase(),
                marque,
            },
        };
        Manquee {
            n: *n,
            id: s.id.clone(),
            main,
        }
    };
    apres.map(une).collect()
}

/// Les siennes d'avant : qui revient sous « k9 » écrivait sous « k3 ».
pub(super) fn miennes(salle: &Salle, marque: &str) -> Vec<(u64, Main)> {
    let siennes = (salle.lettres.iter()).filter(|(_, s)| s.id[..1] == marque[..1]);
    siennes.map(|(n, s)| (*n, s.main.clone())).collect()
}

/// Ce qui part de lui vers la salle, sans les noms tirés au hasard, ni le rang d'un onglet : il compte aussi les tableaux cachés de
/// mes rideaux, que la salle n'a pas.
fn ce_qui_part(s: &Store) -> String {
    let mut s = s.clone();
    s.partager_les_gestes();
    let mut partent = s.prendre_les_sortants();
    for p in &mut partent {
        let Envoi::Geste(g) = &mut p.envoi else {
            continue;
        };
        for e in &mut g.editions {
            if let EditionPartagee::Telle(Edit::Board { slot }) = e {
                slot.index = 0;
            }
        }
    }
    let envois: Vec<_> = partent.iter().map(|p| &p.envoi).collect();
    arrondir(&format!("{envois:?}"))
}

/// Les deux, ou l'endroit où ils se séparent.
fn pareils(un_par_un: &str, d_un_bloc: &str, quoi: &str) {
    let i = (un_par_un.chars().zip(d_un_bloc.chars())).take_while(|(a, b)| a == b);
    let i = i.count().saturating_sub(300);
    let la = |s: &str| s.chars().skip(i).take(700).collect::<String>();
    let (a, b) = (la(un_par_un), la(d_un_bloc));
    assert!(
        un_par_un == d_un_bloc,
        "{quoi}\n  un par un : …{a}\n  d'un bloc : …{b}"
    );
}

/// **Revient par les deux chemins** : le même document, les mêmes rencontres, les mêmes lettres envoyées.
pub(super) fn revenir_des_deux_facons(
    salle: &Salle,
    s: &mut Store,
    retenu: Option<(u64, Lecture)>,
    marque: &str,
) -> Option<Revenu> {
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        panic!("la base d'abord");
    };
    let gestes: Vec<(u64, GestePartage)> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            Envoi::Base(_) | Envoi::Ecrit { .. } => None,
        })
        .collect();
    // Sans passé commun, rien ne dit ce qui manque : l'ancien chemin seul.
    let miennes = miennes(salle, marque);
    let manquees = retenu.map_or_else(Vec::new, |(n, _)| manquees(salle, n, &miennes));
    let garde = |manquees| CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
        manquees,
        deja: &[],
        miennes: &miennes,
    };
    // Revenir part toujours d'un document rouvert : ce qui s'y pose avant d'entrer ne repart pas.
    s.quitter_le_partage();
    let mut d_un_bloc = s.clone();
    let ferme = s.clone();
    let avant = d_un_bloc.revenir_dans_la_salle(garde(&[]), retenu, marque, true);
    let relue = Relecture::commencee_ailleurs(s, &garde(&manquees), retenu);
    let mut ailleurs = s.clone();
    let mut copie = ailleurs.copie_pour_un_retour();
    let rendu = copie.revenir_avec(garde(&manquees), relue.clone(), marque, true);
    // Un mot qu'on allume pendant que la copie se joue reste allumé.
    ailleurs.allumer(Some(["cherché".to_string()].into()));
    drop(ailleurs.prendre_le_retour(copie));
    assert!(ailleurs.est_allume("cherché"), "le retour l'éteint");
    ailleurs.allumer(None);
    let revenu = s.revenir_avec(garde(&manquees), relue, marque, true);
    assert_eq!(rendu, revenu, "joué sur une copie");
    le_meme_partout(&ailleurs, s);
    // Le rang d'un tableau caché, d'un rideau ou d'un dossier, ne se voit nulle part et dépend du chemin, comme en direct ; celui
    // des onglets se voit : le même par les deux chemins, ou celui de la salle, que l'ancien manquait quand j'ai un rideau.
    let onglets = |s: &Store| s.onglets().map(|b| b.0.to_string()).collect::<Vec<_>>();
    let (un_par_un, l_ancien) = (onglets(s), onglets(&d_un_bloc));
    if un_par_un != l_ancien {
        let la_bas = rebatir(base, &gestes, u64::MAX, Lecture::ParChamp).boards;
        let rangs = (un_par_un.iter()).filter_map(|id| la_bas.iter().position(|b| b.id == *id));
        assert!(
            rangs.is_sorted(),
            "ni l'ancien ordre {l_ancien:?}, ni celui de la salle : {un_par_un:?}"
        );
    }
    let dit = |s: &Store| {
        let mut tous: Vec<_> = s.project.boards.iter().collect();
        tous.sort_by(|a, b| a.id.cmp(&b.id));
        arrondir(&format!("{tous:?} {:?}", s.project.domains))
    };
    pareils(&dit(s), &dit(&d_un_bloc), "le document");
    pareils(&ce_qui_part(s), &ce_qui_part(&d_un_bloc), "ce qui part");
    let rencontres = |r: &Option<Revenu>| {
        r.as_ref()
            .map(|r| (r.conflits.clone(), r.croises.clone(), r.gardes))
    };
    assert_eq!(rencontres(&revenu), rencontres(&avant));
    // L'index de l'écran, les tuiles, l'enregistrement se règlent sur la version (🐞 419).
    assert!(
        s.project.boards == ferme.project.boards || s.version != ferme.version,
        "le document a changé au retour, sa version non"
    );
    mes_rideaux_ne_bougent_pas(
        &ferme,
        s,
        revenu.as_ref().map_or(0..0, |r| r.de_l_absence.clone()),
    );
    revenu
}

/// **Joué sur une copie puis pris d'un bloc** (🐞 407), le retour donne le même document et la même histoire, geste par geste, de
/// la même main, et les mêmes lettres.
fn le_meme_partout(ailleurs: &Store, ici: &Store) {
    let ecrits = |s: &Store| {
        let ecrits = s.journal.clone().prendre_les_ecrits_signes();
        ecrits
            .iter()
            .map(|e| format!("{e:?}\n"))
            .collect::<String>()
    };
    pareils(&ecrits(ailleurs), &ecrits(ici), "l'histoire, sur une copie");
    pareils(
        &ce_qui_part(ailleurs),
        &ce_qui_part(ici),
        "ce qui part, d'une copie",
    );
    assert_eq!(ailleurs.project, ici.project);
    assert_eq!(ailleurs.journal.des_agents, ici.journal.des_agents);
    assert_eq!(ailleurs.rideaux_retires, ici.rideaux_retires);
    let dits = |s: &Store| (s.rideaux_refermes, s.rideaux_laisses.clone(), s.next_id);
    assert_eq!(dits(ailleurs), dits(ici));
}

/// **Aucun des gestes de l'absence ne touche mes rideaux personnels** : le passé ne les montre jamais vides. Avant eux, un rideau
/// d'ici a pu prendre un nom.
fn mes_rideaux_ne_bougent_pas(avant: &Store, apres: &Store, de_l_absence: std::ops::Range<usize>) {
    let mut etat = avant.project.clone();
    let ecrits = apres.journal.clone().prendre_les_ecrits();
    if de_l_absence.is_empty() {
        return;
    }
    for tx in &ecrits[avant.journal.en_attente_d_ecriture()..de_l_absence.start] {
        assert!(tx.apply(&mut etat), "l'histoire se rejoue avant l'absence");
    }
    let miens = tableaux_d_ici(&etat, avant.proprietaire.as_deref());
    for tx in &ecrits[de_l_absence] {
        let touches = tx.edits.iter().filter_map(|e| e.board_id());
        for t in touches {
            assert!(
                !miens.contains(t),
                "un geste d'un autre écrit dans mon rideau {t}"
            );
        }
        assert!(tx.apply(&mut etat), "l'histoire se rejoue");
    }
}

/// Bob s'absente ; ce que fait Alice pendant ce temps, puis Bob ; il revient. Rend ce que son histoire a gagné au retour, et
/// ce qu'elle montre après chacun de ces gestes.
fn absence(
    pendant: impl Fn(&mut Store),
    loin: impl Fn(&mut Store),
) -> (Vec<Ecrit>, Vec<Project>, Store) {
    let (mut salle, mut alice, bob) = depart();
    let mut bob = ferme(&bob);
    bob.proprietaire = Some("Bob".into());
    let vu = salle.lettres.len() as u64;
    pendant(&mut alice);
    salle.poster(&mut alice);
    loin(&mut bob);
    bob.journal.prendre_les_ecrits();
    let mut etat = bob.project.clone();
    revenir_des_deux_facons(&salle, &mut bob, Some((vu, Lecture::ParChamp)), "b9").unwrap();
    let ecrits = bob.journal.prendre_les_ecrits_signes();
    let etats = ecrits.iter().map(|e| {
        assert!(e.transaction.apply(&mut etat), "l'histoire se rejoue");
        etat.clone()
    });
    let etats = etats.collect();
    (ecrits, etats, bob)
}

fn cinq_textes(alice: &mut Store) {
    for i in 1..=5 {
        let id = format!("abs{i}");
        alice.add_annotation(T, Annotation::text(&id, 0.0, 300.0 * f64::from(i), &id));
    }
}

fn a(p: &Project, id: &str) -> bool {
    p.boards.iter().any(|b| b.annotation(id).is_some())
}

/// **Cinq gestes d'Alice pendant l'absence de Bob se voient un par un**, signés d'elle, et rien d'autre ne s'écrit.
#[test]
fn absence_582_cinq_gestes_se_voient_un_par_un() {
    let (ecrits, etats, _) = absence(cinq_textes, |_| ());
    assert_eq!(ecrits.len(), 5, "un geste chacun, et aucun de plus");
    for (i, (e, etat)) in ecrits.iter().zip(&etats).enumerate() {
        assert!(
            matches!(&e.main, Main::Participant { marque, .. } if marque == "a7"),
            "{:?}",
            e.main
        );
        assert!(e.nom.is_some(), "la lettre garde son nom");
        for k in 1..=5 {
            assert_eq!(a(etat, &format!("abs{k}")), k <= i + 1, "après {i}, abs{k}");
        }
    }
}

/// **Ce que Bob a écrit loin d'elle reste devant lui** à chacun de ces gestes, et finit dans un geste à lui.
#[test]
fn absence_582_mon_travail_loin_de_la_salle_reste_visible() {
    let loin = |bob: &mut Store| {
        bob.add_annotation(T, Annotation::text("mien", 900.0, 0.0, "loin"));
    };
    let (ecrits, etats, bob) = absence(cinq_textes, loin);
    assert!(etats.iter().take(5).all(|e| a(e, "mien")));
    assert!(ecrits[5..].iter().all(|e| e.main == Main::Humain));
    assert!(a(&bob.project, "mien") && a(&bob.project, "abs5"));
}

/// **Posé puis retiré pendant l'absence** : d'un bloc, rien n'en restait. Les deux gestes se voient.
#[test]
fn absence_582_ce_qui_n_a_fait_que_passer_se_voit() {
    let passe = |alice: &mut Store| {
        alice.add_annotation(T, Annotation::text("passe", 0.0, 300.0, "un instant"));
        alice.remove_annotations(T, &["passe"]);
    };
    let (ecrits, etats, bob) = absence(passe, |_| ());
    assert_eq!(ecrits.len(), 2);
    assert!(a(&etats[0], "passe") && !a(&bob.project, "passe"));
}

/// **Un rideau repris avant l'absence ne se montre pas dans le passé** : la salle numérote une seconde fois l'ouverture, pendant
/// que Bob n'est pas là. Sa propriétaire l'avait repris : aucun geste écrit au retour ne le rouvre, même un instant.
#[test]
fn absence_582_un_rideau_repris_ne_se_rouvre_pas_dans_le_passe() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ouverture = salle.lettres.last().unwrap().1.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    let mut absent = ferme(&bob);
    let vu = salle.lettres.len() as u64;
    salle.lettres.push((vu + 1, ouverture));
    absent.journal.prendre_les_ecrits();
    let mut etat = absent.project.clone();
    revenir_des_deux_facons(&salle, &mut absent, Some((vu, Lecture::ParChamp)), "b9").unwrap();
    let ouverts = |p: &Project| {
        p.boards
            .iter()
            .filter(|b| ouvert_dit(&b.id).is_some())
            .count()
    };
    assert_eq!(ouverts(&etat), 0, "la prémisse : Bob l'a vu repris");
    for (i, e) in absent.journal.prendre_les_ecrits().iter().enumerate() {
        assert!(e.apply(&mut etat), "l'histoire se rejoue");
        assert_eq!(ouverts(&etat), 0, "rouvert après le geste {i}");
    }
}

/// 🐞 409 — **Le même retour range toujours les onglets pareil** : mes rideaux y étaient repris au hasard, et l'onglet né loin de la
/// salle changeait de place d'une fois à l'autre.
#[test]
fn absence_409_l_onglet_ne_loin_de_la_salle_garde_sa_place() {
    let (mut salle, mut alice, mut bob, _) = super::partager_tests::avec_un_rideau();
    for m in ["m1", "m2", "m3"] {
        if m == "m3" {
            alice.add_board("à tous");
        }
        alice.add_annotation(T, Annotation::membrane(m, 0.0, 900.0, 400.0, 300.0));
        let moi = crate::curtain_model::CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        alice.creer_un_rideau(m, moi, 1).expect("un rideau");
    }
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let vu = salle.lettres.len() as u64;
    let mut loin = ferme(&alice);
    loin.add_board("né loin");
    let onglets = |s: &Store| s.onglets().map(|b| b.1.to_string()).collect::<Vec<_>>();
    let avant = onglets(&loin);
    for fois in 0..40 {
        let mut s = loin.clone();
        revenir_des_deux_facons(&salle, &mut s, Some((vu, Lecture::ParChamp)), "a8").unwrap();
        assert_eq!(onglets(&s), avant, "le retour n° {fois}");
    }
}

/// **L'onglet qu'un autre ajoute pendant mon absence se range où il l'a mis** : sa lettre dit un rang, et mon rideau, caché, en prend
/// un ici.
#[test]
fn absence_582_l_onglet_ajoute_sans_moi_garde_le_rang_de_la_salle() {
    let (mut salle, mut alice, mut bob, _) = super::partager_tests::avec_un_rideau();
    alice.add_board("à tous");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    let vu = salle.lettres.len() as u64;
    let mut loin = ferme(&alice);
    bob.add_board("sans moi");
    salle.poster(&mut bob);
    revenir_des_deux_facons(&salle, &mut loin, Some((vu, Lecture::ParChamp)), "a8").unwrap();
    let onglets = |s: &Store| s.onglets().map(|b| b.1.to_string()).collect::<Vec<_>>();
    assert_eq!(onglets(&bob).len(), 3, "la prémisse");
    assert_eq!(onglets(&loin), onglets(&bob));
}

/// **Un document qui n'est plus celui que son histoire raconte** — un défaut, un fichier touché ailleurs : au retour, il finit
/// égal à celui des autres. Rien ne dit ce qui l'a abîmé : l'écart passe pour un travail d'ici, et tous le reçoivent.
#[test]
fn absence_407_un_document_abime_finit_comme_celui_des_autres() {
    type Abimer = fn(&mut Project);
    let abimes: [(&str, Abimer); 4] = [
        ("un texte récrit", |p| {
            if let Some(Annotation::Text { text, .. }) = p.boards[0].annotations.first_mut() {
                *text = "abîmé".into();
            }
        }),
        ("un nœud perdu", |p| {
            drop(p.boards[0].annotations.remove(0))
        }),
        ("un nœud de trop", |p| {
            let de_trop = Annotation::text("de-trop", 5.0, 5.0, "de trop");
            p.boards[0].annotations.push(de_trop);
        }),
        ("deux nœuds échangés", |p| {
            p.boards[0].annotations.swap(0, 1);
        }),
    ];
    for (quoi, abimer) in abimes {
        for pendant in [false, true] {
            let (mut salle, mut alice, mut bob) = depart();
            cinq_textes(&mut alice);
            for _ in 0..2 {
                echanger(&mut salle, &mut [&mut alice, &mut bob]);
            }
            let vu = salle.lettres.len() as u64;
            let mut bob = ferme(&bob);
            abimer(&mut bob.project);
            if pendant {
                alice.ecrire_le_texte(T, "abs2", "pendant");
                salle.poster(&mut alice);
            }
            assert_ne!(alice.project.boards, bob.project.boards, "{quoi}");
            revenir_des_deux_facons(&salle, &mut bob, Some((vu, Lecture::ParChamp)), "b9");
            for _ in 0..3 {
                echanger(&mut salle, &mut [&mut alice, &mut bob]);
            }
            let dit = |s: &Store| arrondir(&format!("{:?}", s.project.boards));
            pareils(&dit(&bob), &dit(&alice), &format!("{quoi}, {pendant}"));
        }
    }
}

/// **Une flèche que je tire d'un bloc retiré pendant mon absence part avec lui**, comme chez les autres, et le reste de mon travail
/// reste.
#[test]
fn fleche_618_tiree_d_un_bloc_que_l_autre_a_retire_elle_part_au_retour() {
    for les_deux in [false, true] {
        let (_, etats, bob) = absence(
            |a| a.remove_images(T, &["a"]),
            |b| {
                let mut f = Annotation::arrow("fl", 0.0, 0.0, 300.0, 300.0);
                if let Annotation::Arrow { source_id, .. } = &mut f {
                    *source_id = Some("a".into());
                }
                b.add_annotation(T, f);
                if les_deux {
                    b.add_annotation(T, Annotation::text("neuf", 0.0, 900.0, "mon mot"));
                }
            },
        );
        let noms = |p: &Project| -> Vec<String> {
            let notes = p.boards.iter().flat_map(|b| &b.annotations);
            notes.map(|a| a.id().to_string()).collect()
        };
        let ici = noms(&bob.project);
        assert!(!ici.iter().any(|n| n == "a" || n == "fl"), "{ici:?}");
        assert_eq!(ici.iter().any(|n| n == "neuf"), les_deux, "{ici:?}");
        assert_eq!(
            etats.last().map(noms).as_ref(),
            Some(&ici),
            "l'histoire rejouée"
        );
    }
}

/// **Et les deux documents disent la même chose** : Alice retire le bloc, ou le range dans un dossier, pendant que Bob, loin, en tire une
/// flèche. Rangé, le bloc existe encore, et la flèche reste, chez l'un comme chez l'autre.
#[test]
fn fleche_618_les_deux_documents_sont_les_memes_apres_le_retour() {
    for range in [false, true] {
        let (mut salle, mut alice, bob) = depart();
        let mut bob = ferme(&bob);
        bob.proprietaire = Some("Bob".into());
        let vu = salle.lettres.len() as u64;
        if range {
            let fait = alice.ranger_dans_un_dossier_neuf(T, "Archives", &["a"]);
            fait.expect("rangé");
        } else {
            alice.remove_images(T, &["a"]);
        }
        salle.poster(&mut alice);
        let mut f = Annotation::arrow("fl", 0.0, 0.0, 300.0, 300.0);
        if let Annotation::Arrow { source_id, .. } = &mut f {
            *source_id = Some("a".into());
        }
        bob.add_annotation(T, f);
        bob.journal.prendre_les_ecrits();
        revenir_des_deux_facons(&salle, &mut bob, Some((vu, Lecture::ParChamp)), "b9").unwrap();
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        assert_eq!(a(&bob.project, "fl"), range, "chez Bob");
        assert_eq!(a(&alice.project, "fl"), range, "chez Alice");
        for (chez_alice, chez_bob) in alice.project.boards.iter().zip(&bob.project.boards) {
            assert_eq!(chez_alice.annotations, chez_bob.annotations);
            assert_eq!(chez_alice.images, chez_bob.images);
            assert_eq!(chez_alice.folders, chez_bob.folders);
        }
    }
}
