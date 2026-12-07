//! Les épreuves du singe : ce qui rend une lecture vide, ce qui part, où le neuf se pose, et la
//! disposition d'un niveau.

use super::*;
use crate::miroir_disque::source_en_attente;

fn entre() -> (Store, String, String) {
    let mut store = Store::new("test");
    let mut f = CanvasFolder::new("miroir", "Références", "");
    f.mirror_source = Some(source_en_attente("/d", None));
    let id = store.create_folder_with_content("main", f, Vec::new());
    store.try_enter_folder(&id).expect("on entre");
    let ici = store.project.active_board_id.clone();
    (store, id, ici)
}

fn photo(id: &str, x: f64, y: f64, l: f64, h: f64) -> BoardImage {
    BoardImage::new(id, x, y, l, h)
}

#[test]
fn test_une_lecture_n_est_vide_que_si_tout_l_est() {
    assert!(Reconciliation::default().est_vide());
    let un = |f: &dyn Fn(&mut Reconciliation)| {
        let mut r = Reconciliation::default();
        f(&mut r);
        r
    };
    let sale = [
        un(&|r| r.neufs.dossiers.push(CanvasFolder::new("d", "d", ""))),
        un(&|r| r.neufs.photos.push(photo("p", 0.0, 0.0, 1.0, 1.0))),
        un(&|r| r.neufs.textes.push(Annotation::text("t", 0.0, 0.0, "t"))),
        un(&|r| r.neufs.tuiles.push(Annotation::sticky("s", 0.0, 0.0, "s"))),
        un(&|r| r.suivis.dossiers.push(CanvasFolder::new("d", "d", ""))),
        un(&|r| r.suivis.photos.push(photo("p", 0.0, 0.0, 1.0, 1.0))),
        un(&|r| r.suivis.textes.push(Annotation::text("t", 0.0, 0.0, "t"))),
        un(&|r| r.suivis.tuiles.push(Annotation::sticky("s", 0.0, 0.0, "s"))),
        un(&|r| r.partis.push(Noeud::Photo("p".into()))),
    ];
    for r in sale {
        assert!(!r.est_vide(), "{r:?}");
    }
}

#[test]
fn test_la_premiere_vue_n_est_a_poser_que_pour_un_miroir_vide_qui_attendait() {
    let un_texte = || Reconciliation {
        neufs: Niveau {
            textes: vec![Annotation::text("t", 0.0, 0.0, "t")],
            ..Niveau::default()
        },
        ..Reconciliation::default()
    };
    // Il attendait, mais il montrait déjà quelque chose.
    let (mut store, id, ici) = entre();
    store.add_annotation(&ici, Annotation::text("la", 0.0, 0.0, "déjà"));
    assert_eq!(
        store.reconcilier_le_miroir("main", &id, un_texte(), 1.0, 1),
        Some(false)
    );
    // Il était vide, mais il ne l'attendait plus : une première lecture déjà faite.
    let (mut store, id, _) = entre();
    assert_eq!(
        store.reconcilier_le_miroir("main", &id, Reconciliation::default(), 1.0, 1),
        Some(false),
        "lu à vide : rien n'est apparu"
    );
    assert!(!store.miroir_ouvert().unwrap().source.pending_scan);
    assert_eq!(
        store.reconcilier_le_miroir("main", &id, un_texte(), 1.0, 2),
        Some(false)
    );
}

#[test]
fn test_ce_qui_part_part_chacun_de_sa_sorte() {
    let (mut store, id, ici) = entre();
    let mut sous = CanvasFolder::new("sous", "sous", "");
    sous.mirror_source = Some(source_en_attente("/d/sous", None));
    let niveau = Niveau {
        dossiers: vec![sous],
        photos: vec![photo("p", 0.0, 0.0, 50.0, 50.0)],
        textes: vec![Annotation::text("t", 0.0, 0.0, "t")],
        tuiles: vec![],
    };
    let r = Reconciliation {
        neufs: niveau,
        ..Reconciliation::default()
    };
    store.reconcilier_le_miroir("main", &id, r, 1.0, 1);
    let nombre = |s: &Store| {
        let b = s.project.boards.iter().find(|b| b.id == ici).unwrap();
        (b.folders.len(), b.images.len(), b.annotations.len())
    };
    assert_eq!(nombre(&store), (1, 1, 1));
    let dossier = store
        .project
        .boards
        .iter()
        .find(|b| b.id == ici)
        .unwrap()
        .folders[0]
        .id
        .clone();
    for (parti, apres) in [
        (Noeud::Photo("p".into()), (1, 0, 1)),
        (Noeud::Note("t".into()), (1, 0, 0)),
        (Noeud::Dossier(dossier), (0, 0, 0)),
    ] {
        let r = Reconciliation {
            partis: vec![parti.clone()],
            ..Reconciliation::default()
        };
        assert!(store
            .reconcilier_le_miroir("main", &id, r, 1.0, 2)
            .is_some());
        assert_eq!(nombre(&store), apres, "{parti:?}");
    }
}

