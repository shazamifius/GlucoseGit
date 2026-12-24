//! PARTAGE-4 — à qui son rideau est ouvert, dans l'application : la languette, la question, et ce que voit un autre.

use super::tests::{cliquer, en_focus_sur_m, gestes};
use crate::agents::{json::Json, protocole::Appel};
use crate::app::GlucoseApp;
use crate::ui::question::Reponse;
use crate::ui::rideaux::Geste;
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::store::journal::{Edit, Main, Slot, Transaction};
use glucose_core::store::{Arrivee, Envoi, Ouverture, Store};
use glucose_core::types::{Annotation, Project};

/// Dans le rideau neuf de la membrane « M » ; `a_plusieurs` : dans un canevas partagé.
fn dans_mon_rideau(a_plusieurs: bool) -> (GlucoseApp, String) {
    let (mut app, _) = en_focus_sur_m();
    if a_plusieurs {
        assert!(app.store.partager_ce_canevas("a7"));
    }
    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    (app, rideau)
}

/// La languette, puis cette réponse.
fn repondre(app: &mut GlucoseApp, reponse: Reponse) {
    cliquer(app, &Geste::Partager);
    assert!(app.ui.question.is_some(), "la question est posée");
    app.repondre_a_la_question(Some(reponse));
    app.suivre_le_focus((1440, 900));
}

/// **La languette demande à qui, et dit l'état présent** ; Entrée ne change rien ; un `Ctrl+Z` défait la réponse.
#[test]
fn partager_4_la_languette_demande_a_qui_est_le_rideau() {
    let (mut app, rideau) = dans_mon_rideau(true);
    let dit = |app: &GlucoseApp| app.ui.rideaux.as_ref().and_then(|r| r.ouvert);
    assert_eq!(gestes(&app), vec![Geste::Revenir, Geste::Partager]);
    assert_eq!(dit(&app), Some(Ouverture::MoiSeul));
    for (reponse, attendu) in [
        (Reponse::Annuler, Ouverture::MoiSeul),
        (Reponse::Choix(1), Ouverture::Montre),
        (Reponse::Choix(2), Ouverture::Partage),
        (Reponse::Choix(0), Ouverture::MoiSeul),
    ] {
        let avant = app.store.mon_rideau(&rideau);
        cliquer(&mut app, &Geste::Partager);
        let (q, _) = app.ui.question.as_ref().expect("la question");
        assert!(q.choix[q.focus].0.ends_with("(en ce moment)"));
        assert_eq!(q.choix.len(), 3);
        app.repondre_a_la_question(Some(q.choix[q.focus].1));
        assert_eq!(
            app.store.mon_rideau(&rideau),
            avant,
            "Entrée ne change rien"
        );
        repondre(&mut app, reponse);
        assert_eq!(app.store.mon_rideau(&rideau), Some(attendu));
        assert_eq!(dit(&app), Some(attendu));
    }
    assert!(app.store.undo());
    assert_eq!(app.store.mon_rideau(&rideau), Some(Ouverture::Partage));
}

/// **Seul, rien à partager** : la languette n'y est pas ; elle paraît dès que le canevas se partage,
/// sans qu'on ait touché au document. Le rideau d'un autre ne la porte jamais.
#[test]
fn partager_4_la_languette_n_est_que_dans_un_canevas_partage_et_chez_soi() {
    let (mut app, _) = dans_mon_rideau(false);
    assert_eq!(gestes(&app), vec![Geste::Revenir]);
    assert!(app.store.partager_ce_canevas("a7"));
    app.suivre_le_focus((1440, 900));
    assert_eq!(gestes(&app), vec![Geste::Revenir, Geste::Partager]);
    app.store.proprietaire = Some("quelqu'un d'autre".into());
    app.store.version += 1;
    app.suivre_le_focus((1440, 900));
    assert_eq!(gestes(&app), vec![Geste::Revenir]);
}

/// **On sait, avant d'y écrire, si les autres le liront** : la bande nomme un rideau montré ou partagé.
#[test]
fn partager_4_la_bande_dit_a_qui_un_rideau_est_ouvert() {
    for (reponse, mot) in [(1, " · montré"), (2, " · partagé")] {
        let (mut app, _) = dans_mon_rideau(true);
        repondre(&mut app, Reponse::Choix(reponse));
        cliquer(&mut app, &Geste::Revenir);
        let nom = (app.ui.rideaux.as_ref())
            .and_then(|r| r.autre.clone())
            .map(|a| a.0);
        assert!(nom.is_some_and(|n| n.ends_with(mot)), "{mot}");
    }
}

