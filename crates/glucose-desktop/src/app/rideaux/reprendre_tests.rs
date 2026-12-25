//! PARTAGE-4 — reprendre son rideau, dans l'application : ce qui attend, ce qui se dit, ce que le disque garde.

use super::super::partager_tests::{
    a_qui, dans_mon_rideau, ici, la_salle_numerote, repondre, MONTRER, REPRENDRE,
};
use super::super::tests::cliquer;
use super::*;
use crate::ui::rideaux::Geste;
use glucose_core::types::Annotation;

/// Mon rideau, montré, avec un mot ; la salle le sait.
fn montre() -> GlucoseApp {
    let mut app = dans_mon_rideau(true);
    repondre(&mut app, MONTRER);
    let t = ici(&app);
    app.store
        .add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "vu"));
    la_salle_numerote(&mut app);
    app
}

fn mots(app: &GlucoseApp) -> usize {
    app.store.active_board().unwrap().annotations.len()
}

fn ecrire(app: &mut GlucoseApp) {
    let t = ici(app);
    let n = mots(app);
    app.store
        .add_annotation(&t, Annotation::text(format!("n{n}"), 0.0, 0.0, "neuf"));
}

/// **Demandé, le rideau ne se lit plus que** ; la salle répond : il se ferme, on y est encore, on y écrit, et une phrase le
/// dit, une fois.
#[test]
fn partager_4_un_rideau_repris_attend_la_salle_en_lecture_seule() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    assert_eq!(a_qui(&app), Some(Ouverture::Montre), "pas encore");
    assert!(app.ui.reprise_attendue);
    let texte = crate::ui::UiAction::SelectTool(crate::ui::ActiveTool::Text);
    assert!(crate::ui::boutons::eteint(&app.ui, &texte));
    ecrire(&mut app);
    assert_eq!(mots(&app), 1, "rien ne s'y écrit");
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("tu ne peux pas y écrire"), "{dit}");
    la_salle_numerote(&mut app);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    assert!(!app.ui.reprise_attendue);
    assert_eq!(
        app.dire_les_rideaux().as_deref(),
        Some(REPRIS_SANS_LES_CODES),
        "sans « refermé »"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    ecrire(&mut app);
    assert_eq!(mots(&app), 2);
}

/// **Relié, l'attente se tait une seconde**, puis se dit une fois ; la boucle se réveille pour elle.
#[test]
fn partager_4_l_attente_ne_se_dit_qu_au_dela_d_une_seconde() {
    let mut app = montre();
    assert_eq!(app.attente_d_une_reprise(), None);
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None);
    let ms = app.attente_d_une_reprise().expect("un réveil");
    assert!((1..=1001).contains(&ms), "{ms}");
    let attendue = &mut app.lancement.agents.reprises[0];
    attendue.depuis = attendue.depuis.checked_sub(PATIENCE).expect("une seconde");
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(IL_ATTEND));
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    assert_eq!(app.attente_d_une_reprise(), None, "plus rien à dire");
}

/// Une phrase, et une seule fois.
fn dit_une_fois(app: &mut GlucoseApp, phrase: &str) {
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(phrase));
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
}

/// Ses lettres partent, et aucune n'arrive.
fn perdre_les_lettres(app: &mut GlucoseApp) {
    app.store.partager_les_gestes();
    assert!(!app.store.prendre_les_sortants().is_empty());
}

/// **Sans réseau** : la languette et `Ctrl+Z` disent pourquoi il ne se reprend pas, sans question ; il s'écrit encore, et rien n'est
/// demandé pour plus tard.
#[test]
fn partager_4_sans_reseau_la_reprise_ne_se_fait_pas_et_se_dit() {
    let mut app = montre();
    app.store.relier_a_la_salle(false);
    cliquer(&mut app, &Geste::Partager);
    assert!(app.ui.question.is_none(), "aucune réponse ne servirait");
    let dit = &app.ui.current_toast.as_ref().expect("il l'apprend").message;
    assert!(dit.contains("une fois reconnecté"), "{dit}");
    // Son mot d'abord, puis l'ouverture, qui reste à défaire.
    app.annuler();
    for _ in 0..2 {
        app.annuler();
        let dit = app.dire_les_rideaux().expect("il l'apprend");
        assert!(dit.contains("une fois reconnecté"), "{dit}");
    }
    assert!(!app.store.reprise_demandee(&ici(&app)));
    ecrire(&mut app);
    assert_eq!(mots(&app), 1, "il s'écrit encore");
    assert!(app.lancement.agents.reprises.is_empty());
}

/// **Demandée par `Ctrl+Z`**, la reprise se dit comme par la languette.
#[test]
fn partager_4_la_reprise_demandee_par_ctrl_z_se_dit() {
    let mut app = montre();
    app.annuler();
    app.annuler();
    assert!(app.store.reprise_demandee(&ici(&app)));
    app.dire_les_rideaux();
    la_salle_numerote(&mut app);
    dit_une_fois(&mut app, REPRIS_SANS_LES_CODES);
}

