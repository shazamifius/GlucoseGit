//! DEPLACER-4 : redire sa place à un nœud ne bouge personne ; ce que l'appel change se juge toujours.

use super::Deplacement;
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, MembraneMode};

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

/// Le tableau du 26/12, en petit, une note juste au-dessus de la mère : une grande membrane, dont le titre monte sur celle du dessus, dans une mère trop serrée pour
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

fn demander<'a>(id: &'a str, r: Rect, dans: Option<&'a str>) -> Deplacement<'a> {
    Deplacement {
        id,
        ou: Some((r.left, r.top)),
        dans,
        taille: None,
    }
}

/// **Une IA redit la place de chacun** : rien ne bouge, et rien n'entre dans l'histoire. Une place arrondie vaut la même.
#[test]
fn rester_596_redire_les_places_ne_bouge_personne() {
    for arrondi in [0.0, 0.3] {
        for nommee in [true, false] {
            let (mut s, b) = tableau();
            let avant = s.project.clone();
            let la = boites(&s, &b);
            let chez = |id: &str| match id {
                "dedans" => Some("grande"),
                "dessus" | "grande" => Some("mere"),
                _ => None,
            };
            let voulus: Vec<Deplacement<'_>> = (la.iter())
                .map(|(id, r)| {
                    let r = Rect {
                        left: r.left + arrondi,
                        ..*r
                    };
                    demander(id, r, chez(id).filter(|_| nommee))
                })
                .collect();
            let faits = s
                .geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &voulus))
                .expect("dit");
            assert!(faits.iter().all(|f| f.place.libre), "{faits:?}");
            assert_eq!(s.project, avant);
            for (id, r) in &la {
                let seul = s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, id, (r.left, r.top)));
                assert!(seul.expect("dit").libre, "{id}");
            }
            assert_eq!(s.project, avant, "un par un");
        }
    }
}

/// **Un peu plus haute, à sa place** : elle grandit là, sa mère la suit en bas, et personne d'autre ne bouge.
#[test]
fn rester_596_plus_haute_elle_grandit_sur_place() {
    let (mut s, b) = tableau();
    let la = boites(&s, &b);
    let voulus = [
        Deplacement {
            taille: Some((4541.0, 13_408.0)),
            ..demander("mere", la[0].1, None)
        },
        Deplacement {
            taille: Some((4407.0, 10_416.0)),
            ..demander("grande", la[2].1, Some("mere"))
        },
    ];
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &voulus))
        .expect("dit");
    let ici = boites(&s, &b);
    assert_eq!(ici[0].1, Rect::new(0.0, 0.0, 4541.0, 13_408.0));
    assert_eq!(ici[2].1, Rect::new(53.0, 2940.0, 4407.0, 10_416.0));
    for k in [1, 3, 4] {
        assert_eq!(ici[k], la[k]);
    }
}

/// **Ce que l'appel change se juge** : un texte qui s'élargit chez lui y reste, et sa voisine s'écarte ; une mère qu'on rétrécit tient
/// encore ce qu'elle porte.
#[test]
fn rester_596_ce_que_l_appel_change_se_juge() {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = vec![
        texte("t", r(0.0, 0.0, 200.0, 100.0), None),
        texte("v", r(300.0, 0.0, 200.0, 100.0), None),
        membrane("m", r(0.0, 2000.0, 900.0, 900.0), None),
        texte("bas", r(100.0, 2700.0, 200.0, 190.0), Some("m")),
    ];
    let voulus = [
        Deplacement {
            taille: Some((400.0, 100.0)),
            ..demander("t", r(0.0, 0.0, 0.0, 0.0), None)
        },
        Deplacement {
            taille: Some((900.0, 300.0)),
            ..demander("m", r(0.0, 2000.0, 0.0, 0.0), None)
        },
    ];
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &voulus))
        .expect("dit");
    let ici = |id: &str| s.boite_d_un_noeud(&b, id).expect("là");
    assert_eq!(ici("t"), r(0.0, 0.0, 400.0, 100.0));
    assert!(!ici("t").overlaps(ici("v")), "{:?}", ici("v"));
    assert_eq!(ici("bas"), r(100.0, 2700.0, 200.0, 190.0));
    assert!(ici("m").contains_rect(ici("bas")), "{:?}", ici("m"));
}