/// Rose, dans la salle, et l'application d'un invité : le rideau de Rose, `ouvert`, y est à l'écran.
fn chez_un_invite(ouvert: Ouverture) -> (Store, GlucoseApp, String) {
    let mut p = Project::new("salle");
    (p.boards[0].annotations).push(Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    let mut rose = Store::new("x");
    rose.load_project(p.clone());
    rose.proprietaire = Some("Rose".into());
    assert!(rose.partager_ce_canevas("a7"));
    rose.prendre_les_sortants();
    let mut app = GlucoseApp::new();
    app.store.load_project(p);
    app.store.proprietaire = Some("Paul".into());
    assert!(app.store.rejoindre("k3", true, 1));
    let elle = CurtainOwner {
        id: "Rose".into(),
        name: "Rose".into(),
        color: "#ff0000".into(),
    };
    let t = rose.creer_un_rideau("M", elle, 1).unwrap();
    rose.add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "de Rose"));
    assert!(rose.ouvrir_mon_rideau(&t, ouvert));
    livrer(&mut rose, &mut app, 2);
    app.store.set_active_board_id(&t);
    app.suivre_le_focus((1440, 900));
    (rose, app, t)
}

fn livrer(rose: &mut Store, app: &mut GlucoseApp, depuis: u64) {
    rose.partager_les_gestes();
    for (n, s) in (depuis..).zip(rose.prendre_les_sortants()) {
        let Envoi::Geste(geste) = s.envoi else {
            panic!("des gestes seulement");
        };
        app.store.recevoir(Arrivee {
            n,
            id: s.id,
            main: Main::Participant {
                marque: "a7".into(),
                nom: "Rose".into(),
            },
            geste,
        });
    }
    app.appliquer_ce_qui_arrive();
}

/// **Dans le rideau que Rose montre, un invité ne pose rien** : le geste est refusé et nomme Rose, une fois ; les outils
/// qui posent sont éteints, et l'IA branchée chez lui lit un refus, pas un succès.
#[test]
fn partager_4_un_rideau_montre_refuse_la_main_et_l_ia_d_un_invite() {
    let (_rose, mut app, t) = chez_un_invite(Ouverture::Montre);
    let textes = |app: &GlucoseApp| app.store.active_board().unwrap().annotations.len();
    assert_eq!(app.ui.montre_par.as_deref(), Some("Rose"));
    app.store
        .add_annotation(&t, Annotation::text("non", 0.0, 0.0, "de Paul"));
    assert_eq!(textes(&app), 1);
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert_eq!(dit, "Seul le propriétaire de ce rideau y écrit : Rose. Si c'est toi, donne ce nom à cet appareil.");
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    let texte = crate::ui::UiAction::SelectTool(crate::ui::ActiveTool::Text);
    assert!(crate::ui::boutons::eteint(&app.ui, &texte));
    let refus = app.executer_dans_sa_portee(&Appel {
        id: Json::Nul,
        nom: "glucose_poser_texte".into(),
        arguments: Json::objet([
            ("texte", Json::texte("de l'IA")),
            ("tableau", Json::texte(&t)),
        ]),
        client: "une IA".into(),
        moderne: true,
        portee: Default::default(),
    });
    assert!(refus.unwrap_err().contains("Rose"));
    assert_eq!(textes(&app), 1);
}

