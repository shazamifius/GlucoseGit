use super::super::ECART;
use super::{sens_de_lecture, Maison, Obstacle, Place, Terrain, PARTOUT};
use crate::geometry::Rect;
use crate::hasard::Hasard;
use crate::store::Store;
use crate::types::Annotation;

/// Un tableau neuf, ces nœuds posés dans l'ordre.
fn un_tableau(noeuds: Vec<Annotation>) -> (Store, String) {
    let mut store = Store::new("place");
    let board = store.project.active_board_id.clone();
    for n in noeuds {
        store.add_annotation(&board, n);
    }
    (store, board)
}

fn boite(store: &Store, board: &str, id: &str) -> Rect {
    store.boite_d_un_noeud(board, id).expect("le nœud")
}

fn place(store: &Store, board: &str, voulue: Rect, maison: Maison<'_>) -> Place {
    store
        .place_libre(board, voulue, maison, &["neuf"])
        .expect("une place")
}

/// **Libre, la place demandée reste la sienne.**
#[test]
fn place_libre_la_place_demandee_reste() {
    let (store, board) = un_tableau(vec![Annotation::text("v", 0.0, 0.0, "un voisin")]);
    let v = boite(&store, &board, "v");
    let voulue = Rect::new(v.right() + 200.0, v.top, 240.0, 100.0);
    let p = place(&store, &board, voulue, Maison::OuIlTombe);
    assert_eq!((p.x, p.y, p.libre), (voulue.left, voulue.top, true));
}

/// **Sur un voisin, elle glisse au plus près** : il dépasse de 10 à droite, elle passe juste
/// derrière lui plutôt que devant, dessous ou dessus — et ne le chevauche plus.
#[test]
fn place_libre_sur_un_voisin_glisse_au_plus_pres() {
    let (store, board) = un_tableau(vec![Annotation::text("v", 0.0, 0.0, "un voisin")]);
    let v = boite(&store, &board, "v");
    let voulue = Rect::new(v.right() - 10.0, v.top, 240.0, 100.0);
    let p = place(&store, &board, voulue, Maison::OuIlTombe);
    assert_eq!((p.x, p.y, p.libre), (v.right() + ECART, v.top, true));
}

/// **À cheval sur une membrane, il en sort** ; tout entier dedans, il y reste : elle devient la
/// sienne, comme sous la main qui lâche.
#[test]
fn place_libre_a_cheval_sur_une_membrane_il_en_sort() {
    let m = Annotation::membrane("m", 0.0, 0.0, 1000.0, 1000.0);
    let (store, board) = un_tableau(vec![m]);
    let a_cheval = Rect::new(950.0, 100.0, 240.0, 100.0);
    let p = place(&store, &board, a_cheval, Maison::OuIlTombe);
    assert_eq!((p.x, p.y, p.libre), (1000.0 + ECART, 100.0, true));
    let dedans = Rect::new(500.0, 100.0, 240.0, 100.0);
    let p = place(&store, &board, dedans, Maison::OuIlTombe);
    assert_eq!((p.x, p.y, p.libre), (500.0, 100.0, true));
}

/// **Une membrane qui n'est pas la sienne ne le contient pas** : posé « dans » une autre, ou
/// hors de toute membrane, il sort de celle où il tomberait — sinon l'œil le verrait dedans et
/// l'IA ailleurs (l'appartenance contredite du contrôleur).
#[test]
fn place_libre_une_membrane_etrangere_ne_le_contient_pas() {
    let ailleurs = Annotation::membrane("ailleurs", 0.0, 0.0, 1000.0, 1000.0);
    let sienne = Annotation::membrane("sienne", 3000.0, 0.0, 1000.0, 1000.0);
    let (store, board) = un_tableau(vec![ailleurs, sienne]);
    let dedans = Rect::new(500.0, 100.0, 240.0, 100.0);
    for maison in [Maison::Dite("sienne"), Maison::Aucune] {
        let p = place(&store, &board, dedans, maison);
        let r = Rect::new(p.x, p.y, 240.0, 100.0);
        assert!(
            p.libre && !r.overlaps(boite(&store, &board, "ailleurs")),
            "{maison:?} {p:?}"
        );
    }
    // Sa propre membrane ne gêne jamais : elle grandira pour lui.
    let chez_elle = Rect::new(3500.0, 100.0, 240.0, 100.0);
    let p = place(&store, &board, chez_elle, Maison::Dite("sienne"));
    assert_eq!((p.x, p.y, p.libre), (3500.0, 100.0, true));
}

