//! 🐞 363 : ce qui arrive ensemble ne recouvre rien, dedans comme dehors, et un seul `Ctrl+Z` rend tout.

use crate::geometry::Rect;
use crate::hasard::Hasard;
use crate::store::pousser::{hauteur_de_page, hauteur_montree, plafond_de_page};
use crate::store::Store;
use crate::types::{Annotation, BoardImage, Id, MembraneMode};

const ECRAN: f64 = 16.0 / 9.0;

fn texte(id: &str, (x, y): (f64, f64), (l, h): (f64, f64)) -> Annotation {
    let mut t = Annotation::text(id, x, y, "t");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(l), Some(h));
    }
    t
}

fn membrane(id: &str, r: Rect, comment: MembraneMode) -> Annotation {
    let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = comment;
    }
    m
}

fn tableau(deja: Vec<Annotation>) -> (Store, String) {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    for a in deja {
        s.add_annotation(&b, a);
    }
    (s, b)
}

/// Le geste d'un dépôt : ces textes de ces tailles, tous nés au point, puis installés.
fn lacher(s: &mut Store, b: &str, point: (f64, f64), tailles: &[(f64, f64)]) -> (Vec<Id>, bool) {
    s.begin_live_edit();
    let avant = s.jusque_la(b);
    for (i, t) in tailles.iter().enumerate() {
        s.add_annotation(b, texte(&format!("neuf{i}"), point, *t));
    }
    let ids = s.arrives_depuis(b, avant);
    let ailleurs = s.installer(b, &ids, None, (point, ECRAN));
    s.end_live_edit();
    (ids, ailleurs)
}

fn boite(s: &Store, b: &str, id: &str) -> Rect {
    s.boite_d_un_noeud(b, id).expect("sa boîte")
}

fn chevauchements(s: &Store, b: &str) -> usize {
    (s.verifier_le_tableau(b).expect("le tableau"))
        .chevauchements
        .len()
}

fn maison<'a>(s: &'a Store, b: &str, id: &str) -> Option<&'a str> {
    s.project
        .annotation(b, id)
        .and_then(Annotation::membrane_id)
}

#[test]
fn bug_363_le_premier_nait_sous_le_doigt_et_le_suivant_a_cote() {
    let (mut s, b) = tableau(Vec::new());
    let (ids, ailleurs) = lacher(&mut s, &b, (100.0, 50.0), &[(520.0, 735.0), (520.0, 735.0)]);
    let (un, deux) = (boite(&s, &b, &ids[0]), boite(&s, &b, &ids[1]));
    assert!(!ailleurs, "la place était libre");
    assert_eq!((un.left, un.top), (100.0, 50.0));
    assert_eq!(
        (deux.left, deux.top),
        (un.right() + 32.0, 50.0),
        "à sa droite"
    );
}

#[test]
fn bug_363_dehors_il_prend_la_place_libre_et_rien_ne_bouge() {
    let grande = Rect::new(0.0, 0.0, 900.0, 600.0);
    for mode in [
        MembraneMode::Classic,
        MembraneMode::Stretched,
        MembraneMode::Minimized,
    ] {
        let (mut s, b) = tableau(vec![
            membrane("m", grande, mode),
            texte("voisin", (-400.0, 100.0), (200.0, 100.0)),
        ]);
        // Le point est hors de la membrane, le texte la couvrirait.
        let (ids, ailleurs) = lacher(&mut s, &b, (-150.0, 60.0), &[(520.0, 735.0)]);
        assert!(ailleurs, "{mode:?} : la place était prise");
        assert_eq!(chevauchements(&s, &b), 0, "{mode:?}");
        assert_eq!(
            maison(&s, &b, &ids[0]),
            None,
            "{mode:?} : lâché dehors, il y reste"
        );
        assert_eq!(boite(&s, &b, "m"), grande, "{mode:?}");
        assert_eq!(boite(&s, &b, "voisin").left, -400.0);
    }
}

