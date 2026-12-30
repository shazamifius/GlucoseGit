//! **Une IA branchée sur une membrane, dans un canevas partagé** (ENCLOS-2, fiche 554) : ce qu'elle fait
//! chez Alice, refait dans le document d'Alice, part à la salle comme un geste d'Alice, et se fond avec
//! ceux de Bob.

use super::partager_tests::{avec_un_rideau_partage, echanger, textes};
use super::tests::Salle;
use super::*;
use crate::store::agents::Refus;
use crate::store::enclos::{Acces, Ouvre, ICI};
use crate::types::{Annotation, BoardImage};

#[path = "participation_enclos_pas_tests.rs"]
mod pas;

const T: &str = "main";

fn acces() -> Acces {
    Acces {
        tableau: T.into(),
        reglages: vec![Ouvre {
            ecrites: vec!["m".into()],
            lues: Vec::new(),
        }],
        marque: "q9".into(),
        signature: "Meta".into(),
    }
}

fn texte(id: &str, (x, y): (f64, f64), membrane: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, format!("le texte {id}"));
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(200.0), Some(50.0));
    }
    a.set_membrane_id(membrane.map(str::to_string));
    a
}

/// Alice partage une membrane, ce qu'elle porte et un voisin ; Bob rejoint ; l'IA est chez Alice.
fn depart() -> (Salle, Store, Store) {
    let mut p = Project::new("partagé");
    let b = &mut p.boards[0];
    b.annotations = vec![
        texte("cache", (3000.0, 0.0), None),
        Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0),
        texte("a", (50.0, 100.0), Some("m")),
        texte("cache-2", (3000.0, 300.0), None),
        texte("b", (50.0, 300.0), Some("m")),
    ];
    b.images = vec![BoardImage {
        membrane_id: Some("m".into()),
        ..BoardImage::new("p", 600.0, 600.0, 100.0, 80.0)
    }];
    let mut alice = Store::new("x");
    alice.load_project(p);
    assert!(alice.partager_ce_canevas("a7"));
    let mut salle = Salle::default();
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let bob = salle.rejoindre("k3", true);
    (salle, alice, bob)
}

/// Un appel de l'IA, chez Alice.
fn appeler(
    alice: &mut Store,
    geste: impl FnOnce(&mut Store) -> Result<(), Refus>,
) -> Result<(), Refus> {
    let mut petit = alice.petit_document(&acces()).ok_or(Refus::SansMembrane)?;
    petit.store.geste_d_agent(geste)?;
    let main = std::mem::replace(&mut alice.journal.main, Main::Agent("Meta".into()));
    let issue = alice.rejouer_de_l_enclos(&acces(), petit);
    alice.journal.main = main;
    issue
}

fn tout_livrer(salle: &mut Salle, alice: &mut Store, bob: &mut Store) {
    // Deux tours : ce qu'on repose se complète d'une lettre de plus (🐞 397).
    for _ in 0..2 {
        for s in [&mut *alice, &mut *bob] {
            salle.poster(s);
        }
        for s in [&mut *alice, &mut *bob] {
            salle.livrer(s);
        }
    }
}

/// Les nœuds du tableau, chacun entier, sans leur rang : deux mains qui posent en même temps ne le
/// tiennent pas (fiche 230 § 4).
fn contenu(s: &Store) -> Vec<String> {
    let b = &s.project.boards[0];
    let mut tout: Vec<String> = (b.annotations.iter().map(|a| format!("{a:?}")))
        .chain(b.images.iter().map(|i| format!("{i:?}")))
        .collect();
    tout.sort();
    tout
}

