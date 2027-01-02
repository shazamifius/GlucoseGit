//! Fiche 269, par la vraie application : l'IA d'Alice écrit sur son geste ; Bob, dans le même
//! canevas, retrouve cet écrit sur le même geste de sa Time Machine, signé d'elle. La salle est
//! simulée : elle numérote ce qu'Alice confie au fil et le donne à Bob.

mod delogee;
mod deux_ia;
mod relecture_759;
mod retour_420;
mod saisie_450;
mod saisie_451;

use super::super::{lien, CanevasPartage, Entree};
use super::*;
use crate::agents::json::Json;
use crate::dock::temps::TempsIntent;
use crate::persist::disque::tests::{application, dossier, image_suivante, noter};
use crate::salle::lien::Nouvelle;
use glucose_core::persist::histoire::{self, Ouvert};
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::types::Annotation;
use std::sync::{mpsc, Arc};
use winit::keyboard::{Key, NamedKey};

/// Un Glucose dans le canevas partagé, sous cette marque : ce qu'il confie au fil, et ce par quoi
/// la salle lui parle.
struct Dedans {
    app: GlucoseApp,
    confies: mpsc::Receiver<lien::Ordre>,
    salle: mpsc::Sender<Nouvelle>,
}

fn dedans(mut app: GlucoseApp, marque: &str, nom: &str) -> Dedans {
    let (fil, salle, confies) = lien::a_l_ecoute();
    let objets = Arc::clone(&app.disque.objets);
    let qui = crate::app::collaborer::signature::Qui::d_epreuve(marque, nom, 0);
    let cp = CanevasPartage::neuf(fil, Code::neuf([7; 32]), qui, Entree::Dedans, objets);
    app.lancement.agents.partage = Some(cp);
    Dedans {
        app,
        confies,
        salle,
    }
}

/// Alice partage ; Bob a reçu la base (n° 1). Rend les deux, Alice d'abord.
fn alice_et_bob(nom: &str) -> (Dedans, Dedans) {
    let d = dossier(nom);
    let mut alice = application(&d.join("alice"));
    noter(&mut alice, "c1", "à plusieurs");
    image_suivante(&mut alice);
    assert!(alice.store.partager_ce_canevas("a1ce"));
    let mut bob = application(&d.join("bob"));
    bob.store.load_project(alice.store.project.clone());
    bob.partir_de_ce_qu_on_voit(); // comme en entrant : son fichier commence à la base reçue.
    assert!(bob.store.rejoindre("b0b", true, 1));
    let mut alice = dedans(alice, "a1ce", "Alice");
    une_image(&mut alice);
    alice.confies.try_iter().for_each(drop); // la base : Bob l'a déjà.
    (alice, dedans(bob, "b0b", "Bob"))
}

fn une_image(g: &mut Dedans) {
    g.app.suivre_le_canevas_partage();
    image_suivante(&mut g.app);
}

/// Ce que ce Glucose a confié au fil depuis la dernière fois : le nom et la lettre.
fn partis(g: &Dedans) -> Vec<(String, Lettre)> {
    (g.confies.try_iter())
        .filter_map(|o| match o {
            lien::Ordre::Lettre { id, clair } => Some((id, Lettre::lire(&clair).expect("lisible"))),
            _ => None,
        })
        .collect()
}

/// La salle donne ces lettres à ce Glucose, numérotées depuis `n`.
fn donner(g: &mut Dedans, n: u64, lettres: &[(String, Lettre)]) {
    for (i, (id, lettre)) in lettres.iter().enumerate() {
        let n = n + i as u64;
        let lettre = Box::new(lettre.clone());
        let id = id.clone();
        g.salle
            .send(Nouvelle::Lettre {
                n,
                id,
                lettre,
                vive: true,
            })
            .expect("le fil");
    }
    une_image(g);
}

fn relue(app: &GlucoseApp) -> Ouvert {
    let ecriture = app.disque.ecriture.as_ref().expect("un fichier");
    ecriture.synchroniser().expect("sur le disque");
    let octets = std::fs::read(&ecriture.chemin).expect("le fichier");
    histoire::ouvrir(&mut std::io::Cursor::new(octets)).expect("il se relit")
}