#[test]
fn bug_363_dans_une_membrane_il_est_a_elle_elle_grandit_et_pousse() {
    for mode in [MembraneMode::Classic, MembraneMode::Stretched] {
        let (mut s, b) = tableau(vec![
            membrane("m", Rect::new(0.0, 0.0, 400.0, 300.0), mode),
            texte("dedans", (40.0, 40.0), (200.0, 60.0)),
            texte("voisin", (450.0, 40.0), (200.0, 60.0)),
            texte("dessous", (40.0, 350.0), (200.0, 60.0)),
        ]);
        let avant = s.project.clone();
        // Le coin est dans la membrane, le milieu du texte n'y est pas.
        let (ids, _) = lacher(
            &mut s,
            &b,
            (300.0, 200.0),
            &[(520.0, 735.0), (520.0, 735.0)],
        );
        let cadre = boite(&s, &b, "m");
        for id in &ids {
            assert_eq!(maison(&s, &b, id), Some("m"), "{mode:?}");
            assert!(
                cadre.contains_rect(boite(&s, &b, id)),
                "{mode:?} : {id} dépasse"
            );
        }
        assert_eq!(
            (cadre.left, cadre.top),
            (0.0, 0.0),
            "elle grandit à droite et en bas"
        );
        assert_eq!(chevauchements(&s, &b), 0, "{mode:?}");
        assert_eq!(
            maison(&s, &b, "voisin"),
            None,
            "{mode:?} : poussé, pas avalé"
        );
        s.undo();
        assert_eq!(
            s.project.boards, avant.boards,
            "{mode:?} : un seul Ctrl+Z rend tout"
        );
    }
}

/// La place la plus proche est au-dessus de son contenu, hors d'elle : il va dessous, là où elle grandit.
#[test]
fn bug_363_il_ne_sort_ni_par_le_haut_ni_par_la_gauche() {
    for mode in [MembraneMode::Classic, MembraneMode::Stretched] {
        for (point, taille) in [((30.0, 25.0), (200.0, 30.0)), ((25.0, 30.0), (30.0, 200.0))] {
            let (mut s, b) = tableau(vec![
                membrane("m", Rect::new(0.0, 0.0, 400.0, 400.0), mode),
                texte("dedans", (20.0, 20.0), (200.0, 200.0)),
            ]);
            let (ids, _) = lacher(&mut s, &b, point, &[taille]);
            let (cadre, neuf) = (boite(&s, &b, "m"), boite(&s, &b, &ids[0]));
            assert_eq!((cadre.left, cadre.top), (0.0, 0.0), "{mode:?}");
            assert!(
                cadre.contains_rect(neuf),
                "{mode:?} : {neuf:?} hors de {cadre:?}"
            );
            assert_eq!(chevauchements(&s, &b), 0, "{mode:?}");
        }
    }
}

#[test]
fn bug_363_dans_une_minimisee_le_cadre_reste() {
    let cadre = Rect::new(0.0, 0.0, 400.0, 300.0);
    let mut dedans = texte("dedans", (40.0, 40.0), (2000.0, 1500.0));
    dedans.set_membrane_id(Some("m".into()));
    let (mut s, b) = tableau(vec![
        membrane("m", cadre, MembraneMode::Minimized),
        texte("voisin", (450.0, 40.0), (200.0, 60.0)),
    ]);
    s.active_board_mut()
        .expect("le tableau")
        .annotations
        .push(dedans);
    let (ids, _) = lacher(
        &mut s,
        &b,
        (200.0, 150.0),
        &[(520.0, 735.0), (520.0, 735.0)],
    );
    assert_eq!(boite(&s, &b, "m"), cadre);
    for id in &ids {
        assert_eq!(maison(&s, &b, id), Some("m"));
        let vu = s.boite_vue(&b, id).expect("sa boîte vue");
        assert!(
            cadre.contains_rect(vu),
            "{id} se voit hors de la membrane : {vu:?}"
        );
    }
    assert_eq!(chevauchements(&s, &b), 0);
}

#[test]
fn bug_363_la_phrase_va_sous_ses_photos() {
    let (mut s, b) = tableau(Vec::new());
    s.begin_live_edit();
    let photos: Vec<Id> = (0..3).map(|i| format!("p{i}")).collect();
    for id in &photos {
        s.add_image(&b, BoardImage::new(id.clone(), 0.0, 0.0, 300.0, 200.0));
    }
    s.add_annotation(&b, texte("phrase", (0.0, 0.0), (200.0, 40.0)));
    let phrase = "phrase".to_string();
    s.installer(&b, &photos, Some(&phrase), ((0.0, 0.0), ECRAN));
    s.end_live_edit();
    let haut = boite(&s, &b, "phrase").top;
    for id in &photos {
        assert!(s.image(&b, id).expect("la photo").rect().bottom() < haut);
    }
    assert_eq!(chevauchements(&s, &b), 0);
}