/// **Chaque sorte de geste arrive chez Bob, signée**, et se défait chez lui quand Alice l'annule.
#[test]
fn enclos_2_dans_un_canevas_partage_le_geste_arrive_et_s_annule() {
    type Geste = fn(&mut Store) -> Result<(), Refus>;
    let gestes: [(&str, Geste); 5] = [
        ("poser", |p| {
            p.poser_pour_un_agent(ICI, texte("n", (50.0, 500.0), None), Some("m"))
        }),
        ("écrire", |p| {
            p.ecrire_pour_un_agent(ICI, "a", " et la suite", true)
        }),
        ("déplacer", |p| {
            p.deplacer_pour_un_agent(ICI, "p", (300.0, 600.0))
                .map(|_| ())
        }),
        ("changer l'ordre", |p| {
            p.project.boards[0].annotations.swap(1, 2);
            Ok(())
        }),
        ("retirer", |p| {
            p.retirer_pour_un_agent(ICI, &["b"]).map(|_| ())
        }),
    ];
    for (nom, geste) in gestes {
        let (mut salle, mut alice, mut bob) = depart();
        let depart = alice.project.boards.clone();
        appeler(&mut alice, geste).expect(nom);
        assert_ne!(alice.project.boards, depart, "{nom}");
        salle.poster(&mut alice);
        let (_, lettre) = salle.lettres.last().expect("partie");
        assert_eq!(lettre.main, Main::Agent("Meta".into()), "{nom} : signé");
        tout_livrer(&mut salle, &mut alice, &mut bob);
        assert_eq!(bob.project.boards, alice.project.boards, "{nom} : chez Bob");
        assert!(alice.undo(), "{nom}");
        tout_livrer(&mut salle, &mut alice, &mut bob);
        assert_eq!(alice.project.boards, depart, "{nom} : défait chez Alice");
        assert_eq!(bob.project.boards, depart, "{nom} : défait chez Bob");
    }
}

/// **Ce que Bob fait pendant l'appel** arrive avant le rejeu : le geste est renvoyé, et se refait sur un
/// petit document neuf.
#[test]
fn enclos_3_dans_un_canevas_partage_le_geste_de_bob_passe_devant() {
    let (mut salle, mut alice, mut bob) = depart();
    let mut petit = alice.petit_document(&acces()).expect("là");
    (petit.store)
        .ecrire_pour_un_agent(ICI, "a", " de l'IA", true)
        .expect("écrit");
    bob.ecrire_pour_un_agent(T, "a", " de Bob", true)
        .expect("écrit");
    tout_livrer(&mut salle, &mut alice, &mut bob);
    let avant = alice.project.boards.clone();
    let issue = alice.rejouer_de_l_enclos(&acces(), petit);
    assert_eq!(issue, Err(Refus::MembraneBouge));
    assert_eq!(alice.project.boards, avant);
    appeler(&mut alice, |p| {
        p.ecrire_pour_un_agent(ICI, "a", " de l'IA", true)
    })
    .expect("refait");
    tout_livrer(&mut salle, &mut alice, &mut bob);
    let lu = bob
        .project
        .annotation(T, "a")
        .and_then(Annotation::own_text);
    assert_eq!(lu.as_deref(), Some("le texte a de Bob de l'IA"));
}

struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
}

/// Un geste au hasard, sur ce tableau : celui de l'IA dans son petit document, ou de Bob dans le vrai.
fn au_hasard(h: &mut Hasard, s: &mut Store, t: &str, qui: &str) -> Result<(), Refus> {
    let ids: Vec<String> = (s.project.boards[0].annotations.iter())
        .map(|a| a.id().to_string())
        .chain(s.project.boards[0].images.iter().map(|i| i.id.clone()))
        .filter(|id| id != "m")
        .collect();
    let id = ids
        .get(h.sous(ids.len().max(1)))
        .cloned()
        .unwrap_or_default();
    let xy = (h.sous(650) as f64 + 24.0, h.sous(780) as f64 + 60.0);
    match h.sous(7) {
        0 | 1 => {
            let nom = format!("{qui}{}", h.sous(1000));
            s.poser_pour_un_agent(t, texte(&nom, xy, None), Some("m"))
        }
        2 => s.ecrire_pour_un_agent(t, &id, &format!(" {}", h.sous(9)), true),
        3 | 4 => s.deplacer_pour_un_agent(t, &id, xy).map(|_| ()),
        5 => s.retirer_pour_un_agent(t, &[&id]).map(|_| ()),
        _ => {
            let autre = ids
                .get(h.sous(ids.len().max(1)))
                .cloned()
                .unwrap_or_default();
            let lien = crate::store::agents::Lien {
                id: &format!("{qui}f{}", h.sous(1000)),
                source: &id,
                cible: &autre,
                ..Default::default()
            };
            s.relier_pour_un_agent(t, lien).map(|_| ())
        }
    }
}