/// **Remonter le temps à travers le rideau montré d'un autre** : rien ne bouge, et la phrase le dit, au lieu de « restauré ».
#[test]
fn partager_4_un_retour_dans_le_temps_refuse_ne_se_dit_pas_restaure() {
    let (_, mut app, t) = chez_un_invite(Ouverture::Montre);
    let present = app.store.project.clone();
    let note = app.store.board(&t).unwrap().annotations[0].clone();
    let slot = Slot::removed(0, note);
    let edits = vec![Edit::Annotation { board: t, slot }];
    assert!(!app.store.appliquer_comme_un_geste(Transaction { edits }));
    assert_eq!(app.store.project, present);
    let dit = app.pourquoi_pas_restaure();
    assert!(
        dit.contains("le rideau de Rose") && dit.contains("inchangé"),
        "{dit}"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    assert!(app.pourquoi_pas_restaure().contains("ne se défait pas"));
}

/// La fin d'un tour de boucle dans un canevas partagé : ce qui part, puis ce qui s'en dit ; rend le message à l'écran.
fn dit_a_la_fin_du_tour(app: &mut GlucoseApp) -> String {
    let defaits = app.faire_partir();
    app.dire_les_croisements(Vec::new(), defaits);
    app.ui.toast_message().unwrap_or_default().to_string()
}

/// **Aucun geste refusé ne se dit fait** : dans le rideau qu'un autre montre, et partout pour qui ne fait que regarder,
/// chaque geste laisse le document tel quel, et le message à l'écran est le refus, jamais une réussite.
#[test]
fn partager_4_aucun_geste_refuse_ne_se_dit_fait() {
    type Main = fn(&mut GlucoseApp, &str);
    let gestes: [(&str, Main); 5] = [
        ("supprimer", |app, _| app.delete_selection()),
        ("dupliquer", |app, _| app.duplicate_selection()),
        ("déplacer", |app, _| app.nudge((1.0, 0.0), false)),
        ("coller", |app, t| app.coller_un_texte(t, (0.0, 0.0), "x")),
        ("poser un lien", |app, t| {
            let dit = app.place_link(t, "https://exemple.fr/", (0.0, 0.0));
            app.dire_le_depot(dit);
        }),
    ];
    for (qui, refus) in [
        (
            "un invité",
            "Seul le propriétaire de ce rideau y écrit : Rose. Si c'est toi, donne ce nom à cet appareil.",
        ),
        ("un lecteur", "Ton code ne fait que regarder"),
    ] {
        for (nom, geste) in gestes {
            let (_rose, mut app, t) = chez_un_invite(Ouverture::Montre);
            if qui == "un lecteur" {
                app.store.partage.as_mut().unwrap().ecrivain = false;
            }
            let note = app.store.board(&t).unwrap().annotations[0].id().to_string();
            app.store.set_selected_annotation_ids(vec![note]);
            app.ui.current_toast = None;
            let present = app.store.project.clone();
            geste(&mut app, &t);
            assert_eq!(app.store.project, present, "{qui}, {nom} : rien ne bouge");
            let dit = dit_a_la_fin_du_tour(&mut app);
            assert!(dit.starts_with(refus), "{qui}, {nom} : « {dit} »");
        }
    }
}

/// **Couper là où l'on ne fait que regarder** copie, ne retire rien, et dit les deux ; partagé, il retire et dit « coupé ».
#[test]
fn partager_4_couper_dans_un_rideau_montre_copie_et_dit_que_rien_ne_part() {
    for (ouvert, lecteur, attendu) in [
        (
            Ouverture::Montre,
            false,
            "1 nœud copié. Rien n'est retiré : seul le propriétaire de ce rideau y écrit : Rose",
        ),
        (
            Ouverture::Partage,
            true,
            "1 nœud copié. Rien n'est retiré : ton code ne fait que regarder",
        ),
        (Ouverture::Partage, false, "1 nœud coupé"),
    ] {
        let (_rose, mut app, t) = chez_un_invite(ouvert);
        app.store.partage.as_mut().unwrap().ecrivain = !lecteur;
        let note = app.store.board(&t).unwrap().annotations[0].id().to_string();
        app.store.set_selected_annotation_ids(vec![note]);
        app.copy_selection(true);
        app.copie_prise_pour_l_epreuve();
        assert_eq!(dit_a_la_fin_du_tour(&mut app), attendu);
        let reste = app.store.board(&t).unwrap().annotations.len();
        assert_eq!(reste, usize::from(attendu.contains("Rien")), "{attendu}");
    }
}

/// **`Ctrl+Z` sur ce qu'on avait écrit dans un rideau qui n'est plus que montré** : la note reste, et le refus se dit.
#[test]
fn partager_4_ctrl_z_dans_un_rideau_referme_dit_le_refus() {
    let (mut rose, mut app, t) = chez_un_invite(Ouverture::Partage);
    (app.store).add_annotation(&t, Annotation::text("oui", 0.0, 0.0, "de Paul"));
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.ouvrir_mon_rideau(&t, Ouverture::Montre));
    livrer(&mut rose, &mut app, n);
    dit_a_la_fin_du_tour(&mut app);
    app.ui.current_toast = None;
    app.annuler();
    let notes = app.store.board(&t).unwrap().annotations.len();
    assert_eq!(notes, 2, "la note de Paul reste");
    let dit = dit_a_la_fin_du_tour(&mut app);
    assert!(dit.starts_with("Seul le propriétaire"), "{dit}");
}

