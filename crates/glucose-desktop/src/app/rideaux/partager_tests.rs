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

pub(super) const MONTRER: Reponse = Reponse::Choix(1);
pub(super) const REPRENDRE: Reponse = Reponse::Choix(0);

/// Dans le rideau neuf de la membrane « M » ; `a_plusieurs` : dans un canevas partagé.
pub(super) fn dans_mon_rideau(a_plusieurs: bool) -> GlucoseApp {
    let (mut app, _) = en_focus_sur_m();
    app.store.appareil = "appareil0a".into();
    if a_plusieurs {
        assert!(app.store.partager_ce_canevas("a7"));
        app.store.relier_a_la_salle(true);
    }
    cliquer(&mut app, &Geste::Creer);
    app
}

pub(super) fn ici(app: &GlucoseApp) -> String {
    app.store.project.active_board_id.clone()
}

/// À qui est ouvert le rideau à l'écran.
pub(super) fn a_qui(app: &GlucoseApp) -> Option<Ouverture> {
    app.store.mon_rideau(&ici(app))
}

/// La languette, puis cette réponse.
pub(super) fn repondre(app: &mut GlucoseApp, reponse: Reponse) {
    cliquer(app, &Geste::Partager);
    assert!(app.ui.question.is_some(), "la question est posée");
    app.repondre_a_la_question(Some(reponse));
    app.suivre_le_focus((1440, 900));
}

