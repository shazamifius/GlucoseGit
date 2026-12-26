//! **Un rangement ne vaut que pour ce qu'il a lu** (🐞 380) : croisé par un autre déplacement, il se retire tout entier.

use super::super::tests::{depart, Salle};
use crate::geometry::Rect;
use crate::store::journal::Main;
use crate::store::mettre_en_ordre::EnOrdre;
use crate::store::Store;
use crate::types::Annotation;

const T: &str = "main";
const NOMS: [&str; 4] = ["m", "un", "deux", "trois"];

/// Où est chaque nœud, le cadre compris.
fn boites(s: &Store) -> Vec<Rect> {
    let boite = |id: &str| s.project.annotation(T, id).expect("là").bounds();
    NOMS.map(boite).to_vec()
}

/// Un canevas partagé par `n` appareils : une membrane et trois notes.
fn scene(n: usize) -> (Salle, Vec<Store>) {
    let (mut salle, mut alice, bob) = depart();
    alice.add_annotation(T, Annotation::membrane("m", 3000.0, 5000.0, 900.0, 600.0));
    for (k, id) in NOMS.into_iter().skip(1).enumerate() {
        let a = Annotation::text(id, 6000.0 + 900.0 * k as f64, 5000.0, id);
        alice.add_annotation(T, a);
    }
    let mut tous = vec![alice, bob];
    if n == 3 {
        tous.push(salle.rejoindre("z9", true));
    }
    finir(&mut salle, &mut tous);
    (salle, tous)
}

/// Tout part et tout arrive, chez tous ; tous voient la même chose.
fn finir(salle: &mut Salle, tous: &mut [Store]) {
    for _ in 0..4 {
        tous.iter_mut().for_each(|s| salle.poster(s));
        tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
    }
    for s in &tous[1..] {
        assert_eq!(boites(s), boites(&tous[0]), "les écrans diffèrent");
    }
}

/// « Ranger » : les notes en colonne à `x`, et le cadre retaillé.
fn ranger(s: &mut Store, x: f64) {
    let vers = |k: usize, r: Rect| match k {
        0 => Rect::new(r.left, r.top, 700.0, 500.0),
        _ => Rect::new(x, 5000.0 + 250.0 * k as f64, r.width, r.height),
    };
    let places = (NOMS.iter().zip(boites(s)).enumerate())
        .map(|(k, (id, r))| (id.to_string(), r, vers(k, r)))
        .collect();
    let ordre = EnOrdre {
        places,
        ..EnOrdre::default()
    };
    s.partager_les_gestes();
    assert!(s.appliquer_l_ordre(T, &ordre));
}

fn glisser(s: &mut Store, id: &str, dx: f64) {
    s.begin_live_edit();
    s.clear_selection();
    s.select_annotation(id.into(), false);
    s.move_selected(T, dx, 0.0);
    s.end_live_edit();
}

/// Les nœuds rendus, et si c'était de ma main.
fn dit(s: &Store) -> (usize, bool) {
    let r = &s.partage.as_ref().expect("partagé").rangements;
    (r.rendus.len(), r.de_ma_main)
}

/// **Deux rangements au même moment n'en font qu'un**, pareils ou différents : le premier numéroté reste. `Ctrl+Z` chez le premier
/// rend le départ ; chez le second, il n'y a plus rien à défaire de ce rangement.
#[test]
fn ranger_380_a_deux_le_premier_numerote_reste() {
    for x_de_bob in [9000.0, 12_000.0] {
        let (mut salle, mut tous) = scene(2);
        let avant = boites(&tous[0]);
        ranger(&mut tous[0], 9000.0);
        let voulu = boites(&tous[0]);
        ranger(&mut tous[1], x_de_bob);
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[0]), voulu, "celui d'Alice, et lui seul");
        assert_eq!((dit(&tous[0]), dit(&tous[1])), ((0, false), (3, true)));
        assert!(!tous[1].undo(), "Bob n'a plus rien à défaire");
        assert!(!tous[1].redo(), "ni à refaire");
        assert!(tous[0].undo());
        finir(&mut salle, &mut tous);
        assert_eq!(
            boites(&tous[1]),
            avant,
            "personne ne repart d'un pas en trop"
        );
        assert!(tous[0].redo());
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[1]), voulu);
    }
}

/// **À trois**, le premier reste, les deux autres se retirent.
#[test]
fn ranger_380_a_trois_un_seul_reste() {
    let (mut salle, mut tous) = scene(3);
    ranger(&mut tous[0], 9000.0);
    let voulu = boites(&tous[0]);
    ranger(&mut tous[1], 9000.0);
    ranger(&mut tous[2], 14_000.0);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[2]), voulu);
}