/// **Repris pendant qu'on y est**, on sort du rideau et on lit pourquoi ; partagé, on y écrit.
#[test]
fn partager_4_un_rideau_repris_dit_pourquoi_il_s_en_va() {
    let (mut rose, mut app, t) = chez_un_invite(Ouverture::Partage);
    app.store
        .add_annotation(&t, Annotation::text("oui", 0.0, 0.0, "de Paul"));
    assert_eq!(app.dire_les_rideaux(), None);
    assert_eq!(app.ui.montre_par, None);
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.ouvrir_mon_rideau(&t, Ouverture::MoiSeul));
    livrer(&mut rose, &mut app, n);
    let ici = |app: &GlucoseApp| app.store.active_board().unwrap().id.clone();
    assert_eq!(
        ici(&app),
        t,
        "son mot n'est pas encore arrivé : le rideau l'attend"
    );
    let siennes = app.store.prendre_les_sortants();
    for (n, s) in (n + 1..).zip(siennes) {
        let Envoi::Geste(geste) = s.envoi else {
            panic!("des gestes seulement");
        };
        let (id, main) = (s.id, Main::Humain);
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.store.appliquer_les_arrivees();
    assert_ne!(ici(&app), t);
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.starts_with("Rose a repris son rideau"), "{dit}");
}

/// **Repris pendant qu'on y tape** : ce qui est déjà tapé part chez Rose, qui le garde.
#[test]
fn partager_4_repris_pendant_qu_on_tape_les_mots_partent_chez_elle() {
    let (mut rose, mut app, t) = chez_un_invite(Ouverture::Partage);
    app.store
        .add_annotation(&t, Annotation::text("oui", 0.0, 0.0, "Nouveau texte"));
    app.store.partager_les_gestes();
    app.start_text_edit("oui".into(), "tapé pendant".into());
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.ouvrir_mon_rideau(&t, Ouverture::MoiSeul));
    livrer(&mut rose, &mut app, n);
    let siennes = format!("{:?}", app.store.prendre_les_sortants());
    assert!(siennes.contains("tapé pendant"), "{siennes}");
}

/// **Il n'est plus que montré, pendant qu'on y tape** : ce qui est déjà tapé arrive chez Rose. Avant, la saisie se fermait
/// sans l'écrire, et sans un mot.
#[test]
fn partager_4_montre_pendant_qu_on_tape_les_mots_arrivent_chez_elle() {
    let (mut rose, mut app, t) = chez_un_invite(Ouverture::Partage);
    app.store
        .add_annotation(&t, Annotation::text("oui", 0.0, 0.0, "Nouveau texte"));
    app.store.partager_les_gestes();
    app.start_text_edit("oui".into(), "tapé pendant".into());
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.ouvrir_mon_rideau(&t, Ouverture::Montre));
    livrer(&mut rose, &mut app, n);
    app.commit_editing();
    app.store.partager_les_gestes();
    let siennes = app.store.prendre_les_sortants();
    for (n, s) in (n..).zip(siennes) {
        let Envoi::Geste(geste) = s.envoi else {
            panic!("des gestes seulement");
        };
        let (id, main) = (s.id, Main::Humain);
        // Le numéro d'avant était celui de sa lettre à elle.
        let n = n + 1;
        rose.recevoir(Arrivee { n, id, main, geste });
    }
    rose.appliquer_les_arrivees();
    let la = format!("{:?}", rose.board(&t).unwrap().annotations);
    assert!(la.contains("tapé pendant"), "{la}");
}