/// Mes lettres reviennent de la salle, numérotées.
pub(super) fn la_salle_numerote(app: &mut GlucoseApp) {
    app.store.partager_les_gestes();
    let premier = app.store.partage.as_ref().unwrap().confirme + 1;
    for (n, s) in (premier..).zip(app.store.prendre_les_sortants()) {
        let Envoi::Geste(geste) = s.envoi else {
            // La base est la première lettre : elle tient son numéro.
            continue;
        };
        let (id, main) = (s.id, Main::Humain);
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.store.appliquer_les_arrivees();
    app.suivre_le_focus((1440, 900));
}

/// **La languette demande à qui, et dit l'état présent** ; Entrée ne change rien ; un `Ctrl+Z` défait la réponse.
#[test]
fn partager_4_la_languette_demande_a_qui_est_le_rideau() {
    let mut app = dans_mon_rideau(true);
    let dit = |app: &GlucoseApp| app.ui.rideaux.as_ref().and_then(|r| r.ouvert);
    assert_eq!(gestes(&app), vec![Geste::Revenir, Geste::Partager]);
    assert_eq!(dit(&app), Some(Ouverture::MoiSeul));
    for (reponse, attendu) in [
        (Reponse::Annuler, Ouverture::MoiSeul),
        (MONTRER, Ouverture::Montre),
        (REPRENDRE, Ouverture::MoiSeul),
        (MONTRER, Ouverture::Montre),
    ] {
        let avant = a_qui(&app);
        cliquer(&mut app, &Geste::Partager);
        let (q, _) = app.ui.question.as_ref().expect("la question");
        assert!(q.choix[q.focus].0.ends_with("(en ce moment)"));
        assert_eq!(q.choix.len(), 2);
        app.repondre_a_la_question(Some(q.choix[q.focus].1));
        assert_eq!(a_qui(&app), avant, "Entrée ne change rien");
        repondre(&mut app, reponse);
        la_salle_numerote(&mut app);
        assert_eq!(a_qui(&app), Some(attendu));
        assert_eq!(dit(&app), Some(attendu));
    }
    app.annuler();
    la_salle_numerote(&mut app);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
}

/// **Seul, rien à partager** : la languette n'y est pas ; elle paraît dès que le canevas se partage,
/// sans qu'on ait touché au document. Le rideau ouvert d'un autre appareil ne la porte jamais.
#[test]
fn partager_4_la_languette_n_est_que_dans_un_canevas_partage_et_chez_soi() {
    let mut app = dans_mon_rideau(false);
    assert_eq!(gestes(&app), vec![Geste::Revenir]);
    assert!(app.store.partager_ce_canevas("a7"));
    app.store.relier_a_la_salle(true);
    app.suivre_le_focus((1440, 900));
    assert_eq!(gestes(&app), vec![Geste::Revenir, Geste::Partager]);
    repondre(&mut app, MONTRER);
    app.store.appareil = "un_autre0b".into();
    app.store.version += 1;
    app.suivre_le_focus((1440, 900));
    assert_eq!(gestes(&app), vec![Geste::Revenir]);
}

/// **On sait, avant d'y écrire, si les autres le liront** : la bande nomme un rideau montré.
#[test]
fn partager_4_la_bande_dit_a_qui_un_rideau_est_ouvert() {
    let mut app = dans_mon_rideau(true);
    let nom = |app: &GlucoseApp| {
        let r = app.ui.rideaux.as_ref().expect("la bande");
        r.autre.clone().expect("son nom").0
    };
    cliquer(&mut app, &Geste::Revenir);
    assert!(!nom(&app).contains("montré"));
    let t = app.store.rideaux_montrables("M")[0]
        .board_id
        .clone()
        .unwrap();
    cliquer(&mut app, &Geste::Ouvrir(t));
    repondre(&mut app, MONTRER);
    cliquer(&mut app, &Geste::Revenir);
    assert!(nom(&app).ends_with(" · montré"));
}

/// **Le rideau que l'onglet montre reste montré** quand il s'ouvre aux autres ou se reprend, donc change de nom ; et
/// `Ctrl+Y` ne le rouvre pas.
#[test]
fn partager_4_un_nom_neuf_ne_change_pas_ce_qu_on_regarde() {
    let mut app = dans_mon_rideau(true);
    cliquer(&mut app, &Geste::Revenir);
    cliquer(&mut app, &Geste::Creer);
    let neuf = ici(&app);
    crate::ui::rideaux::choisir(&mut app.ui, neuf);
    repondre(&mut app, MONTRER);
    let second = ici(&app);
    cliquer(&mut app, &Geste::Revenir);
    let montre = |app: &GlucoseApp| app.ui.rideaux.as_ref().and_then(|r| r.tableau.clone());
    assert_eq!(montre(&app), Some((second.clone(), None)));
    let porteur = ici(&app);
    la_salle_numerote(&mut app);
    app.annuler();
    la_salle_numerote(&mut app);
    let _ = app.dire_les_rideaux();
    app.entrer_dans("M");
    app.suivre_le_focus((1440, 900));
    let (repris, _) = montre(&app).expect("la bande");
    assert_ne!(repris, second);
    assert_eq!(app.store.nom_d_aujourd_hui(&second), Some(repris));
    app.retablir();
    let ouverts = app.rideaux_du_focus().into_iter();
    let ouverts = ouverts.filter(|t| app.store.mon_rideau(t) == Some(Ouverture::Montre));
    assert_eq!(ouverts.count(), 0, "`Ctrl+Y` ne rouvre pas");
    assert_eq!(ici(&app), porteur);
}

/// **Ce qui retient un rideau de s'ouvrir se dit**, au lieu d'une question dont la réponse serait vaine.
#[test]
fn partager_4_ce_qui_retient_un_rideau_se_dit() {
    let clic = |app: &mut GlucoseApp| {
        app.ui.current_toast = None;
        cliquer(app, &Geste::Partager);
        assert!(app.ui.question.is_none(), "aucune question");
        app.ui.toast_message().unwrap_or_default().to_string()
    };
    let mut app = dans_mon_rideau(true);
    app.store.appareil = String::new();
    assert!(clic(&mut app).contains("reconnaître cet appareil"));
    app.store.appareil = "appareil0a".into();
    let present = |app: &GlucoseApp| app.store.project.clone();
    app.store.partage.as_mut().unwrap().sans_la_regle = true;
    let avant = present(&app);
    let t = ici(&app);
    assert_eq!(app.store.ouvrir_mon_rideau(&t), None);
    assert_eq!(present(&app), avant, "le noyau ne l'ouvre pas non plus");
    app.store.relier_a_la_salle(false);
    app.store.partage.as_mut().unwrap().sans_la_regle = false;
    assert!(clic(&mut app).contains("une fois relié"));
}

/// Rose, dans la salle, et l'application d'un invité : le rideau de Rose, ouvert, y est à l'écran.
pub(crate) fn chez_un_invite() -> (Store, GlucoseApp, String) {
    let mut p = Project::new("salle");
    (p.boards[0].annotations).push(Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    let mut rose = Store::new("x");
    rose.load_project(p.clone());
    rose.proprietaire = Some("Rose".into());
    rose.appareil = "rose00000a".into();
    assert!(rose.partager_ce_canevas("a7"));
    rose.relier_a_la_salle(true);
    rose.prendre_les_sortants();
    let mut app = GlucoseApp::new();
    app.store.load_project(p);
    app.store.proprietaire = Some("Paul".into());
    app.store.appareil = "paul00000b".into();
    assert!(app.store.rejoindre("k3", true, 1));
    let elle = CurtainOwner {
        id: "Rose".into(),
        name: "Rose".into(),
        color: "#ff0000".into(),
    };
    let t = rose.creer_un_rideau("M", elle, 1).unwrap();
    rose.add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "de Rose"));
    let t = (rose.ouvrir_mon_rideau(&t)).expect("il s'ouvre");
    livrer(&mut rose, &mut app, 2);
    app.store.set_active_board_id(&t);
    app.suivre_le_focus((1440, 900));
    assert_eq!(ici(&app), t);
    (rose, app, t)
}

