//! **Le retour s'annonce, et attend que ce soit vu** : dix secondes d'image figée sans un mot, on ferme, et tout recommence.

use super::*;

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

/// Il revient, jusqu'au bout.
fn mener(app: &mut GlucoseApp) {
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

fn on_voit(app: &GlucoseApp, attendus: &[&str]) {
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
    assert_eq!(app.ui.toast_message(), Some(CINQ));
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
    assert_ne!(app.ui.toast_message(), Some(CINQ));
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

/// 🐞 407 — **Ce qu'on tape au moment du retour s'écrit** : la saisie se ferme une fois, avec ses mots. Rouverte pendant qu'il se
/// joue, elle reste ouverte jusqu'au bout.
#[test]
fn retour_407_la_saisie_se_ferme_une_fois() {
    let mut app = annonce(&dossier("retour-407-saisie"), cinq_gestes);
    ecrire(&mut app, "tapee", "avant");
    app.start_text_edit("tapee".into(), "tapé au retour".into());
    app.suivre_le_canevas_partage();
    assert!(app.editing_session.is_none(), "fermée, une fois");
    // Un geste, et le tour se refait, la saisie rouverte.
    ecrire(&mut app, "autre", "un autre");
    app.start_text_edit("tapee".into(), "tapé ensuite".into());
    while tours(&app) == 1 {
        app.suivre_le_canevas_partage();
    }
    mener(&mut app);
    let saisie = app.editing_session.as_ref().expect("elle reste ouverte");
    assert_eq!(saisie.buffer, "tapé ensuite");
    on_voit(&app, &["tapé au retour", "abs2"]);
    app.commit_editing();
    on_voit(&app, &["tapé ensuite", "un autre", "abs2"]);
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
        assert_eq!(entree(&app), Some(Entree::Revient), "elle écrit encore");
        assert_eq!(app.ui.toast_message(), Some(CINQ));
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

/// Rien à reprendre, rien d'autre à dire : le message d'avant reprend sa place.
#[test]
fn annonce_582_le_message_d_avant_revient() {
    let mut app = annonce(&dossier("annonce-582-avant"), |base| {
        bob_fait(base, &[&pose("un")])
    });
    let dit = app.ui.toast_message().expect("dit").to_string();
    assert!(dit.starts_with("Tu reviens : un geste"), "{dit}");
    mener(&mut app);
    assert_eq!(app.ui.toast_message(), Some("Le message d'avant."));
}

/// Le document quitté avant la fin : le message s'en va avec lui, et rien ne revient.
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
