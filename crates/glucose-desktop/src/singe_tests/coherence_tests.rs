//! **Le document cohérent** : ce que le singe vérifie après chaque geste (fiche 230).

use crate::app::GlucoseApp;
use crate::interactions::temps::vu;
use glucose_core::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

/// **Le document est-il cohérent ?** Aucun identifiant deux fois dans un tableau ; chaque bout
/// de flèche nommé est un nœud de ce tableau ; les membranes forment un arbre.
///
/// Une seule excuse, après une salle : le bout vient d'être rangé dans un dossier par un autre pendant que j'en tirais la flèche, et
/// chacun la garde ([`super::retour_tests::la_salle_en_voit_un_autre`] compare les deux). Elle s'en va avec le 🐞 618.
pub(super) fn incoherence(p: &Project) -> Option<String> {
    let ranges = match super::absence_tests::a_connu_une_salle() {
        true => ranges_dans_un_dossier(p),
        false => HashSet::new(),
    };
    for b in &p.boards {
        let mut vus = HashSet::new();
        let ids = b
            .annotations
            .iter()
            .map(Annotation::id)
            .chain(b.images.iter().map(|i| i.id.as_str()))
            .chain(b.folders.iter().map(|f| f.id.as_str()));
        for id in ids {
            if !vus.insert(id) {
                return Some(format!("« {id} » deux fois dans le tableau {}", b.id));
            }
        }
        for a in &b.annotations {
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            {
                for bout in [source_id, target_id].into_iter().flatten() {
                    if !vus.contains(bout.as_str()) && !ranges.contains(bout.as_str()) {
                        return Some(format!("la flèche {} vise « {bout} », absent", a.id()));
                    }
                }
            }
        }
        if let Some(cycle) = cycle_de_membranes(b) {
            return Some(cycle);
        }
    }
    None
}

/// Ce que contiennent les tableaux qu'un dossier ouvre.
fn ranges_dans_un_dossier(p: &Project) -> HashSet<&str> {
    let dossiers = p.boards.iter().flat_map(|b| &b.folders);
    let ouverts: HashSet<&str> = dossiers.map(|f| f.child_board_id.as_str()).collect();
    (p.boards.iter().filter(|b| ouverts.contains(b.id.as_str())))
        .flat_map(|b| {
            let notes = b.annotations.iter().map(Annotation::id);
            notes.chain(b.images.iter().map(|i| i.id.as_str()))
        })
        .collect()
}

/// **Les membranes forment un arbre** (graine 328) : en remontant d'un nœud à sa membrane, puis
/// à celle qui la contient, on ne repasse jamais par la même. Un cycle — A dans B, B dans A —
/// faisait déborder la pile de tout ce qui descend l'arbre (`glucose_disposer`).
fn cycle_de_membranes(b: &Board) -> Option<String> {
    let parent: HashMap<&str, &str> = b
        .annotations
        .iter()
        .filter_map(|a| Some((a.id(), a.membrane_id()?)))
        .collect();
    for depart in parent.keys() {
        let (mut vus, mut ici) = (HashSet::new(), *depart);
        while let Some(&p) = parent.get(ici) {
            if !vus.insert(p) {
                return Some(format!(
                    "les membranes de « {depart} » tournent en rond (« {p} »)"
                ));
            }
            ici = p;
        }
    }
    None
}

/// **Ce que l'index rend est ce que le document porte** (🐞 419) : hors d'un geste, chaque texte et chaque photo du tableau
/// regardé se retrouve à sa place. Un texte que l'index ignore n'est ni posé ni remplacé par ses barres, et sa lueur, qui se
/// lit dans le document, reste seule à l'écran.
///
/// Le document est **celui que l'écran montre** : dans la Time Machine, l'instant regardé, et non le présent, qui garde sa
/// version pendant qu'un autre tableau lui est prêté à chaque instant (🐞 426).
pub(super) fn un_noeud_que_l_index_perd(app: &mut GlucoseApp) -> Option<String> {
    let store = vu(&app.store, &app.disque.voyage);
    if store.in_live_edit() || app.renderer.focus.membrane().is_some() {
        return None;
    }
    let board = store.active_board()?;
    let debut = board.images.len();
    let photos = (board.images.iter().enumerate()).map(|(i, p)| (i, p.id.clone(), p.rect()));
    let textes = (board.annotations.iter().enumerate())
        .filter(|(_, a)| matches!(a, Annotation::Text { .. }))
        .filter_map(|(i, a)| Some((debut + i, a.id().to_string(), a.rect()?)));
    let noeuds: Vec<_> = photos.chain(textes).collect();
    noeuds.into_iter().find_map(|(rang, id, r)| {
        let zone = (r.left, r.top, r.right(), r.bottom());
        let rangs = app.renderer.rangs_du_present(store, zone);
        (!rangs.contains(&(rang as u32)))
            .then(|| format!("« {id} » (rang {rang}) absent de l'index"))
    })
}

