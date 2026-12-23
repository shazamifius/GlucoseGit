//! **🐞 263 — un canevas qu'on vient de rejoindre ne s'oublie pas** : Glucose tué aussitôt, le
//! lancement suivant y revient, avec ce qu'on y tapait.

use super::*;
use crate::interactions::text_edit::keys::Command;
use crate::persist::close::Ensuite;
use crate::ui::question::Suite;

/// Glucose, son travail d'avant rangé sous un nom, qui vient d'entrer dans la salle par son code.
fn entre(d: &Path) -> GlucoseApp {
    let mut app = lancer(d);
    noter(&mut app, "c1", "le document d'avant");
    app.save_to(d.join("avant.glucose"));
    image_suivante(&mut app);
    let code = Code::neuf([8; 32]);
    let boite = crate::agents::Boite::nouvelle(Arc::new(|| {}));
    let lien = lien::lancer(MORTE, code.clone(), 0, boite, Default::default());
    app.adopter_un_document_vierge();
    let objets = Arc::clone(&app.disque.objets);
    let qui = ("c0c".into(), "Carla".into(), 1);
    app.lancement.agents.partage = Some(CanevasPartage::neuf(
        lien,
        code,
        qui,
        Entree::AttendLaBase,
        objets,
    ));
    let mut salle = glucose_core::store::Store::new("salle");
    let t = salle.project.active_board_id.clone();
    let texte = glucose_core::types::Annotation::text("s1", 0.0, 0.0, "dans la salle");
    salle.add_annotation(&t, texte);
    app.entrer_par_la_base(3, "base".into(), salle.project.clone());
    app
}

fn texte_de(app: &GlucoseApp, id: &str) -> Option<String> {
    let p = &app.store.project;
    (p.annotation(&p.active_board_id, id)).and_then(glucose_core::types::Annotation::own_text)
}

/// Rien d'écrit, tué : le canevas rejoint se rouvre, et revient dans sa salle.
#[test]
fn rejoint_263_tue_sans_rien_ecrire_il_se_rouvre_dans_sa_salle() {
    let d = dossier("canevas-rejoint-tue");
    drop(entre(&d));
    let relance = relancer(&d);
    assert_eq!(texte_de(&relance, "s1").as_deref(), Some("dans la salle"));
    assert_eq!(entree(&relance), Some(Entree::Revient));
}

/// Un mot tapé, pas validé, tué à l'image suivante : il est encore là, et la salle aussi.
#[test]
fn rejoint_263_le_mot_tape_juste_avant_revient_avec_la_salle() {
    let d = dossier("canevas-rejoint-mot");
    let mut app = entre(&d);
    noter(&mut app, "m1", "");
    app.start_text_edit("m1".into(), String::new());
    app.apply_text_command(Command::Insert("un mot".into()), false);
    image_suivante(&mut app);
    drop(app);
    let relance = relancer(&d);
    let tape = (relance.editing_session.as_ref()).map(|s| (s.ann_id.as_str(), s.buffer.as_str()));
    assert_eq!(tape, Some(("m1", "un mot")));
    assert_eq!(entree(&relance), Some(Entree::Revient));
}

/// Le document rangé d'office par [`quitter`], et ce qu'il laisse ouvert.
fn quitter(app: &mut GlucoseApp, d: &Path) -> PathBuf {
    app.disque.documents = d.join("documents");
    let avant = d.join("avant.glucose");
    app.laisser_puis(Ensuite::Ouvrir(avant.clone()));
    assert!(app.ui.question.is_none(), "rien ne se demande");
    assert_eq!(app.project_path.as_deref(), Some(avant.as_path()));
    let ranges = std::fs::read_dir(d.join("documents")).unwrap();
    let range = ranges.flatten().next().expect("rangé").path();
    assert!(
        souvenir(d, &range).is_some_and(|s| s.dedans),
        "son code le suit"
    );
    range
}

