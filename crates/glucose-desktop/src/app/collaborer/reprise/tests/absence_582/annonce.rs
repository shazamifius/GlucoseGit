//! **Le retour s'annonce, et attend que ce soit vu** : dix secondes d'image figée sans un mot, on ferme, et tout recommence.

use super::*;
use crate::app::collaborer::revenir::annonce::Annonce;

/// Alice rouvre ; la salle lui a donné ces lettres, elle est relue, et son retour s'annonce.
fn annonce(d: &Path, lettres: fn(&Project) -> Vec<Sortant>) -> GlucoseApp {
    let mut app = annonce_a_peine(d, lettres);
    app.attendre_la_relecture();
    assert!(app.la_salle_est_relue());
    app
}

fn annonce_a_peine(d: &Path, lettres: fn(&Project) -> Vec<Sortant>) -> GlucoseApp {
    let (_, base) = alice_s_absente(d);
    let mut app = relancer(d);
    let nom =
        (app.lancement.agents.partage.as_ref()).map_or_else(String::new, |cp| cp.salle.clone());
    let gestes = (lettres(&base).iter())
        .map(|l| match &l.envoi {
            Envoi::Geste(g) => (l.id.clone(), g.clone()),
            _ => panic!("un geste"),
        })
        .collect();
    let (_, n) = la_salle_envoie(&mut app, (nom, base), gestes);
    app.suivre_le_canevas_partage();
    app.ui.show_toast_a_lire("Le message d'avant.");
    app.annoncer_le_retour(n - 1);
    app
}

const CINQ: &str = "Tu reviens : 5 gestes à reprendre. Ne ferme pas Glucose.";

/// Tant qu'aucune image ne l'a montré, rien ne se fige ; montré, le retour se fait en entier, et le message d'avant revient.
#[test]
fn annonce_582_le_retour_attend_que_son_message_soit_vu() {
    let mut app = annonce(&dossier("annonce-582"), cinq_gestes);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Revient));
    assert_eq!(app.ui.toast_message(), Some(CINQ));
    assert!(app.attente_de_l_annonce().is_some_and(|ms| ms > 0));
    let toast = app.ui.current_toast.as_ref().expect("il est là");
    toast.montrer();
    assert_eq!(
        toast.alpha(),
        1.0,
        "entier dès sa première image : la seule"
    );
    assert!(!toast.tombe_au_geste() && !toast.is_expired());
    assert_eq!(app.attente_de_l_annonce(), Some(0));
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Dedans));
    let vus = ce_qu_on_voit(&app.store.project);
    assert!(
        vus.iter().any(|v| v.starts_with("abs2")),
        "la dernière lettre, arrivée après « à jour » : {vus:?}"
    );
    let confirme = app.store.partage.as_ref().map(|p| p.confirme);
    assert_eq!(confirme, Some(6), "et son numéro");
    assert_ne!(app.ui.toast_message(), Some(CINQ));
    assert!(app.attente_de_l_annonce().is_none());
}

/// Rien à reprendre, rien d'autre à dire : le message d'avant reprend sa place.
#[test]
fn annonce_582_le_message_d_avant_revient() {
    let mut app = annonce(&dossier("annonce-582-avant"), |base| {
        bob_fait(base, &[&pose("un")])
    });
    let dit = app.ui.toast_message().expect("dit").to_string();
    assert!(dit.starts_with("Tu reviens : un geste"), "{dit}");
    app.ui.current_toast.as_ref().expect("il est là").montrer();
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Dedans));
    assert_eq!(app.ui.toast_message(), Some("Le message d'avant."));
}

/// Une fenêtre réduite ne dessine rien : le retour n'attend pas pour toujours.
#[test]
fn annonce_582_sans_image_le_retour_se_fait_quand_meme() {
    let mut app = annonce(&dossier("annonce-582-cachee"), cinq_gestes);
    app.attentes
        .annonce
        .as_mut()
        .expect("annoncé")
        .vieillir(Annonce::SANS_IMAGE);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Dedans));
}

