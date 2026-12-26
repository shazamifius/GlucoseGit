//! REVENIR-2 : ce qui revient, ce qui reste, ce qui s'écarte ; puis au hasard.

use super::super::calculer;
use super::super::tests::{au_hasard, avec, boite, discussion, membrane, savoir, texte};
use super::*;
use crate::hasard::Hasard;
use crate::store::agents::Refus;
use crate::store::journal::{Main, Placeur};

/// Range tout, et rend le tableau d'avant, ce qui a été fait, et son rang.
fn ranger(s: &mut Store) -> (Board, Fait, u64) {
    let avant = s.project.boards[0].clone();
    let ordre = calculer(&avant, &savoir(s), &[]).expect("un rangement");
    let fait = (s.appliquer_l_ordre_a_revenir(&avant.id, &ordre)).expect("posé");
    (avant, fait, s.rang_d_annulation())
}

fn d_agent<R>(s: &mut Store, f: impl FnOnce(&mut Store, &str) -> Result<R, Refus>) -> R {
    let b = s.project.active_board_id.clone();
    s.journal.main = Main::Agent("une IA".into());
    let fait = s.geste_d_agent(|s| f(s, &b)).expect("l'IA écrit");
    s.journal.main = Main::Humain;
    fait
}

fn poser(s: &mut Store, id: &str, ou: (f64, f64), dans: Option<&str>) {
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, texte(id, ou, dans));
}

/// La même note, posée par une IA.
fn poser_par_une_ia(s: &mut Store, id: &str, ou: (f64, f64), dans: Option<&str>) {
    s.journal.main = Main::Agent("une IA".into());
    poser(s, id, ou, dans);
    s.journal.main = Main::Humain;
}

fn deplacer(s: &mut Store, id: &str, (dx, dy): (f64, f64)) {
    let b = s.project.active_board_id.clone();
    s.select_annotation(id.into(), false);
    s.move_selected(&b, dx, dy);
    s.clear_selection();
}

/// Une main tire le bord d'un cadre : tant de plus à gauche, en haut, à droite, en bas.
fn tirer(s: &mut Store, id: &str, [g, h, d, b]: [f64; 4]) {
    let tableau = s.project.active_board_id.clone();
    s.update_annotation(&tableau, id, |a| {
        if let Annotation::Membrane {
            x,
            y,
            width,
            height,
            ..
        } = a
        {
            (*x, *y, *width, *height) = (*x - g, *y - h, *width + g + d, *height + h + b);
        }
    });
}

fn place(b: &Board, id: &str) -> Rect {
    let note = b.annotations.iter().find(|a| a.id() == id);
    note.map(Annotation::bounds)
        .or_else(|| b.images.iter().find(|i| i.id == id).map(|i| i.bounds()))
        .expect("le nœud")
}

fn pres(a: Rect, b: Rect) -> bool {
    (a.left - b.left).abs() + (a.top - b.top).abs() < 1e-6
        && (a.width - b.width).abs() + (a.height - b.height).abs() < 1e-6
}

/// **Une IA a écrit ailleurs** : tout revient, la note neuve reste, et un seul `Ctrl+Z` rend le rangement.
#[test]
fn retour_595_tout_revient_en_un_geste() {
    let (mut s, _) = avec(discussion(None));
    let (avant, fait, rang) = ranger(&mut s);
    poser(&mut s, "neuf", (6000.0, 0.0), None);
    let range = s.project.boards[0].clone();
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!((r.laisses, r.ecartes), (0, 0));
    assert!(r.revenus >= 3, "{r:?}");
    assert_eq!(r.en_fil.len(), 4, "les quatre nœuds du fil");
    let ecrits = s.journal.prendre_les_ecrits_signes();
    let dernier = ecrits.last().and_then(|e| e.etiquette);
    assert_eq!(
        dernier,
        Some(Etiquette::Place(Placeur::Revenir)),
        "pas un avis sur les places"
    );
    let ici = &s.project.boards[0];
    for a in &avant.annotations {
        let revenue = ici.annotations.iter().find(|b| b.id() == a.id());
        assert!(
            pres(place(ici, a.id()), place(&avant, a.id())),
            "{}",
            a.id()
        );
        assert_eq!(revenue.and_then(bouts), bouts(a), "la flèche {}", a.id());
    }
    assert_eq!(place(ici, "neuf").left, 6000.0);
    assert!(s.undo());
    for a in &range.annotations {
        let ici = &s.project.boards[0];
        assert!(
            pres(place(ici, a.id()), place(&range, a.id())),
            "{}",
            a.id()
        );
    }
    assert_eq!(s.rang_d_annulation(), rang + 1, "un seul geste");
}

