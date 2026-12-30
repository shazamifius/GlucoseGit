//! 🐞 407 — **On tape pendant tout un retour** : la saisie reste ouverte, et chaque lettre est dans le bloc à la fin. Le même bloc
//! récrit ou supprimé par un autre pendant l'absence suit la même loi qu'en direct.

use super::annonce::{annonce, mener};
use super::*;
use crate::agents::publique::lien::EtatDuLien;
use crate::interactions::text_edit::keys::Command;

/// Une phrase d'une ligne, et une page qui grandit : chaque ligne gagnée est un geste, et refait un tour.
const PHRASES: [&str; 2] = [
    "sans jamais m'arrêter",
    "une\nligne\naprès\nl'autre\net\nencore\nune",
];

fn textes(app: &GlucoseApp) -> Vec<String> {
    let noeuds = app.store.project.boards.iter().flat_map(|b| &b.annotations);
    noeuds.filter_map(Annotation::own_text).collect()
}

fn taper(app: &mut GlucoseApp, lettre: char) {
    app.apply_text_command(Command::Insert(lettre.into()), false);
}

/// La salle a tout donné, et le fil est dans cet état.
fn le_fil(app: &mut GlucoseApp, etat: EtatDuLien) {
    let cp = app.lancement.agents.partage.as_mut().expect("partagé");
    cp.a_tout_donne = true;
    cp.lien.poser_l_etat(etat);
}

/// Alice rouvre et tape dans « c1 », une lettre par image, tant que le retour n'est pas posé ; puis une phrase encore, et elle
/// ferme sa saisie. Rend ce qu'elle a tapé derrière « à plusieurs ».
fn taper_pendant_le_retour(app: &mut GlucoseApp, phrase: &str) -> String {
    le_fil(app, EtatDuLien::Relie);
    app.start_text_edit("c1".into(), "à plusieurs".into());
    let mut tape = String::from("à plusieurs");
    let debut = std::time::Instant::now();
    let mut lettres = phrase
        .chars()
        .chain("·".repeat(100_000).chars().collect::<Vec<_>>());
    while entree(app) == Some(Entree::Revient) {
        assert!(debut.elapsed().as_secs() < 60, "le retour ne finit pas");
        assert!(!app.canevas_a_jour(), "pas encore posé");
        let lettre = lettres.next().expect("assez de lettres");
        taper(app, lettre);
        tape.push(lettre);
        app.suivre_le_canevas_partage();
        app.consigner();
        assert!(app.editing_session.is_some(), "rien ne la ferme");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app.canevas_a_jour(), "posé en entier");
    le_fil(app, EtatDuLien::Hors("pas de réseau".into()));
    assert!(!app.canevas_a_jour(), "sans réseau, rien ne le dit");
    le_fil(app, EtatDuLien::Relie);
    for lettre in " et ensuite".chars() {
        taper(app, lettre);
        tape.push(lettre);
        app.suivre_le_canevas_partage();
    }
    app.commit_editing();
    app.suivre_le_canevas_partage();
    app.consigner();
    tape
}

/// Son fichier, rouvert, dit le même document.
fn relu_pareil(d: &Path, mut app: GlucoseApp) -> Vec<String> {
    let montre = ce_qu_on_voit(&app.store.project);
    let chemin = app.disque.ecriture.as_ref().unwrap().chemin.clone();
    assert!(app.fermer_le_document());
    let relu = crate::persist::disque::tests::rouvrir(&d.join("relu"), &chemin);
    assert_eq!(ce_qu_on_voit(&relu.store.project), montre);
    let o = super::relu(&chemin);
    mains(&o)
}

#[test]
fn saisie_407_chaque_lettre_tapee_pendant_le_retour_reste() {
    for (i, phrase) in PHRASES.into_iter().enumerate() {
        let d = dossier(&format!("saisie-407-{i}"));
        let mut app = annonce(&d, |base| bob_fait(base, &[&pose("abs1"), &pose("abs2")]));
        let tape = taper_pendant_le_retour(&mut app, phrase);
        assert_eq!(textes(&app).iter().filter(|t| **t == tape).count(), 1);
        assert!(textes(&app).contains(&"abs2".to_string()));
        let mains = relu_pareil(&d, app);
        assert_eq!(mains.iter().filter(|m| *m == "Bob").count(), 2);
    }
}

/// Bob a récrit le bloc où elle tape : ses lettres à elle y sont, et ses mots à lui restent dans l'histoire.
#[test]
fn saisie_407_un_autre_a_recrit_ce_bloc() {
    for (i, phrase) in PHRASES.into_iter().enumerate() {
        let d = dossier(&format!("saisie-407-recrit-{i}"));
        let mut app = annonce(&d, cinq_gestes);
        let tape = taper_pendant_le_retour(&mut app, phrase);
        let c1 = (app.store.project).annotation(&app.store.project.active_board_id, "c1");
        assert_eq!(c1.and_then(Annotation::own_text), Some(tape));
        let mains = relu_pareil(&d, app);
        assert_eq!(mains.iter().filter(|m| *m == "Bob").count(), 5);
    }
}

/// Bob a supprimé le bloc où elle tape : ses lettres sont là, une fois, dans ce bloc revenu ou dans une carte neuve.
#[test]
fn saisie_407_un_autre_a_supprime_ce_bloc() {
    for (i, phrase) in PHRASES.into_iter().enumerate() {
        let d = dossier(&format!("saisie-407-supprime-{i}"));
        let mut app = annonce(&d, |base| {
            let retire = |s: &mut Store, t: &str| s.remove_annotations(t, &["c1"]);
            bob_fait(base, &[&pose("abs1"), &retire])
        });
        let tape = taper_pendant_le_retour(&mut app, phrase);
        let vus = textes(&app);
        assert_eq!(vus.iter().filter(|t| **t == tape).count(), 1, "{vus:?}");
        relu_pareil(&d, app);
    }
}

/// Le retour joué d'un trait, là où personne ne regarde, ne la ferme pas non plus.
#[test]
fn saisie_407_joue_sur_place_le_retour_la_laisse_ouverte() {
    let d = dossier("saisie-407-sur-place");
    let (_, base) = alice_s_absente(&d);
    let mut app = relancer(&d);
    app.start_text_edit("c1".into(), "à plusieurs".into());
    taper(&mut app, '!');
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    let saisie = app.editing_session.as_ref().expect("elle reste ouverte");
    assert_eq!(saisie.buffer, "à plusieurs!");
    app.commit_editing();
    assert!(textes(&app).contains(&"à plusieurs!".to_string()));
}

/// Ouvert, rien de tapé, et Bob l'a récrit : la saisie montre ses mots, et ne remet pas les anciens en se fermant.
#[test]
fn saisie_407_rien_de_tape_les_mots_de_l_autre_restent() {
    let mut app = annonce(&dossier("saisie-407-rien"), cinq_gestes);
    app.start_text_edit("c1".into(), "à plusieurs".into());
    mener(&mut app);
    let saisie = app.editing_session.as_ref().expect("elle reste ouverte");
    assert_eq!(saisie.buffer, "Bob");
    app.commit_editing();
    assert!(textes(&app).contains(&"Bob".to_string()));
}
