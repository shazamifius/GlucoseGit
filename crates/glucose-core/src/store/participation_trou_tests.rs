//! **Une lettre refusée, puis le retour** (fiche 366) : une version d'avant refuse une lettre
//! plus neuve (BETA6-2) et compte les numéros au-delà ; mise à jour, elle revient dans la salle.

use super::tests::{depart, revenir, tous, x_de};

const T: &str = "main";

/// **🐞 133** : Alice (le PC à jour) change `b` dans une lettre que Bob (une version d'avant)
/// refuse, puis `c` dans une lettre qu'il lit. Bob, mis à jour, revient depuis sa borne : **le
/// changement d'Alice tient**, chez les deux. Avant, la borne passait par-dessus le trou, et le
/// retour prenait le geste manquant pour un changement d'ici : effacé chez tous.
#[test]
fn trou_un_geste_refuse_n_est_pas_efface_au_retour() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 50.0);
    salle.poster(&mut alice);
    let refusee = salle.lettres.len() as u64;
    alice.update_image(T, "c", |i| i.x = 9.0);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.croiser_sauf(&mut bob, &[refusee]);
    assert_eq!((x_de(&bob, "b"), x_de(&bob, "c")), (Some(1.0), Some(9.0)));
    bob.un_trou(refusee); // Le fil le dit (Nouvelle::Trou), la boucle le passe au magasin.
    let borne = bob.borne_sure();
    assert_eq!(borne, Some(refusee - 1), "la borne s'arrête avant le trou");
    bob.quitter_le_partage();
    revenir(&salle, &mut bob, borne);
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(
        (x_de(&alice, "b"), x_de(&bob, "b")),
        (Some(50.0), Some(50.0)),
        "le geste qu'il avait refusé, effacé chez tous à son retour"
    );
}

/// Le premier trou compte, pas le dernier ; sans partage, aucune borne.
#[test]
fn trou_le_premier_trou_arrete_la_borne() {
    let (_, _, mut bob) = depart();
    if let Some(p) = bob.partage.as_mut() {
        p.confirme = 9;
    }
    assert_eq!(bob.borne_sure(), Some(9));
    bob.un_trou(7);
    bob.un_trou(5);
    bob.un_trou(8);
    assert_eq!(bob.borne_sure(), Some(4));
    bob.quitter_le_partage();
    assert_eq!(bob.borne_sure(), None);
}
