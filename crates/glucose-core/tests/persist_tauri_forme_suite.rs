//! La forme d'un document Tauri se reconnaît à ses premiers octets, et l'auteur d'une main se
//! tire d'une seule loi (gardes du singe, cargo-mutants).

use glucose_core::persist::histoire::Auteur;
use glucose_core::persist::tauri::{automerge, reconnaitre, Forme};
use glucose_core::store::journal::Main;

#[test]
fn test_the_automerge_signature_is_recognised() {
    let mut octets = automerge::MAGIE.to_vec();
    octets.extend_from_slice(&[0, 0, 0]);
    assert_eq!(reconnaitre(&octets), Some(Forme::Automerge));
}

#[test]
fn test_a_json_is_recognised_after_blanks_and_only_by_its_brace() {
    assert_eq!(reconnaitre(b"{\"a\":1}"), Some(Forme::Json));
    assert_eq!(reconnaitre(b" \n\t{"), Some(Forme::Json));
    assert_eq!(reconnaitre(b"[1]"), None);
    assert_eq!(reconnaitre(b"GLUCOSE\0"), None);
    assert_eq!(reconnaitre(b"   "), None);
    assert_eq!(reconnaitre(b""), None);
}

#[test]
fn test_the_author_of_a_hand_follows_one_law() {
    assert_eq!(Auteur::d_une_main(&Main::Humain), None);
    let agent = Auteur::d_une_main(&Main::Agent("claude-code".into())).expect("un agent");
    assert_eq!(agent, Auteur::d_un_agent("claude-code"));
    assert!(agent.agent);
    let participant = Auteur::d_une_main(&Main::Participant {
        marque: "m".into(),
        nom: "Lou".into(),
    })
    .expect("un participant");
    assert_eq!(participant, Auteur::d_un_participant("m", "Lou"));
    assert!(!participant.agent);
}
