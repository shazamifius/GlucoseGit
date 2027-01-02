//! **Le singe s'absente d'une salle, et y revient** (🐞 421, fiche 617) : ce qu'un autre a fait pendant ce temps se pose geste par
//! geste, et l'écran doit le voir. La salle est ici, en mémoire : une base, puis les gestes de l'autre, tels qu'il les enverrait.
//! Lui aussi a travaillé entre-temps : [`retour_tests`] dit ce que son document doit être alors.

use super::retour_tests::{self, Rencontre};
use crate::app::GlucoseApp;
use crate::persist::now_millis;
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::hasard::Hasard;
use glucose_core::store::journal::fusion_projet::rebatir;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::Main;
use glucose_core::store::participation::Envoi;
use glucose_core::store::{CeQueLaSalleGarde, Manquee, Store};
use glucose_core::types::{Annotation, BoardImage, Project};
use std::cell::{Cell, RefCell};

thread_local! {
    /// La salle quittée : le document qui y était, et sa base.
    static QUITTEE: RefCell<Option<(String, Project)>> = const { RefCell::new(None) };
    /// Il vient d'entrer dans une salle, ou d'y revenir.
    static VOYAGE: Cell<bool> = const { Cell::new(false) };
    /// Combien de salles cette partie a ouvertes.
    static SALLES: Cell<usize> = const { Cell::new(0) };
}

/// Vient-il de partir ou de revenir ? Son histoire a changé de départ : `Ctrl+Z` n'y rend plus celui d'avant.
pub(super) fn a_voyage() -> bool {
    VOYAGE.take()
}

/// Une salle de plus dans cette partie.
pub(super) fn compter_une_salle() {
    SALLES.set(SALLES.get() + 1);
}

/// Cette partie est-elle déjà entrée dans une salle ?
pub(super) fn a_connu_une_salle() -> bool {
    SALLES.get() > 0
}

/// Une partie neuve n'a quitté aucune salle.
pub(super) fn oublier() {
    QUITTEE.set(None);
    SALLES.set(0);
}

/// **L'autre entre dans chaque salle sous une marque neuve**, comme pour de vrai : sous la même, deux salles de suite donnaient le
/// même nom à deux nœuds, et le singe accusait le retour.
fn sa_marque() -> String {
    format!("b{}", SALLES.get())
}

/// Un geste ouvert, une saisie, le passé : le document ne change pas de lieu à ce moment-là.
fn occupe(app: &GlucoseApp) -> bool {
    app.store.in_live_edit() || app.editing_session.is_some() || app.disque.voyage.is_some()
}

/// Le document entre dans une salle neuve, et s'en va : ce que les autres y feront l'attend.
pub(super) fn partir(app: &mut GlucoseApp) {
    if occupe(app) || !app.store.partager_ce_canevas("a1") {
        return;
    }
    let base = (app.store.prendre_les_sortants().into_iter()).find_map(|s| match s.envoi {
        Envoi::Base(b) => Some(*b),
        _ => None,
    });
    app.store.quitter_le_partage();
    VOYAGE.set(true);
    compter_une_salle();
    QUITTEE.set(base.map(|b| (app.store.identite.clone(), b)));
}

/// **Il revient** dans la salle quittée, où un autre a travaillé. Rend vrai s'il est revenu.
pub(super) fn revenir(app: &mut GlucoseApp, graine: u64) -> bool {
    let quittee = QUITTEE.with_borrow(Clone::clone);
    let Some((_, base)) = quittee.filter(|(id, _)| *id == app.store.identite && !occupe(app))
    else {
        return false;
    };
    let revenu = rentrer_par_une_copie(app, &base, graine);
    app.sonder();
    // Il en repart aussitôt : la partie continue seule, et peut repartir d'ici.
    app.store.quitter_le_partage();
    QUITTEE.set(None);
    VOYAGE.set(true);
    revenu
}

