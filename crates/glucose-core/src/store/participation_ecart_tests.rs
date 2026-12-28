//! **Un écart n'est pas un travail** (🐞 417), au hasard : Bob travaille loin de la salle, un défaut change son document sans aucun
//! geste, et il revient. Tous finissent comme si le défaut n'avait jamais eu lieu.

use super::super::absence::{manquees, miennes};
use super::super::*;
use super::{depart, ferme, notes, ordre, un_geste, Salle};
use crate::hasard::Hasard;
use crate::persist::histoire::{
    contenu_geste, contenu_instantane, nature, ouvrir, touches_depuis, Chaine, Geste,
};
use crate::store::journal::par_propriete::Lecture;
use crate::store::revenir::{CeQueLaSalleGarde, Relecture, Revenu};
use crate::store::StackMove;
use crate::types::{Annotation, AssetStore, Project};
use std::io::Cursor;

/// Ce qui reste d'un retour, chez les deux.
#[derive(Debug, PartialEq)]
struct Fini {
    notes: std::collections::BTreeMap<String, String>,
    images: Vec<String>,
}

fn fini(s: &Store) -> Fini {
    let mut images: Vec<String> = (s.project.boards[0].images.iter())
        .map(|i| format!("{i:?}"))
        .collect();
    images.sort();
    Fini {
        notes: notes(s),
        images,
    }
}

/// **Un défaut** sur un élément que Bob ne touchera pas : perdu, changé, ou né de rien.
fn abimer(p: &mut Project, intouches: &[String], h: &mut Hasard) {
    let b = &mut p.boards[0];
    let Some(un) = h.choisir(intouches) else {
        return;
    };
    match h.sous(4) {
        0 => {
            b.annotations.retain(|a| a.id() != un);
            b.images.retain(|i| i.id != *un);
        }
        1 => {
            let faux = Annotation::text(un.as_str(), 77.0, 77.0, "abîmé");
            for a in b.annotations.iter_mut().filter(|a| a.id() == un) {
                *a = faux.clone();
            }
            for i in b.images.iter_mut().filter(|i| i.id == *un) {
                i.x = 7777.0;
            }
        }
        2 => {
            let ou = h.sous(b.annotations.len() + 1);
            let fantome = Annotation::text("fantome", 0.0, 0.0, "né d'un défaut");
            b.annotations.insert(ou, fantome);
        }
        _ => {
            // Le voisin de tous : chaque rang d'après change.
            if intouches.iter().any(|n| *n == b.images[0].id) {
                b.images.remove(0);
            }
        }
    }
}

/// Bob, seul : poser, glisser, récrire, retirer, mettre devant, sur les éléments qu'on lui laisse.
fn travailler(bob: &mut Store, tableau: &str, les_siens: &[String], n: usize, h: &mut Hasard) {
    let quoi = h.sous(6);
    let un = h.choisir(les_siens).cloned().unwrap_or_default();
    let b = &bob.project.boards[0];
    let (note, image) = (
        b.annotation(&un).is_some(),
        b.images.iter().any(|i| i.id == un),
    );
    if quoi < 2 || !(note || image) {
        let id = format!("seul{n}");
        bob.add_annotation(tableau, Annotation::text(&id, 1.0, 0.0, "x"));
        return;
    }
    if image {
        bob.select_image(un, false);
        bob.move_selected(tableau, 40.0, 5.0);
        return;
    }
    bob.set_selected_annotation_ids(vec![un.clone()]);
    match quoi {
        2 => bob.ecrire_le_texte(tableau, &un, "récrit par Bob"),
        3 => {
            bob.remove_annotations(tableau, &[un.as_str()]);
        }
        4 => {
            bob.move_selection_in_stack(tableau, StackMove::Front);
        }
        _ => bob.move_selected(tableau, 10.0, 5.0),
    };
}

/// Le fichier de Bob : au calme, puis son travail, un défaut au milieu. Rend ce que ses gestes ont touché, comme Glucose le lit.
struct Fichier {
    octets: Vec<u8>,
    chaine: Chaine,
}

impl Fichier {
    fn au_calme(p: &Project) -> Self {
        let octets = crate::persist::encode(p, &AssetStore::new(), 0);
        let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
        Self { octets, chaine }
    }

