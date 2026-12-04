//! La copie de secours en `.md` : ce que le noyau dit qu'on écrira.

use super::{arbre, nom_sur, Fichier};
use crate::types::{Annotation, Project};

fn chemins(f: &[Fichier]) -> Vec<String> {
    f.iter().map(|x| x.chemin.join("/")).collect()
}

fn projet(annotations: Vec<Annotation>) -> Project {
    let mut p = Project::new("essai");
    let b = p.active_board_id.clone();
    let t = p.boards.iter_mut().find(|t| t.id == b).expect("le tableau");
    t.name = "Idées".into();
    t.annotations = annotations;
    p
}

fn bulle(id: &str, titre: &str) -> Annotation {
    let mut m = Annotation::membrane(id, 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some(titre.into());
    }
    m
}

fn dans(mut a: Annotation, membrane: &str) -> Annotation {
    if let Annotation::Text { membrane_id, .. } = &mut a {
        *membrane_id = Some(membrane.into());
    }
    a
}

#[test]
fn un_nom_se_lit_sur_tout_systeme() {
    assert_eq!(nom_sur("a/b:c*d"), "a-b-c-d");
    assert_eq!(nom_sur("  ...  "), "sans titre");
    assert_eq!(nom_sur("CON"), "_CON");
    assert_eq!(nom_sur("nul.txt"), "_nul.txt");
    assert_eq!(nom_sur(&"é".repeat(200)).chars().count(), 60);
    assert_eq!(nom_sur("fin."), "fin");
    assert_eq!(
        nom_sur("a\u{0}b\tc\nd"),
        "a b c d",
        "les signes de contrôle deviennent des espaces"
    );
}

#[test]
fn un_texte_devient_un_fichier_du_tableau_et_une_membrane_un_dossier() {
    let p = projet(vec![
        Annotation::text("t1", 0.0, 0.0, "# Un bogue\nle détail"),
        Annotation::text("t2", 0.0, 0.0, "Dans la bulle"),
        Annotation::text("t3", 0.0, 0.0, "Dans la bulle"),
        bulle("m1", "Bulle"),
    ]);
    let mut p = p;
    let t = &mut p.boards[0];
    t.annotations[1] = dans(t.annotations[1].clone(), "m1");
    t.annotations[2] = dans(t.annotations[2].clone(), "m1");
    let f = arbre(&p);
    assert_eq!(
        chemins(&f),
        [
            "LISEZ-MOI.md",
            "Idées/Un bogue.md",
            "Idées/Bulle/Dans la bulle.md",
            "Idées/Bulle/Dans la bulle (2).md"
        ]
    );
    assert_eq!(f[1].contenu, "# Un bogue\nle détail\n");
}

#[test]
fn un_texte_vide_ou_un_miroir_ne_se_copie_pas_et_deux_noms_ne_se_confondent_pas() {
    let p = projet(vec![
        Annotation::text("t1", 0.0, 0.0, "   "),
        Annotation::text("t2", 0.0, 0.0, "Note"),
        Annotation::text("t3", 0.0, 0.0, "NOTE"),
    ]);
    assert_eq!(
        chemins(&arbre(&p)),
        ["LISEZ-MOI.md", "Idées/Note.md", "Idées/NOTE (2).md"]
    );
}

#[test]
fn deux_membranes_qui_s_enroulent_ne_bouclent_pas() {
    let mut p = projet(vec![
        bulle("a", "A"),
        bulle("b", "B"),
        Annotation::text("t", 0.0, 0.0, "x"),
    ]);
    let t = &mut p.boards[0];
    if let Annotation::Membrane { membrane_id, .. } = &mut t.annotations[0] {
        *membrane_id = Some("b".into());
    }
    if let Annotation::Membrane { membrane_id, .. } = &mut t.annotations[1] {
        *membrane_id = Some("a".into());
    }
    t.annotations[2] = dans(t.annotations[2].clone(), "a");
    assert_eq!(chemins(&arbre(&p)), ["LISEZ-MOI.md", "Idées/B/A/x.md"]);
}

/// Une membrane qui n'existe plus (le texte la nomme encore) : le texte reste au bord du tableau,
/// jamais rangé dans la première membrane venue.
#[test]
fn une_membrane_disparue_ne_range_pas_le_texte_dans_une_autre() {
    let mut p = projet(vec![
        bulle("m1", "Autre"),
        Annotation::text("t", 0.0, 0.0, "perdu"),
    ]);
    let t = &mut p.boards[0];
    t.annotations[1] = dans(t.annotations[1].clone(), "fantome");
    assert_eq!(chemins(&arbre(&p)), ["LISEZ-MOI.md", "Idées/perdu.md"]);
}

/// **Un très gros document** : 20 000 textes de même titre dans un seul dossier (et un « Note (2) »
/// vrai parmi eux) prennent chacun un nom à lui, vite — la recherche d'un nom libre était
/// quadratique (25 s pour 30 000).
#[test]
fn des_milliers_de_textes_de_meme_titre_ne_se_comptent_pas_en_quadratique() {
    let mut a: Vec<Annotation> = (0..20_000)
        .map(|i| Annotation::text(format!("t{i}"), 0.0, 0.0, "Note"))
        .collect();
    a.push(Annotation::text("vrai", 0.0, 0.0, "Note (2)"));
    let p = projet(a);
    let debut = std::time::Instant::now();
    let f = arbre(&p);
    let duree = debut.elapsed();
    let noms: std::collections::HashSet<String> =
        chemins(&f).iter().map(|c| c.to_lowercase()).collect();
    assert_eq!(
        noms.len(),
        f.len(),
        "deux fichiers ne portent jamais le même nom"
    );
    assert!(
        duree < std::time::Duration::from_secs(5),
        "20 000 noms en {duree:?} : la recherche d'un nom libre est redevenue quadratique"
    );
}