/// **Par les deux chemins** (🐞 407) : le retour joué sur le document même, puis sur une copie qui verse ses gestes et que l'écran
/// prend d'un bloc, comme le fait Glucose. Le même document, la même histoire, geste par geste, et les mêmes lettres.
fn rentrer_par_une_copie(app: &mut GlucoseApp, base: &Project, graine: u64) -> bool {
    app.consigner();
    let mut sur_place = app.store.clone();
    let revenu = rentrer(&mut sur_place, base, graine);
    let plume = app.disque.ecriture.as_mut().map(|e| e.plume());
    let mut copie = app.store.copie_pour_un_retour();
    assert_eq!(rentrer(&mut copie, base, graine), revenu);
    let ecrits = copie.ecrits_a_consigner();
    let attendus = sur_place.ecrits_a_consigner();
    assert_eq!(format!("{ecrits:?}"), format!("{attendus:?}"), "l'histoire");
    match plume {
        Some(plume) => {
            let v = plume.verser(ecrits, &mut copie, now_millis());
            drop(app.store.prendre_le_retour(copie));
            app.ecrire_ce_qui_est_verse(v);
        }
        None => {
            drop(app.store.prendre_le_retour(copie));
            app.ecrire_les_gestes(ecrits);
        }
    }
    assert!(app.store.project == sur_place.project, "le document");
    let partent = |s: &mut Store| format!("{:?}", s.prendre_les_sortants());
    let (de_la_copie, du_document) = (partent(&mut app.store), partent(&mut sur_place));
    assert_eq!(de_la_copie, du_document, "les lettres");
    revenu
}

/// Rentre dans la salle de cette base, où un autre a fait ce que dit la graine. **Tombe si un travail s'est perdu**, d'un côté ou
/// de l'autre.
fn rentrer(s: &mut Store, base: &Project, graine: u64) -> bool {
    let gestes = d_un_autre(base, graine);
    let marque = sa_marque();
    let manquees: Vec<Manquee> = (gestes.iter())
        .map(|(n, _)| Manquee {
            n: *n,
            id: format!("{marque}-{n}"),
            main: Main::Participant {
                nom: "Un autre".into(),
                marque: marque.clone(),
            },
        })
        .collect();
    let salle = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: gestes.last().map_or(1, |g| g.0),
        manquees: &manquees,
        deja: &[],
        miennes: &[],
    };
    let ici = s.project.clone();
    let sans_les_partis = retirer_ce_qui_est_parti(s.clone(), base, &gestes);
    let revenu = s.revenir_dans_la_salle(salle, Some((1, Lecture::ParChamp)), "a1", true);
    if revenu.is_some() {
        let r = Rencontre {
            base,
            ici: &ici,
            sans_les_partis: &sans_les_partis,
            gestes: &gestes,
        };
        let faute = retour_tests::ce_qui_s_est_perdu(&r, &s.project)
            .or_else(|| retour_tests::la_salle_en_voit_un_autre(&r, s));
        assert!(faute.is_none(), "au retour, {}", faute.unwrap_or_default());
    }
    revenu.is_some()
}

/// Mon document, où je retire moi-même ce que ces gestes ont retiré de la base.
fn retirer_ce_qui_est_parti(
    mut moi: Store,
    base: &Project,
    gestes: &[(u64, GestePartage)],
) -> Project {
    let la_bas = rebatir(base, gestes, u64::MAX, Lecture::ParChamp);
    for (avant, apres) in base.boards.iter().zip(&la_bas.boards) {
        let notes = (avant.annotations.iter().map(Annotation::id))
            .filter(|id| !apres.annotations.iter().any(|a| a.id() == *id));
        let photos = (avant.images.iter().map(|i| i.id.as_str()))
            .filter(|id| !apres.images.iter().any(|i| i.id == *id));
        moi.remove_annotations(&avant.id, &notes.collect::<Vec<_>>());
        moi.remove_images(&avant.id, &photos.collect::<Vec<_>>());
    }
    moi.project
}

/// Ce qu'un autre a fait dans la salle, un à six gestes, tels qu'il les enverrait.
fn d_un_autre(base: &Project, graine: u64) -> Vec<(u64, GestePartage)> {
    let mut autre = Store::new("autre");
    let marque = sa_marque();
    autre.appareil = format!("appareil{marque}");
    autre.load_project(base.clone());
    assert!(autre.rejoindre(&marque, true, 1), "l'autre entre");
    let mut h = Hasard::de(graine);
    for n in 0..1 + h.sous(6) {
        un_geste(&mut autre, &mut h, (&marque, n));
        autre.partager_les_gestes();
    }
    let partis = autre.prendre_les_sortants().into_iter();
    let gestes = partis.filter_map(|s| match s.envoi {
        Envoi::Geste(g) => Some(g),
        _ => None,
    });
    (2..).zip(gestes).collect()
}

/// Range ce nœud dans le dossier du tableau, ou dans un neuf s'il n'y en a pas.
fn ranger(s: &mut Store, tableau: &str, id: &str) {
    let dossier = (s.active_board()).and_then(|b| b.folders.first().map(|d| d.id.clone()));
    let range = match dossier {
        Some(d) => s.ranger_dans_un_dossier(tableau, &d, &[id]).map(drop),
        None => (s.ranger_dans_un_dossier_neuf(tableau, "Rangé", &[id])).map(drop),
    };
    range.expect("le nœud se range");
}

