//! `Ctrl+F` joué sur le vrai `GlucoseApp` : la touche, l'écriture, Entrée, `F3`.

use crate::app::GlucoseApp;
use crate::commandes::palette::{But, Etat};
use crate::commandes::Commande;
use crate::ui::question::{Reponse, Suite};
use glucose_core::types::Annotation;

/// Une application à deux onglets ; « loin » est loin de la vue, sur le second.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let un = app.store.project.active_board_id.clone();
    let deux = app.store.add_board("Chimie");
    app.store.add_annotation(
        &un,
        Annotation::text("pres", 0.0, 0.0, "L'eau, ça mouille."),
    );
    app.store.add_annotation(
        &deux,
        Annotation::text("loin", 9000.0, 9000.0, "Eau = H2O. Deux hydrogènes."),
    );
    app.store.journal.clear();
    app
}

/// Écrit dans le champ de la question, comme le clavier, puis laisse la palette le suivre (une image).
fn ecrire(app: &mut GlucoseApp, texte: &str) {
    if let Some((q, _)) = &mut app.ui.question {
        q.champ.as_mut().expect("un champ").texte = texte.to_string();
    }
    app.suivre_la_palette();
}

fn etat(app: &GlucoseApp) -> Etat {
    match &app.ui.question {
        Some((_, Suite::Palette(e))) => e.clone(),
        autre => panic!("pas de palette : {autre:?}"),
    }
}

/// **`Ctrl+F` ouvre la recherche**, qui trouve dans tous les onglets, sans majuscules ni accents, et
/// dit combien.
#[test]
fn ctrl_f_trouve_dans_tous_les_onglets() {
    let mut app = app();
    assert!(app.executer(Commande::Chercher));
    assert_eq!(etat(&app).but, But::Chercher);
    ecrire(&mut app, "EAU");
    let e = etat(&app);
    let ids: Vec<_> = e.trouves.iter().filter_map(|t| t.id.clone()).collect();
    assert_eq!(ids, ["pres", "loin"]);
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert!(q.texte.starts_with("2 résultats"), "{}", q.texte);
    let (_, r) = (q.choix.iter())
        .find(|(l, _)| l == "Eau = H2O.")
        .expect("la phrase, seule dans sa rangée");
    let precision = q.precisions.iter().find(|(p, _)| p == r).map(|(_, p)| p);
    assert!(
        precision.is_some_and(|p| p.texte.contains("Chimie") && p.eclats == [(0, 3)]),
        "l'onglet, et le mot éclairé : {:?}",
        q.choix
    );
    ecrire(&mut app, "feu");
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert!(q.texte.contains("Aucun résultat"), "{}", q.texte);
    assert!(q.choix.is_empty());
}

/// **Entrée va au résultat** (TROUVE-2) : son onglet, le nœud choisi, la caméra qui vole — et rien
/// dans le journal.
#[test]
fn entree_va_au_resultat_sans_rien_ecrire() {
    let mut app = app();
    let profondeur = app.store.undo_depth();
    app.executer(Commande::Chercher);
    ecrire(&mut app, "hydrogenes");
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert!(app.ui.question.is_none(), "la palette se ferme");
    let deux = app.store.project.boards[1].id.clone();
    assert_eq!(app.store.project.active_board_id, deux, "son onglet");
    assert_eq!(
        app.store.selected_annotation_ids,
        ["loin"],
        "le nœud choisi"
    );
    assert!(app.vol.en_cours(), "la caméra vole");
    assert_eq!(
        app.store.undo_depth(),
        profondeur,
        "le journal n'en sait rien"
    );
}

