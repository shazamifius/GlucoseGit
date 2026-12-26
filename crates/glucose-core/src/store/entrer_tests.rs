//! 🐞 359 : un texte à cheval sur le bord, relié à la main à un nœud du dedans, entre — et rien d'autre ne bouge pour une flèche.

use crate::geometry::Rect;
use crate::hasard::Hasard;
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

fn texte(id: &str, r: Rect, dans: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, r.left, r.top, "t");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    t.set_membrane_id(dans.map(str::to_string));
    t
}

fn membrane(id: &str, r: Rect, comment: MembraneMode, dans: Option<&str>) -> Annotation {
    let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = comment;
    }
    m.set_membrane_id(dans.map(str::to_string));
    m
}

/// Une membrane de ce mode, un texte dedans, un autre à cheval sur son bord droit, et un voisin plus loin à droite.
fn son_cas(mode: MembraneMode) -> (Store, String) {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    let noeuds = [
        membrane("m", Rect::new(0.0, 0.0, 600.0, 400.0), mode, None),
        texte("dedans", Rect::new(40.0, 40.0, 200.0, 50.0), Some("m")),
        texte("bord", Rect::new(560.0, 200.0, 300.0, 50.0), None),
        texte("voisin", Rect::new(880.0, 200.0, 200.0, 50.0), None),
    ];
    // D'un bloc, comme un document s'ouvre : chacun garde la membrane qu'il dit.
    let tableau = s.project.boards.iter_mut().find(|x| x.id == b);
    tableau.expect("un tableau").annotations.extend(noeuds);
    (s, b)
}

/// La main tire une flèche de l'un à l'autre, et la lâche.
fn relier(s: &mut Store, b: &str, de: &str, vers: &str) -> Option<String> {
    s.begin_live_edit();
    let mut f = Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
    }
    s.add_annotation(b, f);
    let entre = s.entrer_par_la_fleche(b, "f");
    s.end_live_edit();
    entre
}

fn chez(s: &Store, b: &str, id: &str) -> Option<String> {
    let a = s.project.annotation(b, id).expect("un nœud");
    a.membrane_id().map(str::to_string)
}

fn boite(s: &Store, b: &str, id: &str) -> Rect {
    s.project
        .annotation(b, id)
        .and_then(Annotation::rect)
        .expect("une boîte")
}

/// Tout ce que porte le tableau, pour dire que rien n'a bougé.
fn tout(s: &Store, b: &str) -> Vec<Annotation> {
    s.board(b).expect("un tableau").annotations.clone()
}

/// **Son cas, dans les deux sens de la flèche** : il entre, l'étirée l'entoure et pousse le voisin, un seul `Ctrl+Z` rend tout.
#[test]
fn bug_359_le_texte_du_bord_entre_dans_l_etiree() {
    for (de, vers) in [("bord", "dedans"), ("dedans", "bord")] {
        let (mut s, b) = son_cas(MembraneMode::Stretched);
        let avant = tout(&s, &b);
        assert_eq!(relier(&mut s, &b, de, vers).as_deref(), Some("bord"));
        assert_eq!(chez(&s, &b, "bord").as_deref(), Some("m"));
        let (m, bord, voisin) = (
            boite(&s, &b, "m"),
            boite(&s, &b, "bord"),
            boite(&s, &b, "voisin"),
        );
        assert_eq!(
            bord,
            Rect::new(560.0, 200.0, 300.0, 50.0),
            "sa place était libre : il y reste"
        );
        assert!(m.contains_rect(bord), "{m:?} {bord:?}");
        assert!(
            !m.overlaps(voisin),
            "le voisin est poussé : {m:?} {voisin:?}"
        );
        assert_eq!(chez(&s, &b, "voisin"), None);
        s.undo();
        assert_eq!(tout(&s, &b), avant, "un seul Ctrl+Z, la flèche comprise");
    }
}

/// **La minimisée garde son cadre** : il entre à l'échelle du dedans, et se voit dans elle.
#[test]
fn bug_359_la_minimisee_garde_son_cadre() {
    let (mut s, b) = son_cas(MembraneMode::Minimized);
    let cadre = boite(&s, &b, "m");
    let voisin = boite(&s, &b, "voisin");
    assert_eq!(
        relier(&mut s, &b, "bord", "dedans").as_deref(),
        Some("bord")
    );
    assert_eq!(chez(&s, &b, "bord").as_deref(), Some("m"));
    assert_eq!(boite(&s, &b, "m"), cadre);
    assert_eq!(boite(&s, &b, "voisin"), voisin);
    let vue = s.boite_vue(&b, "bord").expect("il se voit");
    assert!(cadre.contains_rect(vue), "{cadre:?} {vue:?}");
}

/// **Une place prise dedans** : il va à côté, il ne la recouvre pas.
#[test]
fn bug_359_il_ne_recouvre_personne_dedans() {
    let (mut s, b) = son_cas(MembraneMode::Stretched);
    s.project.boards[0].annotations.push(texte(
        "pris",
        Rect::new(500.0, 210.0, 90.0, 50.0),
        Some("m"),
    ));
    relier(&mut s, &b, "bord", "dedans").expect("il entre");
    assert!(!boite(&s, &b, "bord").overlaps(boite(&s, &b, "pris")));
}