/// **Ce qu'on a mis ailleurs y reste** : à la main, par un agent, ou en récrivant le texte avec sa place.
#[test]
fn retour_595_ce_qu_on_a_pose_reste() {
    for comment in 0..3 {
        let (mut s, b) = avec(discussion(None));
        let (avant, fait, rang) = ranger(&mut s);
        match comment {
            0 => {
                s.select_annotation("r2".into(), false);
                s.move_selected(&b, 5000.0, 0.0);
            }
            1 => {
                d_agent(&mut s, |s, b| {
                    s.deplacer_pour_un_agent(b, "r2", (5000.0, 0.0))
                });
            }
            _ => s.update_annotation(&b, "r2", |a| {
                a.translate(5000.0, 0.0);
                if let Annotation::Text { text, .. } = a {
                    text.push_str(" encore");
                }
            }),
        }
        let la = boite(&s, "r2");
        let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
        assert_eq!(boite(&s, "r2"), la, "cas {comment}");
        assert_eq!((r.laisses, r.en_fil.len()), (1, 3), "cas {comment}");
        assert!(pres(boite(&s, "r1"), place(&avant, "r1")), "cas {comment}");
        assert!(pres(boite(&s, "q2"), place(&avant, "q2")), "cas {comment}");
    }
}

/// **Poussé n'est pas posé** : une IA allonge le premier texte du fil, les suivants descendent ; ils reviennent quand même, et
/// le texte garde sa taille neuve.
#[test]
fn retour_595_un_noeud_pousse_revient() {
    let (mut s, _) = avec(discussion(None));
    let (avant, fait, rang) = ranger(&mut s);
    let (r1, q2) = (boite(&s, "r1"), boite(&s, "q2"));
    d_agent(&mut s, |s, b| {
        s.tenir_la_taille_pour_un_agent(b, "q1", 600.0, &|_| 450.0)
    });
    assert!(
        boite(&s, "r1").top > r1.top && boite(&s, "q2").top > q2.top,
        "poussés"
    );
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(r.laisses, 0, "{r:?}");
    for id in ["r1", "q2"] {
        assert!(pres(boite(&s, id), place(&avant, id)), "{id}");
    }
    let q1 = boite(&s, "q1");
    assert_eq!((q1.left, q1.top, q1.height), (100.0, 100.0, 450.0));
}

/// Un texte qui revient plus grand pousse ce qui était dessous.
#[test]
fn retour_595_un_texte_qui_a_grandi_pousse() {
    let mut tout = discussion(None);
    tout.push(texte("sous", (100.0, 320.0), None));
    let (mut s, _) = avec(tout);
    let (_, fait, rang) = ranger(&mut s);
    d_agent(&mut s, |s, b| {
        s.tenir_la_taille_pour_un_agent(b, "q1", 600.0, &|_| 450.0)
    });
    s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(boite(&s, "q1").top, 100.0);
    assert!(
        !boite(&s, "q1").overlaps(boite(&s, "sous")),
        "{:?}",
        boite(&s, "sous")
    );
}