/// **`F3` va au suivant, `Maj+F3` au précédent**, en boucle, sans rouvrir la palette ; sans
/// recherche, `F3` l'ouvre.
#[test]
fn f3_va_au_suivant_en_boucle() {
    let mut app = app();
    assert!(app.executer(Commande::ResultatSuivant));
    assert!(
        matches!(app.ui.question, Some((_, Suite::Palette(ref e))) if e.but == But::Chercher),
        "sans recherche, F3 l'ouvre"
    );
    ecrire(&mut app, "eau");
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert_eq!(app.store.selected_annotation_ids, ["pres"]);
    app.executer(Commande::ResultatSuivant);
    assert!(app.ui.question.is_none(), "pas de palette");
    assert_eq!(app.store.selected_annotation_ids, ["loin"]);
    app.executer(Commande::ResultatSuivant);
    assert_eq!(app.store.selected_annotation_ids, ["pres"], "en boucle");
    app.executer(Commande::ResultatPrecedent);
    assert_eq!(app.store.selected_annotation_ids, ["loin"]);
}

/// **Le document change entre deux `F3`** : la recherche se refait sur ce qu'il est devenu.
#[test]
fn f3_cherche_dans_le_document_tel_qu_il_est() {
    let mut app = app();
    app.executer(Commande::Chercher);
    ecrire(&mut app, "eau");
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    let un = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&un, &["pres"]);
    app.executer(Commande::ResultatSuivant);
    assert_eq!(
        app.store.selected_annotation_ids,
        ["loin"],
        "le seul qui reste"
    );
    let deux = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&deux, &["loin"]);
    app.executer(Commande::ResultatSuivant);
    assert!(app.ui.question.is_some(), "plus rien : la palette s'ouvre");
}

/// **Au doigt** : « Chercher… » au menu du vide, qui fait ce que fait `Ctrl+F`.
#[test]
fn le_menu_du_vide_porte_chercher() {
    use crate::ui::context_menu::MenuAction;
    assert_eq!(MenuAction::Chercher.commande(), Some(Commande::Chercher));
}

/// **Un résultat rangé dans un dossier** : on y entre, la pile des dossiers se refait, et la rangée
/// dit l'onglet qui le porte. La preuve à l'envers : son tableau n'est pas un onglet.
#[test]
fn un_resultat_dans_un_dossier_s_atteint() {
    let mut app = app();
    let un = app.store.project.active_board_id.clone();
    let mut dossier = glucose_core::types::CanvasFolder::new("", "Archives", "");
    (dossier.x, dossier.y) = (-5000.0, -5000.0);
    app.store.create_folder(&un, dossier);
    let dedans = app.store.project.boards[0].folders[0]
        .child_board_id
        .clone();
    assert!(
        app.store.onglets().all(|(id, _, _)| id != dedans),
        "ce n'est pas un onglet"
    );
    app.store.add_annotation(
        &dedans,
        Annotation::text("range", 0.0, 0.0, "Une vieille note sur l'eau."),
    );
    app.executer(Commande::Chercher);
    ecrire(&mut app, "vieille");
    let (q, _) = app.ui.question.as_ref().expect("la question");
    let premier_onglet = app.store.onglets().next().map(|(_, n, _)| n.to_string());
    assert!(
        q.precisions[0].1.texte.ends_with(&premier_onglet.unwrap()),
        "l'onglet qui le porte : {:?}",
        q.precisions
    );
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert_eq!(app.store.project.active_board_id, dedans, "on y entre");
    assert_eq!(
        app.store.folder_path().last().map(String::as_str),
        Some("Archives"),
        "par son dossier"
    );
    assert_eq!(app.store.selected_annotation_ids, ["range"]);
}

/// **Les raccourcis de la recherche** : `Ctrl+F` cherche (décision du 13/10 : tout cadrer est passé
/// à `Alt+F`), `F3` et `Maj+F3` vont au suivant et au précédent.
#[test]
fn ctrl_f_et_f3_sont_a_la_recherche() {
    use glucose_core::raccourcis::Accord;
    let app = app();
    let accords = |id: &str| app.ui.clavier.accords_de(id);
    assert_eq!(accords("chercher"), [Accord::lire("Ctrl+F").unwrap()]);
    assert_eq!(accords("chercher.suivant"), [Accord::lire("F3").unwrap()]);
    assert_eq!(
        accords("chercher.precedent"),
        [Accord::lire("Maj+F3").unwrap()]
    );
    assert_eq!(accords("tout-cadrer"), [Accord::lire("Alt+F").unwrap()]);
}