fn livrer(rose: &mut Store, app: &mut GlucoseApp, depuis: u64) {
    rose.partager_les_gestes();
    for (n, s) in (depuis..).zip(rose.prendre_les_sortants()) {
        let Envoi::Geste(geste) = s.envoi else {
            panic!("des gestes seulement");
        };
        rose.recevoir(Arrivee {
            n,
            id: s.id.clone(),
            main: Main::Humain,
            geste: geste.clone(),
        });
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
    rose.appliquer_les_arrivees();
    app.store.appliquer_les_arrivees();
}

pub(super) const REFUS: &str = "Rien n'a changé : Rose a ouvert ce rideau, et seul son appareil y écrit ou en retire la membrane.";

/// **Dans le rideau que Rose montre, un invité ne pose rien** : le geste est refusé et nomme Rose, une fois ; les outils
/// qui posent sont éteints, et l'IA branchée chez lui lit un refus, pas un succès.
#[test]
fn partager_4_un_rideau_montre_refuse_la_main_et_l_ia_d_un_invite() {
    let (_rose, mut app, t) = chez_un_invite();
    let textes = |app: &GlucoseApp| app.store.active_board().unwrap().annotations.len();
    assert_eq!(app.ui.montre_par.as_deref(), Some("Rose"));
    app.store
        .add_annotation(&t, Annotation::text("non", 0.0, 0.0, "de Paul"));
    assert_eq!(textes(&app), 1);
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(REFUS));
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

/// **Loin de la salle, le refus se dit encore** : le tour de la boucle, hors d'un canevas partagé, le montre.
#[test]
fn partager_4_le_refus_se_dit_loin_de_la_salle() {
    let (_rose, mut app, t) = chez_un_invite();
    app.store.quitter_le_partage();
    app.ui.current_toast = None;
    app.store
        .add_annotation(&t, Annotation::text("non", 0.0, 0.0, "de Paul"));
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.toast_message(), Some(REFUS));
}

