//! **Aucun bouton de l'écran sans sa commande** (fiche 689).

use super::*;
use crate::commandes::palette::{trouvees_pour, But};
use crate::ui::action_bar::{layout_action_bar, ActionBarClick};
use crate::ui::boutons::layout_topbar;
use crate::ui::options_de_fleche::{layout_options_de_fleche, Action};
use glucose_core::arrow::aspect::EPAISSEUR;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage};

/// La barre d'un nœud choisi.
pub(in crate::commandes) fn de_la_selection(clic: ActionBarClick) -> Commande {
    match clic {
        ActionBarClick::ToggleLock => Commande::Verrouiller,
        ActionBarClick::Delete => Commande::Supprimer,
        ActionBarClick::BasculerLOrigine => Commande::Barre(Barre::Origine),
        ActionBarClick::Faire(commande) => commande,
    }
}

/// La barre des flèches choisies.
pub(in crate::commandes) fn de_la_fleche(action: Action) -> Commande {
    use glucose_core::store::Reglage as R;
    Commande::Barre(Barre::Fleche(match action {
        Action::Regler(R::Courbe(false)) => Trait::Droite,
        Action::Regler(R::Courbe(true)) => Trait::Courbe,
        Action::Regler(R::DoubleSens(_)) => Trait::DoubleSens,
        // Quatre épaisseurs à l'écran, deux commandes : un cran de plus, un de moins y mènent toutes.
        Action::Regler(R::Epaisseur(_)) => Trait::Plus,
        Action::Regler(R::Relation(None)) => return Commande::Relation(None),
        Action::Regler(R::Relation(Some(p))) => {
            let rang = glucose_core::types::ArrowPredicate::ALL
                .iter()
                .position(|q| *q == p);
            return Commande::Relation(rang.and_then(|r| u8::try_from(r + 1).ok()));
        }
        Action::Ecrire => Trait::Ecrire,
        Action::Ancrer => Trait::TexteLie,
    }))
}

/// Un texte, deux photos, une flèche qui part du texte ; ces nœuds choisis.
fn avec(images: &[&str], notes: &[&str]) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.store = Store::new("barre-689");
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t", 0.0, 0.0, "un texte"));
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 900.0, 0.0);
    if let Annotation::Arrow { source_id, .. } = &mut fleche {
        *source_id = Some("t".into());
    }
    app.store.add_annotation(&board, fleche);
    for (id, x) in [("i", 1000.0), ("j", 1200.0)] {
        app.store
            .add_image(&board, BoardImage::new(id, x, 0.0, 100.0, 100.0));
    }
    app.store
        .set_selected_image_ids(images.iter().map(|s| s.to_string()).collect());
    app.store
        .set_selected_annotation_ids(notes.iter().map(|s| s.to_string()).collect());
    app
}

/// Elle existe, elle a un nom, et la palette la trouve par ce nom.
fn se_trouve(commande: Commande, bouton: &str) {
    assert!(
        Commande::toutes().contains(&commande),
        "« {bouton} » : {commande:?} n'est pas dans la table"
    );
    let nom = commande.nom();
    assert!(
        !nom.is_empty(),
        "« {bouton} » : {commande:?} n'a pas de nom"
    );
    assert!(
        trouvees_pour(&nom, But::Lancer, &|_| true).contains(&commande),
        "« {nom} » ne se trouve pas"
    );
}

/// **Un bouton de l'écran sans commande fait tomber cette épreuve** : la barre du haut, que le rail du téléphone montre aussi, la
/// barre d'un nœud choisi, celle d'une flèche. Les onglets et les rideaux tiennent par [`du_bouton`], qui ne compile pas sans eux.
#[test]
fn barre_689_chaque_bouton_de_l_ecran_a_sa_commande() {
    let app = avec(&[], &[]);
    let barre = layout_topbar(3000.0, &app.ui, &app.renderer.typography, 2);
    assert!(
        barre.buttons.len() > 12,
        "la barre entière : {}",
        barre.buttons.len()
    );
    for b in &barre.buttons {
        match du_bouton(&b.action) {
            Chemin::Commande(c) => {
                se_trouve(c, b.nom);
                assert!(
                    trouvees_pour(b.nom, But::Lancer, &|_| true).contains(&c),
                    "« {} », son mot à l'écran",
                    b.nom
                );
            }
            autre => assert_eq!((b.nom, autre), ("Trans-domaines", Chemin::PasFait)),
        }
    }
    let mut vus = 0;
    for (images, notes) in [
        (vec!["i"], vec![]),
        (vec!["i", "j"], vec!["t"]),
        (vec![], vec!["f"]),
    ] {
        let app = avec(&images, &notes);
        let ecran = app.ui.ecran_visible(app.taille_de_la_fenetre());
        let typo = &app.renderer.typography;
        let b = layout_action_bar(&app.store, typo, (ecran, 1.0), app.ui.origine_du_groupe)
            .expect("sa barre");
        for b in &b.buttons {
            se_trouve(de_la_selection(b.click), b.label);
            vus += 1;
        }
        if let Some(b) = layout_options_de_fleche(&app.store, typo, ecran, 1.0) {
            for b in &b.boutons {
                se_trouve(de_la_fleche(b.action), &format!("{:?}", b.contenu));
                vus += 1;
            }
        }
    }
    assert!(vus > 15, "{vus} boutons sous un choix");
}

