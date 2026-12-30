//! 🐞 450 — **ouvrir un nœud pour le lire, puis le refermer, n'efface pas ce qu'un autre vient d'y écrire.** Ce qui est tapé, lui,
//! reste.

use super::*;
use crate::interactions::text_edit::keys::Command;
use glucose_core::store::journal::Main;
use glucose_core::text::selection::{Direction, Motion};

pub(super) const AVANT: &str = "avant";
pub(super) const APRES: &str = "les mots d'Alice, récrits";

/// Un texte, un post-it, le titre d'une membrane, le mot d'une flèche.
pub(super) const NOEUDS: [&str; 4] = ["t", "p", "m", "f"];

/// Ce que Bob fait dans la saisie qu'il a ouverte, sans qu'il en reste un mot.
pub(super) const SANS_UN_MOT: [&[fn() -> Command]; 6] = [
    &[],
    &[|| Command::Move(Motion::Char, Direction::Backward)],
    &[|| Command::SelectAll],
    &[
        || Command::Insert("x".into()),
        || Command::Delete(Motion::Char, Direction::Backward),
    ],
    &[|| Command::Insert("x".into()), || Command::Undo],
    &[
        || Command::Delete(Motion::Char, Direction::Backward),
        || Command::Insert("t".into()),
    ],
];

pub(super) fn agir(app: &mut GlucoseApp, gestes: &[fn() -> Command]) {
    for geste in gestes {
        app.apply_text_command(geste(), false);
    }
}

pub(super) fn mot(app: &GlucoseApp, id: &str) -> Option<String> {
    let p = &app.store.project;
    crate::persist::frappe::texte_porte(p, &p.active_board_id, id).map(str::to_string)
}

/// Alice et Bob ont les mêmes quatre nœuds, qui disent « avant ».
pub(super) fn quatre_noeuds(nom: &str) -> (Dedans, Dedans, u64) {
    let (mut alice, mut bob) = alice_et_bob(nom);
    let ici = alice.app.store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", 0.0, 3000.0, 500.0, 300.0);
    let mut f = Annotation::arrow("f", 0.0, 4000.0, 400.0, 4000.0);
    if let Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } = &mut m {
        *text = Some(AVANT.into());
    }
    if let Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } = &mut f {
        *text = Some(AVANT.into());
    }
    let t = Annotation::text("t", 0.0, 1000.0, AVANT);
    let p = Annotation::sticky("p", 0.0, 2000.0, AVANT);
    for noeud in [t, p, m, f] {
        alice.app.store.add_annotation(&ici, noeud);
    }
    une_image(&mut alice);
    let n = passer(&mut alice, &mut bob, 2);
    bob.confies.try_iter().for_each(drop);
    (alice, bob, n)
}

/// La salle donne aux deux ce que l'un a écrit. Rend le numéro suivant.
pub(super) fn passer(de: &mut Dedans, vers: &mut Dedans, n: u64) -> u64 {
    let lettres = partis(de);
    donner(de, n, &lettres);
    donner(vers, n, &lettres);
    n + lettres.len() as u64
}

pub(super) fn alice_recrit(alice: &mut Dedans, id: &str) {
    let ici = alice.app.store.project.active_board_id.clone();
    alice.app.store.ecrire_le_texte(&ici, id, APRES);
    une_image(alice);
}

/// Il l'a lu, rien de plus : les mots d'Alice restent, chez lui comme chez elle.
#[test]
fn bug_450_refermer_sans_un_mot_laisse_ceux_d_un_autre() {
    for id in NOEUDS {
        for (i, gestes) in SANS_UN_MOT.iter().enumerate() {
            for avant_elle in [true, false] {
                let cas = format!("{id}, geste {i}, avant elle : {avant_elle}");
                let (mut alice, mut bob, n) = quatre_noeuds("saisie-450");
                bob.app.start_text_edit(id.into(), AVANT.into());
                if avant_elle {
                    agir(&mut bob.app, gestes);
                }
                une_image(&mut bob);
                bob.confies.try_iter().for_each(drop);
                alice_recrit(&mut alice, id);
                let n = passer(&mut alice, &mut bob, n);
                if !avant_elle {
                    agir(&mut bob.app, gestes);
                }
                assert!(bob.app.editing_session.is_some(), "{cas} : ouverte");
                bob.app.commit_editing();
                une_image(&mut bob);
                let dit = mot(&bob.app, id).expect("il est là");
                if avant_elle || i < 3 {
                    assert_eq!(dit, APRES, "{cas}");
                } else {
                    // Le même geste sur les mots d'Alice, qu'il voyait, là où est son curseur.
                    assert!(dit.ends_with(" d'Alice, récrits"), "{cas} : {dit}");
                }
                passer(&mut bob, &mut alice, n);
                assert_eq!(mot(&alice.app, id), Some(dit), "{cas} : chez elle");
            }
        }
    }
}