    fn ajouter(&mut self, nature: u8, contenu: &[u8]) {
        self.octets.extend(self.chaine.encadrer(nature, contenu));
    }

    fn gestes(&mut self, bob: &mut Store) {
        for transaction in bob.journal.prendre_les_ecrits() {
            let geste = Geste {
                instant: 1_700_000_000_000,
                auteur: 7,
                transaction,
            };
            self.ajouter(nature::GESTE, &contenu_geste(&geste));
        }
    }

    fn touches(&self) -> Option<crate::store::Touches> {
        let ouvert = ouvrir(&mut Cursor::new(&self.octets)).expect("il se relit");
        touches_depuis(&mut Cursor::new(&self.octets), &ouvert, 0)
    }
}

/// Bob revient, et sait ce que ses gestes ont touché.
fn revenir(salle: &Salle, bob: &mut Store, vu: u64, fichier: &Fichier) -> Revenu {
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        panic!("la base d'abord");
    };
    let gestes: Vec<_> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            Envoi::Base(_) | Envoi::Ecrit { .. } => None,
        })
        .collect();
    let miennes = miennes(salle, "k9");
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
        manquees: &manquees(salle, vu, &miennes),
        deja: &[],
        miennes: &miennes,
    };
    bob.quitter_le_partage();
    let retenu = Some((vu, Lecture::ParChamp));
    let mut relue = Relecture::commencee_ailleurs(bob, &garde, retenu);
    relue.touches = fichier.touches();
    assert!(relue.touches.is_some(), "le fichier dit tout");
    let revenu = bob.revenir_avec(garde, relue, "k9", true).unwrap();
    bob.relier_a_la_salle(true);
    revenu
}

/// Une partie entière ; `defauts` : combien d'écarts le document de Bob subit pendant son travail.
fn une_partie(graine: u64, defauts: usize) -> (Fini, usize) {
    let mut h = Hasard::de(graine);
    let (mut salle, alice, bob) = depart();
    let main = alice.project.boards[0].id.clone();
    let mut tous = [alice, bob];
    for n in 0..10 {
        let qui = h.sous(2);
        un_geste(&mut tous[qui], &main, &format!("n{qui}-{n}"), &mut h);
        salle.poster(&mut tous[qui]);
        tous.iter_mut().for_each(|s| {
            salle.livrer(s);
        });
    }
    let [mut alice, bob] = tous;
    let vu = salle.lettres.len() as u64;
    let mut bob = ferme(&bob);
    let mut fichier = Fichier::au_calme(&bob.project);
    for n in 0..3 {
        un_geste(&mut alice, &main, &format!("a{n}"), &mut h);
    }
    salle.poster(&mut alice);
    let images = bob.project.boards[0].images.iter().map(|i| i.id.clone());
    let (siens, intouches): (Vec<String>, Vec<String>) =
        (notes(&bob).into_keys().chain(images)).partition(|_| h.sous(2) == 0);
    let mut sort = Hasard::de(graine ^ 0x417);
    // Le défaut tombe entre deux de ses gestes : ceux d'après ont d'autres rangs que ceux d'avant.
    let quand = graine as usize % 4;
    let mut abime = false;
    for n in 0..4 {
        if n == quand {
            let sain = bob.project.clone();
            (0..defauts).for_each(|_| abimer(&mut bob.project, &intouches, &mut sort));
            abime = bob.project != sain;
        }
        if n == quand && abime {
            fichier.ajouter(nature::INSTANTANE, &contenu_instantane(&bob.project));
        }
        travailler(&mut bob, &main, &siens, n, &mut h);
        fichier.gestes(&mut bob);
    }
    let revenu = revenir(&salle, &mut bob, vu, &fichier);
    for _ in 0..2 {
        salle.poster(&mut bob);
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
    }
    assert_eq!(fini(&alice), fini(&bob), "graine {graine}");
    assert_eq!(ordre(&alice), ordre(&bob), "graine {graine}");
    assert_eq!(
        !revenu.ecarts.is_empty(),
        abime,
        "graine {graine} : {:?}",
        revenu.ecarts
    );
    (fini(&bob), revenu.ecarts.len())
}