/// **Sa membrane ne grandit pas sur un voisin** : si elle le toucherait, la place n'est pas
/// libre, et il recule d'autant (🐞 39 : avant, les quatre lignes droites barrées, il restait là).
#[test]
fn place_libre_sa_membrane_ne_grandit_pas_sur_un_voisin() {
    let m = Annotation::membrane("m", 0.0, 0.0, 500.0, 500.0);
    let (store, board) = un_tableau(vec![m, Annotation::text("v", 700.0, 0.0, "un voisin")]);
    // Le cadre grandi va jusqu'au bord droit de la place, plus l'écart.
    let tient = Rect::new(
        450.0,
        100.0,
        700.0 - crate::membrane_space::MARGE_DE_MEMBRANE - 450.0 - 1.0,
        100.0,
    );
    assert!(place(&store, &board, tient, Maison::Dite("m")).libre);
    let deborde = Rect::new(
        450.0,
        100.0,
        700.0 - crate::membrane_space::MARGE_DE_MEMBRANE - 450.0 + 1.0,
        100.0,
    );
    let p = place(&store, &board, deborde, Maison::Dite("m"));
    assert_eq!((p.x, p.y, p.libre), (449.0, 100.0, true));
}

/// **Déplacer une membrane : ce qu'elle emporte ne la gêne pas**, ce qui reste, si.
#[test]
fn place_libre_deplacer_une_membrane_avec_son_contenu() {
    let m = Annotation::membrane("m", 0.0, 0.0, 1000.0, 1000.0);
    let (mut store, board) = un_tableau(vec![m, Annotation::text("a", 100.0, 100.0, "dedans")]);
    assert_eq!(
        store
            .project
            .annotation(&board, "a")
            .and_then(Annotation::membrane_id),
        Some("m")
    );
    let p = store
        .geste_d_agent(|s| s.deplacer_pour_un_agent(&board, "m", (50.0, 50.0)))
        .expect("déplacée");
    assert_eq!((p.x, p.y, p.libre), (50.0, 50.0, true));
    store.add_annotation(&board, Annotation::text("v", 1100.0, 100.0, "un voisin"));
    let v = boite(&store, &board, "v");
    let p = store
        .geste_d_agent(|s| s.deplacer_pour_un_agent(&board, "m", (200.0, 50.0)))
        .expect("déplacée");
    // La boîte vraie, pas seulement ce que la réponse dit.
    let r = boite(&store, &board, "m");
    assert_eq!((r.left, r.top), (p.x, p.y));
    assert!(p.libre && !r.overlaps(v), "{r:?} chevauche {v:?}");
}

/// **La plus proche, même en biais** (🐞 39) : les quatre lignes droites sont barrées jusqu'au
/// bord de la membrane, mais les quatre coins sont libres. Il va dans le coin voisin — pas à un
/// millier d'unités, hors de la membrane, au bout d'une ligne droite.
#[test]
fn place_libre_en_biais_plutot_qu_au_bout_d_une_ligne() {
    let m = |id, x, y, l, h| Annotation::membrane(id, x, y, l, h);
    let (store, board) = un_tableau(vec![
        m("m", 0.0, 0.0, 2000.0, 2000.0),
        m("barre", 20.0, 900.0, 1960.0, 200.0),
        m("haut", 900.0, 20.0, 200.0, 860.0),
        m("bas", 900.0, 1120.0, 200.0, 860.0),
    ]);
    let voulue = Rect::new(860.0, 880.0, 240.0, 100.0);
    let p = place(&store, &board, voulue, Maison::Dite("m"));
    let attendue = (900.0 - ECART - 240.0, 900.0 - ECART - 100.0, true);
    assert_eq!((p.x, p.y, p.libre), attendue);
}

/// **À cheval sur le bord, plus près du dedans : il entre, à la marge** (fiche 315) — jamais contre
/// le trait, la même loi que la main qui lâche.
#[test]
fn place_libre_a_cheval_plus_pres_du_dedans_il_entre_a_la_marge() {
    let m = Annotation::membrane("m", 0.0, 0.0, 1000.0, 1000.0);
    let (store, board) = un_tableau(vec![m]);
    let a_cheval = Rect::new(-50.0, 100.0, 240.0, 100.0);
    let p = place(&store, &board, a_cheval, Maison::OuIlTombe);
    let marge = crate::membrane_space::MARGE_DE_MEMBRANE;
    assert_eq!((p.x, p.y, p.libre), (marge, 100.0, true));
}