/// **L'index suit le document** : un nœud posé pendant qu'on cherche se trouve à la lettre suivante.
#[test]
fn l_index_suit_le_document() {
    let mut app = app();
    assert_eq!(app.chercher_dans_le_document("braise").len(), 0);
    let un = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&un, Annotation::text("feu", 0.0, 0.0, "Une braise."));
    assert_eq!(app.chercher_dans_le_document("braise").len(), 1);
}

/// **Une flèche trouvée par ce qu'elle dit** : Entrée la choisit et vole jusqu'à son encre, comme
/// `F` la cadrerait. Elle n'a pas de boîte où s'accrocher : sans son emprise, la vue restait où elle
/// était.
#[test]
fn entree_vole_jusqu_a_une_fleche() {
    let mut app = app();
    let un = app.store.project.active_board_id.clone();
    let mut fleche = Annotation::arrow("vapeur", 4000.0, 0.0, 4400.0, 100.0);
    if let Annotation::Arrow { text, .. } = &mut fleche {
        *text = Some("devient de la vapeur".to_string());
    }
    app.store.add_annotation(&un, fleche);
    app.executer(Commande::Chercher);
    ecrire(&mut app, "vapeur");
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert_eq!(app.store.selected_annotation_ids, ["vapeur"]);
    let vue = app.vol.cible().expect("la caméra vole");
    let (l, h) = app.taille_de_la_fenetre();
    let bandeau = f64::from(app.ui.header_height());
    let centre = (
        (f64::from(l) / 2.0 - vue.x) / vue.scale,
        (bandeau + (f64::from(h) - bandeau) / 2.0 - vue.y) / vue.scale,
    );
    assert!(
        (centre.0 - 4200.0).abs() < 1e-6 && (centre.1 - 50.0).abs() < 1e-6,
        "le centre de son encre au centre de l'écran : {centre:?}"
    );
}

/// **Une rangée se lit comme le nœud** (fiche 196) : sans les signes du Markdown, le mot cherché situé dans la phrase montrée.
#[test]
fn recherche_196_la_rangee_se_lit_sans_les_signes() {
    let mut app = app();
    let un = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &un,
        Annotation::text("gras", 0.0, 400.0, "Le **chat** dort.\nLa suite."),
    );
    app.executer(Commande::Chercher);
    ecrire(&mut app, "chat");
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert_eq!(q.choix[0].0, "Le chat dort.", "{:?}", q.choix);
    assert_eq!(q.precisions[0].1.eclats, [(3, 7)], "{:?}", q.precisions);
}

/// **`Ctrl+F` et `Ctrl+Maj+P` pendant qu'on écrit** : le texte en cours se valide, la recherche ou
/// la palette s'ouvre, et ce qu'on tape ensuite ne s'ajoute plus au nœud (🐞 38).
#[test]
fn ctrl_f_pendant_la_saisie_valide_et_cherche() {
    use crate::interactions::shortcuts::Frappe;
    use winit::keyboard::{Key, ModifiersState};
    let maj = ModifiersState::CONTROL | ModifiersState::SHIFT;
    for (lettre, mods, but) in [
        ("f", ModifiersState::CONTROL, But::Chercher),
        ("P", maj, But::Lancer),
    ] {
        let mut app = app();
        app.start_text_edit("pres".to_string(), "L'eau, ça mouille.".to_string());
        app.modifiers = mods;
        let touche = Key::Character(lettre.into());
        app.frapper(&Frappe {
            logique: &touche,
            raccourci: touche.clone(),
            appuyee: true,
            texte: Some(lettre),
            repetee: false,
        });
        assert!(
            app.editing_session.is_none(),
            "{lettre} : le texte se valide"
        );
        assert_eq!(etat(&app).but, but);
    }
}