/// **Un défaut ne change rien pour personne, et aucun travail ne manque** : la même partie, avec et sans lui, finit pareille.
#[test]
fn ecart_417_singe_un_defaut_ne_laisse_aucune_trace() {
    let mut vus = 0;
    for graine in 0..1500 {
        let (sans, rien) = une_partie(graine, 0);
        assert_eq!(rien, 0, "graine {graine} : un travail pris pour un écart");
        let (avec, ecarts) = une_partie(graine, 1 + graine as usize % 3);
        assert_eq!(avec, sans, "graine {graine}");
        vus += ecarts;
    }
    assert!(vus > 1000, "{vus} écarts seulement");
}

/// **La salle refuse qu'il écrive, ou son code ne fait que regarder** : il y revient en lecteur, son document la contenant
/// jusqu'à `vu`.
pub(in super::super) fn revenir_lecteur(
    salle: &Salle,
    s: &mut Store,
    vu: usize,
    marque: &str,
) -> Revenu {
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        panic!("la base d'abord");
    };
    let gestes: Vec<_> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            Envoi::Base(_) | Envoi::Ecrit { .. } => None,
        })
        .collect();
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
        manquees: &[],
        deja: &[],
        miennes: &miennes(salle, marque),
    };
    s.quitter_le_partage();
    let retenu = Some((vu as u64, Lecture::ParChamp));
    let revenu = s.revenir_dans_la_salle(garde, retenu, marque, false);
    s.relier_a_la_salle(true);
    revenu.expect("il revient")
}

/// **La salle refuse ce qu'il écrit**, et il y revient aussitôt, comme l'application le fait.
pub(in super::super) fn refuser(salle: &Salle, s: &mut Store) -> Revenu {
    s.la_salle_refuse_d_ecrire();
    let vu = s.borne_sure().expect("dans la salle");
    let marque = s.partage.as_ref().map(|p| p.marque.clone());
    revenir_lecteur(salle, s, vu as usize, &marque.expect("dans la salle"))
}

/// **Une lectrice ferme Glucose, et un autre retire la membrane où vit son rideau personnel** : au retour, il garde ses mots et
/// sa porte ; ce qu'elle a changé dans le canevas pendant ce temps cède à la salle, et se compte ; rien n'en part.
#[test]
fn refus_398_une_lectrice_revient_ses_rideaux_restent_le_reste_est_a_la_salle() {
    let (mut salle, alice, mut bob, t) = super::super::partager_tests::avec_un_rideau();
    let vu = salle.lettres.len();
    let main = bob.project.boards[0].id.clone();
    let mut alice = ferme(&alice);
    alice.update_image(&main, "a", |i| i.x = 77.0);
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    let lettres = salle.lettres.len();
    let revenu = revenir_lecteur(&salle, &mut alice, vu, "a7");
    assert_eq!(revenu.ecarts, ["a"]);
    let mots: Vec<_> = alice
        .project
        .boards
        .iter()
        .find(|b| b.id == t)
        .into_iter()
        .flat_map(|b| b.annotations.iter().filter_map(Annotation::own_text))
        .collect();
    assert_eq!(mots, ["ferme"]);
    assert!(alice.membrane_du_rideau(&t).is_some(), "sa porte");
    assert_eq!(alice.project.boards[0].images, bob.project.boards[0].images);
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres, "une lectrice n'envoie rien");
}

/// **Refusée, rien de ce qui attendait ne part plus** : une lettre postée après coup dirait à la salle ce qu'elle vient de refuser.
#[test]
fn refus_398_ce_qui_attendait_ne_part_plus() {
    let (_, mut alice, _) = super::super::tests::depart();
    alice.update_image("main", "a", |i| i.x = 77.0);
    alice.partager_les_gestes();
    let attendaient = alice.partage.as_ref().map(|p| p.sortants.len());
    assert_eq!(attendaient, Some(1), "un geste attend");
    alice.la_salle_refuse_d_ecrire();
    assert!(alice.prendre_les_sortants().is_empty(), "rien ne part");
    // Elle lit, dès maintenant : ce qu'elle ferait avant d'être revenue ne part pas non plus.
    assert!(alice.lecteur());
    alice.update_image("main", "a", |i| i.x = 99.0);
    alice.partager_les_gestes();
    assert!(alice.prendre_les_sortants().is_empty(), "ni ensuite");
}

#[path = "participation_ecart_enclos_tests.rs"]
mod enclos;
