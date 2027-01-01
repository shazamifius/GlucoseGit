//! **Le retour s'annonce, et attend que ce soit vu** : dix secondes d'image figée sans un mot, on ferme, et tout recommence.

use super::*;

/// Alice rouvre ; la salle lui a donné ces lettres, elle est relue, et son retour s'annonce.
pub(super) fn annonce(d: &Path, lettres: fn(&Project) -> Vec<Sortant>) -> GlucoseApp {
    let mut app = annonce_a_peine(d, lettres);
    app.attendre_la_relecture();
    assert!(app.la_salle_est_relue());
    app
}

fn annonce_a_peine(d: &Path, lettres: fn(&Project) -> Vec<Sortant>) -> GlucoseApp {
    let (_, base) = alice_s_absente(d);
    rouvert(d, base, lettres)
}

pub(super) fn rouvert(
    d: &Path,
    base: Project,
    lettres: fn(&Project) -> Vec<Sortant>,
) -> GlucoseApp {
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

/// Une image passe, une seconde plus tard : le message est là.
fn une_seconde_plus_tard(app: &mut GlucoseApp) {
    app.attentes
        .annonce
        .as_mut()
        .expect("il revient")
        .vieillir();
    app.revenir_une_fois_annonce();
}

const CINQ: &str = "Tu reviens : 5 gestes des autres arrivent. Tu peux continuer.";

const PAUSE: &str =
    "Ton retour attend une pause dans ce document : 5 gestes des autres arriveront, et les tiens partiront.";

/// Il revient, jusqu'au bout.
pub(super) fn mener(app: &mut GlucoseApp) {
    let debut = std::time::Instant::now();
    while entree(app) == Some(Entree::Revient) {
        assert!(debut.elapsed().as_secs() < 60, "le retour ne finit pas");
        app.suivre_le_canevas_partage();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(entree(app), Some(Entree::Dedans));
}

/// Combien de tours sont partis.
fn tours(app: &GlucoseApp) -> usize {
    let partage = app.lancement.agents.partage.as_ref();
    (partage.and_then(|cp| cp.retour.as_ref())).map_or(0, |r| r.tours)
}

fn ecrire(app: &mut GlucoseApp, id: &str, texte: &str) {
    let tableau = app.store.project.active_board_id.clone();
    let note = Annotation::text(id, 0.0, 9000.0 + app.store.next_id as f64 * 200.0, texte);
    app.store.add_annotation(&tableau, note);
}

pub(super) fn on_voit(app: &GlucoseApp, attendus: &[&str]) {
    let vus = ce_qu_on_voit(&app.store.project);
    for attendu in attendus {
        let combien = vus.iter().filter(|v| v.starts_with(attendu)).count();
        assert_eq!(combien, 1, "{attendu} : {vus:?}");
    }
}

/// Le message reste tant que le retour se joue, et ne dit jamais que c'est fini avant.
#[test]
fn annonce_582_le_message_reste_jusqu_au_retour() {
    let mut app = annonce(&dossier("annonce-582"), cinq_gestes);
    app.store.begin_live_edit();
    une_seconde_plus_tard(&mut app);
    assert_eq!(app.ui.toast_message(), Some(CINQ));
    assert_eq!(app.attente_du_retour(), None, "dit : plus de réveil");
    app.store.end_live_edit();
    let toast = app.ui.current_toast.as_ref().expect("il est là");
    toast.montrer();
    assert_eq!(toast.alpha(), 1.0, "entier dès sa première image");
    assert!(!toast.tombe_au_geste() && !toast.is_expired());
    app.suivre_le_canevas_partage();
    assert_eq!((entree(&app), tours(&app)), (Some(Entree::Revient), 1));
    assert_eq!(app.ui.toast_message(), Some(CINQ), "il se joue");
    mener(&mut app);
    // La dernière lettre, arrivée après « à jour ».
    on_voit(&app, &["abs2"]);
    let confirme = app.store.partage.as_ref().map(|p| p.confirme);
    assert_eq!(confirme, Some(6), "et son numéro");
    let dit = app.ui.toast_message().expect("dit");
    assert!(dit.starts_with("5 gestes des autres sont arrivés"), "{dit}");
}

/// **Un retour court ne dit que ce qui est arrivé**, une fois fini : l'annoncer ne ferait que clignoter. La boucle se réveille à l'instant où il devra se dire.
#[test]
fn annonce_582_un_retour_court_ne_dit_rien() {
    let mut app = annonce(&dossier("annonce-582-court"), |base| {
        bob_fait(base, &[&pose("un")])
    });
    let reveil = app.attente_du_retour().expect("un réveil");
    assert!((1..=1001).contains(&reveil), "{reveil}");
    app.store.begin_live_edit();
    app.revenir_une_fois_annonce();
    assert_eq!(app.ui.toast_message(), Some("Le message d'avant."));
    app.store.end_live_edit();
    mener(&mut app);
    assert_eq!(
        app.ui.toast_message(),
        Some("Un geste des autres est arrivé")
    );
    assert_eq!(app.attente_du_retour(), None);
    app.ui.show_toast("autre chose");
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.toast_message(), Some("autre chose"), "une fois");
}

/// Rien n'est arrivé : rien ne se dit.
#[test]
fn annonce_582_rien_n_est_arrive_rien_ne_se_dit() {
    let d = dossier("annonce-582-rien");
    let (_, base) = alice_s_absente(&d);
    let mut app = relancer(&d);
    app.ui.show_toast("Le message d'avant.");
    la_salle_rejoue(&mut app, &base, &[]);
    assert_eq!(app.ui.toast_message(), Some("Le message d'avant."));
}

/// 🐞 407 — **Ce qu'on fait pendant qu'il se joue reste** : le tour ne vaut plus, un autre part, et mon geste part à la salle.
#[test]
fn retour_407_un_geste_pendant_un_tour_en_fait_un_autre() {
    let mut app = annonce(&dossier("retour-407-geste"), cinq_gestes);
    app.suivre_le_canevas_partage();
    for (tour, id) in ["un", "deux", "trois"].into_iter().enumerate() {
        assert_eq!(
            (entree(&app), tours(&app)),
            (Some(Entree::Revient), tour + 1)
        );
        ecrire(&mut app, id, &format!("pendant {id}"));
        while tours(&app) == tour + 1 {
            app.suivre_le_canevas_partage();
        }
    }
    mener(&mut app);
    on_voit(
        &app,
        &["pendant un", "pendant deux", "pendant trois", "abs2"],
    );
    let (dossier, chemin) = (
        dossier("retour-407-relu"),
        app.disque.ecriture.as_ref().unwrap().chemin.clone(),
    );
    let montre = app.store.project.clone();
    assert!(app.fermer_le_document());
    let relu = crate::persist::disque::tests::rouvrir(&dossier, &chemin);
    assert_eq!(
        ce_qu_on_voit(&relu.store.project),
        ce_qu_on_voit(&montre),
        "le fichier le dit aussi"
    );
}

/// Un geste d'ici, que le retour voit une fois relu : il recommence.
fn recommencer(app: &mut GlucoseApp) {
    let avant = tours(app);
    ecrire(app, &format!("n{avant}"), "pendant");
    while tours(app) == avant {
        app.suivre_le_canevas_partage();
    }
    app.store.begin_live_edit();
    app.revenir_une_fois_annonce();
}

/// **Qui écrit sans s'arrêter l'apprend** (🐞 407) : son retour recommence à chaque geste, et les autres ne voient rien de lui. Un message
/// venu entre-temps garde sa place, et le retour posé retire le sien.
#[test]
fn retour_407_un_retour_qui_recommence_dit_ce_qu_il_attend() {
    let mut app = annonce(&dossier("retour-407-pause"), cinq_gestes);
    app.suivre_le_canevas_partage();
    app.store.begin_live_edit();
    une_seconde_plus_tard(&mut app);
    assert_eq!(app.ui.toast_message(), Some(CINQ), "un seul tour");
    app.store.end_live_edit();
    recommencer(&mut app);
    assert_eq!(app.ui.toast_message(), Some(PAUSE));
    app.ui.show_toast("autre chose");
    app.store.end_live_edit();
    recommencer(&mut app);
    assert_eq!(app.ui.toast_message(), Some("autre chose"));
    app.store.end_live_edit();
    mener(&mut app);
    assert_ne!(app.ui.toast_message(), Some(PAUSE));
}

/// 🐞 407 — Un message venu pendant le premier tour reste à l'écran quand le retour se met à attendre une pause.
#[test]
fn retour_407_un_retour_qui_attend_ne_couvre_aucun_message() {
    let mut app = annonce(&dossier("retour-407-couvre"), cinq_gestes);
    app.suivre_le_canevas_partage();
    app.store.begin_live_edit();
    une_seconde_plus_tard(&mut app);
    assert_eq!(app.ui.toast_message(), Some(CINQ), "un seul tour");
    app.ui.show_toast("autre chose");
    app.store.end_live_edit();
    recommencer(&mut app);
    assert_eq!(app.ui.toast_message(), Some("autre chose"));
}

/// 🐞 407 — **Glucose fermé au milieu d'un retour, puis rouvert** : rien ne manque, rien n'est en double.
#[test]
fn retour_407_ferme_au_milieu_puis_rouvert() {
    let d = dossier("retour-407-ferme");
    let (chemin, base) = alice_s_absente(&d);
    let mut app = rouvert(&d, base.clone(), cinq_gestes);
    app.attendre_la_relecture();
    app.suivre_le_canevas_partage();
    assert_eq!((entree(&app), tours(&app)), (Some(Entree::Revient), 1));
    ecrire(&mut app, "pendant", "écrit pendant");
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Revient), "il n'a pas fini");
    assert!(fermer(&mut app));
    drop(app);
    assert_eq!(
        mains(&relu(&chemin)).iter().filter(|m| *m == "Bob").count(),
        0
    );
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    on_voit(&app, &["écrit pendant", "abs1", "abs2"]);
    app.attendre_la_borne();
    let histoire = mains(&relu(&chemin));
    assert_eq!(
        histoire.iter().filter(|m| *m == "Bob").count(),
        5,
        "{histoire:?}"
    );
}