/// Le document quitté avant l'image : le message s'en va avec lui, et rien ne revient.
#[test]
fn annonce_582_quitter_retire_le_message() {
    let mut app = annonce(&dossier("annonce-582-quitte"), cinq_gestes);
    app.quitter_le_canevas_partage();
    app.suivre_le_canevas_partage();
    assert_ne!(app.ui.toast_message(), Some(CINQ));
    assert!(app.attentes.annonce.is_none());
}

/// 🐞 407 — **Tant que le fil relit la salle, on écrit** : le retour ne se fait pas, rien ne réveille la boucle en vain, et ce qui
/// s'est écrit entre-temps reste.
#[test]
fn relire_407_on_ecrit_pendant_que_la_salle_se_relit() {
    let mut app = annonce(&dossier("relire-407"), cinq_gestes);
    let fil = app.tenir_la_relecture();
    app.ui.current_toast.as_ref().expect("il est là").montrer();
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Revient), "le fil n'a pas fini");
    assert_eq!(app.attente_de_l_annonce(), None, "c'est lui qui réveille");
    let tableau = app.store.project.active_board_id.clone();
    let pendant = Annotation::text("pendant", 0.0, 9000.0, "écrit pendant");
    app.store.add_annotation(&tableau, pendant);
    // Le fil s'arrête sans répondre : le retour se fait quand même.
    drop(fil);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Dedans));
    let vus = ce_qu_on_voit(&app.store.project);
    for attendu in ["écrit pendant", "abs2"] {
        assert!(
            vus.iter().any(|v| v.starts_with(attendu)),
            "{attendu} : {vus:?}"
        );
    }
}

/// 🐞 407 — Relue avant que j'écrive, la salle ne sait rien de ma note : elle reste, et part.
#[test]
fn relire_407_ce_qui_s_ecrit_apres_la_relecture_reste() {
    let mut app = annonce(&dossier("relire-407-apres"), cinq_gestes);
    let tableau = app.store.project.active_board_id.clone();
    let pendant = Annotation::text("pendant", 0.0, 9000.0, "écrit pendant");
    app.store.add_annotation(&tableau, pendant);
    app.ui.current_toast.as_ref().expect("il est là").montrer();
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Dedans));
    let vus = ce_qu_on_voit(&app.store.project);
    for attendu in ["écrit pendant", "abs2"] {
        assert!(
            vus.iter().any(|v| v.starts_with(attendu)),
            "{attendu} : {vus:?}"
        );
    }
}

/// Un autre document s'ouvre avant que le message ait paru, et il a sa salle : l'annonce du premier ne vaut rien pour lui. Tant que sa
/// salle n'a pas tout donné, il n'y rentre pas.
#[test]
fn annonce_686_un_autre_document_n_en_herite_pas() {
    let d = dossier("annonce-686");
    let mut app = annonce(&d, cinq_gestes);
    app.le_partage_s_arrete_avec_son_document();
    app.reprendre_le_canevas_partage();
    let salle =
        (app.lancement.agents.partage.as_ref()).map_or_else(String::new, |cp| cp.salle.clone());
    let base = app.store.project.clone();
    let premier = cinq_gestes(&base).remove(0);
    let Envoi::Geste(geste) = premier.envoi else {
        panic!("un geste");
    };
    // La base et une lettre sur cinq ; la salle ne dit pas « à jour ».
    let (_salle, _) = la_salle_envoie(&mut app, (salle, base), vec![(premier.id, geste)]);
    let assez = Annonce::SANS_IMAGE * 2;
    let debut = std::time::Instant::now();
    while debut.elapsed() < assez {
        app.suivre_le_canevas_partage();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(entree(&app), Some(Entree::Revient), "elle n'a pas tout dit");
}