/// Pose, écrit, déplace, élargit, range ou retire, sous sa marque : ses mots ne ressemblent à aucun autre.
fn un_geste(s: &mut Store, h: &mut Hasard, (marque, n): (&str, usize)) {
    let Some(board) = s.active_board() else {
        return;
    };
    let tableau = board.id.clone();
    let textes: Vec<String> = board
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect();
    let photos: Vec<String> = board.images.iter().map(|i| i.id.clone()).collect();
    let (x, y) = (h.reel() * 1600.0 - 800.0, h.reel() * 1200.0 - 600.0);
    match (
        h.sous(9),
        h.choisir(&textes).cloned(),
        h.choisir(&photos).cloned(),
    ) {
        (2, Some(id), _) => s.remove_annotations(&tableau, &[&id]),
        (3, Some(id), _) => {
            s.select_annotation(id, false);
            s.move_selected(&tableau, x, y);
        }
        (4, _, Some(id)) => s.remove_images(&tableau, &[&id]),
        (5, _, _) => s.add_image(
            &tableau,
            BoardImage::new(format!("{marque}-i{n}"), x, y, 120.0, 90.0),
        ),
        (6, Some(id), _) => s.update_annotation(&tableau, &id, |a| {
            if let Annotation::Text { text, .. } = a {
                *text = format!("{marque} récrit {n}");
            }
        }),
        (7, Some(id), _) => s.update_annotation(&tableau, &id, |a| {
            if let Annotation::Text { width, .. } = a {
                *width = Some(200.0 + x.abs());
            }
        }),
        (8, Some(id), _) => ranger(s, &tableau, &id),
        _ => s.add_annotation(
            &tableau,
            Annotation::text(
                format!("{marque}-t{n}"),
                x,
                y,
                format!("{marque} écrit {n}"),
            ),
        ),
    }
}

/// **Le mal du 🐞 419, joué par le singe** : l'autre pose des textes pendant l'absence, et l'index de l'écran les a au retour.
#[test]
fn bug_421_ce_qu_un_autre_a_pose_se_voit_au_retour() {
    use super::gestes_tests::Geste as G;
    let pose = r#"{"id":"m0","texte":"Une note","x":-515,"y":126}"#.to_string();
    let mut revenus = 0;
    for graine in 0..12 {
        let gestes = [
            G::Outil("glucose_poser_texte", pose.clone()),
            G::Partir,
            G::Peindre,
            G::Revenir(graine),
        ];
        // L'épreuve serait aveugle si rien n'arrivait.
        oublier();
        let mut app = GlucoseApp::new();
        gestes[..3].iter().for_each(|g| g.jouer(&mut app));
        assert!(revenir(&mut app, graine), "graine {graine} : il revient");
        let d_un_autre = |a: &Annotation| a.id().starts_with("b1-");
        let board = app.store.active_board().expect("un tableau");
        revenus += board.annotations.iter().filter(|a| d_un_autre(a)).count();
        if let Some(c) = super::jouer(&gestes) {
            panic!("graine {graine} : « {} » — {}", c.regle, c.detail);
        }
    }
    assert!(revenus > 6, "{revenus} textes d'un autre seulement");
}

/// **Les deux travaillent pendant l'absence, puis il revient** : rien ne se perd d'aucun côté, et tous voient le même document.
#[test]
fn absence_610_les_deux_ont_travaille_rien_ne_se_perd() {
    let mut rencontres = 0;
    for graine in 0..3000 {
        let mut h = Hasard::de(graine);
        let mut s = Store::new("le mien");
        s.appareil = "appareila1".into();
        for n in 0..3 + h.sous(4) {
            un_geste(&mut s, &mut h, ("d", n));
        }
        let base = s.project.clone();
        for n in 0..1 + h.sous(6) {
            un_geste(&mut s, &mut h, ("moi", n));
        }
        let joue = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rentrer(&mut s, &base, graine)
        }));
        assert!(joue.unwrap_or(false), "graine {graine}");
        let mots = |de: &str| {
            let notes = s.project.boards.iter().flat_map(|b| &b.annotations);
            notes
                .filter_map(Annotation::own_text)
                .any(|t| t.starts_with(de))
        };
        rencontres += usize::from(mots("moi") && mots(&sa_marque()));
    }
    assert!(rencontres > 1000, "{rencontres} rencontres seulement");
}

