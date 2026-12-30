//! 🐞 529, **à deux appareils** : une IA déplace un nœud chez Alice pendant que Bob le glisse, et aucun des deux ne perd ce qu'il
//! a fait. Son geste partait comme une place ; il part comme un pas. **Un pas s'ajoute là où une place remplace** : c'est ce
//! que ces épreuves regardent.

use super::super::retour_tests::{ferme, revenir};
use super::*;
use crate::persist::histoire::{contenu_geste, Geste};

type Pas = (f64, f64);

/// Où est « a » au départ ([`depart`]).
const DE: Pas = (50.0, 100.0);
const GLISSE: Pas = (120.0, 300.0);

fn plus(a: Pas, b: Pas) -> Pas {
    (a.0 + b.0, a.1 + b.1)
}

fn place(s: &Store, id: &str) -> Pas {
    let a = s.project.annotation(T, id).expect("il est là");
    (a.x(), a.y())
}

/// L'IA d'Alice déplace « a » ; rend de combien.
fn l_ia_deplace(alice: &mut Store) -> Pas {
    let geste = |p: &mut Store| {
        p.deplacer_pour_un_agent(ICI, "a", (350.0, 200.0))
            .map(|_| ())
    };
    appeler(alice, geste).expect("déplacé");
    let (x, y) = place(alice, "a");
    let pas = (x - DE.0, y - DE.1);
    assert!(
        pas.0 != 0.0 && pas.1 != 0.0,
        "l'essai essaie les deux axes : {pas:?}"
    );
    pas
}

fn la_main_glisse(s: &mut Store, id: &str, pas: Pas) {
    s.select_annotation(id.into(), false);
    s.glisser_la_selection(T, pas);
}

/// Les deux en même temps : aucun n'a reçu l'autre. `ia_d_abord` : l'ordre où la salle les numérote.
fn en_meme_temps(ia_d_abord: bool, id: &str, pas: Pas) -> (Salle, Store, Store, Pas) {
    let (mut salle, mut alice, mut bob) = depart();
    let de_l_ia = l_ia_deplace(&mut alice);
    la_main_glisse(&mut bob, id, pas);
    if ia_d_abord {
        salle.poster(&mut alice);
        salle.poster(&mut bob);
    } else {
        salle.poster(&mut bob);
        salle.poster(&mut alice);
    }
    tout_livrer(&mut salle, &mut alice, &mut bob);
    (salle, alice, bob, de_l_ia)
}

fn d_accord(alice: &Store, bob: &Store, id: &str, la: Pas, quand: &str) {
    assert_eq!(place(alice, id), la, "{quand} : chez Alice");
    assert_eq!(place(bob, id), la, "{quand} : chez Bob");
    assert_eq!(contenu(alice), contenu(bob), "{quand} : tout le reste");
}

/// **Le même bloc, en même temps** : les deux pas s'ajoutent, dans les deux ordres ; chacun, par `Ctrl+Z`, ne reprend que le sien.
#[test]
fn pas_529_deux_deplacent_le_meme_bloc_en_meme_temps() {
    for ia_d_abord in [true, false] {
        let quand = |quoi: &str| format!("l'IA d'abord : {ia_d_abord}, {quoi}");
        let (mut salle, mut alice, mut bob, de_l_ia) = en_meme_temps(ia_d_abord, "a", GLISSE);
        let la = plus(plus(DE, de_l_ia), GLISSE);
        d_accord(&alice, &bob, "a", la, &quand("croisés"));
        assert!(alice.undo());
        tout_livrer(&mut salle, &mut alice, &mut bob);
        let la = plus(DE, GLISSE);
        d_accord(&alice, &bob, "a", la, &quand("Alice annule l'IA"));
        assert!(bob.undo());
        tout_livrer(&mut salle, &mut alice, &mut bob);
        d_accord(&alice, &bob, "a", DE, &quand("Bob annule le sien"));
    }
}

/// **Bob emporte la membrane pendant que l'IA range dedans** : le bloc rangé part avec elle. Écrit comme une place, il restait
/// où la membrane n'est plus.
#[test]
fn pas_529_la_membrane_emporte_ce_que_l_ia_y_deplace() {
    for ia_d_abord in [true, false] {
        let loin = (1000.0, 0.0);
        let (_, alice, bob, de_l_ia) = en_meme_temps(ia_d_abord, "m", loin);
        let quand = format!("l'IA d'abord : {ia_d_abord}");
        d_accord(&alice, &bob, "a", plus(plus(DE, de_l_ia), loin), &quand);
        let boite = |id: &str| alice.project.annotation(T, id).expect("là").bounds();
        assert!(boite("m").contains_rect(boite("a")), "{quand} : dedans");
    }
}

