//! La grande relecture (fiche 759) : ce qu'une main tape survit au geste d'un autre.

use super::*;
use crate::interactions::text_edit::keys::Command;
use glucose_core::types::Annotation;

/// **Bob tape, puis se relit ; Alice fait tant de gestes ; Glucose est tué.** À la réouverture, ce qu'il tapait est là : dans le
/// document, ou rouvert sous son curseur. Son fichier le croyait validé, parce qu'un geste le suivait.
fn tue_pendant_que_bob_tape(dossier: &str, bloc_neuf: bool, gestes: usize) {
    let (mut alice, mut bob) = alice_et_bob(dossier);
    let (bloc, depart) = match bloc_neuf {
        true => ("neuf", ""),
        false => ("c1", "à plusieurs"),
    };
    if bloc_neuf {
        noter(&mut bob.app, bloc, depart);
    }
    bob.app.start_text_edit(bloc.into(), depart.into());
    let taper = Command::Insert(", dix minutes de note".into());
    bob.app.apply_text_command(taper, false);
    une_image(&mut bob);
    let mut lettres = Vec::new();
    for g in 0..gestes {
        noter(&mut alice.app, &format!("d'Alice {g}"), "une note");
        une_image(&mut alice);
        lettres.extend(partis(&alice));
    }
    assert_eq!(lettres.len(), gestes);
    donner(&mut bob, 2, &lettres);
    let ecriture = bob.app.disque.ecriture.as_ref().expect("un fichier");
    ecriture.synchroniser().expect("sur le disque");
    let (chemin, brouillons) = (ecriture.chemin.clone(), bob.app.disque.brouillons.clone());
    drop(bob);

    let mut relance = application(brouillons.parent().expect("chez Bob"));
    relance.open_from(chemin);
    let ici = relance.store.project.active_board_id.clone();
    let dernier = format!("d'Alice {}", gestes - 1);
    let note = relance.store.project.annotation(&ici, &dernier);
    assert!(
        note.is_some(),
        "{dossier} : la dernière note d'Alice est là"
    );
    let pose = relance.store.project.annotation(&ici, bloc);
    let pose = pose.and_then(Annotation::own_text).unwrap_or_default();
    let tape = relance.editing_session.as_ref().map(|s| s.buffer.clone());
    let tout = format!("{depart}, dix minutes de note");
    assert!(
        pose == tout || tape.as_ref() == Some(&tout),
        "{dossier}, au document : {pose:?} ; rouvert : {tape:?}"
    );
}

#[test]
fn relecture_759_ce_que_bob_tape_survit_au_geste_d_alice() {
    tue_pendant_que_bob_tape("relecture-759-un", false, 1);
}

/// Le réseau revient : tout ce qu'elle a fait arrive d'un coup.
#[test]
fn relecture_759_et_a_tout_ce_qui_arrive_d_un_coup() {
    tue_pendant_que_bob_tape("relecture-759-dix", false, 10);
}

/// Un bloc qu'il vient de poser, jamais validé.
#[test]
fn relecture_759_dans_un_bloc_neuf_aussi() {
    tue_pendant_que_bob_tape("relecture-759-neuf", true, 1);
}