/// Absent deux fois de suite, de deux salles : ce que l'autre pose dans la seconde n'a le nom de rien de la première.
#[test]
fn singe_absent_deux_fois_l_autre_ne_redonne_aucun_nom() {
    use super::gestes_tests::Geste as G;
    let gestes = [G::Partir, G::Revenir(917), G::Partir, G::Revenir(936)];
    if let Some(c) = super::jouer(&gestes) {
        panic!("« {} » — {}", c.regle, c.detail);
    }
}

/// **L'onglet que je supprime pendant que l'autre y travaille revient tel qu'il l'a** ; s'il n'y a rien touché, il part. Et le singe
/// tombe encore si l'onglet revient sans raison, ou autrement que chez l'autre.
#[test]
fn singe_618_l_onglet_supprime_ne_revient_que_si_l_autre_y_a_travaille() {
    for graine in 0..24 {
        let mut s = Store::new("moi");
        let main = s.project.boards[0].id.clone();
        s.add_annotation(&main, Annotation::text("mot", 0.0, 0.0, "un mot"));
        let autre = s.add_board("Un autre onglet".to_string());
        s.set_active_board_id(main.clone());
        let base = s.project.clone();
        oublier();
        compter_une_salle();
        assert!(s.try_remove_board(&main).is_ok(), "supprimé");
        let gestes = d_un_autre(&base, graine);
        assert!(
            rentrer(&mut s, &base, graine),
            "graine {graine} : il revient"
        );
        let la_bas = rebatir(&base, &gestes, u64::MAX, Lecture::ParChamp);
        let revenu = s.project.boards.iter().any(|b| b.id == main);
        assert_eq!(revenu, la_bas.boards != base.boards, "graine {graine}");
        let ici = {
            let mut p = base.clone();
            p.boards.retain(|b| b.id == autre);
            p
        };
        let juge = |gestes: &[(u64, GestePartage)], apres: &Project| {
            let r = Rencontre {
                base: &base,
                ici: &ici,
                sans_les_partis: &ici,
                gestes,
            };
            retour_tests::ce_qui_s_est_perdu(&r, apres)
        };
        assert!(juge(&[], &base).is_some(), "revenu sans raison");
        if la_bas.boards != base.boards {
            assert_eq!(juge(&gestes, &la_bas), None, "graine {graine}");
            assert!(juge(&gestes, &ici).is_some(), "graine {graine} : perdu");
        }
    }
    oublier();
}

/// **Le singe n'excuse que mes rideaux personnels** : la salle n'en a rien. Le même rideau ouvert aux autres, ou un mot que mes lettres
/// n'ont pas dit, et il tombe encore.
#[test]
fn singe_596_seul_un_rideau_personnel_reste_ici_sans_faute() {
    oublier();
    compter_une_salle();
    let mut s = Store::new("moi");
    let main = s.project.boards[0].id.clone();
    s.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let base = s.project.clone();
    s.appareil = "appareila1".into();
    assert!(s.rejoindre("a1", true, 1), "j'entre");
    let moi = CurtainOwner {
        id: "moi".into(),
        name: "Moi".into(),
        color: "#ff0000".into(),
    };
    let rideau = s.creer_un_rideau("m", moi, 1).expect("un rideau");
    s.add_annotation(&rideau, Annotation::text("secret", 0.0, 0.0, "à moi"));
    let juge = |mut s: Store| {
        let ici = s.project.clone();
        let r = Rencontre {
            base: &base,
            ici: &ici,
            sans_les_partis: &ici,
            gestes: &[],
        };
        retour_tests::la_salle_en_voit_un_autre(&r, &mut s)
    };
    assert_eq!(juge(s.clone()), None, "mon rideau personnel");

    let mut ouvert = s.clone();
    ouvert.relier_a_la_salle(true);
    assert!(ouvert.ouvrir_mon_rideau(&rideau).is_some(), "ouvert");
    ouvert.partager_les_gestes();
    ouvert.prendre_les_sortants();
    assert!(
        juge(ouvert).is_some(),
        "ouvert aux autres, sans le leur dire"
    );

    let mut tu = s;
    let b = tu.project.boards.iter_mut().find(|b| b.id == main);
    (b.expect("le premier").annotations).push(Annotation::text("tu", 0.0, 500.0, "jamais dit"));
    assert!(juge(tu).is_some(), "un mot que la salle n'a pas");
    oublier();
}