/// **Qui peut changer les codes l'apprend là** : la salle garde les gestes passés, et qui arrive plus tard les relit.
#[test]
fn partager_4_repris_dit_comment_fermer_aux_prochains() {
    use crate::app::collaborer::{signature::Qui, CanevasPartage, Entree};
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    app.dire_les_rideaux();
    la_salle_numerote(&mut app);
    let (fil, _salle, _confies) = crate::salle::lien::a_l_ecoute();
    let code = glucose_core::salle::code::Code::neuf([5; 32]);
    let objets = std::sync::Arc::clone(&app.disque.objets);
    let qui = Qui::d_epreuve("b0b", "Bob", 0);
    app.lancement.agents.partage =
        Some(CanevasPartage::neuf(fil, code, qui, Entree::Dedans, objets));
    dit_une_fois(&mut app, REPRIS);
    assert!(REPRIS.contains("« Changer les codes »"));
}

/// **Le réseau tombe pendant qu'elle est en route** : la salle l'a peut-être reçue, et la phrase ne tranche pas. La réponse revient :
/// il est repris.
#[test]
fn partager_4_sans_reponse_rien_ne_se_dit_ferme_ni_ouvert() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None);
    app.store.relier_a_la_salle(false);
    dit_une_fois(&mut app, SANS_REPONSE);
    app.store.relier_a_la_salle(true);
    la_salle_numerote(&mut app);
    dit_une_fois(&mut app, REPRIS_SANS_LES_CODES);
}

/// **La lettre s'est perdue, et la suivante est revenue** : il n'est pas repris, cela se dit, et la languette le redemande.
#[test]
fn partager_4_une_reprise_perdue_se_dit_et_se_redemande() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None);
    perdre_les_lettres(&mut app);
    let main = app.store.project.boards[0].id.clone();
    app.store
        .add_annotation(&main, Annotation::text("ailleurs", 5000.0, 0.0, "neuf"));
    la_salle_numerote(&mut app);
    dit_une_fois(&mut app, PAS_REPRIS);
    assert_eq!(a_qui(&app), Some(Ouverture::Montre));
    repondre(&mut app, REPRENDRE);
    // Le tour de boucle qui envoie la demande la voit d'abord.
    assert_eq!(app.dire_les_rideaux(), None);
    la_salle_numerote(&mut app);
    dit_une_fois(&mut app, REPRIS_SANS_LES_CODES);
}

/// **Un autre document s'ouvre pendant l'attente** : rien ne se dit d'un rideau qui n'y est pas.
#[test]
fn partager_4_un_autre_document_ne_dit_rien_du_rideau_d_avant() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None);
    app.store = glucose_core::store::Store::new("ailleurs");
    assert_eq!(app.dire_les_rideaux(), None);
    assert!(app.lancement.agents.reprises.is_empty());
}

/// **Ouvert, il ne contient que des nœuds** : le dossier s'éteint et dit pourquoi, le clavier le refuse sans l'annoncer, et l'IA lit un
/// refus. Repris, tout revient.
#[test]
fn partager_4_un_rideau_ouvert_ne_prend_pas_de_dossier() {
    use crate::ui::{boutons, ActiveTool, UiAction};
    let mut app = montre();
    app.suivre_le_focus((1440, 900));
    let dossier = UiAction::SelectTool(ActiveTool::Folder);
    let texte = UiAction::SelectTool(ActiveTool::Text);
    assert!(boutons::eteint(&app.ui, &dossier) && !boutons::eteint(&app.ui, &texte));
    let effet = boutons::effet_du_bouton(&mut app.ui, dossier.clone());
    assert!(effet.is_none(), "le clic ne choisit pas l'outil");
    app.ui.active_tool = ActiveTool::Folder;
    app.poser_le_contenant((5000.0, 0.0, 300.0, 200.0));
    assert!(app.store.active_board().unwrap().folders.is_empty());
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("ne contient que des nœuds"), "{dit}");
    repondre(&mut app, REPRENDRE);
    la_salle_numerote(&mut app);
    app.suivre_le_focus((1440, 900));
    assert!(!boutons::eteint(&app.ui, &dossier), "repris");
}

/// **Taper dans son rideau ouvert, puis le reprendre sans cliquer ailleurs** : le texte est au document avant la question, et
/// il y est encore une fois le rideau fermé.
#[test]
fn trou_24_reprendre_en_pleine_frappe_garde_le_texte() {
    let mut app = montre();
    app.start_text_edit("mot".into(), "vu".into());
    let taper = crate::interactions::text_edit::keys::Command::Insert(" et tapé".into());
    app.apply_text_command(taper, false);
    repondre(&mut app, REPRENDRE);
    app.commit_editing();
    let dit = |app: &GlucoseApp| format!("{:?}", app.store.active_board().unwrap().annotations);
    assert!(dit(&app).contains("vu et tapé"), "{}", dit(&app));
    la_salle_numerote(&mut app);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    assert!(dit(&app).contains("vu et tapé"), "{}", dit(&app));
}

