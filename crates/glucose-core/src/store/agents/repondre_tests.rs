use super::super::{Refus, ECART};
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::Annotation;

/// Une note « n » en (0, 0), seule sur son tableau ; sa boîte.
fn une_note() -> (Store, String, crate::geometry::Rect) {
    let mut store = Store::new("repondre");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("n", 0.0, 0.0, "ma note"));
    let t = store
        .project
        .annotation(&board, "n")
        .expect("la note")
        .bounds();
    (store, board, t)
}

/// **Seule, la réponse se pose à droite de la note**, à son sommet.
#[test]
fn mcp_repondre_seule_a_droite_de_la_note() {
    let (store, board, t) = une_note();
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!((p.x, p.y), (t.right() + ECART, t.top));
}

/// **Un voisin à droite : elle passe dessous**, plus près que derrière lui ; et rien ne chevauche.
#[test]
fn mcp_repondre_un_voisin_a_droite_la_fait_passer_dessous() {
    let (mut store, board, t) = une_note();
    let large = Annotation::text("v", t.right() + ECART, t.top, "un voisin");
    store.add_annotation(&board, large);
    let v = store
        .project
        .annotation(&board, "v")
        .expect("le voisin")
        .bounds();
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    let r = crate::geometry::Rect::new(p.x, p.y, 240.0, 100.0);
    assert!(!r.overlaps(v) && !r.overlaps(t), "{r:?} chevauche");
    // Les deux voies : derrière le voisin, ou sous la note ; la plus proche gagne.
    let derriere = v.right() + ECART - t.right();
    let dessous = t.bottom() + ECART - t.bottom();
    assert_eq!(
        dessous < derriere,
        (p.x, p.y) == (t.left, t.bottom() + ECART),
        "{p:?}"
    );
}

/// **Dans une membrane, la réponse y entre** : la membrane n'est pas un obstacle, et la place le
/// dit.
#[test]
fn mcp_repondre_dans_la_membrane_de_la_note() {
    let mut store = Store::new("repondre");
    let board = store.project.active_board_id.clone();
    let m = Annotation::membrane("m", -100.0, -100.0, 2000.0, 1500.0);
    store.add_annotation(&board, m);
    store.add_annotation(&board, Annotation::text("n", 0.0, 0.0, "ma note"));
    let t = store
        .project
        .annotation(&board, "n")
        .expect("la note")
        .bounds();
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!((p.x, p.y), (t.right() + ECART, t.top));
    assert_eq!(p.membrane.as_deref(), Some("m"));
}

/// Répondre à un nœud qui n'existe pas le dit.
#[test]
fn mcp_repondre_a_un_inconnu_le_dit() {
    let (store, board, _) = une_note();
    assert!(matches!(
        store.place_pour_une_reponse(&board, "personne", (240.0, 100.0)),
        Err(Refus::NoeudInconnu(_))
    ));
}

/// **Le 27/11** : à droite de sa note, une membrane de 6 000 de large ; dessous et à gauche, des
/// voisins ; au-dessus, le vide. À droite et dessous seulement, la réponse tombait à des milliers
/// d'unités ; elle se pose juste au-dessus, et rien ne chevauche.
#[test]
fn mcp_repondre_le_vide_au_dessus_plutot_que_loin() {
    let (mut store, board, t) = une_note();
    let m = Annotation::membrane("loin", t.right() + ECART, t.top - 50.0, 6000.0, 4000.0);
    store.add_annotation(&board, m);
    store.add_annotation(
        &board,
        Annotation::text("dessous", t.left, t.bottom() + ECART, "un voisin"),
    );
    store.add_annotation(
        &board,
        Annotation::text("gauche", t.left - 300.0, t.top, "un voisin"),
    );
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!(
        (p.x, p.y),
        (t.left, t.top - ECART - 100.0),
        "juste au-dessus"
    );
    let r = crate::geometry::Rect::new(p.x, p.y, 240.0, 100.0);
    for d in store.decrire_pour_un_agent(&board).expect("le tableau") {
        assert!(!r.overlaps(d.boite), "{r:?} chevauche {}", d.id);
    }
}

