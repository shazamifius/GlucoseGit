//! « Restaurer cet état » à plusieurs (🐞 420) : ce que la ligne dit avant le clic, et ce que le clic refuse de taire.

use super::PAS_ANNONCE;
use crate::app::collaborer::reprise::{retenir, Souvenir};
use crate::app::GlucoseApp;
use crate::dock::temps::{Reponse, TempsIntent};
use crate::epreuve::Dossier;
use crate::persist::disque::tests::{image_suivante, noter};
use glucose_core::store::journal::Main;
use glucose_core::store::{Arrivee, Envoi, Store};
use glucose_core::types::Annotation;

/// Mon document, où j'ai posé `a` puis `m`.
fn a_moi_seul(dossier: &Dossier) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(dossier);
    noter(&mut app, "a", "Les courses");
    app.save_to(dossier.join("ensemble.glucose"));
    image_suivante(&mut app);
    noter(&mut app, "m", "à moi");
    image_suivante(&mut app);
    app
}

/// Le même, dans une salle.
fn ensemble(dossier: &Dossier) -> GlucoseApp {
    dans_une_salle(a_moi_seul(dossier))
}

fn dans_une_salle(mut app: GlucoseApp) -> GlucoseApp {
    let document = app.disque.objets.document().expect("enregistré");
    let salle = Souvenir {
        code: "une salle".into(),
        ..Souvenir::default()
    };
    let nom = document.display().to_string();
    retenir(&app.disque.canevas, &nom, Some(&salle)).expect("retenue");
    assert!(app.store.rejoindre("a1b2", true, 1));
    app
}

fn une_personne(nom: &str) -> Main {
    Main::Participant {
        marque: format!("m{nom}"),
        nom: nom.into(),
    }
}