/// Un à dix nœuds lâchés n'importe où : jamais un chevauchement de plus, et hors d'une membrane rien d'autre ne bouge.
#[test]
fn bug_363_au_hasard_jamais_un_chevauchement_de_plus() {
    let mut h = Hasard::de(363);
    let entre = |h: &mut Hasard, a: u64, z: u64| (a + h.suivant() % (z - a)) as f64;
    for tour in 0..300 {
        let mut deja = Vec::new();
        // Des membranes sur une grille, écartées, avec un nœud dedans ; des textes entre elles.
        for i in 0..6 {
            let (x, y) = (f64::from(i % 3) * 1100.0, f64::from(i / 3) * 900.0);
            let mode = [
                MembraneMode::Classic,
                MembraneMode::Stretched,
                MembraneMode::Minimized,
            ][h.suivant() as usize % 3];
            let r = Rect::new(x, y, entre(&mut h, 300, 700), entre(&mut h, 300, 500));
            deja.push(membrane(&format!("m{i}"), r, mode));
            deja.push(texte(&format!("d{i}"), (x + 40.0, y + 40.0), (150.0, 60.0)));
            deja.push(texte(
                &format!("t{i}"),
                (x + 760.0, y + 40.0),
                (150.0, 60.0),
            ));
        }
        let (mut s, b) = tableau(deja);
        let avant = chevauchements(&s, &b);
        assert_eq!(avant, 0, "le départ est propre");
        let places: Vec<Rect> = (0..6).map(|i| boite(&s, &b, &format!("t{i}"))).collect();
        let n = 1 + h.suivant() as usize % 10;
        let tailles: Vec<(f64, f64)> = (0..n)
            .map(|_| (entre(&mut h, 60, 600), entre(&mut h, 40, 740)))
            .collect();
        let point = (
            entre(&mut h, 0, 3300) - 200.0,
            entre(&mut h, 0, 1800) - 200.0,
        );
        let chez = s.membrane_sous_le_point(&b, point).map(|m| m.0);
        let (ids, _) = lacher(&mut s, &b, point, &tailles);
        assert_eq!(ids.len(), n);
        let c = s.verifier_le_tableau(&b).expect("le tableau");
        assert!(
            c.chevauchements.is_empty(),
            "tour {tour}, au point {point:?} : {:?}",
            c.chevauchements
        );
        for id in &ids {
            assert_eq!(maison(&s, &b, id), chez.as_deref(), "tour {tour}");
        }
        if chez.is_none() {
            for (i, p) in places.iter().enumerate() {
                assert_eq!(boite(&s, &b, &format!("t{i}")), *p, "tour {tour}");
            }
        }
    }
}

#[test]
fn bug_363_un_texte_ne_s_etire_pas_au_dela_d_une_page() {
    let page = hauteur_de_page(520.0);
    assert!((page - 735.39).abs() < 0.01, "une feuille A4 : {page}");
    let r = |l: f64, h: f64| Rect::new(0.0, 0.0, l, h);
    assert_eq!(hauteur_montree(r(520.0, 40.0), 19_573.0, &[]), page);
    assert_eq!(
        hauteur_montree(r(520.0, 40.0), 600.0, &[]),
        600.0,
        "sous une page, il s'étire"
    );
    assert_eq!(
        hauteur_montree(r(520.0, 2_000.0), 19_573.0, &[]),
        2_000.0,
        "tiré plus haut, il le reste"
    );
    assert_eq!(
        hauteur_montree(r(520.0, 19_573.0), 19_573.0, &[]),
        19_573.0,
        "déjà entier, il le reste"
    );
    assert_eq!(
        plafond_de_page(r(80.0, 20.0)),
        page,
        "une liste étroite n'est pas un long texte"
    );
    let mur = Rect::new(0.0, 300.0, 100.0, 100.0);
    assert!(
        hauteur_montree(r(520.0, 40.0), 19_573.0, &[mur]) < 300.0,
        "un mur avant la page l'arrête"
    );
}

/// 🐞 500 : ce qui était choisi avant ne reste pas avec le lot, même quand la pose ne l'a pas ôté d'elle-même.
#[test]
fn bug_500_l_ancien_choix_s_en_va() {
    let (mut s, b) = tableau(vec![
        texte("ancien", (0.0, 0.0), (100.0, 40.0)),
        texte("un", (300.0, 0.0), (100.0, 40.0)),
        texte("deux", (600.0, 0.0), (100.0, 40.0)),
    ]);
    s.select_annotation("ancien".into(), false);
    s.choisir_ce_qui_arrive(&b, &["un".into(), "deux".into()]);
    let mut choisis: Vec<&Id> = s.selected_annotation_ids.iter().collect();
    choisis.sort();
    assert_eq!(choisis, ["deux", "un"]);
}