/// **Le disque d'abord** : s'il refuse, le rideau reste fermé et l'écran le dit ; s'il refuse juste après, la lettre qui ouvre
/// attend qu'il l'ait, et tout ce qui la suit avec elle.
#[test]
fn trou_24_un_rideau_ne_s_ouvre_a_la_salle_qu_une_fois_sur_le_disque() {
    let mut app = dans_mon_rideau(true);
    app.tout_ecrire().expect("un disque qui accepte");
    app.faire_partir();
    let place = |app: &GlucoseApp, reste: Option<usize>| {
        (app.disque.ecriture.as_ref().expect("il s'écrit")).laisser_la_place(reste);
    };
    let dans = ici(&app);
    (app.store).add_annotation(&dans, Annotation::text("mot", 0.0, 0.0, "à moi"));
    place(&app, Some(0));
    repondre(&mut app, MONTRER);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    let dit = dit.unwrap_or_default();
    assert!(dit.contains("reste fermé"), "{dit}");
    place(&app, None);
    repondre(&mut app, MONTRER);
    assert_eq!(a_qui(&app), Some(Ouverture::Montre));
    place(&app, Some(0));
    app.faire_partir();
    assert!(
        app.store.une_ouverture_part(),
        "elle est partie avant le disque"
    );
    place(&app, None);
    app.faire_partir();
    assert!(!app.store.une_ouverture_part(), "elle attend sans fin");
}

/// **Le rideau fermé où l'on tape disparaît** : le texte se rend à l'écran, jamais dans une carte que les autres liraient.
#[test]
fn delogee_330_un_texte_de_rideau_ne_va_pas_sur_le_tableau_de_tous() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = dans_mon_rideau(true);
    let t = ici(&app);
    (app.store).add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "vu"));
    app.start_text_edit("mot".into(), "vu".into());
    app.apply_text_command(Command::Insert(" et tapé".into()), false);
    let main = app.store.project.boards[0].id.clone();
    assert_ne!(main, t, "aveugle");
    app.store.project.boards.retain(|b| b.id != t);
    app.store.set_active_board_id(main);
    app.suivre_la_saisie_delogee();
    assert!(app.editing_session.is_none());
    let notes = app.store.project.boards.iter().flat_map(|b| &b.annotations);
    assert!({ notes }.all(|a| a.own_text().is_none_or(|t| !t.contains("tapé"))));
    let (question, _) = app.ui.question.as_ref().expect("il l'apprend");
    assert!(question.texte.contains("et tapé"), "{}", question.texte);
}

/// **Une IA retire le nœud où l'on tape, dans son rideau** : ce qui est tapé y continue, dans une carte neuve signée de sa main,
/// que le rideau soit fermé ou montré. Un rideau montré n'accepte que lui : une autre signature l'y ferait passer pour un autre.
#[test]
fn delogee_336_dans_son_rideau_ce_qu_il_tape_reste_signe_de_lui() {
    use crate::agents::outils::Portee;
    use crate::agents::{json::Json, protocole::Appel};
    use crate::interactions::text_edit::keys::Command;
    use glucose_core::store::journal::Main;
    for ouvert in [false, true] {
        let mut app = match ouvert {
            true => montre(),
            false => dans_mon_rideau(true),
        };
        let t = ici(&app);
        if !ouvert {
            (app.store).add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "vu"));
        }
        app.start_text_edit("mot".into(), "vu".into());
        app.apply_text_command(Command::Insert(" et tapé".into()), false);
        app.store.journal.prendre_les_ecrits_signes();
        let appel = Appel {
            id: Json::Nul,
            nom: "glucose_retirer".into(),
            arguments: Json::objet([
                ("ids", Json::Liste(vec![Json::texte("mot")])),
                ("tableau", Json::texte(&t)),
            ]),
            client: "claude".into(),
            moderne: true,
            portee: Portee::MACHINE,
        };
        app.executer_dans_sa_portee(&appel).expect("fait");
        let ecrits = app.store.journal.prendre_les_ecrits_signes();
        let mains: Vec<Main> = ecrits.into_iter().map(|e| e.main).collect();
        let voulues = [Main::Humain, Main::Agent("claude".into()), Main::Humain];
        assert_eq!(mains, voulues, "ouvert : {ouvert}");
        let ici = app.store.board(&t).expect("le rideau");
        let textes: Vec<_> = (ici.annotations.iter())
            .filter_map(|a| a.own_text())
            .collect();
        assert_eq!(textes, ["vu et tapé"], "ouvert : {ouvert}");
    }
}
