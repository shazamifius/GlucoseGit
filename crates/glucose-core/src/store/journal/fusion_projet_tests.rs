//! REVENIR-1, le document entier : le travail des deux côtés gardé, et la salle qui, en appliquant ce
//! qui part par le vrai chemin du journal (`Edit::apply`), retrouve le document fusionné.

use super::super::par_propriete::Lecture;
use super::super::partage::{EditionPartagee, GestePartage};
use super::super::{Edit, Slot};
use super::{fondre_le_document, revenir};
use crate::types::{Board, BoardImage, Project};

fn image(id: &str, x: f64) -> BoardImage {
    BoardImage::new(id, x, 0.0, 100.0, 100.0)
}

fn depart() -> Project {
    let mut p = Project::new("partage");
    p.boards[0].images = vec![image("a", 0.0), image("b", 0.0)];
    p
}

/// Fusionne, et vérifie que la salle retrouve exactement le document fusionné.
fn fondre(a: &Project, l: &Project, r: &Project) -> super::FusionDuDocument {
    let f = fondre_le_document(a, l, r);
    let mut salle = r.clone();
    for e in &f.a_envoyer {
        assert!(e.apply(&mut salle), "une édition ne s'applique pas : {e:?}");
    }
    assert_eq!(salle, f.projet, "la salle ne retrouve pas la fusion");
    f
}

#[test]
fn test_un_noeud_change_ici_un_autre_la_bas_les_deux_restent() {
    let a = depart();
    let mut l = a.clone();
    l.boards[0].images[0].x = 5.0;
    let mut r = a.clone();
    r.boards[0].images[1].x = 9.0;
    let f = fondre(&a, &l, &r);
    let xs: Vec<f64> = f.projet.boards[0].images.iter().map(|i| i.x).collect();
    assert_eq!(xs, [5.0, 9.0]);
    assert!(f.conflits.is_empty());
}

#[test]
fn test_un_tableau_pose_ici_part_entier() {
    let a = depart();
    let mut l = a.clone();
    let mut neuf = Board::new("t2", "Ici");
    neuf.images.push(image("c", 0.0));
    l.boards.push(neuf.clone());
    let f = fondre(&a, &l, &a);
    assert_eq!(f.projet.boards[1], neuf);
}

#[test]
fn test_un_tableau_retire_ici_et_garni_la_bas_reste() {
    let mut a = depart();
    a.boards.push(Board::new("t2", "Deux"));
    let mut l = a.clone();
    l.boards.pop();
    let mut r = a.clone();
    r.boards[1].images.push(image("loin", 0.0));
    let f = fondre(&a, &l, &r);
    assert_eq!(
        f.projet.boards.len(),
        2,
        "le travail de loin n'est pas effacé"
    );
    assert_eq!(f.conflits, ["t2"]);
}

#[test]
fn test_le_nom_du_document_et_d_un_tableau_suivent_la_regle() {
    let a = depart();
    let mut l = a.clone();
    l.name = "renommé ici".into();
    l.boards[0].name = "tableau ici".into();
    let mut r = a.clone();
    r.boards[0].name = "tableau là-bas".into();
    let f = fondre(&a, &l, &r);
    assert_eq!(f.projet.name, "renommé ici");
    assert_eq!(f.projet.boards[0].name, "tableau là-bas");
    assert_eq!(f.conflits, ["le nom d'un tableau"]);
}

#[test]
fn test_sans_ancetre_pour_un_tableau_commun_rien_ne_se_perd() {
    let mut a = depart();
    a.boards.clear();
    let mut l = depart();
    l.boards[0].images.push(image("ici", 0.0));
    let r = depart();
    let f = fondre(&a, &l, &r);
    assert_eq!(f.projet.boards.len(), 1);
    assert_eq!(f.projet.boards[0].images.len(), 3);
}

fn deplacer(id: &str, avant: f64, apres: f64, rang: usize) -> GestePartage {
    let slot = Slot::changed(rang, image(id, avant), image(id, apres));
    let edition = EditionPartagee::Telle(Edit::Image {
        board: "main".into(),
        slot,
    });
    GestePartage {
        editions: vec![edition],
    }
}

#[test]
fn test_revenir_garde_ce_qui_s_est_fait_de_loin_pendant_l_absence() {
    // La salle : sa base, puis « a » déplacé (n° 2, que le fichier d'ici contient), puis « b »
    // déplacé de loin pendant l'absence de ce PC (n° 3). Ici, « a » a encore bougé, hors ligne.
    let base = depart();
    let gestes = vec![
        (2, deplacer("a", 0.0, 1.0, 0)),
        (3, deplacer("b", 0.0, 7.0, 1)),
    ];
    let mut ici = base.clone();
    ici.boards[0].images[0].x = 4.0;
    let f = revenir(&ici, &base, &gestes, (2, Lecture::ParChamp));
    let xs: Vec<f64> = f.projet.boards[0].images.iter().map(|i| i.x).collect();
    assert_eq!(
        xs,
        [4.0, 7.0],
        "le geste d'ici et celui de loin restent tous deux"
    );
    assert_eq!(f.a_envoyer.len(), 1, "seul le geste d'ici part");
    assert!(f.conflits.is_empty());
}