/// **Remonter le temps à travers le rideau montré d'un autre** : rien ne bouge, et la phrase le dit, au lieu de « restauré ».
#[test]
fn partager_4_un_retour_dans_le_temps_refuse_ne_se_dit_pas_restaure() {
    let (_, mut app, t) = chez_un_invite();
    app.store.rideau_refuse = Some("Rose".into());
    let dit = app.pourquoi_pas_restaure();
    assert!(
        dit.contains("un autre appareil") && dit.contains("inchangé"),
        "{dit}"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    assert!(app.pourquoi_pas_restaure().contains("ne se défait pas"));
    // Et le noyau ne touche pas au rideau de Rose : l'état d'alors ne l'a pas, il reste.
    let note = app.store.board(&t).unwrap().annotations[0].clone();
    let slot = Slot::removed(0, note);
    let board = t.clone();
    let edits = vec![Edit::Annotation { board, slot }];
    let present = app.store.project.clone();
    let _ = app.store.appliquer_comme_un_geste(Transaction { edits });
    assert_eq!(app.store.project, present);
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
        ("un invité", REFUS),
        ("un lecteur", "Ton code ne fait que regarder"),
    ] {
        for (nom, geste) in gestes {
            let (_rose, mut app, t) = chez_un_invite();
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

/// **Couper là où l'on ne fait que regarder** copie, ne retire rien, et dit les deux ; chez soi, il retire et dit « coupé ».
#[test]
fn partager_4_couper_dans_un_rideau_montre_copie_et_dit_que_rien_ne_part() {
    let couper = |app: &mut GlucoseApp| {
        let note = app.store.active_board().unwrap().annotations[0]
            .id()
            .to_string();
        app.store.set_selected_annotation_ids(vec![note]);
        app.copy_selection(true);
        app.copie_prise_pour_l_epreuve();
        let dit = dit_a_la_fin_du_tour(app);
        (dit, app.store.active_board().unwrap().annotations.len())
    };
    for (lecteur, raison) in [
        (false, "Rose a ouvert ce rideau"),
        (true, "ton code ne fait que regarder"),
    ] {
        let (_rose, mut app, _) = chez_un_invite();
        app.store.partage.as_mut().unwrap().ecrivain = !lecteur;
        let (dit, reste) = couper(&mut app);
        let debut = "1 nœud copié. Rien n'est retiré : ";
        assert!(dit.starts_with(debut) && dit.contains(raison), "{dit}");
        assert_eq!(reste, 1);
    }
    let mut app = dans_mon_rideau(true);
    repondre(&mut app, MONTRER);
    let t = ici(&app);
    app.store
        .add_annotation(&t, Annotation::text("mien", 0.0, 0.0, "à moi"));
    assert_eq!(couper(&mut app), ("1 nœud coupé".into(), 0));
}

/// **🐞 502 : la membrane qui porte mon rideau ne se coupe pas**, parce que le lot n'emporterait pas ce qu'il cache.
#[test]
fn bug_502_couper_une_membrane_garde_son_rideau() {
    let mut app = dans_mon_rideau(false);
    let t = ici(&app);
    let main = app.store.project.boards[0].id.clone();
    app.store.set_active_board_id(&main);
    app.store.set_selected_annotation_ids(vec!["M".into()]);
    app.copy_selection(true);
    app.copie_prise_pour_l_epreuve();
    let dit = dit_a_la_fin_du_tour(&mut app);
    assert!(
        dit.contains("Rien n'est retiré : une membrane choisie porte un rideau"),
        "{dit}"
    );
    assert!(app.store.board(&t).is_some(), "son rideau est là");
}

/// **Repris pendant qu'on y est**, on sort du rideau et on lit pourquoi, une fois.
#[test]
fn partager_4_un_rideau_repris_dit_pourquoi_il_s_en_va() {
    let (mut rose, mut app, t) = chez_un_invite();
    assert_eq!(app.dire_les_rideaux(), None);
    let n = app.store.partage.as_ref().unwrap().confirme + 1;
    assert!(rose.reprendre_mon_rideau(&t));
    livrer(&mut rose, &mut app, n);
    assert_ne!(ici(&app), t);
    assert!(app.store.board(&t).is_none());
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.starts_with("Rose a repris son rideau"), "{dit}");
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
}

/// **Retiré par un autre de ses appareils pendant qu'on y tape** : le rideau se ferme ici, la saisie continue dedans, et ce
/// qu'on tape s'y écrit.
#[test]
fn partager_4_referme_pendant_qu_on_tape_les_mots_restent() {
    let mut app = dans_mon_rideau(true);
    repondre(&mut app, MONTRER);
    let ouvert = ici(&app);
    app.store
        .add_annotation(&ouvert, Annotation::text("mot", 0.0, 0.0, "Nouveau texte"));
    la_salle_numerote(&mut app);
    let main = app.store.project.boards[0].id.clone();
    let mut mobile = Store::new("x");
    mobile.load_project(app.store.project.clone());
    mobile.appareil = "mobile000b".into();
    mobile.proprietaire = app.store.proprietaire.clone();
    let n = app.store.partage.as_ref().unwrap().confirme;
    assert!(mobile.rejoindre("m2", true, n));
    app.start_text_edit("mot".into(), "tapé pendant".into());
    mobile.en_l_emportant(|m| m.remove_annotations(&main, &["M"]));
    livrer(&mut mobile, &mut app, n + 1);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    app.commit_editing();
    let la = format!("{:?}", app.store.active_board().unwrap().annotations);
    assert!(la.contains("tapé pendant"), "{la}");
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(
        dit.contains("s'est refermé") && dit.contains("resté ici"),
        "{dit}"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
}

/// **Supprimer la membrane où un autre de ses appareils a ouvert un rideau** le demande : Entrée garde tout ; oui, elle part, et
/// son rideau avec elle. La couper ne la retire pas, et dit pourquoi.
#[test]
fn partager_4_retirer_le_rideau_d_un_appareil_perdu_se_demande() {
    let (_rose, mut app, t) = chez_un_invite();
    app.store.proprietaire = Some("Rose".into());
    let main = app.store.project.boards[0].id.clone();
    app.store.set_active_board_id(&main);
    let choisir = |app: &mut GlucoseApp| app.store.set_selected_annotation_ids(vec!["M".into()]);
    choisir(&mut app);
    app.copy_selection(true);
    app.copie_prise_pour_l_epreuve();
    let dit = dit_a_la_fin_du_tour(&mut app);
    assert!(dit.contains("un autre de tes appareils"), "{dit}");
    assert!(app.store.board(&t).is_some());
    choisir(&mut app);
    for (reponse, reste) in [(Reponse::Annuler, true), (Reponse::Oui, false)] {
        app.delete_selection();
        let (q, _) = app.ui.question.as_ref().expect("la question");
        assert_eq!(
            q.choix[q.focus].1,
            Reponse::Annuler,
            "Entrée ne retire rien"
        );
        assert!(q.texte.contains("un élément"), "{}", q.texte);
        app.repondre_a_la_question(Some(reponse));
        assert_eq!(app.store.board(&t).is_some(), reste);
        assert_eq!(app.store.project.annotation(&main, "M").is_some(), reste);
    }
    assert_eq!(app.dire_les_rideaux(), None, "rien n'a été refusé");
}

/// **🐞 509 : un collage arrive pendant que la question attend** : c'est la membrane qu'elle nommait qui part ; ce qui vient de se
/// coller reste, et reste choisi.
#[test]
fn bug_509_la_reponse_supprime_ce_que_la_question_nommait() {
    let (_rose, mut app, _) = chez_un_invite();
    app.store.proprietaire = Some("Rose".into());
    let main = app.store.project.boards[0].id.clone();
    app.store.set_active_board_id(&main);
    app.store.set_selected_annotation_ids(vec!["M".into()]);
    app.delete_selection();
    assert!(app.ui.question.is_some(), "la question");
    let colle = glucose_core::types::Annotation::text("colle", 5000.0, 0.0, "collé");
    app.store.add_annotation(&main, colle);
    app.repondre_a_la_question(Some(Reponse::Oui));
    let la = |id: &str| app.store.project.annotation(&main, id).is_some();
    assert!(!la("M") && la("colle"));
    assert_eq!(app.store.selected_annotation_ids.to_vec(), ["colle"]);
}

/// **Chaque réponse dit ce qu'elle fait partir** : à l'ouverture et à la réouverture, combien d'éléments, et ce que les autres
/// garderont ; à la reprise, ce qui reste ici. « Effacé » ne se dit jamais.
#[test]
fn partager_4_ce_qui_partira_se_dit_avant() {
    let mut app = dans_mon_rideau(true);
    let question = |app: &mut GlucoseApp| {
        cliquer(app, &Geste::Partager);
        let (q, _) = app.ui.question.as_ref().expect("la question");
        let texte = q.texte.clone();
        app.repondre_a_la_question(Some(Reponse::Annuler));
        texte
    };
    let garde = "Ce que les autres auront reçu, ils pourront le garder";
    assert!(
        question(&mut app).starts_with(garde),
        "vide, rien à compter"
    );
    repondre(&mut app, MONTRER);
    let t = ici(&app);
    app.store
        .add_annotation(&t, Annotation::text("a", 0.0, 0.0, "a"));
    assert!(question(&mut app).starts_with(garde), "déjà ouvert");
    la_salle_numerote(&mut app);
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None, "rien n'est encore repris");
    la_salle_numerote(&mut app);
    let repris = app.dire_les_rideaux().expect("il l'apprend");
    assert!(
        repris.contains("reste chez toi") && !repris.contains("ffac"),
        "{repris}"
    );
    la_salle_numerote(&mut app);
    let t = ici(&app);
    assert!(question(&mut app).starts_with("Si tu l'ouvres, l'élément"));
    app.store
        .add_annotation(&t, Annotation::text("b", 0.0, 0.0, "b"));
    let dit = question(&mut app);
    assert!(
        dit.contains("les 2 éléments") && dit.contains(garde),
        "{dit}"
    );
    assert_eq!(
        a_qui(&app),
        Some(Ouverture::MoiSeul),
        "annuler ne fait rien partir"
    );
}

/// **Paul partage sa copie ailleurs** : le rideau de Rose n'y part pas, et il l'apprend une fois, par son nom.
#[test]
fn partager_4_une_copie_repartagee_dit_le_rideau_qui_ne_part_pas() {
    let (_rose, mut app, _) = chez_un_invite();
    app.store.quitter_le_partage();
    app.dire_les_rideaux();
    assert!(app.store.partager_ce_canevas("n9"));
    assert_eq!(
        app.dire_les_rideaux().as_deref(),
        Some(
            "Rose avait ouvert un rideau : il ne part pas avec ta copie, et tu ne le verras plus."
        )
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
}
