//! La copie de secours en `.md` : ce que le noyau dit qu'on écrira.

use super::{arbre, nom_libre, nom_sur, Contenu, Fichier, Pris};
use crate::types::{Annotation, Project};
use std::collections::HashSet;

/// Les fichiers `.md` (la carte `.canvas` de chaque tableau a ses propres épreuves).
fn chemins(f: &[Fichier]) -> Vec<String> {
    let md = f
        .iter()
        .filter(|x| !x.chemin.last().is_some_and(|n| n.ends_with(".canvas")));
    md.map(|x| x.chemin.join("/")).collect()
}

/// La carte du premier tableau.
fn carte(p: &Project) -> String {
    let f = arbre(p, &Default::default());
    let c = f
        .iter()
        .find(|x| x.chemin.last().is_some_and(|n| n.ends_with(".canvas")));
    let c = c.expect("la carte du tableau");
    c.contenu.texte().expect("un texte").to_string()
}

fn fleche(id: &str, de: &str, vers: &str, texte: Option<&str>) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        text,
        ..
    } = &mut f
    {
        *source_id = Some(de.into());
        *target_id = Some(vers.into());
        *text = texte.map(str::to_string);
    }
    f
}

/// **Le sens se garde** (07/12) : la carte `Idées/Idées.canvas` renvoie chaque texte à son `.md`
/// (le chemin même de la copie), la membrane est un groupe titré, la flèche une arête qui dit son mot.
#[test]
fn la_carte_garde_les_places_les_membranes_et_les_fleches() {
    let p = projet(vec![
        bulle("m", "Les bogues"),
        dans(
            Annotation::text("t1", 10.4, 20.6, "# Un bogue\ndétail"),
            "m",
        ),
        Annotation::text("t2", -5.0, 0.0, "Sa cause"),
        fleche("f", "t1", "t2", Some("parce que")),
    ]);
    let f = arbre(&p, &Default::default());
    let canvas = f
        .iter()
        .find(|x| x.chemin.join("/") == "Idées/Idées.canvas");
    let c = canvas
        .expect("la carte, dans le dossier du tableau")
        .contenu
        .texte()
        .expect("un texte");
    assert!(chemins(&f).contains(&"Idées/Les bogues/Un bogue.md".to_string()));
    assert!(
        c.contains("\"id\":\"t1\",\"type\":\"file\",\"x\":10,\"y\":21"),
        "{c}"
    );
    assert!(
        c.contains("\"file\":\"Idées/Les bogues/Un bogue.md\""),
        "{c}"
    );
    assert!(
        c.contains("\"type\":\"group\"") && c.contains("\"label\":\"Les bogues\""),
        "{c}"
    );
    assert!(
        c.contains("{\"id\":\"f\",\"fromNode\":\"t1\",\"toNode\":\"t2\",\"label\":\"parce que\"}"),
        "{c}"
    );
    assert!(c.starts_with("{\"nodes\":[") && c.trim_end().ends_with("]}"));
}

/// Une flèche vers ce que la copie n'a pas (un texte vide, une image) se tait ; un miroir renvoie
/// au fichier de son original ; guillemets et retours à la ligne s'échappent.
#[test]
fn la_carte_tait_ce_qu_elle_n_a_pas_et_echappe_ses_chaines() {
    let mut miroir = Annotation::text("t3", 50.0, 0.0, "Note \"citée\"");
    if let Annotation::Text { mirror_of, .. } = &mut miroir {
        *mirror_of = Some("t2".into());
    }
    let p = projet(vec![
        Annotation::text("t1", 0.0, 0.0, "  "),
        Annotation::text("t2", 0.0, 0.0, "Note \"citée\""),
        miroir,
        fleche("f1", "t1", "t2", None),
        fleche("f2", "t2", "image-absente", None),
        fleche("f3", "t2", "t3", Some("ligne 1\nligne \"2\"")),
    ]);
    let c = carte(&p);
    assert!(
        !c.contains("\"t1\""),
        "un texte vide n'a ni fichier ni nœud : {c}"
    );
    assert!(!c.contains("\"f1\"") && !c.contains("\"f2\""), "{c}");
    assert!(c.contains("\"id\":\"t3\",\"type\":\"file\""), "{c}");
    assert_eq!(
        c.matches("\"file\":\"Idées/Note -citée-.md\"").count(),
        2,
        "{c}"
    );
    assert!(c.contains("\"label\":\"ligne 1\\nligne \\\"2\\\"\""), "{c}");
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
    let f = arbre(&p, &Default::default());
    assert_eq!(
        chemins(&f),
        [
            "LISEZ-MOI.md",
            "Idées/Un bogue.md",
            "Idées/Bulle/Dans la bulle.md",
            "Idées/Bulle/Dans la bulle (2).md"
        ]
    );
    assert_eq!(f[1].contenu.texte(), Some("# Un bogue\nle détail\n"));
}