#[test]
fn test_revenir_avec_un_numero_trop_bas_ne_cree_pas_de_conflit() {
    // Après un arrêt net, on ne sait que « au moins la base » : le geste n° 2 est des deux côtés.
    let base = depart();
    let gestes = vec![(2, deplacer("a", 0.0, 1.0, 0))];
    let mut ici = base.clone();
    ici.boards[0].images[0].x = 1.0;
    let f = revenir(&ici, &base, &gestes, (1, Lecture::ParChamp));
    assert!(f.conflits.is_empty() && f.a_envoyer.is_empty());
    assert_eq!(f.projet.boards[0].images[0].x, 1.0);
}

/// **Un tableau posé des deux côtés sous le même nom** se fond depuis un tableau vide qui garde
/// son nom : un seul côté l'a « changé », ce n'est pas un conflit.
#[test]
fn test_un_tableau_ne_des_deux_cotes_part_d_un_vide_a_son_nom() {
    let a = depart();
    let mut neuf = a.boards[0].clone();
    neuf.id = "neuf".into();
    neuf.name = "salle".into();
    neuf.images.clear();
    let mut l = a.clone();
    let mut r = a.clone();
    let mut ici = neuf.clone();
    ici.name = "ici".into();
    ici.images = vec![image("i", 1.0)];
    neuf.images = vec![image("s", 2.0)];
    l.boards.push(ici);
    r.boards.push(neuf);
    let f = fondre(&a, &l, &r);
    assert!(f.conflits.is_empty(), "{:?}", f.conflits);
    assert_eq!(f.projet.boards[1].name, "ici");
    assert_eq!(f.projet.boards[1].images.len(), 2);
}

/// 🐞 132, la voie sans montée du schéma (fiche 367) : un appareil d'avant a posé en entier le
/// geste d'un autre — « a » déplacé en x (n° 2, d'un appareil à jour) puis en y (n° 3, le sien,
/// né avant le n° 2) : son fichier a x = 0, y = 7 ; la salle, lue par champ, x = 1, y = 7. Mis à
/// jour, il revient : son x d'avant n'est pas un changement fait chez lui.
#[test]
fn fusion_132_un_appareil_d_avant_qui_revient_n_ecrase_pas_la_salle() {
    let base = depart();
    let mut en_y = base.boards[0].images[0].clone();
    en_y.y = 7.0;
    let mut geste_y = deplacer("a", 0.0, 0.0, 0);
    if let EditionPartagee::Telle(Edit::Image { slot, .. }) = &mut geste_y.editions[0] {
        *slot = Slot::changed(0, image("a", 0.0), en_y.clone());
    }
    let gestes = vec![(2, deplacer("a", 0.0, 1.0, 0)), (3, geste_y)];
    let mut ici = base.clone();
    ici.boards[0].images[0] = en_y;
    let f = revenir(&ici, &base, &gestes, (3, Lecture::NoeudEntier));
    let a = &f.projet.boards[0].images[0];
    assert_eq!((a.x, a.y), (1.0, 7.0), "le x de la salle écrasé : {a:?}");
}

/// Un texte de ce document : ses mots et sa couleur.
fn texte_de(p: &crate::types::Project) -> (String, Option<String>) {
    match &p.boards[0].annotations[0] {
        crate::types::Annotation::Text { text, color, .. } => (text.clone(), color.clone()),
        autre => panic!("un texte attendu : {autre:?}"),
    }
}

/// **REVENIR par champ** (fiche 368) : hors ligne, un texte récrit ici ; pendant ce temps, là-bas,
/// le même nœud coloré. Les deux restent, aucun conflit, rien posé en double — comme en direct.
#[test]
fn revenir_par_champ_un_texte_ici_une_couleur_la_bas_les_deux_restent() {
    use crate::types::Annotation;
    let mut a = depart();
    a.boards[0].annotations = vec![Annotation::text("n", 0.0, 0.0, "avant")];
    let mut l = a.clone();
    if let Annotation::Text { text, .. } = &mut l.boards[0].annotations[0] {
        *text = "écrit ici".into();
    }
    let mut r = a.clone();
    if let Annotation::Text { color, .. } = &mut r.boards[0].annotations[0] {
        *color = Some("#f87171".into());
    }
    let f = fondre(&a, &l, &r);
    assert!(
        f.conflits.is_empty(),
        "un conflit dit à tort : {:?}",
        f.conflits
    );
    assert_eq!(
        texte_de(&f.projet),
        ("écrit ici".into(), Some("#f87171".into()))
    );
}

/// **Le même champ des deux côtés** : la salle l'emporte sur ce champ, le reste d'ici demeure, et
/// le conflit se dit.
#[test]
fn revenir_par_champ_le_meme_champ_la_salle_l_emporte_et_le_dit() {
    use crate::types::Annotation;
    let mut a = depart();
    a.boards[0].annotations = vec![Annotation::text("n", 0.0, 0.0, "avant")];
    let mut l = a.clone();
    if let Annotation::Text { text, color, .. } = &mut l.boards[0].annotations[0] {
        *text = "écrit ici".into();
        *color = Some("#60a5fa".into());
    }
    let mut r = a.clone();
    if let Annotation::Text { color, .. } = &mut r.boards[0].annotations[0] {
        *color = Some("#f87171".into());
    }
    let f = fondre(&a, &l, &r);
    assert!(f.conflits.is_empty());
    assert_eq!(f.croises, [("n".to_string(), vec!["color"])]);
    assert_eq!(
        texte_de(&f.projet),
        ("écrit ici".into(), Some("#f87171".into()))
    );
}
