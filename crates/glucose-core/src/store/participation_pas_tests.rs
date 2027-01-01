//! **Deux appareils glissent les mêmes nœuds et finissent d'accord** (🐞 355) : rien ne se dit remplacé à tort, et rouvrir sans
//! avoir rien changé n'écrit rien.

use super::retour_tests::ecart::revenir_lecteur;
use super::retour_tests::{ce_que_rouvrir_ecrit, ferme, rentrer};
use super::tests::{depart, Salle};
use crate::hasard::Hasard;
use crate::monde::pas::{au_pas, Place, PAS};
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

/// Ce qui sépare au plus les deux canevas, photo par photo.
fn ecart(a: &Store, b: &Store) -> f64 {
    let (a, b) = (&a.project.boards[0].images, &b.project.boards[0].images);
    assert_eq!(a.len(), b.len());
    let d = a.iter().map(|i| {
        let j = b.iter().find(|j| j.id == i.id).unwrap();
        (i.x - j.x).abs().max((i.y - j.y).abs())
    });
    d.fold(0.0, f64::max)
}

fn tout_arrive(salle: &mut Salle, tous: &mut [Store; 2]) -> usize {
    tous.iter_mut().for_each(|s| salle.poster(s));
    let croises = tous.iter_mut().map(|s| {
        salle.mettre_en_file(s, &[]);
        s.appliquer_les_arrivees().len()
    });
    croises.sum()
}

/// Mille retours : chacun glisse au hasard, et reçoit la salle quand cela tombe. Tous les cent, on compare, on rouvre, et une
/// place se pose sans que rien ne la croise. `vieux` : ces nœuds ont des décimales quelconques. Rend le pire écart.
fn mille_retours(graine: u64, vieux: bool) -> f64 {
    let mut h = Hasard::de(graine);
    let (mut salle, alice, bob) = depart();
    let (mut tous, mut pire) = ([alice, bob], 0.0_f64);
    for tour in 0..=1000 {
        if tour % 100 == 0 {
            tout_arrive(&mut salle, &mut tous);
            pire = pire.max(ecart(&tous[0], &tous[1]));
            for s in &tous {
                assert_eq!(
                    ce_que_rouvrir_ecrit(&salle, s),
                    0,
                    "graine {graine}, tour {tour}"
                );
            }
            for id in ["a", "b", "c"] {
                let pas = if vieux { h.reel() } else { 1.0 };
                tous[0].update_image("main", id, |i| i.x += pas);
            }
            let faux = tout_arrive(&mut salle, &mut tous);
            assert_eq!(faux, 0, "graine {graine}, tour {tour} : remplacé à tort");
        }
        for _ in 0..4 {
            let qui = &mut tous[h.sous(2)];
            qui.select_image(["a", "b", "c"][h.sous(3)].into(), false);
            let (dx, dy) = (h.reel() * 90.0 - 45.0, h.reel() * 90.0 - 45.0);
            qui.glisser_la_selection("main", (dx, dy));
            qui.partager_les_gestes();
            if h.sous(2) == 0 {
                salle.poster(qui);
            }
            let vues = h.sous(salle.lettres.len() + 1) as u64;
            let plus_tard: Vec<u64> = (vues + 1..=salle.lettres.len() as u64).collect();
            let qui = &mut tous[h.sous(2)];
            salle.mettre_en_file(qui, &plus_tard);
            qui.appliquer_les_arrivees();
        }
    }
    pire
}

#[test]
fn pas_355_des_noeuds_neufs_finissent_egaux_au_bit_pres() {
    for graine in 0..3 {
        assert_eq!(mille_retours(graine, false), 0.0, "graine {graine}");
    }
}

#[test]
fn pas_355_de_vieux_noeuds_ne_se_disent_rien_de_faux() {
    let pires: Vec<f64> = (0..3).map(|g| mille_retours(g, true)).collect();
    assert!(pires.iter().all(|p| *p < PAS), "{pires:?}");
    assert!(
        pires.iter().any(|p| *p > 0.0),
        "l'épreuve ne sépare plus rien"
    );
}

/// Un texte, une flèche et ses points de passage naissent sur le pas, où qu'on les pose.
#[test]
fn pas_355_ce_qui_nait_tombe_juste() {
    let mut s = Store::new("x");
    s.add_annotation("main", Annotation::text("t", 0.1, 1.0 / 3.0, "mot"));
    s.add_annotation("main", Annotation::arrow("f", 0.1, 0.2, 0.3, 0.7));
    s.add_image("main", BoardImage::new("i", 0.1, 0.7, 10.0, 10.0));
    let b = &mut s.project.boards[0];
    assert_eq!((b.annotations.len(), b.images.len()), (2, 1));
    let notes = b.annotations.iter_mut().flat_map(Place::coordonnees);
    let toutes = notes.chain(b.images.iter_mut().flat_map(Place::coordonnees));
    let toutes: Vec<f64> = toutes.map(|v| *v).collect();
    assert_eq!(toutes.len(), 8);
    assert!(toutes.iter().all(|v| *v == au_pas(*v)), "{toutes:?}");
}