/// 🐞 407 — Un nœud tenu n'est pas lâché par le retour : il attend, sans rien jouer en vain.
#[test]
fn retour_407_un_noeud_tenu_fait_attendre() {
    let mut app = annonce(&dossier("retour-407-tenu"), cinq_gestes);
    app.store.begin_live_edit();
    for _ in 0..5 {
        app.suivre_le_canevas_partage();
        assert_eq!((entree(&app), tours(&app)), (Some(Entree::Revient), 0));
    }
    app.store.end_live_edit();
    mener(&mut app);
    on_voit(&app, &["abs2"]);
}

/// 🐞 407 — Regarder n'est pas écrire : la vue, la sélection et les signets d'ici restent, et le tour vaut toujours.
#[test]
fn retour_407_regarder_ailleurs_ne_refait_rien() {
    let mut app = annonce(&dossier("retour-407-vue"), cinq_gestes);
    ecrire(&mut app, "choisie", "choisie");
    app.suivre_le_canevas_partage();
    assert_eq!(tours(&app), 1);
    let vue = glucose_core::types::Viewport {
        x: 321.0,
        y: -45.0,
        scale: 0.5,
    };
    app.store.active_board_mut().expect("un tableau").viewport = vue;
    app.store.select_annotation("choisie".into(), false);
    while tours(&app) == 1 {
        app.suivre_le_canevas_partage();
    }
    assert_eq!(entree(&app), Some(Entree::Dedans), "un seul tour");
    assert_eq!(app.store.active_board().expect("un tableau").viewport, vue);
    assert!(app
        .store
        .selected_annotation_ids
        .iter()
        .any(|i| i == "choisie"));
    on_voit(&app, &["choisie", "abs2"]);
}

