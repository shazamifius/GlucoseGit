//! ORDRE-2 : ce que « Ranger » fait, ce qu'il ne touche pas, puis au hasard.

use super::*;
use crate::hasard::Hasard;
use crate::types::{ArrowPredicate, BoardImage, MembraneMode, Point2D};

pub(super) fn texte(id: &str, (x, y): (f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, format!("les mots de {id}"));
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(600.0), Some(200.0));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

pub(super) fn membrane(id: &str, r: Rect, dans: Option<&str>) -> Annotation {
    let mut a = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { text, .. } = &mut a {
        *text = Some(format!("le titre de {id}"));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

pub(super) fn fleche(id: &str, de: &str, vers: &str, mot: &str) -> Annotation {
    let mut a = Annotation::arrow(id, 0.0, 0.0, 50.0, 50.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        text,
        ..
    } = &mut a
    {
        *source_id = Some(de.to_string());
        *target_id = Some(vers.to_string());
        *text = (!mot.is_empty()).then(|| mot.to_string());
    }
    a
}

pub(super) fn avec(annotations: Vec<Annotation>) -> (Store, String) {
    let mut s = Store::new("ordre");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = annotations;
    (s, b)
}

/// Ce que l'IA a écrit : tout ce dont l'identifiant commence par « r ».
pub(super) fn savoir(s: &Store) -> Savoir {
    let ia = (s.project.boards[0].annotations.iter())
        .filter(|a| a.id().starts_with('r'))
        .map(|a| (a.id().to_string(), "agent".to_string()));
    Savoir {
        mains: ia.collect(),
        naissances: nes_dans_l_ordre(s),
        dehors: HashSet::new(),
    }
}

/// Chacun est né à son rang dans le tableau.
fn nes_dans_l_ordre(s: &Store) -> std::collections::HashMap<String, i64> {
    let b = &s.project.boards[0];
    let notes = b.annotations.iter().map(|a| a.id().to_string());
    (notes.chain(b.images.iter().map(|i| i.id.clone())).zip(0..)).collect()
}

fn seule(dans: Option<&str>) -> Vec<String> {
    dans.map(str::to_string).into_iter().collect()
}

fn ranger(s: &mut Store, dans: Option<&str>) -> EnOrdre {
    let b = s.project.active_board_id.clone();
    let ordre = calculer(&s.project.boards[0], &savoir(s), &seule(dans)).expect("un rangement");
    assert!(s.appliquer_l_ordre(&b, &ordre));
    ordre
}

pub(super) fn boite(s: &Store, id: &str) -> Rect {
    let b = &s.project.boards[0];
    (b.annotations
        .iter()
        .find(|a| a.id() == id)
        .map(Annotation::bounds))
    .or_else(|| b.images.iter().find(|i| i.id == id).map(BoardImage::bounds))
    .expect("le nœud")
}

/// Une discussion éparpillée : deux questions, deux réponses.
pub(super) fn discussion(dans: Option<&str>) -> Vec<Annotation> {
    vec![
        texte("q1", (100.0, 100.0), dans),
        texte("r1", (900.0, 150.0), dans),
        texte("q2", (1700.0, 130.0), dans),
        texte("r2", (400.0, 700.0), dans),
        fleche("f1", "r1", "q1", REPONSE),
        fleche("f2", "r1", "q2", ""),
        fleche("f3", "r2", "q2", REPONSE),
    ]
}

/// **Un fil devient une colonne**, ses flèches descendent, avec leur mot ; un seul `Ctrl+Z` rend tout.
#[test]
fn ordre_2_une_discussion_devient_une_colonne() {
    let (mut s, _) = avec(discussion(None));
    let avant = s.project.clone();
    let ordre = ranger(&mut s, None);
    assert_eq!((ordre.fils, ordre.a_cheval), (1, 0));
    let q1 = boite(&s, "q1");
    for (k, id) in ["q1", "r1", "q2", "r2"].into_iter().enumerate() {
        let b = boite(&s, id);
        assert_eq!(
            (b.left, b.top),
            (q1.left, q1.top + 232.0 * k as f64),
            "{id}"
        );
    }
    let bouts = |id: &str| match s.project.annotation(&s.project.active_board_id, id) {
        Some(Annotation::Arrow {
            source_id,
            target_id,
            text,
            ..
        }) => (source_id.clone(), target_id.clone(), text.clone()),
        _ => panic!("{id}"),
    };
    let dit = |de: &str, vers: &str, mot: Option<&str>| {
        (Some(de.into()), Some(vers.into()), mot.map(str::to_string))
    };
    assert_eq!(bouts("f1"), dit("q1", "r1", Some(REPONSE)));
    assert_eq!(bouts("f2"), dit("r1", "q2", None), "elle descendait déjà");
    assert!(s.undo());
    assert_eq!(s.project, avant, "un seul Ctrl+Z");
    assert!(!s.undo(), "rien d'autre à défaire");
}

/// **Un schéma dessiné à deux n'est pas une discussion** (fiche 587 § 2) : une seule réponse sur quatre flèches, une flèche qui
/// dit autre chose, une main seule.
#[test]
fn ordre_2_un_schema_ne_se_range_pas() {
    let quatre = |mots: [&str; 4]| {
        let mut v = vec![
            texte("q1", (0.0, 0.0), None),
            texte("r1", (900.0, 0.0), None),
            texte("q2", (0.0, 700.0), None),
            texte("r2", (900.0, 700.0), None),
        ];
        let liens = [("q1", "r1"), ("r1", "q2"), ("q2", "r2"), ("q1", "r2")];
        let traits = (liens.iter().zip(mots).enumerate())
            .map(|(k, ((de, vers), mot))| fleche(&format!("f{k}"), de, vers, mot));
        v.extend(traits);
        v
    };
    for (cas, fils) in [
        (quatre([REPONSE, "", "", ""]), 0),
        (quatre([REPONSE, REPONSE, REPONSE, "lit"]), 0),
        (quatre(["", "", "", ""]), 0),
        (quatre([REPONSE, REPONSE, "", ""]), 1),
    ] {
        let (mut s, _) = avec(cas);
        let avant = s.project.clone();
        assert_eq!(ranger(&mut s, None).fils, fils);
        assert_eq!(s.project == avant, fils == 0, "un schéma ne bouge pas");
    }
}

/// **Se répondre à soi-même n'est pas une discussion**, et une note qu'on y accroche en fait un schéma : seuls deux vrais fils
/// se joignent par une flèche de la même main.
#[test]
fn ordre_593_une_seule_main_ou_une_note_accrochee_ne_se_range_pas() {
    let ici = |id: &str, x: f64| texte(id, (x, 700.0 - x / 2.0), None);
    let seul = vec![
        ici("q1", 0.0),
        ici("q2", 900.0),
        fleche("f", "q2", "q1", REPONSE),
    ];
    let accrochee = vec![
        ici("q1", 0.0),
        ici("r1", 900.0),
        ici("q2", 1800.0),
        fleche("f1", "r1", "q1", REPONSE),
        fleche("f2", "q1", "q2", ""),
    ];
    let mut jointes = accrochee.clone();
    jointes.extend([ici("r2", 2700.0), fleche("f3", "r2", "q2", REPONSE)]);
    for (cas, fils) in [(seul, 0), (accrochee, 0), (jointes, 1)] {
        let (mut s, _) = avec(cas);
        assert_eq!(ranger(&mut s, None).fils, fils);
    }
}

/// Une membrane qui ne porte que des notes garde leurs places, même de travers.
#[test]
fn ordre_2_une_membrane_de_notes_ne_bouge_pas() {
    let (mut s, _) = avec(vec![
        membrane("m", Rect::new(0.0, 0.0, 3000.0, 2000.0), None),
        texte("a", (40.0, 90.0), Some("m")),
        texte("b", (1900.0, 1300.0), Some("m")),
    ]);
    let avant = s.project.clone();
    assert_eq!(ranger(&mut s, None).places, Vec::new());
    assert_eq!(s.project, avant);
}

/// **Un fil à cheval sur deux membranes reste où il est**, et se compte.
#[test]
fn ordre_2_un_fil_a_cheval_reste() {
    let (mut s, _) = avec(vec![
        membrane("m", Rect::new(0.0, 0.0, 700.0, 300.0), None),
        texte("q1", (50.0, 50.0), Some("m")),
        texte("r1", (900.0, 50.0), None),
        fleche("f", "r1", "q1", REPONSE),
    ]);
    let ordre = ranger(&mut s, None);
    assert_eq!((ordre.fils, ordre.a_cheval), (0, 1));
    assert_eq!(boite(&s, "q1").top, 50.0);
}

/// **Une photo verrouillée ne bouge pas**, ni ce qui la recouvre, ni la membrane qui la porte et tout son dedans.
#[test]
fn ordre_2_ce_qui_est_verrouille_ne_bouge_pas() {
    let mut tout = discussion(Some("m"));
    tout.extend([
        membrane("m", Rect::new(0.0, 0.0, 2500.0, 1000.0), None),
        texte("dessus", (5050.0, 60.0), None),
        texte("loin", (9000.0, 9000.0), None),
    ]);
    let (mut s, _) = avec(tout);
    for (id, x, dans) in [("p", 5100.0, None), ("dans-m", 2300.0, Some("m"))] {
        let mut p = BoardImage::new(id, x, 100.0, 200.0, 150.0);
        p.locked = true;
        p.membrane_id = dans.map(str::to_string);
        s.project.boards[0].images.push(p);
    }
    let avant = s.project.clone();
    let ordre = ranger(&mut s, None);
    let bouges: Vec<&str> = ordre.places.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(bouges, ["loin"]);
    assert_eq!(
        ordre.fils, 0,
        "le fil d'une membrane verrouillée n'est pas rangé"
    );
    assert_eq!(avant.boards[0].images, s.project.boards[0].images);
    let dedans = calculer(&s.project.boards[0], &savoir(&s), &seule(Some("m")));
    assert_eq!(dedans, None, "ni elle seule");
}

/// **Un fil posé sur une photo verrouillée reste où il est** : le ranger la découvrirait, et elle ne bouge pas.
#[test]
fn ordre_593_un_fil_sur_une_photo_verrouillee_reste() {
    let (mut s, _) = avec(discussion(None));
    let mut p = BoardImage::new("p", 1000.0, 200.0, 200.0, 150.0);
    p.locked = true;
    s.project.boards[0].images.push(p);
    let ordre = ranger(&mut s, None);
    assert_eq!(ordre.places, Vec::new());
    assert_eq!(ordre.fils, 0);
}

/// **Une légende reste avec sa photo** : posées l'une près de l'autre, elles vont du même pas.
#[test]
fn ordre_2_une_legende_suit_sa_photo() {
    let mut tout = discussion(None);
    tout.push(texte("legende", (9000.0, 5160.0), None));
    let (mut s, _) = avec(tout);
    let mut photo = BoardImage::new("p", 9200.0, 5000.0, 400.0, 300.0);
    photo.membrane_id = None;
    s.project.boards[0].images.push(photo);
    let ecart = |s: &Store| {
        let (p, l) = (boite(s, "p"), boite(s, "legende"));
        (p.left - l.left, p.top - l.top)
    };
    let (avant, place) = (ecart(&s), boite(&s, "p"));
    ranger(&mut s, None);
    assert_ne!(boite(&s, "p"), place, "elles se rapprochent");
    let apres = ecart(&s);
    assert!((avant.0 - apres.0).abs() + (avant.1 - apres.1).abs() < 1e-6);
}

/// **Deux « Ranger » de suite se défont en deux fois** : leur geste porte la même marque, et ne se fond pas.
#[test]
fn ordre_2_deux_rangements_se_defont_l_un_apres_l_autre() {
    let (mut s, _) = avec(discussion(None));
    ranger(&mut s, None);
    let premier = s.project.boards[0].annotations.clone();
    let b = s.project.active_board_id.clone();
    let mut ailleurs = calculer(&s.project.boards[0], &savoir(&s), &[]).expect("un ordre");
    let q = boite(&s, "q1");
    let vers = Rect::new(q.left - 5000.0, q.top, q.width, q.height);
    ailleurs.places = vec![("q1".into(), q, vers)];
    assert!(s.appliquer_l_ordre(&b, &ailleurs));
    assert!(s.undo());
    assert_eq!(s.project.boards[0].annotations, premier, "le second seul");
}

/// **Un schéma relié dont deux nœuds se recouvrent les écarte** : la page promet qu'aucun nœud n'en recouvre un autre.
#[test]
fn ordre_2_un_schema_ne_garde_pas_ses_chevauchements() {
    let mut tout = discussion(None);
    tout.push(texte("s1", (5000.0, 0.0), None));
    tout.push(texte("s2", (5040.0, 60.0), None));
    tout.push(fleche("fs", "s1", "s2", "donc"));
    let (mut s, _) = avec(tout);
    assert!(
        boite(&s, "s1").overlaps(boite(&s, "s2")),
        "la scène exerce le cas"
    );
    ranger(&mut s, None);
    let (un, deux) = (boite(&s, "s1"), boite(&s, "s2"));
    assert!(!un.overlaps(deux), "{un:?} {deux:?}");
    assert_eq!(deux.left - un.left, 40.0, "de côté, ils n'ont pas bougé");
    assert!(
        ranger(&mut s, None).places.is_empty(),
        "une seconde fois ne bouge rien"
    );
}

/// **Une seule membrane** : le nœud neuf va au bout de son fil, la membrane grandit, la voisine s'écarte, le reste ne bouge pas.
#[test]
fn ordre_2_une_seule_membrane() {
    let mut tout = discussion(Some("m"));
    tout.extend([
        membrane("m", Rect::new(0.0, 0.0, 2500.0, 1000.0), None),
        texte("dessous", (0.0, 1100.0), None),
        texte("ailleurs", (8000.0, 0.0), None),
    ]);
    let (mut s, _) = avec(tout);
    ranger(&mut s, Some("m"));
    let m = boite(&s, "m");
    assert_eq!(
        (m.width, m.height),
        (664.0, 4.0 * 232.0 + 32.0),
        "juste ce qu'elle porte"
    );
    s.project.boards[0].annotations.extend([
        texte("q3", (1500.0, 400.0), Some("m")),
        fleche("f4", "r2", "q3", ""),
    ]);
    let ailleurs = boite(&s, "ailleurs");
    ranger(&mut s, Some("m"));
    let (r2, q3) = (boite(&s, "r2"), boite(&s, "q3"));
    assert_eq!(
        (q3.left, q3.top),
        (r2.left, r2.bottom() + 32.0),
        "au bout du fil"
    );
    assert_eq!(boite(&s, "m").height, m.height + 232.0);
    assert!(
        boite(&s, "dessous").top >= boite(&s, "m").bottom(),
        "poussé"
    );
    assert_eq!(boite(&s, "ailleurs"), ailleurs);
}

/// **L'ordre que la main a donné à une colonne reste**, même contre l'ordre de naissance.
#[test]
fn ordre_2_la_main_gagne() {
    let (mut s, b) = avec(discussion(None));
    ranger(&mut s, None);
    let (q2, r2) = (boite(&s, "q2"), boite(&s, "r2"));
    s.update_annotation(&b, "q2", |a| a.translate(0.0, r2.top - q2.top));
    s.update_annotation(&b, "r2", |a| a.translate(0.0, q2.top - r2.top));
    ranger(&mut s, None);
    assert_eq!((boite(&s, "r2").top, boite(&s, "q2").top), (q2.top, r2.top));
}

/// **Un nœud neuf vient à la colonne**, jamais la colonne à lui : posé loin à gauche, il va au bout, et rien d'autre ne bouge.
#[test]
fn ordre_593_un_noeud_neuf_vient_a_la_colonne() {
    let (mut s, b) = avec(discussion(None));
    ranger(&mut s, None);
    let noms = ["q1", "r1", "q2", "r2"];
    let avant = noms.map(|id| boite(&s, id));
    s.add_annotation(
        &b,
        texte("r3", (avant[0].left - 3000.0, avant[0].top), None),
    );
    s.add_annotation(&b, fleche("f4", "r3", "q2", REPONSE));
    let ordre = ranger(&mut s, None);
    assert_eq!(noms.map(|id| boite(&s, id)), avant);
    assert_eq!(boite(&s, "r3").left, avant[0].left);
    assert_eq!(ordre.places.len(), 1);
}

/// **Une flèche nue descend, une relation garde son sens** : « illustre » va de la photo au texte, même vers le haut.
#[test]
fn ordre_593_une_relation_ne_se_retourne_pas() {
    for (relation, retournee) in [(None, true), (Some(ArrowPredicate::ALL[5]), false)] {
        let mut tout = discussion(None);
        let mut f = fleche("f-photo", "p", "r1", "");
        if let Annotation::Arrow { predicate, .. } = &mut f {
            *predicate = relation;
        }
        tout.push(f);
        let (mut s, _) = avec(tout);
        let photo = BoardImage::new("p", 3000.0, 100.0, 200.0, 150.0);
        s.project.boards[0].images.push(photo);
        let ordre = ranger(&mut s, None);
        assert!(boite(&s, "p").top > boite(&s, "r1").top, "sous son texte");
        let elle = ordre.retournees.contains(&"f-photo".to_string());
        assert_eq!(elle, retournee, "{relation:?}");
    }
}

/// **Le cadre, une fois son dedans rangé** : agrandie à la main, une membrane garde sa taille ; une étirée se resserre sur ce
/// qu'elle porte ; une vide garde la sienne.
#[test]
fn ordre_2_le_cadre_d_une_membrane() {
    for (voulu, large) in [
        (MembraneMode::Classic, 3000.0),
        (MembraneMode::Stretched, 664.0),
    ] {
        let mut tout = discussion(Some("m"));
        tout.push(membrane("m", Rect::new(0.0, 0.0, 2500.0, 1000.0), None));
        tout.push(membrane("vide", Rect::new(0.0, 4000.0, 777.0, 555.0), None));
        let (mut s, b) = avec(tout);
        ranger(&mut s, None);
        s.update_annotation(&b, "m", |a| {
            if let Annotation::Membrane { width, mode, .. } = a {
                (*width, *mode) = (3000.0, voulu);
            }
        });
        ranger(&mut s, None);
        assert_eq!(boite(&s, "m").width, large, "{voulu:?}");
        let vide = boite(&s, "vide");
        assert_eq!((vide.width, vide.height), (777.0, 555.0));
        assert_eq!(ranger(&mut s, None).places, Vec::new());
    }
}

/// Une minimisée garde sa boîte ; son dedans se range.
#[test]
fn ordre_2_une_minimisee_garde_sa_boite() {
    let mut tout = discussion(Some("m"));
    let mut m = membrane("m", Rect::new(0.0, 0.0, 500.0, 300.0), None);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    tout.push(m);
    let (mut s, _) = avec(tout);
    assert_eq!(ranger(&mut s, None).fils, 1);
    assert_eq!(boite(&s, "m"), Rect::new(0.0, 0.0, 500.0, 300.0));
    assert_eq!(boite(&s, "q1").left, boite(&s, "r2").left);
}

/// **Les flèches suivent** : les points de passage vont avec elles, une relation garde son sens, une phrase désignée change de
/// bout avec son nœud.
#[test]
fn ordre_2_les_fleches_suivent() {
    use crate::types::{ArrowPredicate, TextSelection};
    let mut tout = discussion(None);
    if let Annotation::Arrow {
        waypoints,
        source_text_sel,
        ..
    } = &mut tout[4]
    {
        waypoints.push(Point2D { x: 700.0, y: 100.0 });
        *source_text_sel = Some(TextSelection::Legacy("une phrase".into()));
    }
    let mut relation = fleche("h", "a", "b", "");
    if let Annotation::Arrow { predicate, .. } = &mut relation {
        *predicate = Some(ArrowPredicate::Contredit);
    }
    tout.extend([
        texte("a", (9000.0, 9000.0), None),
        texte("b", (9000.0, 8000.0), None),
        relation,
    ]);
    let (mut s, _) = avec(tout);
    ranger(&mut s, None);
    let lue = |id: &str| (s.project.annotation(&s.project.active_board_id, id)).cloned();
    let Some(Annotation::Arrow {
        waypoints,
        source_text_sel: None,
        target_text_sel: Some(_),
        ..
    }) = lue("f1")
    else {
        panic!("la phrase suit son nœud");
    };
    // Le point de passage fait la moyenne des deux chemins : « q1 » partait de (100, 100), « r1 » de (900, 150).
    let (q1, r1) = (boite(&s, "q1"), boite(&s, "r1"));
    let milieu = |a: f64, b: f64| (a + b) / 2.0;
    assert_eq!(
        waypoints[0].x,
        700.0 + milieu(q1.left - 100.0, r1.left - 900.0)
    );
    assert_eq!(
        waypoints[0].y,
        100.0 + milieu(q1.top - 100.0, r1.top - 150.0)
    );
    let Some(Annotation::Arrow { source_id, .. }) = lue("h") else {
        panic!("la relation");
    };
    assert_eq!(source_id.as_deref(), Some("a"));
}

/// Le tableau a changé pendant le calcul : rien ne bouge, et l'appelant le sait.
#[test]
fn ordre_2_un_tableau_qui_a_change_est_refuse() {
    let (mut s, b) = avec(discussion(None));
    let ordre = calculer(&s.project.boards[0], &savoir(&s), &[]).expect("un rangement");
    s.update_annotation(&b, "r2", |a| a.translate(5.0, 0.0));
    let avant = s.project.clone();
    assert!(!s.appliquer_l_ordre(&b, &ordre));
    s.project.boards[0].annotations.retain(|a| a.id() != "r2");
    assert!(!s.appliquer_l_ordre(&b, &ordre), "un nœud parti");
    s.project = avant.clone();
    assert_eq!(s.project, avant);
}

/// Des membranes l'une dans l'autre sans fin, et une boucle : ni pile qui déborde, ni attente.
#[test]
fn ordre_2_des_membranes_sans_fond() {
    let nom = |k: usize| format!("m{k}");
    let mut tout: Vec<Annotation> = (0..5000)
        .map(|k| {
            let dans = (k > 0).then(|| nom(k - 1));
            membrane(&nom(k), Rect::new(0.0, 0.0, 900.0, 900.0), dans.as_deref())
        })
        .collect();
    tout.push(membrane("x", Rect::new(0.0, 0.0, 9.0, 9.0), Some("y")));
    tout.push(membrane("y", Rect::new(0.0, 0.0, 9.0, 9.0), Some("x")));
    let (s, _) = avec(tout);
    assert!(calculer(&s.project.boards[0], &savoir(&s), &[]).is_some());
    assert!(calculer(&s.project.boards[0], &savoir(&s), &seule(Some("x"))).is_some());
}

/// Un tableau au hasard : des membranes l'une dans l'autre, des notes, des discussions, des photos, parfois verrouillées.
pub(super) fn au_hasard(graine: u64) -> Store {
    let mut h = Hasard::de(graine);
    let mut sous = |n: usize| h.sous(n);
    let mut v: Vec<Annotation> = Vec::new();
    let membranes = sous(6);
    let porteuse = |k: usize| (k > 0).then(|| format!("m{}", k - 1));
    for k in 0..membranes {
        let r = Rect::new(sous(9000) as f64, sous(9000) as f64, 1500.0, 900.0);
        let dans = porteuse(sous(k + 1));
        v.push(membrane(&format!("m{k}"), r, dans.as_deref()));
    }
    let textes = 2 + sous(24);
    for k in 0..textes {
        let main = ["q", "r"][sous(2)];
        let place = (sous(9000) as f64, sous(9000) as f64);
        let dans = porteuse(sous(membranes + 1));
        v.push(texte(&format!("{main}{k}"), place, dans.as_deref()));
    }
    let noms: Vec<String> = v[membranes..].iter().map(|a| a.id().to_string()).collect();
    for k in 0..sous(textes) {
        let (de, vers) = (sous(textes), sous(textes));
        let mot = [REPONSE, REPONSE, "", "lit"][sous(4)];
        v.push(fleche(&format!("f{k}"), &noms[de], &noms[vers], mot));
    }
    let photos: Vec<BoardImage> = (0..sous(5))
        .map(|k| {
            let (x, y) = (sous(9000) as f64, sous(9000) as f64);
            let mut p = BoardImage::new(format!("p{k}"), x, y, 400.0, 300.0);
            p.membrane_id = porteuse(sous(membranes + 1));
            p.locked = sous(6) == 0;
            p
        })
        .collect();
    let (mut s, _) = avec(v);
    s.project.boards[0].images = photos;
    s
}

/// Ce qui ne change jamais : chaque nœud, ses mots, sa taille et sa membrane, dans l'ordre du tableau.
fn sans_les_places(s: &Store) -> Vec<String> {
    let b = &s.project.boards[0];
    let notes = b.annotations.iter().map(|a| {
        let taille = match a {
            Annotation::Text { width, height, .. } => (*width, *height),
            _ => (None, None),
        };
        let mots = format!("{:?}", crate::store::journal::Case::cle(a));
        format!("{mots} {taille:?} {:?}", a.membrane_id())
    });
    let photos = (b.images.iter()).map(|i| {
        format!(
            "{} {} {} {:?} {}",
            i.id, i.width, i.height, i.membrane_id, i.locked
        )
    });
    notes.chain(photos).collect()
}

/// **Au hasard** : aucun nœud perdu, aucune taille de texte changée, rien de verrouillé qui bouge, une seconde fois ne bouge
/// plus rien, et `Ctrl+Z` rend tout.
#[test]
fn ordre_2_au_hasard() {
    for graine in 0..600 {
        let mut s = au_hasard(graine);
        let (avant, dit) = (s.project.clone(), sans_les_places(&s));
        let ordre = ranger(&mut s, None);
        assert_eq!(sans_les_places(&s), dit, "graine {graine}");
        let verrouillees = |p: &crate::types::Project| -> Vec<BoardImage> {
            (p.boards[0].images.iter())
                .filter(|i| i.locked)
                .cloned()
                .collect()
        };
        assert_eq!(
            verrouillees(&s.project),
            verrouillees(&avant),
            "graine {graine}"
        );
        let encore = calculer(&s.project.boards[0], &savoir(&s), &[]).expect("rangé");
        assert_eq!(
            encore.places,
            Vec::new(),
            "graine {graine} : ça bouge encore"
        );
        assert_eq!(encore.retournees, Vec::<String>::new(), "graine {graine}");
        if !(ordre.places.is_empty() && ordre.retournees.is_empty()) {
            assert!(s.undo());
        }
        for (a, b) in avant.boards[0]
            .annotations
            .iter()
            .zip(&s.project.boards[0].annotations)
        {
            let (a, b) = (a.bounds(), b.bounds());
            let ecart = (a.left - b.left).abs() + (a.top - b.top).abs();
            assert!(ecart < 1e-6, "graine {graine} : Ctrl+Z laisse {ecart}");
        }
    }
}

/// **Plusieurs membranes choisies, un seul geste** ; celle qu'une autre porte déjà ne compte pas deux fois.
#[test]
fn ordre_2_plusieurs_membranes_en_un_geste() {
    let renommes = |dans: &str, suffixe: &str, dx: f64| {
        let v = discussion(Some(dans)).into_iter().map(|mut a| {
            a.translate(dx, 0.0);
            match &mut a {
                Annotation::Text { id, .. } => id.push_str(suffixe),
                Annotation::Arrow {
                    id,
                    source_id,
                    target_id,
                    ..
                } => {
                    id.push_str(suffixe);
                    for bout in [source_id, target_id].into_iter().flatten() {
                        bout.push_str(suffixe);
                    }
                }
                _ => {}
            }
            a
        });
        v.collect::<Vec<_>>()
    };
    let mut tout = renommes("m", "-a", 0.0);
    tout.extend(renommes("n", "-b", 4000.0));
    tout.extend([
        membrane("m", Rect::new(0.0, 0.0, 2500.0, 1000.0), None),
        membrane("n", Rect::new(4000.0, 0.0, 2500.0, 1000.0), None),
        membrane("grande", Rect::new(-100.0, -200.0, 7000.0, 1500.0), None),
    ]);
    let (mut s, b) = avec(tout);
    let avant = s.project.clone();
    let choisies = ["m".to_string(), "n".to_string()];
    let ordre = calculer(&s.project.boards[0], &savoir(&s), &choisies).expect("deux");
    assert_eq!((ordre.fils, ordre.membranes.len()), (2, 2));
    assert!(s.appliquer_l_ordre(&b, &ordre));
    assert_eq!((boite(&s, "m").left, boite(&s, "n").left), (0.0, 4000.0));
    assert!(s.undo());
    assert_eq!(s.project, avant, "un seul Ctrl+Z");
    s.update_annotation(&b, "m", |a| a.set_membrane_id(Some("grande".into())));
    let imbriquees = ["m".to_string(), "grande".to_string()];
    let ordre = calculer(&s.project.boards[0], &savoir(&s), &imbriquees).expect("une");
    assert_eq!((ordre.fils, ordre.membranes.len()), (1, 1));
}
