//! 🐞 402 : « Rejoindre » avec le code de la salle que ce document connaît déjà, et ce que « Ne pas enregistrer » efface.

use super::*;
use crate::agents::publique::lien::EtatDuLien;
use crate::app::collaborer::REJOINDRE;
use crate::persist::close::Ensuite;
use crate::ui::question::{reponse_en_evidence, Reponse, Suite};
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::persist::histoire::Genre;
use glucose_core::types::Annotation;

fn texte(app: &GlucoseApp) -> String {
    (app.ui.question.as_ref()).map_or_else(String::new, |(q, _)| q.texte.clone())
}

fn en_evidence(app: &GlucoseApp) -> Option<Reponse> {
    reponse_en_evidence(&app.ui.question.as_ref()?.0)
}

/// Le document partagé, quitté : son code, et de quoi continuer dessus.
fn quitte(nom: &str) -> (PathBuf, GlucoseApp, PathBuf, Code) {
    let d = dossier(nom);
    let (mut app, chemin, code) = document_partage(&d);
    app.repondre_a_collaborer(QUITTER);
    (d, app, chemin, code)
}

/// Ce document n'a gardé que ce code-là.
fn n_a_que(d: &Path, chemin: &Path, code: String) {
    let s = souvenir(d, chemin).unwrap();
    let document = chemin.display().to_string();
    retenir(&d.join(FICHIER), &document, Some(&Souvenir { code, ..s })).unwrap();
}

fn rejoindre(app: &mut GlucoseApp, code: &str) {
    app.rejoindre_par_le_code(Reponse::Oui, Some(code.into()));
}

fn repondre(app: &mut GlucoseApp, code: &Code, reponse: Reponse) {
    app.suivre_l_entree(Suite::Retrouver(code.clone()), reponse, None);
}

fn dans(app: &GlucoseApp) -> Option<(String, Entree)> {
    let cp = app.lancement.agents.partage.as_ref()?;
    Some((cp.code.salle(), cp.entree))
}

fn la_salle_refuse(app: &mut GlucoseApp) {
    let refus = "le serveur refuse l'ouverture : HTTP/1.1 403 Forbidden";
    let cp = app.lancement.agents.partage.as_ref().unwrap();
    cp.lien.poser_l_etat(EtatDuLien::Hors(refus.into()));
    app.presenter_un_autre_code();
}

/// **On y revient avec ce document**, après avoir dit combien de gestes partiront ; les deux portes disent la même phrase.
#[test]
fn salle_402_le_code_de_sa_salle_y_ramene_ce_document() {
    let (_, mut app, chemin, code) = quitte("402-revenir");
    noter(&mut app, "seul-1", "écrit seul");
    noter(&mut app, "seul-2", "écrit seul aussi");
    rejoindre(&mut app, &code.texte_ecrire().unwrap());
    assert!(matches!(&app.ui.question, Some((_, Suite::Retrouver(_)))));
    let dit = "Les 2 gestes que tu as faits ici et que les autres n'ont pas partiront chez eux. Tes rideaux personnels \
               restent à toi.";
    assert!(texte(&app).contains(dit), "{}", texte(&app));
    assert_eq!(en_evidence(&app), Some(Reponse::Oui));
    assert!(dans(&app).is_none(), "rien avant sa réponse");
    app.montrer_collaborer();
    assert!(texte(&app).contains(dit), "Collaborer : {}", texte(&app));
    repondre(&mut app, &code, Reponse::Oui);
    assert_eq!(dans(&app), Some((code.salle(), Entree::Revient)));
    assert_eq!(
        app.disque.objets.document(),
        Some(chemin),
        "le même document"
    );
}

/// Rien écrit depuis : rien ne part, et c'est dit. Ce qu'on écrit dans un rideau personnel ne compte pas.
#[test]
fn salle_402_ce_qui_ne_part_pas_ne_se_compte_pas() {
    let (_, mut app, _, code) = quitte("402-rien");
    let tableau = app.store.project.active_board_id.clone();
    rejoindre(&mut app, &code.texte_ecrire().unwrap());
    assert!(texte(&app).contains("rien ne part"), "{}", texte(&app));
    repondre(&mut app, &code, Reponse::Annuler);
    let membrane = Annotation::membrane("m", 0.0, 900.0, 400.0, 300.0);
    app.store.add_annotation(&tableau, membrane);
    image_suivante(&mut app);
    let moi = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    let rideau = app.store.creer_un_rideau("m", moi, 2).expect("un rideau");
    image_suivante(&mut app);
    for mot in ["un secret", "un autre"] {
        let note = Annotation::text(mot, 0.0, 0.0, mot);
        app.store.add_annotation(&rideau, note);
        image_suivante(&mut app);
    }
    rejoindre(&mut app, &code.texte_ecrire().unwrap());
    let dit = texte(&app);
    assert!(
        dit.contains("Le geste que tu as fait ici"),
        "la membrane seule : {dit}"
    );
}