/// 🐞 407 — Une lettre venue pendant qu'il se joue s'applique comme en direct : elle ne le refait pas.
#[test]
fn retour_407_une_lettre_pendant_un_tour_suit_en_direct() {
    let mut app = annonce(&dossier("retour-407-lettre"), cinq_gestes);
    app.suivre_le_canevas_partage();
    let tableau = app.store.project.active_board_id.clone();
    let mut bob = Store::new("bob");
    bob.load_project(app.store.project.clone());
    assert!(bob.rejoindre("b0b", true, 6));
    bob.add_annotation(&tableau, Annotation::text("tard", 5000.0, 0.0, "venu tard"));
    bob.partager_les_gestes();
    let sa_main = Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    };
    for l in bob.prendre_les_sortants() {
        if let Envoi::Geste(g) = l.envoi {
            app.recueillir(7, l.id, sa_main.clone(), Corps::Geste(g));
        }
    }
    while tours(&app) == 1 {
        app.suivre_le_canevas_partage();
    }
    assert_eq!(entree(&app), Some(Entree::Dedans), "un seul tour");
    app.suivre_le_canevas_partage();
    on_voit(&app, &["venu tard", "abs2"]);
    assert_eq!(app.store.partage.as_ref().map(|p| p.confirme), Some(7));
}

