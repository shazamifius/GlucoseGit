//! **Un rangement ne vaut que pour ce qu'il a lu** (🐞 380) : croisé par un autre déplacement, il se retire tout entier.

use super::super::sautees::perdre;
use super::super::tests::{depart, Salle};
use crate::geometry::Rect;
use crate::store::journal::{Main, Placeur};
use crate::store::mettre_en_ordre::{EnOrdre, Fait};
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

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

/// « Ranger » : les notes en colonne à `x`, et le cadre retaillé. Rend de quoi en revenir, et son rang.
fn ranger(s: &mut Store, x: f64) -> (Fait, u64) {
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
    let rang = s.rang_d_annulation() + 1;
    let fait = s.appliquer_l_ordre_a_revenir(T, &ordre).expect("posé");
    (fait, rang)
}

fn glisser(s: &mut Store, id: &str, dx: f64) {
    s.begin_live_edit();
    s.clear_selection();
    s.select_annotation(id.into(), false);
    s.move_selected(T, dx, 0.0);
    s.end_live_edit();
}

/// Les nœuds rendus, et s'il y a quelque chose à refaire de ma main.
fn dit(s: &Store) -> (usize, bool) {
    let r = &s.partage.as_ref().expect("partagé").rangements.retires;
    let rendus = r.iter().map(|r| r.rendus.len()).sum();
    (rendus, r.iter().any(|r| r.a_refaire))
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

/// **Un « Revenir » croisé se retire tout entier**, et mon « Ranger » reste : le rangement est de nouveau là, plus le pas de
/// l'autre. Recliqué, il revient ; ce que l'autre a déplacé reste où il l'a mis.
#[test]
fn ranger_380_un_revenir_croise_se_retire() {
    let (mut salle, mut tous) = scene(2);
    let avant = boites(&tous[1]);
    let (fait, rang) = ranger(&mut tous[1], 9000.0);
    finir(&mut salle, &mut tous);
    glisser(&mut tous[0], "un", 40.0);
    let range = boites(&tous[0]);
    tous[1].revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(boites(&tous[1]), avant);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[1]), range);
    let retires = &tous[1]
        .partage
        .as_ref()
        .expect("partagé")
        .rangements
        .retires;
    let vus: Vec<_> = (retires.iter())
        .map(|r| (r.par, r.a_refaire, r.emporte))
        .collect();
    assert_eq!(vus, [(Placeur::Revenir, true, false)]);
    tous[1].revenir_d_un_ordre(&fait, rang).expect("recliqué");
    finir(&mut salle, &mut tous);
    let mut voulu = avant;
    voulu[1] = range[1];
    assert_eq!(boites(&tous[0]), voulu);
    assert!(tous[1].undo() && tous[1].undo(), "le retour, le rangement");
    assert!(!tous[1].undo(), "le retour retiré n'est plus dans la pile");
    finir(&mut salle, &mut tous);
}

/// **Rangé, puis revenu, avant le retour de ma première lettre** : le rangement croisé emporte son « Revenir », même quand l'autre
/// a déplacé un nœud que « Revenir » laissait. On est revenu, il n'y a rien à redire. Défait par `Ctrl+Z` une fois ou deux, pareil.
#[test]
fn ranger_380_un_rangement_retire_emporte_son_revenir() {
    for (a_moi, defaits) in [(0.0, 0), (500.0, 0), (0.0, 1), (0.0, 2)] {
        let (mut salle, mut tous) = scene(2);
        let mut voulu = boites(&tous[0]);
        glisser(&mut tous[0], "un", 40.0);
        let (fait, rang) = ranger(&mut tous[1], 9000.0);
        if a_moi != 0.0 {
            glisser(&mut tous[1], "un", a_moi);
        }
        tous[1].revenir_d_un_ordre(&fait, rang).expect("un retour");
        for _ in 0..defaits {
            assert!(tous[1].undo());
        }
        finir(&mut salle, &mut tous);
        voulu[1].left += 40.0 + a_moi;
        assert_eq!(boites(&tous[0]), voulu, "{a_moi}, {defaits} Ctrl+Z");
        assert_eq!(
            dit(&tous[1]).1,
            defaits == 1,
            "seul le rangement qu'il voulait se redemande"
        );
        assert_eq!(tous[1].undo(), a_moi != 0.0, "à défaire : mon glisser");
        finir(&mut salle, &mut tous);
    }
}

/// **« Trier » suit la même règle** : deux au même moment, le premier numéroté reste, places et tailles.
#[test]
fn ranger_380_deux_tris_n_en_font_qu_un() {
    let (mut salle, mut tous) = scene(2);
    let noms = ["i", "j", "k"];
    for (k, id) in noms.into_iter().enumerate() {
        let photo = BoardImage::new(id, 20_000.0 + 700.0 * k as f64, 0.0, 300.0, 200.0);
        tous[0].add_image(T, photo);
    }
    finir(&mut salle, &mut tous);
    let ou = |s: &Store| noms.map(|id| s.image(T, id).expect("là").bounds());
    let trier = |s: &mut Store, pas: f64, taille: f64| {
        s.partager_les_gestes();
        let places: Vec<_> = (noms.iter().enumerate())
            .map(|(k, id)| (id.to_string(), 30_000.0, pas * k as f64, taille, taille))
            .collect();
        s.poser_le_rangement(T, &places, false);
    };
    trier(&mut tous[0], 400.0, 250.0);
    let voulu = ou(&tous[0]);
    trier(&mut tous[1], 900.0, 150.0);
    finir(&mut salle, &mut tous);
    assert_eq!((ou(&tous[0]), ou(&tous[1])), (voulu, voulu));
    let retires = &tous[1]
        .partage
        .as_ref()
        .expect("partagé")
        .rangements
        .retires;
    assert_eq!(retires.len(), 1);
    assert!(retires[0].par == Placeur::Trier && retires[0].a_refaire);
}