/// **Une note posée dans une membrane la suit** ; si un nœud revient dessus, elle s'écarte ; et la membrane la tient.
#[test]
fn retour_595_une_note_posee_depuis_suit_sa_membrane_et_s_ecarte() {
    let mut tout = vec![
        membrane("n", Rect::new(-3000.0, 0.0, 800.0, 600.0), None),
        membrane("m", Rect::new(4000.0, 3000.0, 2500.0, 1100.0), None),
        texte("dans-n", (-2900.0, 100.0), Some("n")),
    ];
    tout.extend(discussion(Some("m")).into_iter().map(|mut a| {
        a.translate(4000.0, 3000.0);
        a
    }));
    let (mut s, _) = avec(tout);
    let (avant, fait, rang) = ranger(&mut s);
    let m = boite(&s, "m");
    assert!(!pres(m, place(&avant, "m")), "la membrane a bougé");
    // Posée là où « r1 » reviendra, une fois la membrane remise.
    let r1 = place(&avant, "r1");
    let pas = (m.left - 4000.0, m.top - 3000.0);
    poser_par_une_ia(
        &mut s,
        "neuf",
        (r1.left + pas.0 + 20.0, r1.top + pas.1 + 20.0),
        Some("m"),
    );
    // Et une autre, loin de tout : elle garde sa place dans la membrane.
    let ici = (m.left + 40.0, m.bottom() + 900.0);
    poser_par_une_ia(&mut s, "a-l-ecart", ici, Some("m"));
    s.select_annotation("q1".into(), false);
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(r.ecartes, 1, "{r:?}");
    for id in ["q1", "r1", "q2", "r2", "n", "dans-n"] {
        assert!(pres(boite(&s, id), place(&avant, id)), "{id}");
    }
    assert_eq!(s.selected_annotation_ids, ["q1"], "son choix reste");
    let ecart = boite(&s, "a-l-ecart");
    let suivie = (4000.0 + 40.0, 3000.0 + m.height + 900.0);
    assert!(
        (ecart.left - suivie.0).abs() + (ecart.top - suivie.1).abs() < 1e-6,
        "{ecart:?}"
    );
    let neuf = boite(&s, "neuf");
    assert!(!neuf.overlaps(boite(&s, "r1")));
    assert!(
        boite(&s, "m").contains_rect(neuf),
        "{neuf:?} hors de {:?}",
        boite(&s, "m")
    );
}

/// Deux notes d'une IA qui se recouvraient déjà ne s'écartent pas : rien ne les recouvre de neuf.
#[test]
fn retour_595_un_recouvrement_voulu_reste() {
    let (mut s, _) = avec(discussion(None));
    let (_, fait, rang) = ranger(&mut s);
    for (id, x) in [("un", 8000.0), ("deux", 8050.0)] {
        poser_par_une_ia(&mut s, id, (x, 0.0), None);
    }
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(r.ecartes, 0);
    assert_eq!(
        (boite(&s, "un").left, boite(&s, "deux").left),
        (8000.0, 8050.0)
    );
}

/// Un nœud changé de membrane reste, avec tout ce qu'il porte ; un nœud retiré ne se compte pas ; un tableau parti ne rend rien.
#[test]
fn retour_595_ce_qui_a_change_de_maison() {
    let mut tout = vec![
        membrane("grande", Rect::new(9000.0, 0.0, 4000.0, 4000.0), None),
        membrane("m", Rect::new(4000.0, 3000.0, 2500.0, 1100.0), None),
    ];
    tout.extend(discussion(Some("m")).into_iter().map(|mut a| {
        a.translate(4000.0, 3000.0);
        a
    }));
    let (mut s, b) = avec(tout);
    let (_, fait, rang) = ranger(&mut s);
    s.update_annotation(&b, "m", |a| a.set_membrane_id(Some("grande".into())));
    d_agent(&mut s, |s, b| s.retirer_pour_un_agent(b, &["q2"]));
    let dedans = |s: &Store| {
        let (m, r1) = (boite(s, "m"), boite(s, "r1"));
        (r1.left - m.left, r1.top - m.top)
    };
    let tenu = dedans(&s);
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    let ici = dedans(&s);
    assert!((ici.0 - tenu.0).abs() + (ici.1 - tenu.1).abs() < 1e-6);
    assert!(boite(&s, "grande").contains_rect(boite(&s, "m")));
    assert_eq!(r.en_fil, Vec::<String>::new());
    s.project.boards[0].id = "un-autre".into();
    assert_eq!(s.revenir_d_un_ordre(&fait, rang), None);
}

/// Une membrane « m » qui porte la discussion, rangée ; une autre à côté.
fn une_membrane_rangee() -> (Store, Board, Fait, u64) {
    let mut tout = vec![
        membrane("n", Rect::new(-3000.0, 0.0, 800.0, 600.0), None),
        membrane("m", Rect::new(4000.0, 3000.0, 2500.0, 1100.0), None),
        texte("dans-n", (-2900.0, 100.0), Some("n")),
    ];
    tout.extend(discussion(Some("m")).into_iter().map(|mut a| {
        a.translate(4000.0, 3000.0);
        a
    }));
    let (mut s, _) = avec(tout);
    let (avant, fait, rang) = ranger(&mut s);
    (s, avant, fait, rang)
}