/// Une photo verrouillée ne s'écarte pas : celui qui grandit dessus cherche une place.
#[test]
fn rester_596_un_mur_ne_s_ecarte_pas() {
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    let r = Rect::new(0.0, 0.0, 200.0, 100.0);
    s.project.boards[0].annotations = vec![texte("t", r, None)];
    let mut mur = BoardImage::new("p", 300.0, 0.0, 200.0, 100.0);
    mur.locked = true;
    s.project.boards[0].images = vec![mur];
    let v = Deplacement {
        taille: Some((400.0, 100.0)),
        ..demander("t", r, None)
    };
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
        .expect("dit");
    let ici = s.boite_d_un_noeud(&b, "t").expect("là");
    assert!(
        !ici.overlaps(s.project.boards[0].images[0].rect()),
        "{ici:?}"
    );
}

/// Chez elle, un mur l'arrête aussi : elle cherche sa place à côté, pas sous tout ce que porte sa membrane.
#[test]
fn rester_596_un_mur_ne_l_envoie_pas_en_bas() {
    let (la, bas) = (
        Rect::new(100.0, 100.0, 200.0, 100.0),
        Rect::new(100.0, 4000.0, 200.0, 100.0),
    );
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = vec![
        membrane("m", Rect::new(0.0, 0.0, 3000.0, 4300.0), None),
        texte("t", la, Some("m")),
        texte("bas", bas, Some("m")),
    ];
    let mut mur = BoardImage::new("p", 400.0, 100.0, 200.0, 100.0);
    mur.locked = true;
    mur.membrane_id = Some("m".into());
    s.project.boards[0].images = vec![mur];
    let v = Deplacement {
        id: "t",
        ou: None,
        dans: Some("m"),
        taille: Some((400.0, 100.0)),
    };
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
        .expect("dit");
    let ici = s.boite_d_un_noeud(&b, "t").expect("là");
    assert!(!ici.overlaps(s.project.boards[0].images[0].rect()));
    assert!(ici.bottom() < 1000.0, "{ici:?}");
}

/// **Un petit pas** : la grande va où on le dit tant qu'elle ne recouvre pas davantage la voisine ; vers elle, elle reste où elle
/// est, et la réponse le dit. Jamais envoyée au loin. La première, dont le titre sort de la marge, pareil.
#[test]
fn rester_596_un_petit_pas_n_envoie_pas_au_loin() {
    let pas = [
        (0.0, 5.0),
        (0.0, 100.0),
        (0.0, 300.0),
        (0.0, -5.0),
        (0.0, -200.0),
    ];
    for id in ["grande", "dessus"] {
        for nommee in [true, false] {
            for (dx, dy) in pas {
                let (mut s, b) = tableau();
                // La mère a la place de les laisser bouger.
                s.update_annotation(&b, "mere", |a| {
                    if let Annotation::Membrane { height, .. } = a {
                        *height += 1000.0;
                    }
                });
                let (la, autres) = (s.boite_d_un_noeud(&b, id).expect("là"), boites(&s, &b));
                let ou = Rect {
                    left: la.left + dx,
                    top: la.top + dy,
                    ..la
                };
                let v = demander(id, ou, nommee.then_some("mere"));
                let fait = s
                    .geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
                    .expect("dit");
                let ici = s.boite_d_un_noeud(&b, id).expect("là");
                let dit = &fait[0].place;
                assert_eq!((dit.x, dit.y, dit.libre), (ici.left, ici.top, true));
                // La grande s'éloigne de sa voisine en descendant. Celle du dessus est tenue des deux côtés.
                let permis = id == "grande" && dy > 0.0;
                let voulu = if permis { ou.top } else { la.top };
                assert_eq!((ici.left, ici.top), (la.left, voulu), "{id} {nommee} {dy}");
                let bougent: &[&str] = if id == "grande" {
                    &["grande", "dedans"]
                } else {
                    &["dessus"]
                };
                for (autre, r) in autres
                    .iter()
                    .filter(|(a, _)| !bougent.contains(&a.as_str()))
                {
                    assert_eq!(s.boite_d_un_noeud(&b, autre), Ok(*r), "{id} {dy} : {autre}");
                }
            }
        }
    }
}