/// **`Ctrl+Z` après** : l'IA déplace, Bob glisse ensuite, Alice annule l'IA. Le glissé de Bob reste, et rétablir rend tout.
#[test]
fn pas_529_annuler_l_ia_laisse_ce_que_bob_a_glisse_depuis() {
    let (mut salle, mut alice, mut bob) = depart();
    let de_l_ia = l_ia_deplace(&mut alice);
    tout_livrer(&mut salle, &mut alice, &mut bob);
    la_main_glisse(&mut bob, "a", GLISSE);
    tout_livrer(&mut salle, &mut alice, &mut bob);
    let la = plus(plus(DE, de_l_ia), GLISSE);
    d_accord(&alice, &bob, "a", la, "l'un après l'autre");
    assert!(alice.undo());
    tout_livrer(&mut salle, &mut alice, &mut bob);
    d_accord(&alice, &bob, "a", plus(DE, GLISSE), "annulé");
    assert!(alice.redo());
    tout_livrer(&mut salle, &mut alice, &mut bob);
    d_accord(&alice, &bob, "a", la, "rétabli");
}

/// **Une absence** : au retour, ce sont deux documents qui se comparent, pas deux gestes. La place de la salle l'emporte, que
/// l'absent soit Bob ou celui dont l'IA travaille — comme entre deux mains.
#[test]
fn pas_529_apres_une_absence_la_salle_l_emporte() {
    let (mut salle, mut alice, bob) = depart();
    let vu = salle.lettres.len();
    let mut loin = ferme(&bob);
    let de_l_ia = l_ia_deplace(&mut alice);
    salle.poster(&mut alice);
    la_main_glisse(&mut loin, "a", GLISSE);
    let _ = revenir(&salle, &mut loin, vu, "k4");
    tout_livrer(&mut salle, &mut alice, &mut loin);
    d_accord(&alice, &loin, "a", plus(DE, de_l_ia), "Bob revient");

    let (mut salle, alice, mut bob) = depart();
    let vu = salle.lettres.len();
    let mut loin = ferme(&alice);
    loin.appareil = "appareila8".into();
    l_ia_deplace(&mut loin);
    la_main_glisse(&mut bob, "a", GLISSE);
    salle.poster(&mut bob);
    let _ = revenir(&salle, &mut loin, vu, "a8");
    tout_livrer(&mut salle, &mut loin, &mut bob);
    d_accord(&loin, &bob, "a", plus(DE, GLISSE), "Alice revient");
}

/// Ce que pèse, dans l'histoire du fichier, le geste d'une IA qui déplace 150 textes de `lettres` lettres.
fn poids(lettres: usize) -> usize {
    let mut p = Project::new("seul");
    let mut notes = vec![Annotation::membrane("m", 0.0, 0.0, 6000.0, 6000.0)];
    for k in 0..150 {
        let (x, y) = (
            50.0 + 300.0 * f64::from(k % 15),
            50.0 + 200.0 * f64::from(k / 15),
        );
        let mut a = Annotation::text(format!("t{k}"), x, y, "x".repeat(lettres));
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(200.0), Some(50.0));
        }
        a.set_membrane_id(Some("m".into()));
        notes.push(a);
    }
    p.boards[0].annotations = notes;
    let mut s = Store::new("x");
    s.load_project(p);
    s.journal.prendre_les_ecrits();
    let geste = |petit: &mut Store| {
        for k in 0..150 {
            petit.update_annotation(ICI, &format!("t{k}"), |a| a.translate(10.0, 20.0));
        }
        Ok(())
    };
    appeler(&mut s, geste).expect("déplacés");
    assert_eq!(place(&s, "t0"), (60.0, 70.0), "l'essai essaie");
    let mut ecrits = s.journal.prendre_les_ecrits();
    assert_eq!(ecrits.len(), 1);
    let transaction = ecrits.remove(0);
    contenu_geste(&Geste {
        instant: 0,
        auteur: 0,
        transaction,
    })
    .len()
}

/// **Le poids d'un déplacement ne dépend pas des mots** : 150 textes de dix lettres, ou de dix mille, à l'octet près.
#[test]
fn pas_529_le_poids_d_un_deplacement_ne_depend_pas_des_mots() {
    let (courts, longs) = (poids(10), poids(10_000));
    assert_eq!(courts, longs);
    assert!(courts < 1000, "150 rangs et un vecteur : {courts} octets");
}