/// **Une membrane du bord entre avec ce qu'elle porte** ; plus grande que l'autre, elle n'y entre pas.
#[test]
fn bug_359_une_membrane_entre_avec_son_contenu() {
    for (largeur, entre) in [(300.0, true), (900.0, false)] {
        let (mut s, b) = son_cas(MembraneMode::Stretched);
        let r = Rect::new(580.0, 20.0, largeur, 300.0);
        s.project.boards[0].annotations.extend([
            membrane("n", r, MembraneMode::Classic, None),
            texte("porte", Rect::new(640.0, 80.0, 200.0, 50.0), Some("n")),
        ]);
        let ecart = |s: &Store| boite(s, &b, "porte").left - boite(s, &b, "n").left;
        let avant = ecart(&s);
        assert_eq!(
            relier(&mut s, &b, "n", "dedans").is_some(),
            entre,
            "{largeur}"
        );
        assert_eq!(chez(&s, &b, "porte").as_deref(), Some("n"));
        assert_eq!(ecart(&s), avant, "son contenu la suit");
    }
}

/// **Rien ne bouge** : loin du bord ; déjà rangé ailleurs ; relié à un nœud qui n'est pas dedans ; une flèche au bout libre.
#[test]
fn bug_359_les_refus() {
    let (depart, b) = son_cas(MembraneMode::Stretched);
    let mut loin = depart.clone();
    let mut range = depart.clone();
    range.project.boards[0].annotations.extend([membrane(
        "autre",
        Rect::new(500.0, 150.0, 900.0, 300.0),
        MembraneMode::Classic,
        None,
    )]);
    for a in &mut range.project.boards[0].annotations {
        if a.id() == "bord" {
            a.set_membrane_id(Some("autre".into()));
        }
    }
    let mut deux_dehors = depart.clone();
    for (s, de, vers) in [
        (&mut loin, "voisin", "dedans"),
        (&mut range, "bord", "dedans"),
        (&mut deux_dehors, "bord", "voisin"),
    ] {
        let avant = tout(s, &b);
        assert_eq!(relier(s, &b, de, vers), None, "{de} → {vers}");
        assert_eq!(tout(s, &b)[..avant.len()], avant[..], "{de} → {vers}");
    }
}

/// **Une photo verrouillée reste où elle est** ; déverrouillée, elle entre.
#[test]
fn bug_359_une_photo_verrouillee_n_entre_pas() {
    for verrou in [true, false] {
        let (mut s, b) = son_cas(MembraneMode::Stretched);
        let mut p = crate::types::BoardImage::new("photo", 620.0, 330.0, 200.0, 100.0);
        p.locked = verrou;
        s.project.boards[0].images.push(p);
        assert_eq!(relier(&mut s, &b, "photo", "dedans").is_some(), !verrou);
        let photo = s.image(&b, "photo").expect("la photo");
        assert_eq!(photo.membrane_id.is_some(), !verrou);
    }
}

/// **À n'importe quelle profondeur, et sans jamais changer d'étage** : au hasard, seul le nœud du bord change de membrane, il
/// entre dans celle qu'il touche, et n'y recouvre personne.
#[test]
fn bug_359_au_hasard() {
    let mut entres = 0;
    for graine in 0..400 {
        let mut h = Hasard::de(graine);
        let (mut s, b) = son_cas(MembraneMode::Stretched);
        let mut au = |a: f64, b: f64| a + h.reel() * (b - a);
        let interieur = Rect::new(40.0, 150.0, 250.0, 200.0);
        s.project.boards[0].annotations.extend([
            membrane("petite", interieur, MembraneMode::Classic, Some("m")),
            texte(
                "profond",
                Rect::new(80.0, 200.0, 120.0, 50.0),
                Some("petite"),
            ),
            texte(
                "x",
                Rect::new(au(-200.0, 700.0), au(-100.0, 450.0), au(60.0, 300.0), 50.0),
                None,
            ),
        ]);
        let touche = boite(&s, &b, "x").overlaps(boite(&s, &b, "m"));
        let avant = tout(&s, &b);
        let entre = relier(&mut s, &b, "profond", "x");
        assert_eq!(entre.is_some(), touche, "graine {graine}");
        for a in &avant {
            let voulu = match a.id() == "x" && touche {
                true => Some("m"),
                false => a.membrane_id(),
            };
            assert_eq!(
                chez(&s, &b, a.id()).as_deref(),
                voulu,
                "graine {graine} : {}",
                a.id()
            );
        }
        if touche {
            entres += 1;
            let x = boite(&s, &b, "x");
            assert!(boite(&s, &b, "m").contains_rect(x), "graine {graine}");
            for autre in ["dedans", "petite"] {
                assert!(
                    !x.overlaps(boite(&s, &b, autre)),
                    "graine {graine} : {autre}"
                );
            }
        }
    }
    assert!(
        entres > 100 && entres < 400,
        "le cas n'est pas exercé : {entres}"
    );
}