/// Celle dont le titre sort déjà de la marge va où on le dit, si elle n'en sort pas davantage : la marge ne la repousse pas.
#[test]
fn rester_596_un_vieux_debord_ne_repousse_pas() {
    let (mut s, b) = tableau();
    s.remove_annotations(&b, &["grande", "dedans"]);
    let la = s.boite_d_un_noeud(&b, "dessus").expect("là");
    let mere = s.boite_d_un_noeud(&b, "mere");
    let ou = Rect {
        top: la.top + 5.0,
        ..la
    };
    let v = demander("dessus", ou, Some("mere"));
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
        .expect("dit");
    assert_eq!(s.boite_d_un_noeud(&b, "dessus"), Ok(ou));
    assert_eq!(s.boite_d_un_noeud(&b, "mere"), mere);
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
    let v = demander("t", r(50.0, 0.0, 0.0, 0.0), None);
    s.geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
        .expect("dit");
    let ici = s.boite_d_un_noeud(&b, "t").expect("là");
    assert_eq!(
        (ici.left, ici.top),
        (0.0, 0.0),
        "elle recouvrirait davantage la droite"
    );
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
    // Redite seule, puis avec une taille de plus.
    for taille in [None, Some((280.0, 210.0))] {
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
        let v = Deplacement {
            taille,
            ..demander("perdu", la, None)
        };
        let faits = s
            .geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
            .expect("dit");
        assert_eq!(faits[0].membrane.as_deref(), Some("pleine"));
        let ici = |id: &str| s.boite_d_un_noeud(&b, id).expect("là");
        assert!(!ici("perdu").overlaps(ici("dedans")), "{:?}", ici("perdu"));
    }
}

/// **Nommer une autre membrane l'y envoie**, même à sa propre place, et même s'il grandit.
#[test]
fn rester_596_nommer_une_autre_membrane_l_y_envoie() {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    s.project.boards[0].annotations = vec![
        membrane("m", r(5000.0, 0.0, 900.0, 900.0), None),
        texte("t", r(0.0, 0.0, 200.0, 100.0), None),
    ];
    let v = Deplacement {
        taille: Some((300.0, 100.0)),
        ..demander("t", r(0.0, 0.0, 0.0, 0.0), Some("m"))
    };
    let faits = s
        .geste_d_agent(|s| s.deplacer_tout_pour_un_agent(&b, &[v]))
        .expect("dit");
    assert_eq!(faits[0].membrane.as_deref(), Some("m"));
}

/// **Sorti d'une minimisée, ce qu'il y couvrait ne compte plus** : au dedans, sa place se lit dans un autre cadre. Un voisin du
/// dehors qui a par hasard les mêmes nombres n'était pas couvert, et ne se couvre pas davantage à la sortie.
#[test]
fn rester_596_sortir_d_une_minimisee_ne_recouvre_rien() {
    let r = Rect::new;
    let mut s = Store::new("596");
    let b = s.project.active_board_id.clone();
    let mut m = membrane("m", r(0.0, 0.0, 300.0, 200.0), None);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    s.project.boards[0].annotations = vec![
        m,
        texte("lui", r(1500.0, 900.0, 300.0, 300.0), Some("m")),
        texte("voisin", r(1700.0, 900.0, 50_000.0, 300.0), None),
    ];
    // Moins sur le bout du voisin que ce que ses nombres du dedans en couvraient.
    let ou = (51_640.0, 900.0);
    s.geste_d_agent(|s| s.deplacer_pour_un_agent(&b, "lui", ou))
        .expect("dit");
    let chez = s.project.annotation(&b, "lui").expect("là").membrane_id();
    assert_eq!(chez, None, "il en est sorti");
    let ici = |id: &str| s.boite_d_un_noeud(&b, id).expect("là");
    assert!(!ici("lui").overlaps(ici("voisin")), "{:?}", ici("lui"));
}