/// **Rien écrit, rien demandé** (fiche 530) : le quitter pour un autre document le range, son code
/// avec lui, au bureau comme au téléphone — même quand un autre y a écrit entre-temps, et même
/// après une relance. Il ne passe jamais devant le document qu'on a ouvert.
#[test]
fn rejoint_530_le_quitter_sans_y_avoir_ecrit_le_range_sans_question() {
    for telephone in [false, true] {
        let d = dossier(&format!("canevas-rejoint-range-{telephone}"));
        let mut app = entre(&d);
        app.ui.documents_ranges = telephone;
        let geste = geste_de_bob(&app.store.project, "b0b-1");
        let main = Main::Participant {
            marque: "b0b".into(),
            nom: "Bob".into(),
        };
        let (n, id) = (4, "b0b-1".into());
        app.store.recevoir(Arrivee { n, id, main, geste });
        let version = app.store.version;
        app.suivre_le_canevas_partage();
        assert_ne!(app.store.version, version, "Bob a écrit");
        assert!(!app.is_dirty(), "le geste d'un autre n'est pas le mien");
        drop(app);
        let mut app = relancer(&d);
        app.ui.documents_ranges = telephone;
        let range = quitter(&mut app, &d);
        drop(app);
        let mut relance = relancer(&d);
        let avant = d.join("avant.glucose");
        assert_eq!(relance.project_path.as_deref(), Some(avant.as_path()));
        relance.laisser_puis(Ensuite::Ouvrir(range));
        drop(relance);
        assert_eq!(entree(&relancer(&d)), Some(Entree::Revient), "sa salle");
    }
}

/// Fermer Glucose non plus ne demande rien, et le lancement suivant y revient.
#[test]
fn rejoint_530_fermer_glucose_sans_y_avoir_ecrit_ne_demande_rien() {
    let d = dossier("canevas-rejoint-ferme");
    let mut app = entre(&d);
    app.fermer_puis(crate::persist::close::Apres::Quitter);
    assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
    drop(app);
    assert_eq!(entree(&relancer(&d)), Some(Entree::Revient));
}

/// Dès qu'un mot est écrit d'ici, la question est à sa place.
#[test]
fn rejoint_530_un_mot_ecrit_et_le_bureau_demande() {
    let d = dossier("canevas-rejoint-ecrit");
    let mut app = entre(&d);
    noter(&mut app, "m1", "un mot");
    app.suivre_le_canevas_partage();
    app.laisser_puis(Ensuite::Ouvrir(d.join("avant.glucose")));
    let question = app.ui.question.as_ref().map(|(_, s)| s);
    assert!(matches!(question, Some(Suite::Laisser(_))));
}

/// **🐞 269 — un nom donné pendant que des lettres attendent les garde, et la salle avec elles** :
/// au bureau comme au téléphone, relié à une salle muette ou tout juste relancé. Ce qui attend est
/// dans le fichier ; la borne ne monte pas, donc le retour dans la salle les y portera.
#[test]
fn rejoint_269_un_nom_donne_hors_ligne_garde_la_salle_et_ce_qui_attend() {
    for (relance, telephone) in [(false, false), (false, true), (true, false), (true, true)] {
        let d = dossier(&format!("canevas-269-{relance}-{telephone}"));
        let mut app = entre(&d);
        let code = code_en_cours(&app).expect("dans la salle");
        noter(&mut app, "m1", "une lettre qui attend");
        app.suivre_le_canevas_partage();
        image_suivante(&mut app);
        if relance {
            drop(app);
            app = relancer(&d);
        }
        app.disque.documents = d.join("documents");
        let chemin = match telephone {
            true => {
                assert!(app.ranger_dans_les_documents());
                app.project_path.clone().expect("rangé")
            }
            false => {
                app.save_to(d.join("nomme.glucose"));
                d.join("nomme.glucose")
            }
        };
        image_suivante(&mut app);
        drop(app);
        let s = souvenir(&d, &chemin).expect("la salle suit le nom");
        assert!(s.dedans && s.retenu <= 3, "la borne n'a pas monté : {s:?}");
        let revenu = relancer(&d);
        assert_eq!(revenu.project_path.as_deref(), Some(chemin.as_path()));
        assert_eq!(entree(&revenu), Some(Entree::Revient));
        assert_eq!(code_en_cours(&revenu), Some(code), "la même salle");
        let attend = texte_de(&revenu, "m1");
        assert_eq!(attend.as_deref(), Some("une lettre qui attend"));
    }
}

/// Partager un document où rien n'est écrit, tué aussitôt : la salle ne s'oublie pas non plus.
#[test]
fn rejoint_263_un_document_vierge_partage_revient_dans_sa_salle() {
    let d = dossier("canevas-vierge-partage");
    let mut app = lancer(&d);
    app.partager_ce_canevas();
    let code = code_en_cours(&app).expect("partagé");
    drop(app);
    let relance = relancer(&d);
    assert_eq!(code_en_cours(&relance), Some(code), "la même salle");
}