/// Les fonctions que la recherche nomme, telles qu'elle les écrit.
fn fonctions(app: &GlucoseApp) -> Vec<String> {
    let (q, _) = app.ui.question.as_ref().expect("la question");
    (q.choix.iter())
        .filter(|(_, r)| matches!(r, Reponse::De(crate::ui::question::Famille::Fonction, _)))
        .map(|(l, _)| l.clone())
        .collect()
}

/// **`Ctrl+F` trouve aussi une fonction** (fiche 666), sous les textes : Entrée va au texte, la fonction attend qu'on la choisisse.
#[test]
fn chercher_666_une_fonction_se_trouve_sous_les_textes() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::text("mot", 50.0, 400.0, "Grouper les photos"),
    );
    app.store.set_selected_annotation_ids(vec!["pres".into()]);
    app.executer(Commande::Chercher);
    assert_eq!(fonctions(&app), ["Toutes les fonctions…"], "rien d'écrit");
    ecrire(&mut app, "g");
    assert!(fonctions(&app).is_empty(), "une lettre ne nomme rien");
    ecrire(&mut app, "grouper");
    let dites = fonctions(&app);
    assert!(
        dites
            .iter()
            .any(|f| f.starts_with("Grouper dans une membrane")),
        "{dites:?}"
    );
    assert!(dites.len() <= 3);
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert_eq!(
        q.choix[q.focus].1,
        Reponse::Choix(0),
        "le texte en évidence"
    );
    assert!(
        matches!(q.choix[0].1, Reponse::Choix(0)),
        "et le texte d'abord"
    );
    let combien = |app: &GlucoseApp| app.store.active_board().expect("").annotations.len();
    let avant = combien(&app);
    let rang = (q.choix.iter())
        .find(|(l, _)| l.starts_with("Grouper dans"))
        .expect("elle")
        .1;
    app.repondre_a_la_question(Some(rang));
    assert_eq!(
        combien(&app),
        avant + 1,
        "elle a groupé ce qui était choisi"
    );
}

/// Ce qui ne s'applique pas ne se nomme pas, et la recherche ne se propose pas elle-même.
#[test]
fn chercher_666_seulement_ce_qui_s_applique() {
    let mut app = app();
    app.store.clear_selection();
    app.executer(Commande::Chercher);
    ecrire(&mut app, "grouper");
    assert!(
        !fonctions(&app)
            .iter()
            .any(|f| f.starts_with("Grouper dans")),
        "rien de choisi"
    );
    ecrire(&mut app, "chercher");
    assert!(!fonctions(&app).iter().any(|f| f.starts_with("Chercher…")));
}

/// **Sans texte trouvé, Entrée ne lance rien** : la fonction se voit, il faut la choisir.
#[test]
fn chercher_666_entree_ne_lance_jamais_une_fonction() {
    let mut app = app();
    app.store.set_selected_annotation_ids(vec!["pres".into()]);
    app.executer(Commande::Chercher);
    ecrire(&mut app, "supprimer");
    assert!(!fonctions(&app).is_empty(), "elle se voit");
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert!(q.choix.get(q.focus).is_none(), "rien en évidence");
}

/// Rien d'écrit, la dernière rangée mène à toutes les fonctions.
#[test]
fn chercher_666_toutes_les_fonctions() {
    let mut app = app();
    app.executer(Commande::Chercher);
    app.repondre_a_la_question(Some(Reponse::De(crate::ui::question::Famille::Fonction, 0)));
    assert_eq!(etat(&app).but, But::Lancer);
}