/// Un autre fait cela chez lui ; la salle numérote ce qui part d'ici, puis son geste, et il arrive.
fn arrive(app: &mut GlucoseApp, main: Main, faire: impl FnOnce(&mut Store, &str)) {
    let mut lui = Store::new("lui");
    lui.load_project(app.store.project.clone());
    assert!(lui.rejoindre("b0b", true, 1));
    let tableau = lui.project.active_board_id.clone();
    faire(&mut lui, &tableau);
    lui.partager_les_gestes();
    app.store.partager_les_gestes();
    let miennes = app.store.prendre_les_sortants();
    let siennes = lui.prendre_les_sortants();
    assert!(!siennes.is_empty(), "il a fait quelque chose");
    let toutes = (miennes.into_iter().map(|s| (s, Main::Humain)))
        .chain(siennes.into_iter().map(|s| (s, main.clone())));
    let mut n = app.store.partage.as_ref().unwrap().confirme;
    for (s, main) in toutes {
        let Envoi::Geste(geste) = s.envoi else {
            continue;
        };
        n += 1;
        let id = match main {
            Main::Humain => s.id,
            _ => format!("b0b-{n}"),
        };
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.store.appliquer_les_arrivees();
    image_suivante(app);
}

fn pose(id: &'static str) -> impl FnOnce(&mut Store, &str) {
    move |s, t| s.add_annotation(t, Annotation::text(id, 0.0, 900.0, id))
}

fn ecrit(id: &'static str, dit: &'static str) -> impl FnOnce(&mut Store, &str) {
    move |s, t| {
        s.update_annotation(t, id, |a| {
            if let Annotation::Text { text, .. } = a {
                *text = dit.into();
            }
        });
    }
}

fn texte(app: &GlucoseApp, id: &str) -> Option<String> {
    let note = app.store.project.boards[0].annotation(id);
    note.and_then(Annotation::own_text)
}

fn gestes(app: &GlucoseApp) -> usize {
    app.dock_manager.temps.gestes.len()
}

/// Les tours de boucle qu'il faut pour que la ligne soit à jour ; ce qu'elle dit.
fn ligne(app: &mut GlucoseApp) -> String {
    for _ in 0..5000 {
        app.suivre_le_noeud();
        let t = &app.dock_manager.temps;
        let pour = t.regarde.map(|k| (k, t.gestes.len()));
        if app.attentes.perte.is_none() && t.perte.as_ref().map(|p| p.pour) == pour {
            return t
                .perte
                .as_ref()
                .map_or_else(String::new, |p| p.lignes.join(" "));
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("la ligne n'est pas venue");
}

/// La Time Machine s'ouvre sur l'état d'après `k` gestes.
fn regarder(app: &mut GlucoseApp, k: usize) -> String {
    app.basculer_la_machine();
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    ligne(app)
}

fn restaurer(app: &mut GlucoseApp) {
    app.agir_dans_le_temps(TempsIntent::Restaurer);
}

/// **Bob et une IA ont écrit depuis : la ligne le dit, et le clic fait ce qu'elle a dit**, du premier coup. Un `Ctrl+Z` rend tout.
#[test]
fn bug_420_la_ligne_dit_ce_que_les_autres_perdraient() {
    let dossier = Dossier::nouveau("perte-420-dite");
    let mut app = ensemble(&dossier);
    let k = app
        .disque
        .ecriture
        .as_mut()
        .unwrap()
        .histoire()
        .unwrap()
        .gestes
        .len();
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    arrive(&mut app, Main::Agent("claude-code".into()), pose("b0b-2"));
    let dite = regarder(&mut app, k);
    assert_eq!(
        dite,
        "Retire aussi 1 geste de Bob, et 1 de l'IA claude-code, chez tous Pour un seul bloc, clique-le."
    );
    let avant = app.store.project.boards.clone();
    restaurer(&mut app);
    assert_eq!((texte(&app, "b0b-1"), texte(&app, "b0b-2")), (None, None));
    assert!(texte(&app, "m").is_some());
    assert!(app.store.undo());
    assert_eq!(app.store.project.boards, avant, "Ctrl+Z, d'un coup");
}

/// **Seul, ou quand rien des autres ne part, rien ne change à l'écran.**
#[test]
fn bug_420_seul_l_ecran_est_celui_de_toujours() {
    let dossier = Dossier::nouveau("perte-420-seul");
    let mut app = a_moi_seul(&dossier);
    assert_eq!(regarder(&mut app, 0), "");
    restaurer(&mut app);
    assert_eq!(texte(&app, "m"), None, "du premier coup");

    let dossier = Dossier::nouveau("perte-420-mes-gestes");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    arrive(&mut app, une_personne("Bob"), |s, t| {
        s.remove_annotations(t, &["b0b-1"]);
    });
    noter(&mut app, "encore", "à moi aussi");
    image_suivante(&mut app);
    assert_eq!(
        regarder(&mut app, 1),
        "",
        "posé puis retiré : personne n'y perd"
    );
    restaurer(&mut app);
    assert_eq!(texte(&app, "encore"), None, "du premier coup");
}

/// 🐞 516 : **une IA a écrit dans mon document, où je suis seul : la ligne le dit** avant le clic, sans « chez tous », et un jalon
/// restauré sans l'avoir regardé y mène d'abord. Ce qui la précède ne la concerne pas.
#[test]
fn bug_516_seul_la_ligne_dit_ce_que_l_ia_y_perdrait() {
    let dossier = Dossier::nouveau("perte-516-seul-avec-une-ia");
    let mut app = a_moi_seul(&dossier);
    let humain = std::mem::replace(
        &mut app.store.journal.main,
        Main::Agent("claude-code".into()),
    );
    noter(&mut app, "ia", "de l'IA");
    image_suivante(&mut app);
    app.store.journal.main = humain;
    noter(&mut app, "encore", "à moi aussi");
    image_suivante(&mut app);
    app.basculer_la_machine();
    let n = gestes(&app);

    app.agir_dans_le_temps(TempsIntent::Voir(n - 1));
    assert_eq!(ligne(&mut app), "", "seul mon dernier geste partirait");
    app.revenir_au_present();

    app.agir_dans_le_temps(TempsIntent::RestaurerLeJalon(n - 2));
    assert!(texte(&app, "ia").is_some(), "rien n'est parti");
    assert_eq!(app.ui.toast_message(), Some(PAS_ANNONCE));
    assert_eq!(
        ligne(&mut app),
        "Retire aussi 1 geste de l'IA claude-code Pour un seul bloc, clique-le."
    );
    restaurer(&mut app);
    assert_eq!((texte(&app, "ia"), texte(&app, "encore")), (None, None));
    assert!(texte(&app, "m").is_some());
}

/// **Un geste de plus dans un bloc annoncé n'arrête pas le clic** ; un bloc, ou quelqu'un, que la ligne ne disait pas l'arrête : rien
/// ne part, la ligne neuve se montre, et le clic suivant restaure.
#[test]
fn bug_420_le_clic_ne_s_arrete_que_devant_du_neuf() {
    type Faire = Box<dyn FnOnce(&mut Store, &str)>;
    let cas: [(&str, Faire, bool); 3] = [
        ("Bob", Box::new(ecrit("b0b-1", "la suite")), true),
        ("Bob", Box::new(ecrit("a", "Les courses de Bob")), false),
        ("Nina", Box::new(ecrit("b0b-1", "de Nina")), false),
    ];
    for (rang, (qui, faire, du_premier_coup)) in cas.into_iter().enumerate() {
        let dossier = Dossier::nouveau("perte-420-neuf");
        let mut app = ensemble(&dossier);
        arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
        let k = app
            .disque
            .ecriture
            .as_mut()
            .unwrap()
            .histoire()
            .unwrap()
            .gestes
            .len()
            - 1;
        regarder(&mut app, k);
        // Il écrit entre la dernière lecture de la ligne et le clic.
        arrive(&mut app, une_personne(qui), faire);
        let avant = app.store.project.boards.clone();
        restaurer(&mut app);
        assert_eq!(
            texte(&app, "b0b-1").is_none(),
            du_premier_coup,
            "cas {rang}"
        );
        if du_premier_coup {
            continue;
        }
        assert_eq!(
            app.store.project.boards, avant,
            "cas {rang} : rien n'est parti"
        );
        assert_eq!(app.ui.toast_message(), Some(PAS_ANNONCE));
        assert_eq!(
            app.dock_manager.temps.regarde,
            Some(k),
            "on regarde toujours là"
        );
        let neuve = app
            .dock_manager
            .temps
            .perte
            .as_ref()
            .unwrap()
            .lignes
            .join(" ");
        assert!(neuve.contains("2 gestes") && neuve.contains(qui), "{neuve}");
        restaurer(&mut app);
        assert_eq!(texte(&app, "b0b-1"), None, "cas {rang} : au second clic");
        assert_eq!(texte(&app, "a").as_deref(), Some("Les courses"));
    }
}

/// **Un jalon se restaure sans qu'on l'ait regardé** : si d'autres y perdent, le premier clic mène à la ligne.
#[test]
fn bug_420_un_jalon_mene_d_abord_a_la_ligne() {
    let dossier = Dossier::nouveau("perte-420-jalon");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.basculer_la_machine();
    let k = gestes(&app) - 1;
    app.agir_dans_le_temps(TempsIntent::RestaurerLeJalon(k));
    assert!(texte(&app, "b0b-1").is_some(), "rien n'est parti");
    assert_eq!(app.dock_manager.temps.regarde, Some(k));
    assert!(ligne(&mut app).starts_with("Retire aussi 1 geste de Bob, chez tous"));
    app.agir_dans_le_temps(TempsIntent::RestaurerLeJalon(k));
    assert_eq!(texte(&app, "b0b-1"), None);
}

/// **La ligne se tient à jour seule**, et reste lisible pendant qu'elle se relit.
#[test]
fn bug_420_la_ligne_suit_ceux_qui_ecrivent() {
    let dossier = Dossier::nouveau("perte-420-suit");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.basculer_la_machine();
    let k = gestes(&app) - 1;
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    app.suivre_le_noeud();
    assert!(ligne(&mut app).starts_with("Retire aussi 1 geste de Bob"));
    arrive(&mut app, une_personne("Nina"), pose("b0b-2"));
    app.suivre_le_noeud();
    let pendant = app.dock_manager.temps.perte.as_ref().unwrap();
    assert!(
        matches!(pendant.reponse, Reponse::Sait(..)),
        "elle reste lisible"
    );
    assert!(ligne(&mut app).starts_with("Retire aussi 2 gestes de Bob et de Nina"));
    app.revenir_au_present();
    app.suivre_le_noeud();
    assert!(
        app.dock_manager.temps.perte.is_none(),
        "au présent, plus rien"
    );
}

/// **Le seul bloc disparu se propose**, sous son nom : un clic, et la réglette ne regarde plus que lui ; le rendre ne prend rien à
/// personne. Un bloc choisi passe devant.
#[test]
fn bug_420_le_bloc_disparu_se_rend_seul() {
    let dossier = Dossier::nouveau("perte-420-bloc");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), |s, t| {
        s.remove_annotations(t, &["a"]);
    });
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.basculer_la_machine();
    let k = gestes(&app) - 2;
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    assert_eq!(ligne(&mut app), "Retire aussi 2 gestes de Bob, chez tous");
    let bloc = app.dock_manager.temps.perte.as_ref().unwrap().bloc.clone();
    assert_eq!(bloc.unwrap().libelle, "Rendre « Les courses » seulement");
    app.agir_dans_le_temps(TempsIntent::UnBlocSeul);
    app.suivre_le_noeud();
    let t = &app.dock_manager.temps;
    let n = t.noeud.as_ref().expect("le nœud");
    assert_eq!((n.id.as_str(), n.seul, t.regarde), ("a", true, Some(k)));
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    // Dans une salle, un nœud effacé revient en copie : sous un nom neuf.
    let dits: Vec<_> = (app.store.project.boards[0].annotations.iter())
        .filter_map(Annotation::own_text)
        .collect();
    let combien = dits.iter().filter(|t| *t == "Les courses").count();
    assert_eq!(combien, 1, "{dits:?}");
    assert!(texte(&app, "b0b-1").is_some(), "Bob garde le sien");
}

/// **Ne pas avoir pu lire n'est pas « personne n'y perd »** : la ligne le dit, le premier clic s'arrête, le second passe.
/// Sous Windows, un document ouvert ne se déplace pas : l'épreuve ne sait pas y rendre le sien illisible.
#[cfg(not(windows))]
#[test]
fn bug_420_ne_pas_pouvoir_lire_se_dit() {
    let dossier = Dossier::nouveau("perte-420-illisible");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.basculer_la_machine();
    let k = gestes(&app) - 1;
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    let (la, ailleurs) = (dossier.join("ensemble.glucose"), dossier.join("ailleurs"));
    std::fs::rename(&la, &ailleurs).expect("le fichier s'en va");
    let pas_lue = "Je n'ai pas pu lire ce que les autres y perdraient.";
    assert_eq!(ligne(&mut app), pas_lue);
    let avant = app.store.project.boards.clone();
    restaurer(&mut app);
    assert_eq!(app.ui.toast_message(), Some(super::PAS_LU));
    assert_eq!(
        app.dock_manager.temps.regarde,
        Some(k),
        "on regarde toujours là"
    );
    assert_eq!(
        ligne(&mut app),
        pas_lue,
        "le clic l'a relue : elle le dit encore"
    );
    restaurer(&mut app);
    assert_eq!(app.dock_manager.temps.regarde, None, "le second passe");
    assert_eq!(
        app.store.project.boards, avant,
        "et la restauration dit qu'elle n'a pas pu"
    );
    std::fs::rename(&ailleurs, &la).expect("il revient");
}

/// **La ligne à jour ne se relit pas au clic** ; un geste arrivé pendant qu'elle se relit suffit à la dire en retard.
#[test]
fn bug_420_le_clic_ne_relit_que_si_un_geste_est_arrive() {
    let dossier = Dossier::nouveau("perte-420-relit");
    let mut app = ensemble(&dossier);
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.basculer_la_machine();
    let k = gestes(&app) - 1;
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    ligne(&mut app);
    assert!(app.la_ligne_est_a_jour(k));
    assert!(!app.la_ligne_est_a_jour(k - 1), "elle est d'un autre état");
    arrive(&mut app, une_personne("Bob"), ecrit("b0b-1", "la suite"));
    assert!(!app.la_ligne_est_a_jour(k));
    app.suivre_le_noeud();
    if app.attentes.perte.is_some() {
        assert!(!app.la_ligne_est_a_jour(k), "elle se relit encore");
    }
    ligne(&mut app);
    assert!(app.la_ligne_est_a_jour(k));
}

/// **Ce qu'on ne sait pas dire** (`DEFAUTS-CONNUS.md`) : le document vient de Bob, en fichier. Rien n'y dit que ses gestes sont
/// les siens : la ligne se tait sur eux, et compte ceux qu'il fait dans la salle.
#[test]
fn bug_420_un_document_recu_en_fichier_passe_pour_le_mien() {
    let chez_bob = Dossier::nouveau("perte-420-chez-bob");
    drop(a_moi_seul(&chez_bob));
    let ici = Dossier::nouveau("perte-420-recu");
    let recu = ici.join("ensemble.glucose");
    std::fs::copy(chez_bob.join("ensemble.glucose"), &recu).expect("reçu");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.open_from(recu);
    assert!(texte(&app, "m").is_some(), "ouvert");
    let mut app = dans_une_salle(app);
    assert_eq!(regarder(&mut app, 0), "");
    app.revenir_au_present();
    arrive(&mut app, une_personne("Bob"), pose("b0b-1"));
    app.agir_dans_le_temps(TempsIntent::Voir(0));
    assert!(ligne(&mut app).starts_with("Retire aussi 1 geste de Bob, chez tous"));
}

/// **Ce qu'on tapait se retrouve** (fiche 759) : un jalon d'avant ce bloc, restauré pendant qu'on y écrit, puis `Ctrl+Z`.
#[test]
fn relecture_759_ce_qu_on_tape_survit_a_un_jalon() {
    let dossier = Dossier::nouveau("perte-759-tape");
    let mut app = a_moi_seul(&dossier);
    let k = gestes(&app);
    noter(&mut app, "neuf", "");
    image_suivante(&mut app);
    app.start_text_edit("neuf".into(), String::new());
    let saisie = app.editing_session.as_mut().expect("une saisie");
    saisie.buffer = "dix lignes".into();
    app.agir_dans_le_temps(TempsIntent::RestaurerLeJalon(k));
    app.commit_editing();
    assert_eq!(texte(&app, "neuf"), None, "restauré");
    assert!(app.store.undo());
    assert_eq!(texte(&app, "neuf").as_deref(), Some("dix lignes"));
}
