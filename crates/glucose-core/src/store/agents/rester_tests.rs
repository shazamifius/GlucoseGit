//! DEPLACER-4 : redire sa place à un nœud ne bouge personne ; une hauteur seule ne monte pas le haut.

use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

fn membrane(id: &str, r: Rect, chez: Option<&str>) -> Annotation {
    let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some(format!("le titre de {id}"));
    }
    m.set_membrane_id(chez.map(str::to_string));
    m
}

fn texte(id: &str, r: Rect, chez: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, r.left, r.top, "un mot");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    t.set_membrane_id(chez.map(str::to_string));
    t
}

/// Le tableau du 26/12, en petit : une grande membrane, dont le titre monte sur celle du dessus, dans une mère trop serrée pour
/// le titre de la première.
fn tableau() -> (Store, String) {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = vec![
        membrane("mere", r(0.0, 0.0, 4541.0, 13_388.0), None),
        membrane("dessus", r(53.0, 159.0, 4408.0, 2600.0), Some("mere")),
        membrane("grande", r(53.0, 2940.0, 4407.0, 10_396.0), Some("mere")),
        texte("dedans", r(200.0, 3100.0, 600.0, 8000.0), Some("grande")),
        texte("voisine", r(100.0, -250.0, 600.0, 200.0), None),
    ];
    (s, b)
}

fn boites(s: &Store, b: &str) -> Vec<(String, Rect)> {
    let ids = ["mere", "dessus", "grande", "dedans", "voisine"];
    ids.map(|id| (id.to_string(), s.boite_d_un_noeud(b, id).expect("là")))
        .to_vec()
}

/// **Une IA redit la place de chacun** : rien ne bouge, et rien n'entre dans l'histoire. Une place arrondie vaut la même.
#[test]
fn rester_596_redire_les_places_ne_bouge_personne() {
    for arrondi in [0.0, 0.3] {
        let (mut s, b) = tableau();
        let avant = s.project.clone();
        for (id, r) in boites(&s, &b) {
            let ou = (r.left + arrondi, r.top);
            let fait = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, &id, ou));
            assert!(fait.expect("dit").libre, "{id}");
            assert_eq!(s.project, avant, "{id}");
        }
    }
}

/// **La hauteur seule d'une mère trop serrée** : son bord du haut reste, celui du bas descend ; rétrécie, elle tient encore son
/// contenu.
#[test]
fn rester_596_une_hauteur_seule_ne_monte_pas_le_haut() {
    let (s, b) = tableau();
    let plus = Rect::new(0.0, 0.0, 4541.0, 14_000.0);
    assert_eq!(s.cadre_tenu_sur_place(&b, "mere", plus), Ok(plus));
    assert!(
        s.cadre_tenu(&b, "mere", plus).expect("un cadre").top < 0.0,
        "la loi entière la monterait"
    );
    let moins = Rect::new(0.0, 0.0, 4541.0, 5000.0);
    let tenu = s.cadre_tenu_sur_place(&b, "mere", moins).expect("un cadre");
    assert_eq!((tenu.top, tenu.bottom()), (0.0, 2940.0 + 10_396.0 + 32.0));
}

/// **Redire sa place à un nœud qui n'a plus de maison l'y remet** : posé sur une minimisée sans lui appartenir, il y entre, à
/// côté de ce qu'elle porte déjà.
#[test]
fn rester_596_redire_sa_place_le_remet_chez_lui() {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    let mut pleine = membrane("pleine", r(783.0, 659.0, 326.0, 329.0), None);
    if let Annotation::Membrane { mode, .. } = &mut pleine {
        *mode = MembraneMode::Minimized;
    }
    s.project.boards[0].annotations = vec![
        pleine,
        texte("dedans", r(659.0, 749.0, 322.0, 234.0), Some("pleine")),
        texte("perdu", r(810.0, 720.0, 276.0, 210.0), None),
    ];
    let la = s.boite_d_un_noeud(&b, "perdu").expect("là");
    s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "perdu", (la.left, la.top)))
        .expect("dit");
    let chez = s
        .project
        .annotation(&b, "perdu")
        .and_then(|a| a.membrane_id());
    assert_eq!(chez, Some("pleine"));
    let ici = |id: &str| s.boite_d_un_noeud(&b, id).expect("là");
    assert!(!ici("perdu").overlaps(ici("dedans")), "{:?}", ici("perdu"));
}

