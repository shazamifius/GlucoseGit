//! **Un endroit abîmé, sauté** (fiche 328) : un octet changé dans le
//! contenu d'un geste, suivi d'un instantané, et le document s'ouvre entier — il le dit au jaune,
//! et continue de s'écrire sur place : rien n'y est perdu.

use super::futur_tests::{ajouter, document, poser};
use super::tests::{dossier, rouvrir};
#[cfg(not(windows))]
use super::tests::{ids, trois_gestes};
use super::Abime;
#[cfg(not(windows))]
use crate::{dock::temps::TempsIntent, interactions::temps::ILLISIBLE};
use glucose_core::persist::histoire::{self, nature};
use std::path::Path;

fn relu(chemin: &Path) -> histoire::Ouvert {
    histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap()
}

#[test]
fn test_328_un_geste_abime_puis_un_instantane_s_ouvre_entier_et_le_dit() {
    let d = dossier("saute-328");
    let chemin = document(&d);
    let o = relu(&chemin);
    let t = o.gestes.last().expect("un geste").tranche;
    ajouter(
        &chemin,
        nature::INSTANTANE,
        &histoire::contenu_instantane(&o.projet),
    );
    let mut octets = std::fs::read(&chemin).unwrap();
    octets[usize::try_from(t.offset + t.longueur / 2).unwrap()] ^= 0x5a;
    std::fs::write(&chemin, &octets).unwrap();
    let abime = relu(&chemin);
    assert_eq!(abime.projet, o.projet, "le même état que la copie intacte");
    assert_eq!((abime.abimees.len(), abime.geste_en_echec), (1, None));

    let mut autre = rouvrir(&d, &chemin);
    let toast = autre.ui.current_toast.as_ref().expect("l'ouverture parle");
    assert!(
        toast.message.contains("abîmé à un endroit"),
        "{}",
        toast.message
    );
    assert!(toast.alerte, "un message sur ses données, au jaune");
    assert_eq!(autre.disque.abime, Abime::Saute);
    assert!(autre.disque.intouchable.is_none(), "il s'écrit sur place");
    poser(&mut autre, "apres", false);
    assert!(autre.fermer_le_document());
    drop(autre);
    assert!(std::fs::read(&chemin).unwrap().len() > octets.len());
    let b = &relu(&chemin).projet.boards[0];
    assert!(
        b.annotations.iter().any(|a| a.id() == "apres"),
        "écrit sur place"
    );
}

/// Sans instantané derrière lui, le rejeu s'arrête au geste abîmé : le message compte ce geste
/// et tous ceux qui le suivent, qui restent dans le fichier.
#[test]
fn test_328_sans_instantane_le_compte_des_changements_non_montres() {
    let d = dossier("arrete-328");
    let chemin = document(&d);
    let o = relu(&chemin);
    let t = o.gestes[0].tranche;
    let mut octets = std::fs::read(&chemin).unwrap();
    octets[usize::try_from(t.offset + t.longueur / 2).unwrap()] ^= 0x5a;
    // Une entrée après lui le confirme : sans elle, ce serait une fin déchirée.
    std::fs::write(&chemin, &octets).unwrap();
    let jalon = histoire::Jalon {
        instant: 0,
        genre: histoire::Genre::Enregistrement,
        libelle: String::new(),
    };
    ajouter(&chemin, nature::JALON, &histoire::contenu_jalon(&jalon));
    let autre = rouvrir(&d, &chemin);
    assert_eq!(autre.disque.abime, Abime::Arrete(o.gestes.len()));
    assert!(
        autre.disque.intouchable.is_some(),
        "rien ne s'écrit après lui"
    );
}

/// **Une histoire déjà lue ne se prolonge pas par-dessus un endroit abîmé** : elle se relit entière, seule à savoir
/// où reprendre.
#[test]
fn test_328_une_histoire_lue_ne_s_enjambe_pas_en_la_prolongeant() {
    let d = dossier("prolonger-328");
    let chemin = document(&d);
    let mut o = relu(&chemin);
    let etat = histoire::contenu_instantane(&o.projet);
    let debut = usize::try_from(o.fin).unwrap();
    ajouter(&chemin, nature::INSTANTANE, &etat);
    let suite = std::fs::read(&chemin).unwrap().len();
    ajouter(&chemin, nature::INSTANTANE, &etat);
    let prolonger = |o: &mut histoire::Ouvert| {
        histoire::prolonger(&mut std::fs::File::open(&chemin).unwrap(), o)
    };
    prolonger(&mut o.clone()).expect("intacte, elle se prolonge");

    let mut octets = std::fs::read(&chemin).unwrap();
    octets[(debut + suite) / 2] ^= 0x5a;
    std::fs::write(&chemin, &octets).unwrap();
    assert_eq!(relu(&chemin).abimees.len(), 1, "relue, elle l'enjambe");
    assert!(prolonger(&mut o).is_err());
}

/// 🐞 517 : **un point du passé que le fichier ne rend plus le dit** ; on reste où l'on était, et les autres points s'ouvrent.
/// Sous Windows, personne d'autre n'abîme un fichier que Glucose tient (`histoire_tests`).
#[cfg(not(windows))]
#[test]
fn bug_517_un_point_illisible_du_passe_le_dit() {
    let (mut app, chemin, etats) = trois_gestes("illisible-517");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let present = app.store.project.clone();
    let t = relu(&chemin).gestes[1].tranche;
    let mut octets = std::fs::read(&chemin).unwrap();
    let debut = usize::try_from(t.offset).unwrap();
    octets[debut..debut + usize::try_from(t.longueur).unwrap()].fill(0xff);
    std::fs::write(&chemin, &octets).unwrap();

    app.ui.current_toast = None;
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert_eq!(app.ui.toast_message(), Some(ILLISIBLE));
    assert_eq!(app.dock_manager.temps.regarde, Some(1), "on n'a pas bougé");
    assert_eq!(ids(&app), etats[1]);
    assert!(app.store.project == present);

    app.ui.current_toast = None;
    app.agir_dans_le_temps(TempsIntent::Voir(0));
    assert_eq!(ids(&app), etats[0], "avant l'endroit abîmé, tout se lit");
    assert_eq!(app.ui.toast_message(), None);
}