/// **Ce qu'une main a posé ne bouge pas** : née de sa main, née d'une IA puis déplacée, c'est le nœud qui revient qui prend la
/// place d'à côté, et le compte le dit. Née d'une IA et jamais touchée, c'est elle qui s'écarte.
#[test]
fn retour_596_ce_qu_une_main_a_pose_ne_bouge_pas() {
    for comment in 0..3 {
        let (mut s, _) = avec(discussion(None));
        let (avant, fait, rang) = ranger(&mut s);
        let r1 = place(&avant, "r1");
        let ou = (r1.left + 20.0, r1.top + 20.0);
        match comment {
            0 => poser(&mut s, "neuf", ou, None),
            1 => {
                poser_par_une_ia(&mut s, "neuf", (ou.0 + 7000.0, ou.1), None);
                deplacer(&mut s, "neuf", (-7000.0, 0.0));
            }
            _ => poser_par_une_ia(&mut s, "neuf", ou, None),
        }
        let la = boite(&s, "neuf");
        let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
        let (neuf, r1_ici) = (boite(&s, "neuf"), boite(&s, "r1"));
        assert!(!neuf.overlaps(r1_ici), "cas {comment}");
        let main = comment < 2;
        assert_eq!(pres(neuf, la), main, "cas {comment} : la note");
        assert_eq!(
            pres(r1_ici, r1),
            !main,
            "cas {comment} : le nœud qui revient"
        );
        assert_eq!(
            (r.a_cote, r.ecartes),
            (usize::from(main), usize::from(!main)),
            "cas {comment}"
        );
        for id in ["q1", "q2"] {
            assert!(
                pres(boite(&s, id), place(&avant, id)),
                "cas {comment} : {id}"
            );
        }
    }
}

/// Un texte qui revient plus grand ne pousse pas ce qu'une main a posé : il prend la place d'à côté.
#[test]
fn retour_596_un_texte_qui_a_grandi_ne_pousse_pas_une_main() {
    let (mut s, _) = avec(discussion(None));
    let (_, fait, rang) = ranger(&mut s);
    d_agent(&mut s, |s, b| {
        s.tenir_la_taille_pour_un_agent(b, "r1", 600.0, &|_| 450.0)
    });
    poser(&mut s, "a-moi", (900.0, 400.0), None);
    let la = boite(&s, "a-moi");
    assert!(!boite(&s, "r1").overlaps(la), "rien ne la recouvre encore");
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert!(pres(boite(&s, "a-moi"), la), "{:?}", boite(&s, "a-moi"));
    assert!(!boite(&s, "r1").overlaps(la));
    assert_eq!(r.ecartes, 0, "{r:?}");
}

/// Une membrane qui grandit autour d'une note née depuis ne pousse pas non plus ce qu'une main a posé à côté.
#[test]
fn retour_596_un_cadre_qui_grandit_ne_pousse_pas_une_main() {
    let (mut s, avant, fait, rang) = une_membrane_rangee();
    let m = boite(&s, "m");
    poser_par_une_ia(
        &mut s,
        "neuf",
        (m.left + 40.0, m.bottom() + 1500.0),
        Some("m"),
    );
    // Sous la place d'avant de « m », là où son cadre descendra.
    let ancien = place(&avant, "m");
    poser(
        &mut s,
        "a-moi",
        (ancien.left + 50.0, ancien.bottom() + 300.0),
        None,
    );
    let la = boite(&s, "a-moi");
    assert!(!boite(&s, "m").overlaps(la), "{:?} {la:?}", boite(&s, "m"));
    s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert!(pres(boite(&s, "a-moi"), la), "{:?}", boite(&s, "a-moi"));
    assert!(!boite(&s, "m").overlaps(la), "{:?}", boite(&s, "m"));
    assert!(boite(&s, "m").contains_rect(boite(&s, "neuf")));
}