/// **Chaque commande de tiroir ouvre le sien**, comme son bouton.
#[test]
fn barre_689_un_tiroir_s_ouvre_et_se_ferme() {
    for commande in Barre::toutes() {
        let Commande::Barre(Barre::Tiroir(tiroir)) = commande else {
            continue;
        };
        let mut app = avec(&[], &[]);
        let avant = app.dock_manager.is_open(tiroir);
        assert!(app.executer(commande));
        assert_ne!(
            app.dock_manager.is_open(tiroir),
            avant,
            "{}",
            commande.nom()
        );
        assert!(app.executer(commande));
        assert_eq!(
            app.dock_manager.is_open(tiroir),
            avant,
            "{}",
            commande.nom()
        );
    }
}

/// **L'aimant bascule, et le dit.**
#[test]
fn barre_689_l_aimant_dit_ce_qu_il_est() {
    let mut app = avec(&[], &[]);
    let avant = app.ui.smart_align;
    app.ui.current_toast = None;
    assert!(app.executer(Commande::Barre(Barre::Aimant)));
    assert_ne!(app.ui.smart_align, avant);
    assert!(app.ui.current_toast.is_some());
}

/// **L'épaisseur va d'un bout à l'autre par crans, et s'arrête** ; un `Ctrl+Z` défait un cran.
#[test]
fn barre_689_l_epaisseur_monte_par_crans_et_s_arrete() {
    let epaisseur = |app: &GlucoseApp| match app.store.selected_arrows()[..] {
        [Annotation::Arrow { stroke_width, .. }] => stroke_width.unwrap_or(EPAISSEUR),
        _ => panic!("la flèche est choisie"),
    };
    let mut app = avec(&[], &["f"]);
    let plus = Commande::Barre(Barre::Fleche(Trait::Plus));
    let depart = epaisseur(&app);
    let mut crans = 0;
    while app.s_applique(plus) {
        assert!(app.executer(plus));
        crans += 1;
        assert!(crans < 10, "elle s'arrête");
    }
    assert!(crans > 0 && epaisseur(&app) > depart);
    let bout = epaisseur(&app);
    app.executer(Commande::Annuler);
    assert!(epaisseur(&app) < bout);
    let texte = avec(&[], &["t"]);
    assert!(!texte.s_applique(plus), "rien à régler sur un texte");
}

/// **Le dernier onglet reste**, et l'on supprime celui qu'on regarde.
#[test]
fn barre_689_supprimer_l_onglet_regarde() {
    let mut app = avec(&[], &[]);
    let commande = Commande::Barre(Barre::SupprimerLOnglet);
    assert!(!app.s_applique(commande), "le dernier reste");
    let neuf = app.store.add_board("le second");
    app.store.set_active_board_id(&neuf);
    assert!(app.executer(commande));
    assert!(app.store.onglets().all(|(id, _, _)| id != neuf));
    assert!(!app.s_applique(commande));
}

/// **Un bouton d'un tiroir et sa commande font la même chose** (fiche 744), et la commande montre son tiroir : sans lui, un tri choisi par son
/// nom ne se verrait nulle part.
#[test]
fn barre_744_un_reglage_se_fait_par_son_nom() {
    use crate::dock::{reglage, Reglage};
    let mut vus = std::collections::BTreeSet::new();
    for (r, id, nom) in reglage::TOUS {
        assert!(vus.insert(id) && vus.insert(nom), "deux fois « {nom} »");
        assert_eq!(
            Commande::de_l_id(id),
            Some(Commande::Barre(Barre::Reglage(r)))
        );
        if r.ecrit() {
            continue;
        }
        let mut app = avec(&[], &[]);
        app.dock_manager.tout_fermer();
        app.dock_manager.pomodoro.left_seconds = 7;
        assert!(app.executer(Commande::Barre(Barre::Reglage(r))), "{nom}");
        let (dock, tiroir) = (
            &app.dock_manager,
            match r {
                Reglage::Tri(t) => {
                    assert_eq!(app.dock_manager.organize.sort_by, t);
                    TabId::Organize
                }
                Reglage::Disposition(d) => {
                    assert_eq!(app.dock_manager.organize.layout, d);
                    TabId::Organize
                }
                Reglage::Minuteur => {
                    assert!(app.dock_manager.pomodoro.running);
                    TabId::Pomodoro
                }
                _ => {
                    let p = &app.dock_manager.pomodoro;
                    assert!(!p.running && p.left_seconds == p.total_seconds, "{nom}");
                    TabId::Pomodoro
                }
            },
        );
        assert!(dock.is_open(tiroir), "{nom} ne se voit pas");
        // Une fois de plus : le tiroir ouvert le reste.
        assert!(app.executer(Commande::Barre(Barre::Reglage(r))));
        assert!(app.dock_manager.is_open(tiroir));
    }
}

/// « Retirer la planche » ne s'offre que s'il y en a une, et se défait.
#[test]
fn barre_744_la_planche_se_retire_par_son_nom() {
    let retirer = Commande::Barre(Barre::Reglage(crate::dock::Reglage::RetirerLaPlanche));
    let mut app = avec(&[], &[]);
    let b = app.store.project.active_board_id.clone();
    assert!(!app.s_applique(retirer));
    let zones = glucose_core::store::zones::rangee(("g", &["a", "b"]), (0.0, 0.0));
    app.store.poser_les_zones(&b, zones);
    assert!(app.executer(retirer));
    assert!(app.store.zones(&b).is_empty());
    assert!(app.executer(Commande::Annuler));
    assert_eq!(app.store.zones(&b).len(), 2);
}