/// **Ce qui attendait en quittant se compte aussi** : la salle ne l'a jamais reçu.
#[test]
fn salle_402_ce_qui_attendait_en_quittant_se_compte() {
    let d = dossier("402-attendait");
    let (mut app, chemin, code) = document_partage(&d);
    noter(&mut app, "pasparti", "pas parti");
    app.store.partager_les_gestes();
    app.repondre_a_collaborer(QUITTER);
    assert_eq!(souvenir(&d, &chemin).unwrap().attendaient, Some(1));
    rejoindre(&mut app, &code.texte_ecrire().unwrap());
    let dit = texte(&app);
    assert!(dit.contains("Le geste que tu as fait ici"), "{dit}");
}

/// **Le plus fort des deux codes vaut**, dans les deux sens : un code pour regarder n'enlève pas le droit d'écrire, ni celui
/// d'administrer ; un code qui permet plus sert.
#[test]
fn salle_402_le_plus_fort_des_deux_codes_vaut() {
    let (d, mut app, chemin, code) = quitte("402-fort");
    let regarder = Code::lire_le_texte(&code.texte_lire()).unwrap();
    noter(&mut app, "seul", "écrit seul");
    rejoindre(&mut app, &code.texte_lire());
    let dit = texte(&app);
    assert!(dit.contains("partira chez eux"), "{dit}");
    repondre(&mut app, &regarder, Reponse::Oui);
    let cp = app.lancement.agents.partage.as_ref().unwrap();
    assert!(cp.code.peut_ecrire(), "le sien, plus fort");
    assert_eq!(
        souvenir(&d, &chemin).unwrap().code,
        code.texte_ecrire().unwrap()
    );

    let admin = Code::neuf_administre([5; 32]);
    app.repondre_a_collaborer(QUITTER);
    n_a_que(&d, &chemin, admin.texte_lire());
    repondre(&mut app, &admin, Reponse::Oui);
    let cp = app.lancement.agents.partage.as_ref().unwrap();
    assert!(cp.code.peut_administrer(), "le donné, plus fort");
    assert_eq!(
        souvenir(&d, &chemin).unwrap().code,
        admin.texte_admin().unwrap()
    );
}

/// **La salle refuse l'ancien code : celui qu'on a donné sert.** Refusé à son tour, il n'efface pas l'ancien ; relié, c'est lui qu'on
/// retient.
#[test]
fn salle_402_refuse_le_code_donne_sert() {
    let (d, mut app, chemin, code) = quitte("402-refus");
    let fort = code.texte_ecrire().unwrap();
    let regarder = Code::lire_le_texte(&code.texte_lire()).unwrap();
    let ecrit = |app: &GlucoseApp| {
        let cp = app.lancement.agents.partage.as_ref().unwrap();
        cp.code.peut_ecrire()
    };
    repondre(&mut app, &regarder, Reponse::Oui);
    app.presenter_un_autre_code();
    assert!(ecrit(&app), "pas de réponse encore : le sien");
    la_salle_refuse(&mut app);
    assert!(!ecrit(&app), "refusé : le donné");
    assert_eq!(
        souvenir(&d, &chemin).unwrap().code,
        fort,
        "pas encore choisi"
    );
    la_salle_refuse(&mut app);
    assert!(
        !ecrit(&app),
        "refusés tous les deux : on ne tourne pas en rond"
    );
    let cp = app.lancement.agents.partage.as_ref().unwrap();
    cp.lien.poser_l_etat(EtatDuLien::Relie);
    app.presenter_un_autre_code();
    assert_eq!(
        souvenir(&d, &chemin).unwrap().code,
        code.texte_lire(),
        "relié : c'est lui"
    );
}