/// **Un geste abandonné rend l'index avec le document** (🐞 419) : le retrait l'avait remis d'accord en plein geste, et la
/// version, qui ne bouge pas, disait à tort qu'il l'était encore.
#[test]
fn bug_419_un_retrait_abandonne_rend_le_noeud_a_l_ecran() {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    for (k, id) in ["a", "b", "c"].into_iter().enumerate() {
        let t = Annotation::text(id, k as f64 * 3000.0, 0.0, "des mots");
        app.store.add_annotation(&tableau, t);
    }
    assert_eq!(un_noeud_que_l_index_perd(&mut app), None);
    for finir in [
        |app: &mut GlucoseApp| assert!(app.store.cancel_live_edit()),
        |app: &mut GlucoseApp| {
            let t = Annotation::text("a", 0.0, 0.0, "des mots");
            let tableau = app.store.project.active_board_id.clone();
            app.store.add_annotation(&tableau, t);
            app.store.end_live_edit();
        },
    ] {
        app.store.begin_live_edit();
        app.store.remove_annotations(&tableau, &["a"]);
        // Une image, en plein geste.
        app.renderer
            .rangs_du_present(&app.store, (0.0, 0.0, 10.0, 10.0));
        finir(&mut app);
        assert_eq!(un_noeud_que_l_index_perd(&mut app), None);
    }
}

#[test]
fn singe_230_un_cycle_de_membranes_est_incoherent() {
    let mut p = Project::new("cycle");
    let b = &mut p.boards[0];
    for (id, dans) in [("A", "B"), ("B", "A")] {
        let mut m = Annotation::membrane(id, 0.0, 0.0, 100.0, 100.0);
        if let Annotation::Membrane { membrane_id, .. } = &mut m {
            *membrane_id = Some(dans.into());
        }
        b.annotations.push(m);
    }
    assert!(incoherence(&p).is_some_and(|d| d.contains("tournent en rond")));
}

/// **La frise de la Time Machine se parcourt, et chaque instant montre ses nœuds** (🐞 426) : l'onglet ouvert ici est né
/// après eux, le tableau d'avant lui est donc prêté au présent. La garde lisait le présent, que l'écran ne montre pas.
#[test]
fn bug_426_chaque_instant_parcouru_montre_ses_noeuds() {
    use super::gestes_tests::Geste as G;
    use crate::commandes::Commande;
    let commande =
        |c: Commande| G::Commande(Commande::toutes().iter().position(|t| *t == c).unwrap());
    let mut app = GlucoseApp::new();
    let gestes = [
        G::Deposer(169, 264),
        commande(Commande::TimeMachine),
        commande(Commande::NouvelOnglet),
        G::Aller(17.2, 144.3),
        G::Appuyer(winit::event::MouseButton::Left),
        G::Aller(104.5, 64.6),
    ];
    let mut instants = Vec::new();
    for g in gestes {
        g.jouer(&mut app);
        assert_eq!(un_noeud_que_l_index_perd(&mut app), None, "{g:?}");
        if app.disque.voyage.is_some() {
            let photos = app.vu().active_board().map(|b| b.images.len());
            instants.push((app.store.version, photos));
            if let Some(d) = std::env::var_os("GLUCOSE_SINGE_PNG") {
                app.pixmap = None;
                app.une_image_sans_fenetre((1000, 700));
                let nom = format!("passe-{}.png", photos.unwrap_or(9));
                app.pixmap
                    .as_ref()
                    .unwrap()
                    .save_png(std::path::Path::new(&d).join(nom))
                    .unwrap();
            }
        }
    }
    let version = app.store.version;
    assert_eq!(
        instants,
        [(version, Some(0)), (version, Some(1))],
        "deux instants du passé, sous une seule version du présent"
    );
}

/// **Le singe n'excuse qu'une flèche, celle d'un bloc rangé dans un dossier après une salle** : sur un autre onglet, nulle part, ou sans
/// salle, il tombe encore.
#[test]
fn singe_618_une_seule_fleche_sans_bout_s_excuse() {
    use glucose_core::store::Store;
    let (dossier, onglet, nulle_part) = ("range", "ailleurs", "parti");
    let document = |bout: &str| {
        let mut s = Store::new("x");
        let main = s.project.boards[0].id.clone();
        let autre = s.add_board("Un autre onglet".to_string());
        s.add_annotation(&autre, Annotation::text(onglet, 0.0, 0.0, "ailleurs"));
        s.add_annotation(&main, Annotation::text(dossier, 0.0, 0.0, "rangé"));
        (s.ranger_dans_un_dossier_neuf(&main, "Archives", &[dossier])).expect("rangé");
        let mut fleche = Annotation::arrow("fl", 0.0, 0.0, 300.0, 300.0);
        if let Annotation::Arrow { source_id, .. } = &mut fleche {
            *source_id = Some(bout.into());
        }
        let b = s.project.boards.iter_mut().find(|b| b.id == main);
        b.expect("le premier").annotations.push(fleche);
        s.project
    };
    super::absence_tests::oublier();
    assert!(incoherence(&document(dossier)).is_some(), "sans salle");
    super::absence_tests::compter_une_salle();
    assert_eq!(incoherence(&document(dossier)), None, "rangé");
    assert!(incoherence(&document(onglet)).is_some(), "un autre onglet");
    assert!(incoherence(&document(nulle_part)).is_some(), "nulle part");
    super::absence_tests::oublier();
}