/// **À gauche, quand c'est le plus près** : un voisin à droite, un autre dessous, la gauche libre.
#[test]
fn mcp_repondre_a_gauche_quand_droite_et_dessous_sont_pris() {
    let (mut store, board, t) = une_note();
    store.add_annotation(
        &board,
        Annotation::text("droite", t.right() + ECART, t.top, "un voisin"),
    );
    store.add_annotation(
        &board,
        Annotation::text("dessous", t.left, t.bottom() + ECART, "un voisin"),
    );
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!((p.x, p.y), (t.left - ECART - 240.0, t.top));
}

/// **À gauche, elle glisse derrière son voisin** : à droite, dessous et au-dessus, de grandes
/// membranes ; à gauche, un voisin collé — la réponse passe derrière lui, sans le chevaucher.
#[test]
fn mcp_repondre_a_gauche_glisse_derriere_son_voisin() {
    let (mut store, board, t) = une_note();
    let mur = |id: &str, x: f64, y: f64| Annotation::membrane(id, x, y, 8000.0, 8000.0);
    store.add_annotation(&board, mur("droite", t.right() + ECART, t.top - 4000.0));
    // Dessous et au-dessus, à partir du bord gauche de la note : la voie de gauche reste ouverte.
    store.add_annotation(&board, mur("dessous", t.left, t.bottom() + ECART));
    store.add_annotation(&board, mur("dessus", t.left, t.top - ECART - 8000.0));
    store.add_annotation(
        &board,
        Annotation::text("voisin", t.left - ECART - 100.0, t.top, "v"),
    );
    let v = store
        .project
        .annotation(&board, "voisin")
        .expect("le voisin")
        .bounds();
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!(
        (p.x, p.y),
        (v.left - ECART - 240.0, t.top),
        "derrière le voisin"
    );
}

/// La membrane « a » autour de la note « n », un voisin sous la note, et trois membranes posées
/// **dans la marge** que « a » prendrait en grandissant pour une réponse à droite, à gauche ou
/// au-dessus — hors de la réponse elle-même. Avec `enveloppe`, « a » est dans une membrane « p »,
/// et la voisine de droite est hors de « p », dans la seule marge que « p » prendrait en grandissant.
fn entre_ses_voisines(enveloppe: bool) -> (Store, String, Rect, Rect) {
    use crate::membrane_space::MARGE_DE_MEMBRANE as TITRE;
    let mut store = Store::new("repondre");
    let board = store.project.active_board_id.clone();
    store.add_annotation(
        &board,
        Annotation::membrane("a", -50.0, -60.0, 400.0, 300.0),
    );
    store.add_annotation(&board, Annotation::text("n", 0.0, 0.0, "ma note"));
    let t = store
        .project
        .annotation(&board, "n")
        .expect("la note")
        .bounds();
    let v = Annotation::text("voisin", 0.0, t.bottom() + ECART, "un voisin");
    store.add_annotation(&board, v);
    let v = store
        .project
        .annotation(&board, "voisin")
        .expect("le voisin")
        .bounds();
    let (l, h) = (240.0, 100.0);
    let droite = t.right() + ECART + l; // le bord droit d'une réponse à droite
    let gauche = t.left - ECART - l;
    let haut = t.top - ECART - h;
    let x_droite = if enveloppe {
        droite + 1.5 * ECART
    } else {
        droite + ECART / 2.0
    };
    store.add_annotation(
        &board,
        Annotation::membrane("droite", x_droite, -60.0, 400.0, 400.0),
    );
    let x_gauche = gauche - ECART / 2.0 - 400.0;
    store.add_annotation(
        &board,
        Annotation::membrane("gauche", x_gauche, -60.0, 400.0, 400.0),
    );
    let y_dessus = haut - TITRE / 2.0 - 400.0;
    store.add_annotation(
        &board,
        Annotation::membrane("dessus", -50.0, y_dessus, 400.0, 400.0),
    );
    if enveloppe {
        // « p » contient « a », « gauche » et « dessus » ; son bord droit, un écart après « a ».
        let (gauche_p, haut_p) = (x_gauche - ECART, y_dessus - TITRE);
        let p = Rect::new(
            gauche_p,
            haut_p,
            350.0 + ECART - gauche_p,
            240.0 + ECART - haut_p,
        );
        store.add_annotation(
            &board,
            Annotation::membrane("p", p.left, p.top, p.width, p.height),
        );
        for id in ["a", "gauche", "dessus"] {
            store.update_annotation(&board, id, |a| a.set_membrane_id(Some("p".into())));
        }
    }
    (store, board, t, v)
}