/// **Une main contre un rangement** : numérotée avant, elle le retire ; après, les deux restent. Déplacé puis remis à sa place, un
/// nœud n'a pas bougé, et le rangement reste.
#[test]
fn ranger_380_une_main_avant_lui_le_retire() {
    for (pas, reste) in [(&[40.0][..], false), (&[40.0, -40.0][..], true)] {
        let (mut salle, mut tous) = scene(2);
        for dx in pas {
            glisser(&mut tous[0], "un", *dx);
        }
        let main = boites(&tous[0]);
        ranger(&mut tous[1], 9000.0);
        let range = boites(&tous[1]);
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[0]), if reste { range } else { main });
    }
    let (mut salle, mut tous) = scene(2);
    ranger(&mut tous[0], 9000.0);
    let mut voulu = boites(&tous[0]);
    glisser(&mut tous[1], "un", 40.0);
    finir(&mut salle, &mut tous);
    voulu[1].left += 40.0;
    assert_eq!(
        boites(&tous[0]),
        voulu,
        "la main vient après : elle s'ajoute"
    );
}

/// **Un nœud qu'il ne déplace pas ne le regarde pas** : le cadre, retaillé sur place, peut bouger sans le retirer.
#[test]
fn ranger_380_un_autre_noeud_ne_le_retire_pas() {
    let (mut salle, mut tous) = scene(2);
    glisser(&mut tous[0], "m", 5.0);
    ranger(&mut tous[1], 9000.0);
    let range = boites(&tous[1]);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0])[1..], range[1..]);
}

/// **Rangé hors réseau, pendant que l'autre déplaçait** : au retour, il se retire. Ce que j'ai fait depuis reste : un glisser, un
/// cadre retaillé à la main.
#[test]
fn ranger_380_ce_que_j_ai_fait_depuis_reste() {
    let (mut salle, mut tous) = scene(2);
    ranger(&mut tous[1], 9000.0);
    glisser(&mut tous[1], "deux", 70.0);
    tous[1].update_annotation(T, "m", |a| {
        if let Annotation::Membrane { width, .. } = a {
            *width = 1234.0;
        }
    });
    let mut voulu = boites(&tous[0]);
    glisser(&mut tous[0], "trois", 40.0);
    salle.poster(&mut tous[0]);
    finir(&mut salle, &mut tous);
    voulu[2].left += 70.0;
    voulu[3].left += 40.0;
    voulu[0].width = 1234.0;
    voulu[0].height = boites(&tous[0])[0].height;
    assert_eq!(boites(&tous[0]), voulu);
    assert!(tous[1].undo() && tous[1].undo(), "mes deux gestes à moi");
    assert!(!tous[1].undo(), "et rien d'autre");
    finir(&mut salle, &mut tous);
}

/// **Déjà défait par `Ctrl+Z` avant le retour de sa lettre** : rien de plus à retirer, et `Ctrl+Y` ne le ramène pas de travers.
/// Refait avant, il se retire comme les autres.
#[test]
fn ranger_380_defait_puis_refait_avant_le_retour() {
    for refait in [false, true] {
        let (mut salle, mut tous) = scene(2);
        glisser(&mut tous[0], "un", 40.0);
        let main = boites(&tous[0]);
        ranger(&mut tous[1], 9000.0);
        assert!(tous[1].undo());
        assert!(!refait || tous[1].redo());
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[0]), main, "refait : {refait}");
        assert!(!tous[1].redo() && !tous[1].undo());
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[0]), main);
    }
}

/// **Une IA qui range** : le retrait est signé d'elle, et l'écran ne me dit rien.
#[test]
fn ranger_380_une_ia_qui_range_signe_son_retrait() {
    let (mut salle, mut tous) = scene(2);
    glisser(&mut tous[0], "un", 40.0);
    let main = boites(&tous[0]);
    tous[1].partager_les_gestes();
    tous[1].journal.main = Main::Agent("Une IA".into());
    ranger(&mut tous[1], 9000.0);
    tous[1].partager_les_gestes();
    tous[1].journal.main = Main::Humain;
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[1]), main);
    assert_eq!(dit(&tous[1]), (3, false));
    let signe = salle.lettres.last().map(|(_, s)| s.main.clone());
    assert_eq!(signe, Some(Main::Agent("Une IA".into())));
}