/// **Un grand document n'arrête pas la fenêtre** (INDEX-2) : elle s'ouvre avant qu'il soit lu, dit qu'il se lit, et montre ce qu'elle
/// trouve sans qu'on retape rien. Un document qui change ensuite ne vide pas la liste.
#[test]
fn index_704_un_grand_document_se_lit_pendant_qu_on_ecrit() {
    let mut app = app();
    let b = app.store.active_board_mut().expect("un tableau");
    for i in 0..60_000 {
        let dit = format!("La version {i} du plan {}", i % 700);
        b.annotations
            .push(Annotation::text(format!("t{i}"), 0.0, 0.0, dit));
    }
    app.executer(Commande::Chercher);
    assert!(
        app.ui.index_de_recherche.lu().is_none(),
        "elle s'ouvre avant"
    );
    ecrire(&mut app, "version 59999");
    let dit = |app: &GlucoseApp| {
        app.ui
            .question
            .as_ref()
            .expect("la palette")
            .0
            .texte
            .clone()
    };
    assert_eq!(dit(&app), "Je lis le document…");
    let mut images = 0;
    while app.ui.index_de_recherche.lu().is_none() {
        app.suivre_la_palette();
        images += 1;
        assert!(images < 100_000, "il ne finit pas");
    }
    assert!(images > 1, "{images}");
    assert!(dit(&app).starts_with("1 résultat."), "{}", dit(&app));

    let un = app.store.project.active_board_id.clone();
    let neuf = Annotation::text("neuf", 0.0, 0.0, "La version 59999 encore");
    app.store.add_annotation(&un, neuf);
    ecrire(&mut app, "version 5999");
    assert!(!dit(&app).starts_with("Je lis"), "la liste d'avant reste");
    while app.ui.index_de_recherche.lu().is_none() {
        app.suivre_la_palette();
    }
    assert!(dit(&app).starts_with("17 résultats."), "{}", dit(&app));
}

/// **L'interface neuve ne perd aucun bouton de l'ancienne barre** : le mot écrit dessus, tapé dans « Chercher », nomme sa fonction, au
/// PC et au téléphone, rien de choisi comme quelque chose de choisi. Tous ceux qui manquent se disent d'un coup.
#[test]
fn chercher_708_chaque_bouton_de_l_ancienne_barre_se_tape() {
    use crate::commandes::barre::{du_bouton, Chemin};
    let ancienne = GlucoseApp::new();
    let typo = &ancienne.renderer.typography;
    let barre = crate::ui::boutons::layout_topbar(3000.0, &ancienne.ui, typo, 2);
    let (mut manquent, mut vus) = (Vec::new(), 0);
    for (telephone, choisi) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut app = app();
        app.ui.neuve = Some(Default::default());
        app.ui.documents_ranges = telephone;
        app.store.clear_selection();
        if choisi {
            app.store.set_selected_annotation_ids(vec!["pres".into()]);
        }
        app.executer(Commande::Chercher);
        for b in &barre.buttons {
            let Chemin::Commande(voulue) = du_bouton(&b.action) else {
                assert_eq!(b.nom, "Trans-domaines", "le seul qui n'est pas fait");
                continue;
            };
            if !app.s_applique(voulue) {
                // Un seul texte choisi : le bouton aussi répond qu'il n'y a rien à ranger.
                assert_eq!((b.nom, choisi), ("Ranger", true));
                continue;
            }
            ecrire(&mut app, b.nom);
            let dites = etat(&app).fonctions;
            let montrees = fonctions(&app).len();
            vus += 1;
            if !dites.iter().take(montrees).any(|c| *c == voulue) {
                let dites: Vec<_> = dites.iter().map(|c| c.nom()).collect();
                manquent.push(format!(
                    "« {} » (téléphone {telephone}, choisi {choisi}) : {dites:?}",
                    b.nom
                ));
            }
        }
    }
    assert!(vus > 60, "{vus} boutons tapés");
    assert!(manquent.is_empty(), "{}", manquent.join("\n"));
}