/// Choisit ces nœuds, et rien d'autre.
fn choisir(s: &mut Store, notes: &[&str], images: &[&str]) {
    s.clear_selection();
    for id in notes {
        s.select_annotation(id.to_string(), true);
    }
    for id in images {
        s.select_image(id.to_string(), true);
    }
}

/// Deux appareils font ce geste au même moment, chacun à sa façon : celui d'Alice reste, celui de Bob se retire et se dit.
fn le_premier_reste<T: PartialEq + std::fmt::Debug>(
    par: Placeur,
    (mut salle, mut tous): (Salle, Vec<Store>),
    lire: impl Fn(&Store) -> T,
    geste: impl Fn(&mut Store, bool),
) {
    let avant = lire(&tous[0]);
    for (k, s) in tous.iter_mut().enumerate() {
        s.partager_les_gestes();
        geste(s, k == 0);
        assert_ne!(lire(s), avant, "{par:?} : l'épreuve déplace quelque chose");
    }
    let voulu = lire(&tous[0]);
    finir(&mut salle, &mut tous);
    assert_eq!(lire(&tous[0]), voulu, "{par:?}, chez Alice");
    assert_eq!(lire(&tous[1]), voulu, "{par:?}, chez Bob");
    let retires = &(tous[1].partage.as_ref().expect("partagé"))
        .rangements
        .retires;
    let vus: Vec<_> = retires.iter().map(|r| (r.par, r.a_refaire)).collect();
    assert_eq!(vus, [(par, true)]);
}

/// **« Aligner » et « Distribuer » suivent la même règle** : deux fois le même alignement envoyait les nœuds deux fois trop loin.
#[test]
fn ranger_380_deux_alignements_n_en_font_qu_un() {
    use crate::store::{Bord, Rangee};
    let notes = &NOMS[1..];
    for bord_de_bob in [Bord::Gauche, Bord::Droite] {
        le_premier_reste(Placeur::Aligner, scene(2), boites, |s, alice| {
            choisir(s, notes, &[]);
            let bord = if alice { Bord::Gauche } else { bord_de_bob };
            s.aligner_la_selection(T, bord);
        });
    }
    le_premier_reste(Placeur::Distribuer, scene(2), boites, |s, alice| {
        choisir(s, notes, &[]);
        s.distribuer_la_selection(T, Rangee::Colonne, if alice { 50.0 } else { 90.0 });
    });
}

/// **« Empiler » aussi**, places et ordre des images ; et « Trier » quand il range des membranes.
#[test]
fn ranger_380_deux_eventails_ou_deux_tris_de_membranes_n_en_font_qu_un() {
    let (mut salle, mut tous) = scene(2);
    let noms = ["i", "j", "k"];
    for (k, id) in noms.into_iter().enumerate() {
        let photo = BoardImage::new(id, 20_000.0 + 700.0 * k as f64, 0.0, 300.0, 200.0);
        tous[0].add_image(T, photo);
    }
    finir(&mut salle, &mut tous);
    let photos = |s: &Store| -> Vec<(String, Rect)> {
        let b = s.board(T).expect("là");
        b.images
            .iter()
            .map(|i| (i.id.clone(), i.bounds()))
            .collect()
    };
    le_premier_reste(Placeur::Empiler, (salle, tous), photos, |s, alice| {
        choisir(s, &[], if alice { &noms } else { &noms[..2] });
        s.empiler_la_selection(T);
    });

    let (mut salle, mut tous) = scene(2);
    let membranes = ["m", "m2", "m3"];
    for (k, id) in membranes.into_iter().enumerate().skip(1) {
        let y = 5000.0 + 1500.0 * k as f64;
        tous[0].add_annotation(
            T,
            Annotation::membrane(id, 3000.0 + 90.0 * k as f64, y, 900.0, 600.0),
        );
    }
    finir(&mut salle, &mut tous);
    let cadres = |s: &Store| membranes.map(|id| s.project.annotation(T, id).expect("là").bounds());
    let ids = membranes.map(String::from);
    le_premier_reste(Placeur::Trier, (salle, tous), cadres, |s, alice| {
        s.ranger_les_membranes(T, &ids, if alice { 40.0 } else { 80.0 }, 3);
    });
}

/// **Perdu en route, un rangement repart sous un autre nom** (🐞 421) : croisé par celui d'un autre, il se retire encore.
#[test]
fn ranger_421_un_rangement_perdu_puis_croise_se_retire() {
    let (mut salle, mut tous) = scene(2);
    ranger(&mut tous[1], 12_000.0);
    perdre(&mut salle, &mut tous[1]);
    ranger(&mut tous[0], 9000.0);
    let voulu = boites(&tous[0]);
    salle.poster(&mut tous[0]);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu, "celui d'Alice, et lui seul");
    assert_eq!((dit(&tous[0]), dit(&tous[1])), ((0, false), (3, true)));
}
