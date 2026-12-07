//! Fiche 269 : chaque geste de la file à écrire porte son nom dans la salle — le mien, celui qu'on
//! reçoit, un pas d'annulation partagé —, et l'écrit d'une IA part nommé par lui.

use super::tests::depart;
use super::*;
use crate::types::BoardImage;

/// Les noms des gestes que la file donne à écrire.
fn noms(st: &mut Store) -> Vec<Option<String>> {
    st.ecrits_a_consigner().into_iter().map(|e| e.nom).collect()
}

#[test]
fn ecrits_269_chaque_geste_partage_porte_son_nom_dans_la_salle() {
    let (mut salle, mut alice, mut bob) = depart();
    noms(&mut alice);
    noms(&mut bob);
    let t = alice.project.active_board_id.clone();
    alice.add_image(&t, BoardImage::new("d", 5.0, 0.0, 10.0, 10.0));
    salle.poster(&mut alice);
    let parti = salle.lettres.last().expect("une lettre").1.id.clone();
    assert_eq!(noms(&mut alice), vec![Some(parti.clone())], "le mien");
    salle.livrer(&mut bob);
    assert_eq!(noms(&mut bob), vec![Some(parti)], "le même, chez l'autre");
    assert!(alice.undo());
    salle.poster(&mut alice);
    let defait = salle.lettres.last().expect("le pas").1.id.clone();
    assert_eq!(noms(&mut alice), vec![Some(defait)], "un pas partagé");
    // Hors d'un canevas partagé, un geste n'a pas de nom.
    let mut seul = Store::new("seul");
    let t = seul.project.active_board_id.clone();
    seul.add_image(&t, BoardImage::new("e", 0.0, 0.0, 10.0, 10.0));
    assert_eq!(noms(&mut seul), vec![None]);
}

#[test]
fn ecrits_269_un_ecrit_part_nomme_par_son_geste_jamais_d_un_lecteur() {
    let (salle, mut alice, _bob) = depart();
    alice.prendre_les_sortants();
    alice.partager_un_ecrit(
        Main::Agent("proteo".into()),
        "a7-2".into(),
        "pourquoi".into(),
    );
    let s = alice.prendre_les_sortants();
    assert!(
        matches!(&s[..], [Sortant { main: Main::Agent(a), envoi: Envoi::Ecrit { geste, texte }, .. }]
            if a == "proteo" && geste == "a7-2" && texte == "pourquoi"),
        "{s:?}"
    );
    let mut lecteur = salle.rejoindre("l0", false);
    lecteur.partager_un_ecrit(Main::Humain, "a7-2".into(), "non".into());
    assert!(lecteur.prendre_les_sortants().is_empty(), "un lecteur");
    let mut seul = Store::new("seul");
    seul.partager_un_ecrit(Main::Humain, "a7-2".into(), "non".into());
    assert!(seul.prendre_les_sortants().is_empty(), "hors partage");
}

#[test]
fn ecrits_269_des_arrivees_attendent_tant_qu_elles_ne_sont_pas_appliquees() {
    let (_salle, _alice, mut bob) = depart();
    assert!(!bob.des_arrivees_attendent());
    bob.recevoir(Arrivee {
        n: 99,
        id: "a7-99".into(),
        main: Main::Humain,
        geste: Default::default(),
    });
    assert!(bob.des_arrivees_attendent());
    bob.appliquer_les_arrivees();
    assert!(!bob.des_arrivees_attendent());
    assert!(!Store::new("seul").des_arrivees_attendent());
}