/// Il voit les mots d'Alice sans refermer ; un passé à annuler, lui, attend la fermeture.
#[test]
fn bug_450_la_saisie_ouverte_montre_les_mots_d_un_autre() {
    for (gestes, montre) in [(SANS_UN_MOT[0], APRES), (SANS_UN_MOT[3], AVANT)] {
        let (mut alice, mut bob, n) = quatre_noeuds("saisie-450-montre");
        bob.app.start_text_edit("t".into(), AVANT.into());
        agir(&mut bob.app, gestes);
        alice_recrit(&mut alice, "t");
        passer(&mut alice, &mut bob, n);
        let saisie = bob.app.editing_session.as_ref().expect("ouverte");
        assert_eq!(saisie.buffer, montre);
        assert!(saisie.selection.head <= montre.len());
    }
}

/// Un seul mot tapé : ce qu'il a écrit reste, comme avant.
#[test]
fn bug_450_ce_qui_est_tape_reste() {
    for id in NOEUDS {
        let (mut alice, mut bob, n) = quatre_noeuds("saisie-450-tape");
        bob.app.start_text_edit(id.into(), AVANT.into());
        agir(&mut bob.app, &[|| Command::Insert(" et moi".into())]);
        alice_recrit(&mut alice, id);
        passer(&mut alice, &mut bob, n);
        bob.app.commit_editing();
        assert_eq!(mot(&bob.app, id).as_deref(), Some("avant et moi"), "{id}");
    }
}

/// Alice supprime ce qu'il lit : la saisie se ferme, et rien ne revient.
#[test]
fn bug_450_supprime_pendant_qu_on_le_lit_il_ne_revient_pas() {
    for id in NOEUDS {
        let (mut alice, mut bob, n) = quatre_noeuds("saisie-450-supprime");
        bob.app.start_text_edit(id.into(), AVANT.into());
        agir(&mut bob.app, SANS_UN_MOT[1]);
        let ici = alice.app.store.project.active_board_id.clone();
        alice.app.store.remove_annotations(&ici, &[id]);
        une_image(&mut alice);
        let combien = alice.app.store.project.boards[0].annotations.len();
        passer(&mut alice, &mut bob, n);
        assert!(bob.app.editing_session.is_none(), "{id}");
        let restent = bob.app.store.project.boards[0].annotations.len();
        assert_eq!((mot(&bob.app, id), restent), (None, combien), "{id}");
    }
}

/// **Seul, une IA récrit le nœud qu'il lit** : ses mots à elle restent. Et ce qu'il avait tapé, puis effacé, ne revient pas parce
/// qu'une IA est passée entre les deux.
#[test]
fn bug_450_une_ia_recrit_le_noeud_qu_on_lit() {
    let ia = |app: &mut GlucoseApp, nom: &str, arguments: &str| {
        let arguments = Json::lire(arguments).expect("du JSON");
        app.executer_pour_un_agent(nom, &arguments).expect("fait");
    };
    let recrire = r#"{"id":"c1","texte":"de l'IA"}"#;
    let ailleurs = r#"{"id":"autre","texte":"ailleurs"}"#;
    let ouvrir = |nom: &str| {
        let mut app = application(&dossier(nom));
        app.store.journal.main = Main::Humain;
        noter(&mut app, "c1", AVANT);
        app.start_text_edit("c1".into(), AVANT.into());
        app
    };
    let mut app = ouvrir("saisie-450-ia");
    ia(&mut app, "glucose_poser_texte", ailleurs);
    ia(&mut app, "glucose_ecrire", recrire);
    app.commit_editing();
    assert_eq!(mot(&app, "c1").as_deref(), Some("de l'IA"));

    let mut app = ouvrir("saisie-450-ia-tape");
    agir(&mut app, &[|| Command::Insert("x".into())]);
    ia(&mut app, "glucose_poser_texte", ailleurs);
    assert_eq!(mot(&app, "c1").as_deref(), Some("avantx"));
    agir(
        &mut app,
        &[|| Command::Delete(Motion::Char, Direction::Backward)],
    );
    app.commit_editing();
    assert_eq!(mot(&app, "c1").as_deref(), Some(AVANT));
}