/// **Sa membrane ne déborde pas sur ses voisines** (le 27/11, « 29 · post-it » a grandi sur
/// « 30 ») : la réponse à droite serait la plus proche, mais « a », en grandissant, recouvrirait
/// sa voisine ; de même à gauche et au-dessus. Elle va dessous, derrière le voisin.
#[test]
fn mcp_repondre_sa_membrane_ne_deborde_pas_sur_ses_voisines() {
    let (mut store, board, t, v) = entre_ses_voisines(false);
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!(
        (p.x, p.y),
        (t.left, v.bottom() + ECART),
        "dessous, derrière le voisin"
    );
    assert_eq!(p.membrane.as_deref(), Some("a"));
    // Et en vrai : posée, sa membrane grandie ne touche aucune voisine.
    let r = Rect::new(p.x, p.y, 240.0, 100.0);
    store
        .agrandir_la_membrane_pour(&board, "a", r)
        .expect("elle grandit");
    let a = store.boite_d_un_noeud(&board, "a").expect("la membrane");
    for id in ["droite", "gauche", "dessus"] {
        let o = store.boite_d_un_noeud(&board, id).expect("une voisine");
        assert!(!a.overlaps(o), "{a:?} recouvre {id}");
    }
}

/// **Les membranes qui l'entourent non plus** : « a » grandirait sans toucher la voisine de
/// droite, mais « p », qui grandit à son tour, la recouvrirait.
#[test]
fn mcp_repondre_ses_membranes_englobantes_ne_debordent_pas() {
    let (store, board, t, v) = entre_ses_voisines(true);
    let p = store
        .place_pour_une_reponse(&board, "n", (240.0, 100.0))
        .expect("une place");
    assert_eq!(
        (p.x, p.y),
        (t.left, v.bottom() + ECART),
        "dessous, derrière le voisin"
    );
}

/// **Du côté montré, et de lui seul** (fiche 676) : face au milieu du côté ; un voisin pousse plus loin, jamais ailleurs.
#[test]
fn plus_676_la_place_reste_du_cote_montre() {
    use crate::plus::Cote;
    let taille = (240.0, 100.0);
    for cote in Cote::TOUS {
        let (mut store, board, t) = une_note();
        let place = |s: &Store| {
            let p = s.place_de_ce_cote(&board, "n", taille, cote);
            let p = p.expect("une place");
            Rect::new(p.x, p.y, taille.0, taille.1)
        };
        let seule = place(&store);
        let (x, y) = cote.poser(cote.au_large(cote.milieu(t), ECART), taille);
        assert_eq!((seule.left, seule.top), (x, y), "{cote:?}");
        let c = seule.center();
        let voisin = crate::types::BoardImage::new("v", c.x, c.y, 300.0, 300.0);
        store.add_image(&board, voisin);
        let v = store.image(&board, "v").expect("le voisin").rect();
        let poussee = place(&store);
        let au_dela = match cote {
            Cote::Droite => poussee.left >= v.right(),
            Cote::Dessous => poussee.top >= v.bottom(),
            Cote::Gauche => poussee.right() <= v.left,
            Cote::Dessus => poussee.bottom() <= v.top,
        };
        assert!(au_dela, "{cote:?} : {poussee:?} contre {v:?}");
    }
}