/// 🐞 407 — **Une IA pose deux cents nœuds à la suite pendant le retour** : il attend qu'elle s'arrête, puis finit aussitôt ; rien
/// d'elle ne se perd, et tout part.
#[test]
fn retour_407_deux_cents_noeuds_d_une_ia_pendant_le_retour() {
    let mut app = annonce(&dossier("retour-407-ia"), cinq_gestes);
    for n in 0..200 {
        app.store.journal.main = Main::Agent("une IA".into());
        ecrire(&mut app, &format!("ia-{n}"), &format!("nœud {n}."));
        app.store.journal.main = Main::Humain;
        app.suivre_le_canevas_partage();
        app.consigner();
        if n == 0 {
            app.attentes
                .annonce
                .as_mut()
                .expect("il revient")
                .vieillir();
            app.dire_qu_on_revient();
        }
        assert_eq!(entree(&app), Some(Entree::Revient), "elle écrit encore");
        assert!(!app.canevas_a_jour(), "pas encore posé");
        let dit = if tours(&app) > 1 { PAUSE } else { CINQ };
        assert_eq!(app.ui.toast_message(), Some(dit));
    }
    let avant = tours(&app);
    let mut apres = avant;
    while entree(&app) == Some(Entree::Revient) {
        apres = tours(&app);
        app.suivre_le_canevas_partage();
    }
    assert!(
        apres <= avant + 1,
        "{avant} puis {apres} tours : un seul de plus"
    );
    let poses: Vec<String> = (0..200).map(|n| format!("nœud {n}.")).collect();
    on_voit(&app, &poses.iter().map(String::as_str).collect::<Vec<_>>());
    on_voit(&app, &["abs2"]);
}

/// Un message sur ses données reprend sa place : que des gestes soient arrivés ne le recouvre pas.
#[test]
fn annonce_582_le_message_d_avant_revient() {
    let mut app = annonce(&dossier("annonce-582-avant"), |base| {
        bob_fait(base, &[&pose("un")])
    });
    app.ui.show_alerte("Le message d'avant.");
    app.store.begin_live_edit();
    une_seconde_plus_tard(&mut app);
    app.store.end_live_edit();
    let dit = app.ui.toast_message().expect("dit").to_string();
    assert!(dit.starts_with("Tu reviens : un geste"), "{dit}");
    mener(&mut app);
    assert_eq!(app.ui.toast_message(), Some("Le message d'avant."));
}

/// Le document quitté avant la fin : le message s'en va avec lui, et rien ne revient.
#[test]
fn annonce_582_quitter_retire_le_message() {
    let mut app = annonce(&dossier("annonce-582-quitte"), cinq_gestes);
    app.store.begin_live_edit();
    une_seconde_plus_tard(&mut app);
    app.store.end_live_edit();
    assert_eq!(app.ui.toast_message(), Some(CINQ));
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
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Revient), "le fil n'a pas fini");
    let tableau = app.store.project.active_board_id.clone();
    let pendant = Annotation::text("pendant", 0.0, 9000.0, "écrit pendant");
    app.store.add_annotation(&tableau, pendant);
    // Le fil s'arrête sans répondre : le retour se fait quand même.
    drop(fil);
    mener(&mut app);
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
    mener(&mut app);
    let vus = ce_qu_on_voit(&app.store.project);
    for attendu in ["écrit pendant", "abs2"] {
        assert!(
            vus.iter().any(|v| v.starts_with(attendu)),
            "{attendu} : {vus:?}"
        );
    }
}