/// **🐞 39, une seule recherche, et l'égalité tranchée comme avant** : posée pile sur un voisin de
/// sa taille, elle est aussi près à droite, dessous, à gauche et au-dessus — elle va à droite,
/// l'ordre de lecture ; puis, le côté droit pris, dessous.
#[test]
fn place_libre_a_egalite_l_ordre_de_lecture() {
    let (store, board) = un_tableau(vec![Annotation::membrane("v", 0.0, 0.0, 100.0, 100.0)]);
    let v = boite(&store, &board, "v");
    let p = place(&store, &board, v, Maison::Aucune);
    assert_eq!((p.x, p.y, p.libre), (v.right() + ECART, v.top, true));
    let (store, board) = un_tableau(vec![
        Annotation::membrane("v", 0.0, 0.0, 100.0, 100.0),
        Annotation::membrane("d", 100.0 + ECART, -50.0, 100.0, 200.0),
    ]);
    let p = place(&store, &board, v, Maison::Aucune);
    assert_eq!((p.x, p.y, p.libre), (v.left, v.bottom() + ECART, true));
}

/// La même recherche, sans rien épargner : tous les appuis rangés d'avance, tous les croisements essayés.
fn plus_pres_en_essayant_tout(t: &Terrain, voulue: Rect) -> Option<Rect> {
    let ranges = |mut places: Vec<f64>, depart: f64| {
        places.sort_by(|a, b| (a - depart).abs().total_cmp(&(b - depart).abs()));
        places.dedup();
        places
    };
    let xs = t.appuis((voulue.left, None), voulue.width, |o| {
        (o.boite.left, o.boite.right())
    });
    let ys = t.appuis((voulue.top, None), voulue.height, |o| {
        (o.boite.top, o.boite.bottom())
    });
    let (xs, ys) = (
        ranges(xs.places, voulue.left),
        ranges(ys.places, voulue.top),
    );
    let croisements = xs.iter().flat_map(|&x| ys.iter().map(move |&y| (x, y)));
    croisements
        .map(|(x, y)| {
            let (dx, dy) = (x - voulue.left, y - voulue.top);
            let r = Rect::new(x, y, voulue.width, voulue.height);
            (dx.abs() + dy.abs(), sens_de_lecture(dx, dy), r)
        })
        .filter(|(_, _, r)| t.libre(*r))
        // `min_by` garde le premier des égaux.
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|t| t.2)
}

/// **🐞 340 : chercher moins ne change pas la place trouvée.** Mille terrains au hasard, sur une grille grossière pour que
/// les égalités abondent : la recherche qui s'arrête tôt rend la place de celle qui essaie tout.
#[test]
fn bug_340_la_place_est_celle_qu_on_trouve_en_essayant_tout() {
    let mut h = Hasard::de(340);
    let (mut deplacees, mut sans_place) = (0, 0);
    for partie in 0..1_000 {
        let boite = |h: &mut Hasard, cote: usize| {
            let mut n = |de: usize| h.sous(de) as f64 * 20.0;
            Rect::new(n(20), n(20), 20.0 + n(cote), 20.0 + n(cote))
        };
        let obstacles = (0..h.sous(14))
            .map(|_| {
                let membrane = h.sous(3) == 0;
                let boite = boite(&mut h, if membrane { 16 } else { 6 });
                Obstacle {
                    boite,
                    cadre: boite,
                    membrane,
                    deja: 0.0,
                }
            })
            .collect();
        let chaine = match h.sous(3) {
            0 => vec![
                Rect::new(0.0, 0.0, 200.0, 200.0),
                Rect::new(-40.0, -40.0, 400.0, 400.0),
            ],
            _ => Vec::new(),
        };
        let accueille = chaine.is_empty() && h.sous(2) == 0;
        let t = Terrain {
            obstacles,
            chaine,
            accueille,
            coin: PARTOUT,
            ici: None,
            debord: None,
        };
        let voulue = boite(&mut h, 6);
        let trouvee = t.plus_pres(voulue);
        assert_eq!(
            trouvee,
            plus_pres_en_essayant_tout(&t, voulue),
            "partie {partie}"
        );
        deplacees += usize::from(trouvee.is_some_and(|r| r != voulue));
        sans_place += usize::from(trouvee.is_none());
    }
    assert!(
        deplacees > 300,
        "le hasard ne pousse presque rien : {deplacees}, {sans_place} sans place"
    );
}