/// **Seulement le droit de regarder, et du travail que la salle n'a pas** : il quitterait l'écran, et `Entrée` ne le fait jamais.
#[test]
fn salle_402_ce_qui_quitterait_l_ecran_n_est_pas_sous_entree() {
    let (d, mut app, chemin, code) = quitte("402-regarder");
    let regarder = Code::lire_le_texte(&code.texte_lire()).unwrap();
    n_a_que(&d, &chemin, code.texte_lire());
    rejoindre(&mut app, &code.texte_lire());
    assert_eq!(
        en_evidence(&app),
        Some(Reponse::Oui),
        "rien d'écrit : y revenir"
    );
    app.ui.question = None;
    noter(&mut app, "seul", "écrit seul");
    rejoindre(&mut app, &code.texte_lire());
    let dit = texte(&app);
    assert!(
        dit.contains("rien de ce que tu as écrit ici ne part"),
        "{dit}"
    );
    assert_eq!(en_evidence(&app), Some(Reponse::Non), "l'ouvrir à part");
    app.montrer_collaborer();
    assert_eq!(en_evidence(&app), Some(REJOINDRE), "ni par Collaborer");
    repondre(&mut app, &regarder, Reponse::Oui);
    let cp = app.lancement.agents.partage.as_ref().unwrap();
    assert!(!cp.code.peut_ecrire());
}

/// Une salle que ce document ne connaît pas : aucune question de plus, comme avant.
#[test]
fn salle_402_une_autre_salle_ne_demande_rien() {
    let (_, mut app, _, code) = quitte("402-autre");
    let autre = Code::neuf([9; 32]);
    assert_ne!(autre.salle(), code.salle(), "la prémisse");
    rejoindre(&mut app, &autre.texte_ecrire().unwrap());
    assert_eq!(dans(&app), Some((autre.salle(), Entree::AttendLaBase)));
}

/// « L'ouvrir à part » : un second document, comme avant.
#[test]
fn salle_402_a_part_ouvre_un_second_document() {
    let (_, mut app, chemin, code) = quitte("402-part");
    repondre(&mut app, &code, Reponse::Non);
    assert_eq!(dans(&app), Some((code.salle(), Entree::AttendLaBase)));
    assert_ne!(app.disque.objets.document(), Some(chemin));
}

/// **« Ne pas enregistrer » dit ce qu'il efface** quand la salle ne l'a jamais eu ; un document d'aucune salle n'en dit rien.
#[test]
fn salle_402_ne_pas_enregistrer_dit_ce_que_la_salle_n_a_pas() {
    let d = dossier("402-efface");
    let mut app = lancer(&d);
    noter(&mut app, "c1", "sans nom");
    image_suivante(&mut app);
    app.laisser_puis(Ensuite::Vierge);
    let dit = texte(&app);
    assert!(dit.contains("non enregistrées"), "la prémisse : {dit}");
    assert!(!dit.contains("canevas partagé"), "{dit}");
    app.ui.question = None;
    app.partager_ce_canevas();
    assert!(app.lancement.agents.partage.is_some(), "partagé");
    app.repondre_a_collaborer(QUITTER);
    noter(&mut app, "seul", "écrit seul");
    let projet = app.store.project.clone();
    let e = app.disque.ecriture.as_mut().unwrap();
    e.jalon(&projet, Genre::Nomme, "monjalon", 1).unwrap();
    app.laisser_puis(Ensuite::Vierge);
    let dit = texte(&app);
    let attendu = "« Ne pas enregistrer » efface ce que les autres n'ont pas : ce que tu as écrit ici, tes jalons.";
    assert!(dit.contains(attendu), "{dit}");
    app.ui.question = None;
    let t = app.store.active_board_id().to_string();
    let bulle = Annotation::membrane("m", 0.0, 600.0, 400.0, 300.0);
    app.store.add_annotation(&t, bulle);
    let moi = CurtainOwner {
        id: "moi".into(),
        name: "moi".into(),
        color: "#ff0000".into(),
    };
    app.store.creer_un_rideau("m", moi, 1).expect("un rideau");
    app.laisser_puis(Ensuite::Vierge);
    let dit = texte(&app);
    assert!(
        dit.contains("ce que tu as écrit ici, tes rideaux personnels, tes jalons."),
        "{dit}"
    );
}