#[test]
fn un_texte_vide_ou_un_miroir_ne_se_copie_pas_et_deux_noms_ne_se_confondent_pas() {
    let p = projet(vec![
        Annotation::text("t1", 0.0, 0.0, "   "),
        Annotation::text("t2", 0.0, 0.0, "Note"),
        Annotation::text("t3", 0.0, 0.0, "NOTE"),
    ]);
    assert_eq!(
        chemins(&arbre(&p, &Default::default())),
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
    assert_eq!(
        chemins(&arbre(&p, &Default::default())),
        ["LISEZ-MOI.md", "Idées/B/A/x.md"]
    );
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
    assert_eq!(
        chemins(&arbre(&p, &Default::default())),
        ["LISEZ-MOI.md", "Idées/perdu.md"]
    );
}

/// **Un fichier et un dossier ne portent jamais le même nom** : un disque le refuse, et la copie s'arrêtait là. Une
/// membrane « Note.md » à côté d'un texte « Note », une autre qui prend le nom de la carte, un tableau celui du mot
/// d'accueil.
#[test]
fn un_dossier_ne_prend_jamais_le_nom_d_un_fichier() {
    let mut p = projet(vec![
        bulle("m1", "Note.md"),
        bulle("m2", "LISEZ-MOI.md (2).canvas"),
        dans(Annotation::text("t1", 0.0, 0.0, "a"), "m1"),
        Annotation::text("t2", 0.0, 0.0, "note"),
        dans(Annotation::text("t3", 0.0, 0.0, "b"), "m2"),
    ]);
    p.boards[0].name = "LISEZ-MOI.md".into();
    let f = arbre(&p, &Default::default());
    let tous: HashSet<String> = f
        .iter()
        .map(|x| x.chemin.join("/").to_lowercase())
        .collect();
    assert_eq!(tous.len(), f.len());
    for x in &f {
        for n in 1..x.chemin.len() {
            let dossier = x.chemin[..n].join("/").to_lowercase();
            assert!(
                !tous.contains(&dossier),
                "« {dossier} » est aussi un fichier"
            );
        }
    }
}

/// **Cinq mille membranes l'une dans l'autre, un texte dans chacune** (🐞 439), sur la pile d'un petit fil : tout se
/// copie, chaque texte a son fichier, et aucun chemin ne dépasse ce qu'un disque accepte. Avant, la remontée
/// débordait de cette pile, et les chemins s'allongeaient sans fin.
#[test]
fn bug_439_des_membranes_sans_fin_se_copient() {
    const N: usize = 5_000;
    let mut annotations = Vec::new();
    for i in 0..N {
        let mut m = bulle(&format!("m{i}"), "Une boîte");
        m.set_membrane_id(i.checked_sub(1).map(|d| format!("m{d}")));
        let t = Annotation::text(format!("t{i}"), 0.0, 0.0, format!("texte {i}"));
        annotations.extend([dans(t, &format!("m{i}")), m]);
    }
    // La plus profonde d'abord : c'est elle qui fait remonter toute la chaîne.
    annotations.reverse();
    let p = projet(annotations);
    let petit = std::thread::Builder::new().stack_size(256 << 10);
    let f = petit
        .spawn(move || arbre(&p, &Default::default()))
        .expect("un fil")
        .join()
        .expect("aucune panique");
    let copies: HashSet<&str> = f.iter().filter_map(|x| x.contenu.texte()).collect();
    assert!((0..N).all(|i| copies.contains(format!("texte {i}\n").as_str())));
    let noms: HashSet<String> = f.iter().map(|x| x.chemin.join("/")).collect();
    assert_eq!(noms.len(), f.len(), "deux fichiers au même endroit");
    let dossiers = f.iter().map(|x| &x.chemin[..x.chemin.len() - 1]);
    let fond = dossiers
        .clone()
        .max_by_key(|d| d.len())
        .expect("un dossier");
    for d in dossiers {
        assert!(fond.starts_with(d), "{d:?} n'est pas sur le chemin du fond");
    }
    let plus_long = fond.join("/").len();
    let borne = super::dossiers::DOSSIERS_MAX;
    assert!(
        (borne - 20..=borne).contains(&plus_long),
        "{plus_long} octets de dossiers pour {borne}"
    );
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
    let f = arbre(&p, &Default::default());
    let noms: std::collections::HashSet<String> = f
        .iter()
        .map(|x| x.chemin.join("/").to_lowercase())
        .collect();
    assert_eq!(
        noms.len(),
        f.len(),
        "deux fichiers ne portent jamais le même nom"
    );
}

/// **La recherche d'un nom libre se compte** : 20 000 textes de même titre demandent, en tout, moins
/// de deux essais chacun (un numéro de plus à chaque fois, grâce au dernier essayé) — pas les
/// 200 millions (n²/2) d'une recherche qui repart de « (2) ». Un nombre, le même sur toutes les machines.
#[test]
fn la_recherche_d_un_nom_libre_se_compte_en_lineaire() {
    let mut pris = Pris::default();
    let n = 20_000u64;
    for _ in 0..n {
        nom_libre(&mut pris, "Note", ".md");
    }
    assert_eq!(pris.noms.len() as u64, n);
    assert!(
        pris.essais <= 2 * n,
        "{} essais pour {n} noms : la recherche est redevenue quadratique",
        pris.essais
    );
}

fn photo(
    id: &str,
    src: &str,
    mime: Option<&str>,
    membrane: Option<&str>,
) -> crate::types::BoardImage {
    let mut i = crate::types::BoardImage::new(id, 100.0, 50.0, 40.0, 20.0);
    i.src = Some(src.into());
    i.membrane_id = membrane.map(str::to_string);
    i.asset = mime.map(|m| crate::types::AssetRef::Embed {
        sha256: "e".into(),
        mime: m.into(),
        size_bytes: None,
    });
    i
}

/// **Les photos se copient** (07/12 : une photo collée ne vivait que dans le `.glucose`) : dans le
/// dossier de leur membrane, sous le nom de leur fichier, ou « photo » et l'extension de leur type ;
/// la carte les cite, et une flèche vers une photo y devient une arête.
#[test]
fn les_photos_se_copient_et_la_carte_les_cite() {
    let mut p = projet(vec![
        bulle("m", "Refs"),
        Annotation::text("t", 0.0, 0.0, "Note"),
        fleche("f", "t", "i1", None),
    ]);
    p.boards[0].images = vec![
        photo("i1", "/home/x/Vacances.JPG", None, Some("m")),
        photo("i2", "collee:abc", Some("image/jpeg"), None),
        photo("i3", "collee:def", Some("image/svg+xml"), None),
        photo("i4", "collee:ghi", None, None),
        photo("i5", "collee:jkl", Some("image/jpeg"), None),
    ];
    let mut cote = photo("v", "/home/x/film.mp4", None, None);
    cote.video.a_cote = true;
    p.boards[0].images.push(cote);
    let f = arbre(&p, &Default::default());
    let photos: Vec<(String, &Contenu)> = f
        .iter()
        .filter(|x| matches!(x.contenu, Contenu::Photo { .. }))
        .map(|x| (x.chemin.join("/"), &x.contenu))
        .collect();
    let chemins: Vec<&str> = photos.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(
        chemins,
        [
            "Idées/Refs/Vacances.jpg",
            "Idées/photo.jpg",
            "Idées/photo.svg",
            "Idées/photo.png",
            "Idées/photo (2).jpg"
        ]
    );
    assert_eq!(
        photos[1].1,
        &Contenu::Photo {
            cle: "collee:abc".into()
        }
    );
    let c = carte(&p);
    assert!(
        c.contains("\"id\":\"i1\",\"type\":\"file\",\"x\":80,\"y\":40"),
        "{c}"
    );
    assert!(c.contains("\"file\":\"Idées/Refs/Vacances.jpg\""), "{c}");
    assert!(c.contains("\"fromNode\":\"t\",\"toNode\":\"i1\""), "{c}");
    assert!(
        !c.contains("\"v\""),
        "une vidéo gardée à côté n'est pas copiée : {c}"
    );
}

fn domaine(id: &str, nom: &str) -> crate::types::Domain {
    crate::types::Domain {
        id: id.into(),
        name: nom.into(),
        color: "#000000".into(),
        icon: String::new(),
        defini_a: 0,
    }
}

fn porter(a: &mut Annotation, domaine: &str, poids: f64) {
    a.domains_mut().push(crate::types::DomainAssignment {
        domain_id: domaine.into(),
        weight: poids,
    });
}

/// **Les domaines se gardent** (NASA, fiche 276) : en tête du `.md`, les étiquettes qu'Obsidian
/// lit (sans espace) et chaque nom exact avec son poids ; celui de la membrane est hérité (DOM-6) ;
/// un texte sans domaine, ou de poids nul, reste sans en-tête.
#[test]
fn les_domaines_d_un_texte_se_lisent_en_tete_de_son_md() {
    let mut p = projet(vec![
        Annotation::text("t1", 0.0, 0.0, "Le serpent"),
        bulle("m1", "Bulle"),
        Annotation::text("t2", 0.0, 0.0, "Sans domaine"),
    ]);
    p.domains = vec![domaine("d1", "Python \"serpent\""), domaine("d2", "1984")];
    let t = &mut p.boards[0];
    t.annotations[0] = dans(t.annotations[0].clone(), "m1");
    porter(&mut t.annotations[0], "d1", 0.5);
    porter(&mut t.annotations[1], "d2", 1.0);
    porter(&mut t.annotations[2], "d1", 0.0);
    let f = arbre(&p, &Default::default());
    let texte = |nom: &str| {
        let x = f.iter().find(|x| x.chemin.last().is_some_and(|n| n == nom));
        x.and_then(|x| x.contenu.texte()).expect(nom).to_string()
    };
    assert_eq!(
        texte("Le serpent.md"),
        "---\ntags:\n  - \"Python-serpent\"\n  - \"domaine-1984\"\ndomaines:\n  - nom: \
         \"Python \\\"serpent\\\"\"\n    poids: 0.5\n  - nom: \"1984\"\n    poids: 1\n    \
         herite: true\n---\n\nLe serpent\n"
    );
    assert_eq!(texte("Sans domaine.md"), "Sans domaine\n");
}