/// **Un cadre agrandi exprès garde ce qu'on lui a ajouté**, de chaque côté, et pousse ce qu'il recouvre. Un cadre qui a grandi
/// pour une note, ou parce qu'un texte s'allongeait, reprend sa taille d'avant ; un côté rétréci aussi.
#[test]
fn retour_596_un_cadre_agrandi_garde_son_agrandissement() {
    for comment in 0..5 {
        let (mut s, avant, fait, rang) = une_membrane_rangee();
        let ancien = place(&avant, "m");
        match comment {
            0 => tirer(&mut s, "m", [50.0, 60.0, 300.0, 200.0]),
            1 => {
                tirer(&mut s, "m", [0.0, 0.0, 700.0, 0.0]);
                tirer(&mut s, "m", [0.0, 0.0, -400.0, 0.0]);
            }
            4 => tirer(&mut s, "m", [0.0, 0.0, 300.0, -20.0]),
            // Une note tirée hors du cadre l'agrandit, puis s'en va.
            2 => {
                let m = boite(&s, "m");
                poser_par_une_ia(&mut s, "neuf", (m.left + 40.0, m.top + 100.0), Some("m"));
                d_agent(&mut s, |s, b| {
                    s.deplacer_tout_pour_un_agent(
                        b,
                        &[crate::store::agents::Deplacement {
                            id: "neuf",
                            ou: Some((m.right() + 900.0, m.top + 100.0)),
                            dans: Some("m"),
                            taille: None,
                        }],
                    )
                });
                d_agent(&mut s, |s, b| s.retirer_pour_un_agent(b, &["neuf"]));
            }
            _ => {
                d_agent(&mut s, |s, b| {
                    s.tenir_la_taille_pour_un_agent(b, "r2", 600.0, &|_| 900.0)
                });
                d_agent(&mut s, |s, b| {
                    s.tenir_la_taille_pour_un_agent(b, "r2", 600.0, &|_| 200.0)
                });
            }
        }
        s.revenir_d_un_ordre(&fait, rang).expect("un retour");
        let [g, h, d, b] = match comment {
            0 => [50.0, 60.0, 300.0, 200.0],
            1 | 4 => [0.0, 0.0, 300.0, 0.0],
            _ => [0.0; 4],
        };
        let voulu = Rect::new(
            ancien.left - g,
            ancien.top - h,
            ancien.width + g + d,
            ancien.height + h + b,
        );
        assert!(
            pres(boite(&s, "m"), voulu),
            "cas {comment} : {:?}, voulu {voulu:?}",
            boite(&s, "m")
        );
        for id in ["q1", "r1", "q2"] {
            assert!(
                pres(boite(&s, id), place(&avant, id)),
                "cas {comment} : {id}"
            );
        }
    }
}

/// Un cadre qui grandit autour d'une note née depuis pousse ce qui revient dessous.
#[test]
fn retour_596_un_cadre_qui_grandit_pousse_ce_qui_revient() {
    let mut tout = vec![
        membrane("m", Rect::new(0.0, 0.0, 2500.0, 1100.0), None),
        texte("sous", (300.0, 1200.0), None),
    ];
    tout.extend(discussion(Some("m")));
    let (mut s, _) = avec(tout);
    let (_, fait, rang) = ranger(&mut s);
    let m = boite(&s, "m");
    poser_par_une_ia(&mut s, "neuf", (m.left + 300.0, m.top + 1500.0), Some("m"));
    s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    let (m, sous) = (boite(&s, "m"), boite(&s, "sous"));
    assert!(m.contains_rect(boite(&s, "neuf")), "{m:?}");
    assert!(!m.overlaps(sous), "{m:?} {sous:?}");
}

/// Agrandi, le cadre revenu pousse son voisin d'avant.
#[test]
fn retour_596_un_cadre_agrandi_pousse_son_voisin() {
    let mut tout = vec![
        membrane("m", Rect::new(0.0, 0.0, 2500.0, 1100.0), None),
        texte("voisin", (2600.0, 300.0), None),
    ];
    tout.extend(discussion(Some("m")));
    let (mut s, _) = avec(tout);
    let (_, fait, rang) = ranger(&mut s);
    tirer(&mut s, "m", [0.0, 0.0, 400.0, 0.0]);
    let r = s.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!(boite(&s, "m").width, 2900.0, "{r:?}");
    assert!(!boite(&s, "m").overlaps(boite(&s, "voisin")));
}

