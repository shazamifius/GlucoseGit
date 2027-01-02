use super::*;
use crate::commandes::Commande;
use crate::ui::ActiveTool;

fn carte(app: &GlucoseApp) -> Option<String> {
    let la = app
        .store
        .active_board()
        .and_then(|b| b.annotation(BIENVENUE));
    match la {
        Some(Annotation::Text { text, .. }) => Some(text.clone()),
        _ => None,
    }
}

/// Une idée posée par l'outil, puis écrite, loin de la carte.
fn ecrire(app: &mut GlucoseApp, dit: &str) {
    app.ui.active_tool = ActiveTool::Text;
    assert!(app.place_with_tool(2_000.0, 2_000.0));
    app.editing_session.as_mut().expect("on écrit").buffer = dit.into();
    app.commit_editing();
}

#[test]
fn accueil_606_la_premiere_idee_ecrite_le_fait_partir_et_annuler_rend_les_deux() {
    let mut app = GlucoseApp::new();
    let avant = carte(&app).expect("il est là");
    ecrire(&mut app, "Le pain coûte trop cher");
    assert_eq!(carte(&app), None, "il laisse la place");
    assert!(app.executer(Commande::Annuler));
    assert_eq!(carte(&app), Some(avant), "d'un seul « Annuler »");
    let textes = app
        .store
        .active_board()
        .expect("un tableau")
        .annotations
        .len();
    assert_eq!(textes, 1, "et l'idée avec");
    assert!(app.executer(Commande::Retablir));
    assert_eq!(carte(&app), None);
}

/// Ce qui est choisi le reste : la touche `Suppr`, juste après avoir écrit, supprime l'idée.
#[test]
fn accueil_606_il_n_emporte_pas_le_choix() {
    let mut app = GlucoseApp::new();
    ecrire(&mut app, "Une idée de trop");
    assert_eq!(
        app.store.compte_de_la_selection(),
        1,
        "l'idée reste choisie"
    );
    assert!(app.executer(Commande::Supprimer));
    let la = app.store.active_board().expect("un tableau");
    assert!(la.annotations.is_empty());
}

/// Une idée laissée vide, ou pas encore écrite, n'en est pas une.
#[test]
fn accueil_606_rien_d_ecrit_il_reste() {
    for dit in ["", "  ", DE_NAISSANCE[0]] {
        let mut app = GlucoseApp::new();
        ecrire(&mut app, dit);
        assert!(carte(&app).is_some(), "« {dit} »");
    }
}

/// Ce que l'utilisateur en a fait est à lui.
#[test]
fn accueil_606_touche_il_est_a_lui() {
    type Geste = fn(&mut GlucoseApp, &str);
    let gestes: [(&str, Geste); 4] = [
        ("déplacé", |app, b| {
            app.store.update_annotation(b, BIENVENUE, |a| {
                if let Annotation::Text { x, .. } = a {
                    *x = 40.0;
                }
            });
        }),
        ("récrit", |app, b| {
            app.store.update_annotation(b, BIENVENUE, |a| {
                if let Annotation::Text { text, .. } = a {
                    text.push_str(" À moi.");
                }
            });
        }),
        ("coloré", |app, b| {
            app.store
                .colorer(b, &[BIENVENUE.to_string()], Some("#ff0000"));
        }),
        ("relié", |app, b| {
            let mut fleche = Annotation::arrow("f", 0.0, 0.0, 900.0, 900.0);
            if let Annotation::Arrow { source_id, .. } = &mut fleche {
                *source_id = Some(BIENVENUE.into());
            }
            app.store.add_annotation(b, fleche);
        }),
    ];
    for (quoi, geste) in gestes {
        let mut app = GlucoseApp::new();
        let b = app.store.project.active_board_id.clone();
        geste(&mut app, &b);
        ecrire(&mut app, "Une idée");
        assert!(carte(&app).is_some(), "{quoi}, il reste");
    }
}

/// **Dans la neuve, il dit les mots de l'écran**, en trois lignes, et aucune touche ; sans rien à annuler ni à enregistrer.
#[test]
fn accueil_606_dans_la_neuve_il_dit_ce_qui_est_a_l_ecran() {
    for ecran in [(360.0, 780.0), (1_920.0, 1_080.0)] {
        let mut app = GlucoseApp::new();
        app.basculer_l_interface();
        app.montrer_l_accueil(ecran);
        let dit = carte(&app).expect("il est là");
        for mot in ["Texte", "Flèche", "Entourer", "Chercher"] {
            assert!(dit.contains(&format!("**{mot}**")), "{mot}");
            let typo = &app.renderer.typography;
            let r = crate::ui::neuve::rangee::placer(&app.store, &app.ui, typo, ecran);
            let cases = r.expect("la rangée").cases;
            assert!(
                cases.iter().any(|c| c.mot == mot),
                "« {mot} » n'est pas à l'écran"
            );
        }
        assert!(!dit.contains('`') && !dit.contains("clic") && !dit.contains("molette"));
        let (_, corps) = dit.split_once("\n\n").expect("son titre");
        assert_eq!(corps.lines().count(), 3);
        assert_eq!(app.store.undo_depth(), 0, "rien à annuler");
        assert!(!app.is_dirty(), "rien à enregistrer");
        let depart = app.disque.depart.as_ref().expect("l'état de départ");
        let textes = |p: &glucose_core::types::Project| p.boards[0].annotations.clone();
        assert_eq!(
            textes(depart),
            textes(&app.store.project),
            "l'état de départ"
        );
        ecrire(&mut app, "Courses");
        assert_eq!(carte(&app), None);
    }
}

/// **Lire n'est pas écrire** (🐞 674) : un vieux texte ouvert puis refermé tel quel laisse la carte où elle est. Un mot de plus, elle part.
#[test]
fn accueil_674_lire_un_texte_ne_la_fait_pas_partir() {
    for ecrit in [false, true] {
        let mut app = GlucoseApp::new();
        let b = app.store.project.active_board_id.clone();
        app.store
            .add_annotation(&b, Annotation::text("vieux", 2_000.0, 0.0, "une idée"));
        app.start_text_edit("vieux".into(), "une idée".into());
        if ecrit {
            app.editing_session.as_mut().expect("on écrit").buffer = "une idée de plus".into();
        }
        app.commit_editing();
        assert_eq!(carte(&app).is_some(), !ecrit, "écrit : {ecrit}");
    }
}
