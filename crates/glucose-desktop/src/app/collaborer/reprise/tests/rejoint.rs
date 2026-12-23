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

/// Le quitter pour un autre document : au téléphone il se range, son code avec lui ; au bureau,
/// Glucose demande. Il ne passe donc jamais, sans un mot, devant le document qu'on a ouvert.
#[test]
fn rejoint_263_le_quitter_le_range_ou_le_demande() {
    let d = dossier("canevas-rejoint-quitte");
    let avant = d.join("avant.glucose");
    let mut bureau = entre(&d);
    bureau.laisser_puis(Ensuite::Ouvrir(avant.clone()));
    let question = bureau.ui.question.as_ref().map(|(_, s)| s);
    assert!(
        matches!(question, Some(Suite::Laisser(_))),
        "le bureau demande"
    );
    drop(bureau);

    let d = dossier("canevas-rejoint-range");
    let avant = d.join("avant.glucose");
    let mut telephone = entre(&d);
    telephone.ui.documents_ranges = true;
    telephone.disque.documents = d.join("documents");
    telephone.laisser_puis(Ensuite::Ouvrir(avant.clone()));
    assert_eq!(telephone.project_path.as_deref(), Some(avant.as_path()));
    let range = std::fs::read_dir(d.join("documents"))
        .unwrap()
        .flatten()
        .next();
    let range = range.expect("rangé dans les documents").path();
    assert!(
        souvenir(&d, &range).is_some_and(|s| s.dedans),
        "son code le suit"
    );
    drop(telephone);
    assert_eq!(relancer(&d).project_path.as_deref(), Some(avant.as_path()));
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