/// **Rouvert d'un autre de ses appareils, pendant qu'elle y tape seule** : ces mots vont à part, et aucun ne part, même la
/// saisie finie.
#[test]
fn partager_4_rouvert_d_ailleurs_pendant_qu_on_tape_les_mots_restent_a_part() {
    let (mut mobile, mut app, t) = chez_un_invite(Ouverture::Partage);
    app.store.proprietaire = Some("Rose".into());
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(app.store.ouvrir_mon_rideau(&t, Ouverture::MoiSeul));
    for (n, s) in (n..).zip(app.store.prendre_les_sortants()) {
        let Envoi::Geste(geste) = s.envoi else {
            panic!("des gestes seulement");
        };
        let (id, main) = (s.id, Main::Humain);
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.appliquer_ce_qui_arrive();
    assert_eq!(app.store.mon_rideau(&t), Some(Ouverture::MoiSeul));
    app.start_text_edit("mot".into(), "tapé seule".into());
    // Le mobile n'a pas encore vu la reprise : il le montre.
    assert!(mobile.ouvrir_mon_rideau(&t, Ouverture::Montre));
    livrer(&mut mobile, &mut app, n + 1);
    app.commit_editing();
    app.store.partager_les_gestes();
    let siennes = format!("{:?}", app.store.prendre_les_sortants());
    assert!(!siennes.contains("tapé seule"), "{siennes}");
    let garde = (app.store.project.boards.iter())
        .find(|b| format!("{:?}", b.annotations).contains("tapé seule"));
    assert!(
        garde.is_some_and(|b| b.id != t),
        "gardés, dans un autre rideau"
    );
}

/// **Chaque réponse dit ce qu'elle fait partir** : à l'ouverture, ce que les autres garderont ; à la reprise, ce qui reste
/// ici ; à la réouverture, combien d'éléments ont changé depuis. « Effacé » ne se dit jamais.
#[test]
fn partager_4_ce_qui_partira_se_dit_avant() {
    let (mut app, t) = dans_mon_rideau(true);
    let envoyer = |app: &mut GlucoseApp| {
        app.store.partager_les_gestes();
        let premier = app.store.partage.as_ref().unwrap().confirme + 1;
        for (n, s) in (premier..).zip(app.store.prendre_les_sortants()) {
            let Envoi::Geste(geste) = s.envoi else {
                continue;
            };
            app.store.recevoir(Arrivee {
                n,
                id: s.id,
                main: Main::Humain,
                geste,
            });
        }
        app.store.appliquer_les_arrivees();
    };
    let question = |app: &mut GlucoseApp| {
        cliquer(app, &Geste::Partager);
        let texte = app
            .ui
            .question
            .as_ref()
            .expect("la question")
            .0
            .texte
            .clone();
        app.repondre_a_la_question(Some(Reponse::Annuler));
        texte
    };
    assert!(question(&mut app).starts_with("Ce que les autres auront reçu"));
    repondre(&mut app, Reponse::Choix(2));
    envoyer(&mut app);
    repondre(&mut app, Reponse::Choix(0));
    let repris = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        repris.contains("reste chez toi") && !repris.contains("ffac"),
        "{repris}"
    );
    envoyer(&mut app);
    let ailleurs = "Ce que tu y as écrit depuis un autre appareil reste à toi.";
    assert!(question(&mut app).starts_with(ailleurs));
    app.store
        .add_annotation(&t, Annotation::text("a-moi", 0.0, 0.0, "à moi"));
    let dit = question(&mut app);
    assert!(
        dit.contains("un élément y a changé ici : si tu le rouvres, il partira")
            && dit.contains(ailleurs),
        "{dit}"
    );
    assert_eq!(
        app.store.mon_rideau(&t),
        Some(Ouverture::MoiSeul),
        "annuler ne fait rien partir"
    );
}

/// **Rouvert d'un autre appareil**, ce qu'on avait écrit seul ici est à part, et on le lit une fois.
#[test]
fn partager_4_rouvert_d_ailleurs_le_dit_une_fois() {
    let (mut app, _) = dans_mon_rideau(true);
    assert_eq!(app.dire_les_rideaux(), None);
    app.store.partage.as_mut().unwrap().rideaux_a_part = 1;
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(
        dit.contains("n'est pas parti") && dit.contains("à part"),
        "{dit}"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
}

/// **Le cadenas** : Rose reprend son rideau depuis un autre appareil ; ici, il s'en va, et sa languette propose de l'y
/// reprendre. Dire non ne change rien ; dire oui l'ouvre, tel que la salle le garde, et rien ne part.
#[test]
fn partager_4_le_cadenas_reprend_ici_un_rideau_tenu_ailleurs() {
    let (mut rose, mut app, t) = chez_un_invite(Ouverture::Partage);
    app.store.proprietaire = Some("Rose".into());
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.ouvrir_mon_rideau(&t, Ouverture::MoiSeul));
    livrer(&mut rose, &mut app, n);
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("un autre de tes appareils"), "{dit}");
    app.entrer_dans("M");
    app.suivre_le_focus((1440, 900));
    let cadenas = Geste::Ailleurs(t.clone());
    assert_eq!(gestes(&app)[..2], [cadenas.clone(), Geste::Creer]);
    for (reponse, ouvert) in [(Reponse::Annuler, false), (Reponse::Oui, true)] {
        cliquer(&mut app, &cadenas);
        let (q, _) = app.ui.question.as_ref().expect("la question");
        assert_eq!(q.choix[q.focus].1, Reponse::Annuler, "Entrée ne fait rien");
        app.repondre_a_la_question(Some(reponse));
        app.suivre_le_focus((1440, 900));
        assert_eq!(app.store.project.active_board_id == t, ouvert);
    }
    let tableau = app.store.active_board().unwrap();
    assert_eq!(tableau.annotations[0].id(), "mot");
    app.store.partager_les_gestes();
    assert!(app.store.prendre_les_sortants().is_empty(), "rien ne part");
    assert_eq!(app.store.mon_rideau(&t), Some(Ouverture::MoiSeul));
}