#[test]
fn test_le_neuf_se_pose_sous_le_contenu_a_son_bord_gauche() {
    let (mut store, _, ici) = entre();
    store.add_annotation(&ici, Annotation::text("la", 300.0, 200.0, "déjà"));
    let c = store.content_bounds(&ici).expect("du contenu");
    assert!(c.left != 0.0 && c.top != 0.0 && c.height != 0.0);
    let (dx, dy) = (c.left, c.top + c.height + super::super::zones::ECART);
    let mut f = CanvasFolder::new("d", "d", "");
    (f.x, f.y) = (10.0, 20.0);
    let niveau = Niveau {
        dossiers: vec![f],
        photos: vec![photo("p", 30.0, 40.0, 5.0, 5.0)],
        textes: vec![Annotation::text("t", 50.0, 60.0, "t")],
        tuiles: vec![Annotation::sticky("s", 70.0, 80.0, "s")],
    };
    let rt = niveau.textes[0].rect().unwrap();
    let rs = niveau.tuiles[0].rect().unwrap();
    let n = store.sous_le_contenu(&ici, niveau);
    assert_eq!((n.dossiers[0].x, n.dossiers[0].y), (10.0 + dx, 20.0 + dy));
    assert_eq!((n.photos[0].x, n.photos[0].y), (30.0 + dx, 40.0 + dy));
    let (t, s) = (n.textes[0].rect().unwrap(), n.tuiles[0].rect().unwrap());
    assert_eq!((t.left, t.top), (rt.left + dx, rt.top + dy));
    assert_eq!((s.left, s.top), (rs.left + dx, rs.top + dy));
    // Un tableau sans contenu ne déplace rien.
    let (vide, _, v) = entre();
    let mut g = CanvasFolder::new("d", "d", "");
    (g.x, g.y) = (10.0, 20.0);
    let n = vide.sous_le_contenu(
        &v,
        Niveau {
            dossiers: vec![g],
            ..Niveau::default()
        },
    );
    assert_eq!((n.dossiers[0].x, n.dossiers[0].y), (10.0, 20.0));
}

fn positions(n: &Niveau) -> Vec<(String, f64, f64)> {
    let mut v: Vec<(String, f64, f64)> = n
        .dossiers
        .iter()
        .map(|f| (f.id.clone(), f.x, f.y))
        .collect();
    v.extend(n.photos.iter().map(|i| (i.id.clone(), i.x, i.y)));
    for a in n.textes.iter().chain(&n.tuiles) {
        let r = a.rect().unwrap();
        v.push((a.id().to_string(), r.left, r.top));
    }
    v
}

fn beaucoup() -> Niveau {
    Niveau {
        dossiers: (0..3)
            .map(|k| {
                let mut f = CanvasFolder::new(format!("d{k}"), "d", "");
                (f.width, f.height) = (200.0, 150.0);
                f
            })
            .collect(),
        photos: (0..9)
            .map(|k| photo(&format!("p{k}"), 0.0, 0.0, 300.0, 200.0 + 30.0 * k as f64))
            .collect(),
        textes: (0..4)
            .map(|k| Annotation::text(format!("t{k}"), 0.0, 0.0, "# notes"))
            .collect(),
        tuiles: vec![],
    }
}

#[test]
fn test_une_proportion_qui_n_en_est_pas_une_vaut_un_et_une_vraie_change_la_disposition() {
    let base = positions(&disposer_le_niveau(beaucoup(), 1.0));
    for p in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -2.0] {
        assert_eq!(positions(&disposer_le_niveau(beaucoup(), p)), base, "{p}");
    }
    assert_ne!(positions(&disposer_le_niveau(beaucoup(), 16.0 / 9.0)), base);
    assert_ne!(positions(&disposer_le_niveau(beaucoup(), 0.25)), base);
}

#[test]
fn test_une_photo_se_pose_par_son_centre_et_un_texte_par_son_coin() {
    // Seul, chaque nœud reçoit la même place : celle du bloc de sa taille.
    let t = Annotation::text("t", 100.0, 200.0, "# notes");
    let r = t.rect().unwrap();
    let mut f = CanvasFolder::new("d", "d", "");
    (f.width, f.height) = (r.width, r.height);
    let seul_f = disposer_le_niveau(
        Niveau {
            dossiers: vec![f],
            ..Niveau::default()
        },
        1.0,
    );
    let (fx, fy) = (seul_f.dossiers[0].x, seul_f.dossiers[0].y);
    let seul_t = disposer_le_niveau(
        Niveau {
            textes: vec![t],
            ..Niveau::default()
        },
        1.0,
    );
    let rt = seul_t.textes[0].rect().unwrap();
    assert_eq!((rt.left, rt.top), (fx, fy), "le texte par son coin");
    let seul_p = disposer_le_niveau(
        Niveau {
            photos: vec![photo("p", 0.0, 0.0, r.width, r.height)],
            ..Niveau::default()
        },
        1.0,
    );
    let p = &seul_p.photos[0];
    assert_eq!(
        (p.x, p.y),
        (fx + r.width / 2.0, fy + r.height / 2.0),
        "la photo par son centre"
    );
    // Un niveau vide reste vide.
    assert!(positions(&disposer_le_niveau(Niveau::default(), 1.0)).is_empty());
}