/// **Au hasard** : quatre écritures d'une IA ou d'une main après le rangement, puis le retour. Sans membrane, donc sans cadre
/// qui pousse, ce qu'une main a posé ne bouge pas d'un point, et ce que personne n'a touché revient à sa place exacte si elle est libre ; rien ne recouvre de neuf une note posée depuis ; `Ctrl+Z` rend l'état d'avant le retour.
#[test]
fn retour_595_au_hasard() {
    let (mut revenus, mut ecartes, mut laisses, mut a_part, mut exacts) = (0, 0, 0, 0, 0);
    let (mut a_cote, mut plats) = (0, 0);
    for graine in 0..800 {
        let mut s = au_hasard(graine);
        let mut h = Hasard::de(graine + 7_000);
        let (avant, fait, rang) = ranger(&mut s);
        let mut touches: HashSet<String> = HashSet::new();
        let mut a_moi: HashSet<String> = HashSet::new();
        for k in 0..4 {
            let noms: Vec<String> = (s.project.boards[0].annotations.iter())
                .filter(|a| matches!(a, Annotation::Text { .. }))
                .map(|a| a.id().to_string())
                .collect();
            let qui = noms[h.sous(noms.len())].clone();
            let ou = (h.sous(6000) as f64, h.sous(6000) as f64);
            if h.sous(4) == 0 {
                poser(&mut s, &format!("moi{k}"), ou, None);
                a_moi.insert(format!("moi{k}"));
            } else if h.sous(2) == 0 {
                d_agent(&mut s, |s, b| s.deplacer_pour_un_agent(b, &qui, ou));
                touches.insert(qui);
            } else {
                let id = format!("neuf{k}");
                let chez = (s.project.annotation(&avant.id, &qui))
                    .and_then(|a| a.membrane_id().map(str::to_string));
                poser_par_une_ia(&mut s, &id, ou, None);
                if let Some(m) = chez {
                    let vers = crate::store::agents::Deplacement {
                        id: &id,
                        ou: Some(ou),
                        dans: Some(&m),
                        taille: None,
                    };
                    d_agent(&mut s, |s, b| s.deplacer_tout_pour_un_agent(b, &[vers]));
                }
            }
        }
        let range = s.project.boards[0].clone();
        let rang_d_avant = s.rang_d_annulation();
        let Some(r) = s.revenir_d_un_ordre(&fait, rang) else {
            panic!("graine {graine} : pas de retour");
        };
        revenus += r.revenus;
        ecartes += r.ecartes;
        laisses += r.laisses;
        let ici = s.project.boards[0].clone();
        assert_eq!(ici.annotations.len(), range.annotations.len());
        let sans_membrane = !avant
            .annotations
            .iter()
            .any(|a| matches!(a, Annotation::Membrane { .. }));
        a_moi.extend(touches.iter().cloned());
        for id in a_moi.iter().filter(|_| sans_membrane) {
            assert!(
                pres(place(&ici, id), place(&range, id)),
                "graine {graine} : {id}"
            );
        }
        if sans_membrane {
            a_cote += r.a_cote;
            plats += r.revenus;
        }
        let prise = |r: Rect| a_moi.iter().any(|id| place(&ici, id).overlaps(r));
        for a in (avant.annotations.iter())
            .filter(|a| sans_membrane && bouts(a).is_none() && !touches.contains(a.id()))
            .filter(|a| !prise(a.bounds()))
        {
            exacts += 1;
            assert!(
                pres(place(&ici, a.id()), place(&avant, a.id())),
                "graine {graine} : {}",
                a.id()
            );
        }
        let (arbre, etait) = (Arbre::de(&ici), Arbre::de(&range));
        for n in arbre
            .noeuds
            .iter()
            .filter(|n| !fait.noeuds.contains_key(n.id))
        {
            let neuf: Vec<String> = recouvre(&arbre, n.id)
                .difference(&recouvre(&etait, n.id))
                .cloned()
                .collect();
            assert!(neuf.is_empty(), "graine {graine} : {} sous {neuf:?}", n.id);
        }
        if s.rang_d_annulation() > rang_d_avant {
            // Une étirée qu'un mur arrêtait, libérée par le retour, finit de grandir dans un geste à part (`arret.rs`).
            let gestes = s.rang_d_annulation() - rang_d_avant;
            a_part += usize::from(gestes > 1);
            for _ in 0..gestes {
                assert!(s.undo(), "graine {graine}");
            }
            for a in &range.annotations {
                let la = place(&s.project.boards[0], a.id());
                let voulue = place(&range, a.id());
                assert!(
                    pres(la, voulue),
                    "graine {graine} : {} {la:?} {voulue:?}",
                    a.id()
                );
            }
        }
    }
    let compte = (revenus, laisses, ecartes, a_part, exacts, a_cote, plats);
    assert!(
        revenus > 2000 && laisses > 100 && ecartes > 10 && a_cote > 5 && exacts > 100,
        "{compte:?}"
    );
    assert!(a_part < 40, "{compte:?}");
}