/// L'IA d'Alice pose un texte, puis écrit sur ce geste : rend ce qu'Alice confie au fil.
fn l_ia_d_alice_ecrit(alice: &mut Dedans) -> Vec<(String, Lettre)> {
    alice.app.store.journal.main = Main::Agent("proteo".into());
    noter(&mut alice.app, "c2", "posé par l'IA");
    une_image(alice);
    let args = Json::lire(r#"{"texte":"je l'ai posé pour relier les deux idées"}"#).expect("json");
    (alice.app)
        .executer_pour_un_agent("glucose_noter", &args)
        .expect("l'écrit se pose");
    une_image(alice);
    partis(alice)
}

#[test]
fn ecrits_269_l_ecrit_de_son_ia_se_lit_chez_l_autre_sur_le_meme_geste() {
    let (mut alice, mut bob) = alice_et_bob("ecrits-269-voyage");
    let lettres = l_ia_d_alice_ecrit(&mut alice);
    let [(geste_id, _), (_, ecrit)] = &lettres[..] else {
        panic!("le geste puis l'écrit : {lettres:?}");
    };
    assert_eq!(
        ecrit.corps,
        Corps::Ecrit {
            geste: geste_id.clone(),
            texte: "je l'ai posé pour relier les deux idées".into()
        }
    );
    // Le geste et son écrit arrivent ensemble : l'écrit attend que son geste s'écrive.
    donner(&mut bob, 2, &lettres);
    let o = relue(&bob.app);
    let [note] = &o.notes[..] else {
        panic!("un écrit chez Bob : {:?}", o.notes);
    };
    assert_eq!(note.texte, "je l'ai posé pour relier les deux idées");
    let geste = &o.gestes[note.geste as usize];
    assert_eq!(
        geste.auteur, note.auteur,
        "sur le geste de l'IA, signé d'elle"
    );
    assert!(o
        .auteurs
        .get(&note.auteur)
        .is_some_and(|a| a.nom == "proteo"));
    // Revenues à Alice, ses lettres ne le doublent pas.
    donner(&mut alice, 2, &lettres);
    assert_eq!(relue(&alice.app).notes.len(), 1, "le sien, une fois");
}

/// **Ce qu'on écrit d'un geste ne dit pas un rideau fermé** : le geste touchait aussi un rideau d'ici, ou un rideau ouvert
/// alors, repris quand l'écrit se pose. Le geste, lui, est bien parti ; l'écrit reste ici.
#[test]
fn rideau_284_l_ecrit_d_un_geste_derriere_un_rideau_reste_ici() {
    for (rideau, repris) in [
        ("ici-r1", false),
        ("rideau-r1~a1ce-1", true),
        ("rideau-r1~a1ce-1", false),
    ] {
        let cas = format!("{rideau}, repris : {repris}");
        let (mut alice, _bob) = alice_et_bob(&format!("ecrits-284-{}-{repris}", &rideau[..3]));
        let store = &mut alice.app.store;
        store.appareil = "a1ce".into();
        let main = store.project.boards[0].id.clone();
        (store.project.boards).push(glucose_core::types::Board::new(rideau, "Rideau"));
        let pose = |board: &str, id: &str| Edit::Annotation {
            board: board.to_string(),
            slot: Slot::inserted(0, Annotation::text(id, 5000.0, 0.0, id)),
        };
        let edits = vec![pose(rideau, "derriere"), pose(&main, "devant")];
        assert!(
            store.appliquer_comme_un_geste(Transaction { edits }),
            "{cas}"
        );
        une_image(&mut alice);
        assert!(!partis(&alice).is_empty(), "{cas} : le geste part");
        if repris {
            alice.app.store.project.boards.retain(|b| b.id != rideau);
        }
        let ecrit = alice.app.noter_un_geste(None, "ce qu'il y a derrière");
        assert!(ecrit.is_some_and(|e| e.is_ok()), "{cas} : il se pose ici");
        une_image(&mut alice);
        let lettres = partis(&alice);
        let ouvert = rideau.starts_with("rideau") && !repris;
        assert_eq!(!lettres.is_empty(), ouvert, "{cas} : {lettres:?}");
    }
}

#[test]
fn ecrits_269_un_ecrit_dont_le_geste_precede_l_entree_s_oublie() {
    let (mut alice, mut bob) = alice_et_bob("ecrits-269-oubli");
    let lettres = l_ia_d_alice_ecrit(&mut alice);
    // Bob n'a que l'écrit (son geste était dans la base qu'il a reçue) : rien où l'attacher.
    donner(&mut bob, 3, &lettres[1..]);
    // Un geste du même nom ne peut plus le recevoir : l'écrit ne l'a pas attendu.
    donner(&mut bob, 4, &lettres[..1]);
    assert!(relue(&bob.app).notes.is_empty());
}

#[test]
fn ecrits_269_pendant_qu_on_revient_un_ecrit_attend_ses_gestes() {
    let (mut alice, mut bob) = alice_et_bob("ecrits-269-revient");
    let lettres = l_ia_d_alice_ecrit(&mut alice);
    // Bob revient dans la salle : ce qu'elle donne n'est pas encore tout écrit chez lui.
    let entree = |bob: &mut Dedans, e| {
        if let Some(cp) = bob.app.lancement.agents.partage.as_mut() {
            cp.entree = e;
        }
    };
    entree(&mut bob, Entree::Revient);
    donner(&mut bob, 3, &lettres[1..]);
    entree(&mut bob, Entree::Dedans);
    donner(&mut bob, 4, &lettres[..1]);
    assert_eq!(
        relue(&bob.app).notes.len(),
        1,
        "l'écrit a attendu son geste"
    );
}

/// **Sa note, au pied de la Time Machine, voyage aussi** (fiche 204) : sur le geste regardé,
/// nommé par la lettre de ce geste.
#[test]
fn ecrits_269_sa_note_dans_la_time_machine_part_aussi() {
    let (mut alice, _bob) = alice_et_bob("ecrits-269-sa-main");
    for (id, texte) in [("c2", "deux"), ("c3", "trois")] {
        noter(&mut alice.app, id, texte);
        une_image(&mut alice);
    }
    let gestes = partis(&alice);
    alice.app.basculer_la_machine();
    alice.app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert_eq!(alice.app.dock_manager.temps.geste_a_noter(), Some(1));
    alice.app.agir_dans_le_temps(TempsIntent::CommencerAuPied);
    for c in "à revoir".chars() {
        assert!(alice
            .app
            .frapper_dans_un_champ(&Key::Character(c.to_string().into()), None));
    }
    assert!(alice
        .app
        .frapper_dans_un_champ(&Key::Named(NamedKey::Enter), None));
    alice.app.agir_dans_le_temps(TempsIntent::Maintenant);
    une_image(&mut alice);
    let ecrits: Vec<Corps> = partis(&alice).into_iter().map(|(_, l)| l.corps).collect();
    let attendu = Corps::Ecrit {
        geste: gestes[0].0.clone(),
        texte: "à revoir".into(),
    };
    assert_eq!(ecrits, vec![attendu], "sur c2, le geste regardé");
}

/// **🐞 31 — le canevas partagé entre pendant qu'on regarde le passé** (fiche 399) : le présent le
/// porte tout de suite ; le passé dessiné ne bouge pas ; au retour, il est là.
#[test]
fn passe_31_le_partage_entre_pendant_le_passe() {
    let (mut alice, mut bob) = alice_et_bob("passe-31-partage");
    noter(&mut alice.app, "c2", "deux");
    une_image(&mut alice);
    let c2 = partis(&alice);
    donner(&mut bob, 2, &c2);
    bob.app.basculer_la_machine();
    bob.app.agir_dans_le_temps(TempsIntent::Voir(0));
    assert!(bob.app.disque.voyage.is_some(), "Bob regarde le passé");
    noter(&mut alice.app, "c3", "trois");
    une_image(&mut alice);
    let c3 = partis(&alice);
    donner(&mut bob, 2 + c2.len() as u64, &c3);
    let porte = |s: &glucose_core::store::Store| {
        (s.project.boards[0].annotations.iter()).any(|a| a.id() == "c3")
    };
    assert!(
        porte(&bob.app.store),
        "le présent l'a reçu pendant le passé"
    );
    assert!(!porte(bob.app.vu()), "le passé dessiné n'a pas bougé");
    bob.app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert!(porte(&bob.app.store) && bob.app.disque.voyage.is_none());
}