/// **À deux et une IA, les canevas finissent identiques**, dans tous les ordres que la salle donne ; et
/// ce qu'Alice annule de l'IA s'annule chez Bob.
#[test]
fn enclos_2_dans_un_canevas_partage_tous_finissent_pareil() {
    let mut refaits = 0;
    for graine in 0..1500u64 {
        let mut h = Hasard(0x9E37_79B9_7F4A_7C15 ^ (graine * 104_729 + 1));
        let (mut salle, mut alice, mut bob) = depart();
        for _ in 0..16 {
            match h.sous(8) {
                0..=2 => {
                    let issue = appeler(&mut alice, |p| au_hasard(&mut h, p, ICI, "i"));
                    refaits += usize::from(issue.is_ok());
                }
                3 | 4 => {
                    let _ = bob.geste_d_agent(|s| au_hasard(&mut h, s, T, "b"));
                }
                5 => {
                    alice.undo();
                }
                6 => salle.poster(if h.sous(2) == 0 { &mut alice } else { &mut bob }),
                _ => {
                    salle.livrer(if h.sous(2) == 0 { &mut alice } else { &mut bob });
                }
            }
        }
        tout_livrer(&mut salle, &mut alice, &mut bob);
        assert_eq!(contenu(&alice), contenu(&bob), "graine {graine}");
    }
    assert!(refaits > 4000, "l'essai essaie : {refaits}");
}

/// **Dans sa membrane, le rideau ouvert d'un autre** : retirer ce qui le porte est refusé d'une phrase qui ne dit ni le rideau ni
/// Alice, rien ne part, et Bob lira encore le refus d'un geste à lui.
#[test]
fn enclos_2_le_rideau_d_un_autre_ne_part_pas_avec_sa_membrane() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = bob.project.boards[0].id.clone();
    bob.add_annotation(
        &main,
        Annotation::membrane("mere", -50.0, -50.0, 600.0, 500.0),
    );
    bob.update_annotation(&main, "m", |a| a.set_membrane_id(Some("mere".into())));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let acces = Acces {
        tableau: main,
        reglages: vec![Ouvre {
            ecrites: vec!["mere".into()],
            lues: Vec::new(),
        }],
        ..acces()
    };
    let (avant, lettres) = (bob.project.clone(), salle.lettres.len());
    let mut petit = bob.petit_document(&acces).expect("sa membrane est là");
    let geste = |p: &mut Store| p.retirer_pour_un_agent(ICI, &["m"]).map(|_| ());
    petit.store.geste_d_agent(geste).unwrap();
    // Un refus que Bob n'a pas encore lu, d'un geste à lui.
    bob.rideau_refuse = Some("Zoé".into());
    let issue = bob.rejouer_de_l_enclos(&acces, petit);
    assert_eq!(issue, Err(Refus::PasPermis));
    assert_eq!(bob.project, avant, "chez Bob, rien n'a bougé");
    let a_lire = (bob.rideau_refuse.take(), bob.rideau_retenu);
    assert_eq!(a_lire, (Some("Zoé".into()), None), "le sien, et lui seul");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(salle.lettres.len(), lettres, "rien n'est parti");
    assert!(textes(&alice, &t).is_some() && textes(&bob, &t).is_some());
}