/// **Un petit pas** (DEPLACER-5) : la grande va où on le dit tant qu'elle ne recouvre pas davantage la voisine ; vers elle, elle
/// reste où elle est, et la réponse le dit. Jamais envoyée au loin. La première, dont le titre sort de la marge, pareil.
#[test]
fn rester_596_un_petit_pas_n_envoie_pas_au_loin() {
    for id in ["grande", "dessus"] {
        for dy in [5.0, 100.0, 300.0, -5.0, -200.0] {
            let (mut s, b) = tableau();
            // La mère a la place de les laisser bouger.
            s.update_annotation(&b, "mere", |a| {
                if let Annotation::Membrane { height, .. } = a {
                    *height += 1000.0;
                }
            });
            let (la, autres) = (s.boite_d_un_noeud(&b, id).expect("là"), boites(&s, &b));
            let ou = (la.left, la.top + dy);
            let dit = s
                .geste_d_agent(|s| s.deplacer_pour_un_agent(&b, id, ou))
                .expect("dit");
            let ici = s.boite_d_un_noeud(&b, id).expect("là");
            assert_eq!((dit.x, dit.y, dit.libre), (ici.left, ici.top, true));
            // La grande s'éloigne de sa voisine en descendant. Celle du dessus est tenue des deux côtés.
            let voulu = if id == "grande" && dy > 0.0 {
                ou.1
            } else {
                la.top
            };
            assert_eq!((ici.left, ici.top), (la.left, voulu), "{id} {dy}");
            let suit = |autre: &str| autre == id || (id == "grande" && autre == "dedans");
            for (autre, r) in autres.iter().filter(|(a, _)| !suit(a)) {
                assert_eq!(s.boite_d_un_noeud(&b, autre), Ok(*r), "{id} {dy} : {autre}");
            }
        }
    }
}

/// **« Davantage » se compte voisin par voisin** : moins sur l'un ne paie pas plus sur l'autre.
#[test]
fn rester_596_moins_sur_l_un_ne_paie_pas_l_autre() {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = vec![
        texte("t", r(0.0, 0.0, 400.0, 100.0), None),
        texte("gauche", r(-300.0, 0.0, 400.0, 100.0), None),
        texte("droite", r(380.0, 0.0, 400.0, 100.0), None),
    ];
    s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "t", (50.0, 0.0)))
        .expect("dit");
    let ici = s.boite_d_un_noeud(&b, "t").expect("là");
    assert_eq!(
        (ici.left, ici.top),
        (0.0, 0.0),
        "elle recouvrirait davantage la droite"
    );
}

/// **Ce qu'il couvrait dehors ne compte pas dedans** : posé sur une minimisée, un nœud y entre sans recouvrir ce qu'elle porte,
/// d'où qu'il vienne et où qu'on le dise.
#[test]
fn rester_596_entrer_dans_une_minimisee_ne_recouvre_rien() {
    let r = Rect::new;
    let mut entres = 0;
    for pas in 0..40 {
        let mut s = Store::new("596");
        let b = s.project.active_board_id.clone();
        let mut m = membrane("m", r(0.0, 0.0, 1000.0, 1000.0), None);
        if let Annotation::Membrane { mode, .. } = &mut m {
            *mode = MembraneMode::Minimized;
        }
        s.project.boards[0].annotations = vec![
            m,
            texte("dedans", r(100.0, 100.0, 300.0, 300.0), Some("m")),
            texte("dehors", r(50.0, 50.0, 300.0, 300.0), None),
        ];
        let ou = (50.0 + 15.0 * f64::from(pas), 100.0);
        s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "dehors", ou))
            .expect("dit");
        let ici = |id: &str| s.boite_d_un_noeud(&b, id).expect("là");
        let chez = (s.project.annotation(&b, "dehors")).and_then(|a| a.membrane_id());
        if chez == Some("m") {
            entres += 1;
            assert!(
                !ici("dehors").overlaps(ici("dedans")),
                "{ou:?} : {:?}",
                ici("dehors")
            );
        }
    }
    assert!(entres > 20, "{entres} seulement y sont entrés");
}
