//! **L'ancêtre lu comme le fichier l'a lu** (🐞 132, fiche 367) : un fichier qu'une version d'avant
//! a tenu (le geste posé nœud entier) revient sans écraser la salle ; un fichier d'une version
//! d'après garde la lecture par champ.

use super::*;
use crate::store::journal::partage::EditionPartagee;

fn photo(x: f64, y: f64) -> BoardImage {
    let mut p = BoardImage::new("a", x, 0.0, 100.0, 100.0);
    p.y = y;
    p
}

fn geste(avant: BoardImage, apres: BoardImage) -> GestePartage {
    GestePartage {
        editions: vec![EditionPartagee::Telle(Edit::Image {
            board: "main".into(),
            slot: Slot::changed(0, avant, apres),
        })],
    }
}

/// La salle : « a » déplacé en x par un appareil à jour (n° 2), puis en y par un appareil d'avant,
/// d'un geste né avant le n° 2 (n° 3). Lue par champ : x = 1, y = 7.
fn salle_croisee() -> (Project, Vec<(u64, GestePartage)>) {
    let mut base = Project::new("partagé");
    base.boards[0].images = vec![photo(0.0, 0.0)];
    let gestes = vec![
        (2, geste(photo(0.0, 0.0), photo(1.0, 0.0))),
        (3, geste(photo(0.0, 0.0), photo(0.0, 7.0))),
    ];
    (base, gestes)
}

/// Revient avec ce fichier, lu ainsi jusqu'au n° 3 : rend la photo, les conflits, et combien de
/// gestes d'ici partent à la salle.
fn revenir_avec(ici: BoardImage, lecture: Lecture) -> ((f64, f64), Vec<String>, usize) {
    let (base, gestes) = salle_croisee();
    let mut fichier = base.clone();
    fichier.boards[0].images = vec![ici];
    let mut st = Store::new("ici");
    st.load_project(fichier);
    let salle = CeQueLaSalleGarde {
        base: &base,
        gestes: &gestes,
        n: 3,
    };
    let conflits = (st.revenir_dans_la_salle(
        salle,
        Some(Contenu {
            lecture,
            ..Contenu::jusqu_a(3)
        }),
        "z9",
        true,
    ))
    .expect("on participe");
    let conflits: Vec<String> = (conflits.conflits.into_iter())
        .chain(conflits.croises.into_iter().map(|c| c.0))
        .collect();
    st.partager_les_gestes();
    let a = &st.project.boards[0].images[0];
    let partent = st.partage.as_ref().map_or(0, |p| p.en_attente());
    ((a.x, a.y), conflits, partent)
}

/// **Il se recolle** : l'appareil d'avant a posé le n° 3 en entier (x = 0) ; mis à jour, il
/// revient avec la valeur de la salle, sans conflit dit à tort, et rien ne part d'ici.
#[test]
fn fusion_132_l_appareil_d_avant_mis_a_jour_se_recolle_a_la_salle() {
    let (a, conflits, partent) = revenir_avec(photo(0.0, 7.0), Lecture::NoeudEntier);
    assert_eq!(a, (1.0, 7.0), "le x de la salle écrasé");
    assert!(conflits.is_empty(), "un conflit dit à tort : {conflits:?}");
    assert_eq!(partent, 0, "son x d'avant part à la salle");
}

/// **Deux appareils d'après** : le fichier a lu les deux gestes par champ (x = 1, y = 7), puis x
/// a bougé ici, hors ligne. Ce changement d'ici part, sans conflit.
#[test]
fn fusion_132_un_fichier_lu_par_champ_garde_son_changement_d_ici() {
    let (a, conflits, partent) = revenir_avec(photo(5.0, 7.0), Lecture::ParChamp);
    assert_eq!(a, (5.0, 7.0), "le changement d'ici perdu");
    assert!(conflits.is_empty(), "un conflit dit à tort : {conflits:?}");
    assert_eq!(partent, 1, "le changement d'ici ne part pas");
}