/// Un vieux nœud glissé des deux côtés, puis retiré : personne ne l'avait changé autrement, rien ne se dit.
#[test]
fn pas_355_retirer_un_vieux_noeud_ne_prend_rien() {
    let mut separes = 0;
    for graine in 0..40 {
        let mut h = Hasard::de(graine);
        let (mut salle, alice, bob) = depart();
        let mut tous = [alice, bob];
        tous[0].update_image("main", "a", |i| i.x += h.reel());
        tout_arrive(&mut salle, &mut tous);
        for s in &mut tous {
            s.select_image("a".into(), false);
            s.glisser_la_selection("main", (h.reel() * 90.0, h.reel() * 90.0));
        }
        tout_arrive(&mut salle, &mut tous);
        separes += usize::from(ecart(&tous[0], &tous[1]) > 0.0);
        tous[0].select_image("a".into(), false);
        tous[0].delete_selected("main");
        assert_eq!(tout_arrive(&mut salle, &mut tous), 0, "graine {graine}");
        assert!(tous
            .iter()
            .all(|s| s.project.boards[0].images.iter().all(|i| i.id != "a")));
    }
    assert!(separes > 0, "l'épreuve ne sépare rien");
}

/// **Une décimale n'est pas un geste à moi** : glissé ou retiré là-bas pendant que je n'y suis pas, un vieux nœud l'est au
/// retour, et rien ne se dit croisé.
#[test]
fn pas_355_au_retour_une_decimale_ne_croise_personne() {
    let mut separes = 0;
    for (graine, retire) in (0..40).flat_map(|g| [(g, false), (g, true)]) {
        let mut h = Hasard::de(graine);
        let (mut salle, alice, bob) = depart();
        let mut tous = [alice, bob];
        tous[0].update_image("main", "a", |i| i.x += h.reel());
        tout_arrive(&mut salle, &mut tous);
        for s in &mut tous {
            s.select_image("a".into(), false);
            s.glisser_la_selection("main", (h.reel() * 90.0, h.reel() * 90.0));
        }
        tout_arrive(&mut salle, &mut tous);
        separes += usize::from(ecart(&tous[0], &tous[1]) > 0.0);
        let vues = salle.lettres.len();
        for (parti, reste) in [(0, 1), (1, 0)] {
            let mut parti = ferme(&tous[parti]);
            let mut reste = tous[reste].clone();
            let lettres = salle.lettres.clone();
            let mut salle = Salle { lettres };
            if retire {
                reste.select_image("a".into(), false);
                reste.delete_selected("main");
            } else {
                reste.update_image("main", "a", |i| i.x += 500.0);
            }
            salle.poster(&mut reste);
            let croises = rentrer(&salle, &mut parti, vues, "z9");
            assert!(croises.is_empty(), "graine {graine} : {croises:?}");
            assert!(ecart(&parti, &reste) < PAS, "graine {graine}");
        }
    }
    assert!(separes > 0, "l'épreuve ne sépare rien");
}

/// La photo « id » du fichier de celui-ci est à moins d'un pas de là où les autres la voient.
fn a_une_decimale_pres(s: &mut Store, id: &str) {
    let photo = (s.project.boards[0].images.iter_mut()).find(|i| i.id == id);
    let photo = photo.expect("elle est là");
    let avant = photo.x;
    photo.x += PAS / 4.0;
    assert!(
        photo.x > avant && photo.x - avant < PAS,
        "rien ne les sépare"
    );
}

/// **Une décimale n'est pas un écart** : celle qui ne fait que regarder revient, et rien de ce qu'elle voit ne se dit refusé. Le
/// compte se fait au bit près, sur un passé commun déjà aux décimales d'ici.
#[test]
fn pas_355_une_decimale_ne_se_compte_pas_comme_un_ecart() {
    let (salle, alice, _) = depart();
    let vues = salle.lettres.len();
    let mut alice = ferme(&alice);
    a_une_decimale_pres(&mut alice, "a");
    let revenu = revenir_lecteur(&salle, &mut alice, vues, "a7");
    assert_eq!(revenu.ecarts, Vec::<String>::new());
}

/// **Une place venue d'un autre appareil n'est pas à moi pour une décimale** : la photo reçue, puis supprimée là-bas sans moi, part
/// d'ici aussi. Le passé commun la tient de la lettre ; à une décimale d'ici, elle passerait pour changée de ma main, et reviendrait.
#[test]
fn pas_355_une_photo_recue_a_une_decimale_pres_part_avec_la_salle() {
    let (salle, alice, bob) = depart();
    let vues = salle.lettres.len();
    let (mut salle, mut tous) = (salle, [alice, bob]);
    tous[0].add_image("main", BoardImage::new("recue", 600.0, 0.0, 120.0, 90.0));
    tout_arrive(&mut salle, &mut tous);
    tout_arrive(&mut salle, &mut tous);
    let [mut alice, bob] = tous;
    let mut bob = ferme(&bob);
    a_une_decimale_pres(&mut bob, "recue");
    alice.select_image("recue".into(), false);
    alice.delete_selected("main");
    salle.poster(&mut alice);
    let croises = rentrer(&salle, &mut bob, vues, "b9");
    assert!(croises.is_empty(), "{croises:?}");
    let images = &bob.project.boards[0].images;
    assert!(images.iter().all(|i| i.id != "recue"), "elle revient");
}
