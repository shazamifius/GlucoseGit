//! ENCLOS-1, 2, 3 — ce qu'une IA branchée sur une membrane voit, change, et ne peut pas.

mod deux_mondes;
mod juge;
mod reglages;

use super::*;
use crate::geometry::Rect;
use crate::store::agents::{Lien, Refus};
use crate::types::{Annotation, BoardImage, CanvasFolder, Reserve};

const T: &str = "main";
const SECRET: &str = "xylophone";

fn acces() -> Acces {
    Acces {
        tableau: T.into(),
        reglages: vec![Ouvre {
            ecrites: vec!["m".into()],
            lues: Vec::new(),
        }],
        marque: "k7".into(),
        signature: "Meta".into(),
    }
}

/// Un nœud dans cette membrane, ou dans aucune.
fn dans(mut a: Annotation, membrane: Option<&str>) -> Annotation {
    if let Annotation::Text { width, height, .. } | Annotation::Sticky { width, height, .. } =
        &mut a
    {
        (*width, *height) = (Some(200.0), Some(50.0));
    }
    a.set_membrane_id(membrane.map(str::to_string));
    a
}

fn photo(id: &str, (x, y): (f64, f64), membrane: Option<&str>) -> BoardImage {
    BoardImage {
        membrane_id: membrane.map(str::to_string),
        src: Some(format!("/home/{SECRET}/{id}.png")),
        ..BoardImage::new(id, x, y, 100.0, 80.0)
    }
}

/// La membrane `m`, deux textes, un post-it et une photo ; `autour` : le même document, et tout ce qui
/// ne la regarde pas — avant, entre et après ses nœuds, dont les rangs diffèrent donc.
fn document(autour: bool) -> Store {
    let mut p = Project::new("doc");
    let b = &mut p.boards[0];
    let cache = |id: &str, y: f64| dans(Annotation::text(id, 5000.0, y, SECRET), None);
    let mut poser = |a: Annotation, k: usize| {
        if autour {
            b.annotations
                .push(cache(&format!("cache-{k}"), 200.0 * k as f64));
        }
        b.annotations.push(a);
    };
    let mut m = Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Missions".into());
    }
    poser(m, 0);
    poser(
        dans(Annotation::text("a", 50.0, 100.0, "un mot ici"), Some("m")),
        1,
    );
    poser(
        dans(Annotation::text("b", 50.0, 300.0, "un autre"), Some("m")),
        2,
    );
    poser(
        dans(
            Annotation::sticky("c", 400.0, 100.0, "un papier"),
            Some("m"),
        ),
        3,
    );
    b.images.push(photo("p", (600.0, 600.0), Some("m")));
    if autour {
        b.annotations.push(dans(
            Annotation::text("cache-9", 1000.0, 400.0, SECRET),
            None,
        ));
        b.images
            .insert(0, photo("photo-cachee", (7000.0, 0.0), None));
        b.images
            .push(photo("photo-cachee-2", (7000.0, 300.0), None));
        let mut f = Annotation::arrow("fleche-cachee", 0.0, 0.0, 1.0, 1.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            text,
            ..
        } = &mut f
        {
            (*source_id, *target_id) = (Some("cache-1".into()), Some("a".into()));
            *text = Some(SECRET.into());
        }
        b.annotations.push(f);
        b.folders.push(CanvasFolder {
            x: 6000.0,
            ..CanvasFolder::new("dossier", SECRET, "enfant")
        });
        p.boards.push(Board::new("enfant", SECRET));
    }
    let mut s = Store::new("doc");
    s.load_project(p);
    s
}

/// **Joue ce geste dans le petit document, puis dans le vrai** ; rend ce que le juge a dit.
fn jouer(s: &mut Store, geste: impl FnOnce(&mut Store) -> Result<(), Refus>) -> Result<(), Refus> {
    let mut petit = s.petit_document(&acces()).ok_or(Refus::SansMembrane)?;
    petit.store.geste_d_agent(geste)?;
    s.rejouer_de_l_enclos(&acces(), petit)
}

fn noeud<'a>(s: &'a Store, id: &str) -> Option<&'a Annotation> {
    s.project.annotation(T, id)
}

fn poser(id: &str, (x, y): (f64, f64), texte: &str) -> Annotation {
    dans(Annotation::text(id, x, y, texte), None)
}

fn lien<'a>(id: &'a str, source: &'a str, cible: &'a str) -> Lien<'a> {
    Lien {
        id,
        source,
        cible,
        ..Lien::default()
    }
}

/// **Qui a écrit, sans aucun nom** (fiche 559) : elle, un humain, une autre IA ; et si cette autre vient
/// d'internet.
#[test]
fn enclos_1_qui_a_ecrit_se_lit_sans_nom() {
    use crate::persist::histoire::Auteur;
    use crate::store::journal::Provenance;
    let agent = Auteur::d_un_agent;
    /// Ce que l'histoire en sait, les autres mains, ce qu'elle lit, et si la marque y est.
    type Cas<'a> = (&'a [&'a str], Vec<Auteur>, &'a [&'a str], bool);
    let cas: [Cas<'_>; 6] = [
        (&["humain"], vec![], &["un humain"], false),
        (&["agent Meta"], vec![agent("Meta")], &["toi"], false),
        (
            &["Bob", "humain", "agent claude"],
            vec![Auteur::d_un_participant("b0b", "Bob"), agent("claude")],
            &["un humain", "une autre IA"],
            false,
        ),
        (
            &["agent Claude (claude.ai)", "agent Meta"],
            vec![agent("Claude (claude.ai)"), agent("Meta")],
            &["une autre IA", "toi"],
            true,
        ),
        (
            &["Meta"],
            vec![Auteur::d_un_participant("x", "Meta")],
            &["un humain"],
            false,
        ),
        (
            &["l'IA de Glucose"],
            vec![Auteur::de_glucose()],
            &["une autre IA"],
            false,
        ),
    ];
    for (par, autres, voulu, d_internet) in cas {
        let mut s = document(true);
        let p = Provenance {
            par: par.iter().map(|m| m.to_string()).collect(),
            le: 1_800_000_000_000,
            ne: Some(1_700_000_000_000),
            autres: autres.into_iter().map(|a| (a, 7)).collect(),
            retire: None,
        };
        let la = s.journal.provenances.entry(T.into()).or_default();
        la.insert("a".into(), p.clone());
        la.insert("cache-1".into(), p);
        let petit = s.petit_document(&acces()).expect("sa membrane");
        let dits = &petit.store.journal.provenances;
        assert_eq!(dits.len(), 1);
        let dit = &dits[ICI]["a"];
        assert_eq!(dit.par, voulu);
        assert_eq!(dit.le, 0, "sans date");
        assert_eq!(dit.ecrit_d_internet(None), d_internet, "{par:?}");
        assert!(!dits[ICI].contains_key("cache-1"));
        let tout = format!("{dits:?}");
        for nom in ["Bob", "Claude", "claude", "b0b"] {
            assert!(!tout.contains(nom), "{nom} : {tout}");
        }
    }
}

/// **Elle ne lit que les domaines de ses nœuds** : le nom d'un autre dit de quoi parle ce qu'elle ne voit pas.
#[test]
fn enclos_1_seuls_les_domaines_de_ses_noeuds_se_lisent() {
    let mut s = document(true);
    for (nom, noeud) in [("vu", "a"), (SECRET, "cache-1")] {
        let domaine = crate::types::Domain {
            id: nom.into(),
            name: nom.into(),
            color: "#ff0000".into(),
            icon: String::new(),
            defini_a: 0,
        };
        s.try_add_domain(domaine).expect("neuf");
        let pose = s.try_assign_domain_to_node(T, noeud, nom, 1.0);
        pose.expect("porté");
    }
    let petit = s.petit_document(&acces()).expect("là");
    let lus = petit.store.project.domains.iter().map(|d| d.name.as_str());
    assert_eq!(lus.collect::<Vec<_>>(), ["vu"]);
}

/// **Ce qu'une autre version a écrit dans un nœud ne se montre pas à elle** (RESERVE-1) : rien ne dit ce que c'est. Et son geste
/// ne l'efface pas : ce qui ne tenait qu'à lui reste, ce que son mot rend faux s'en va.
#[test]
fn enclos_1_la_reserve_d_un_noeud_ne_se_montre_pas_et_ne_se_perd_pas() {
    use crate::store::journal::reserve::tests::{champ, decrire, noms};
    let mut s = document(true);
    s.update_annotation(T, "a", decrire);
    s.update_image(T, "p", |i| {
        i.reserve = Reserve::de(vec![champ("seul", 0, SECRET)]);
    });
    let petit = s.petit_document(&acces()).expect("sa membrane");
    let b = &petit.store.project.boards[0];
    assert!(b.annotations.iter().all(|a| a.reserve().est_vide()));
    assert!(b.images.iter().all(|i| i.reserve.est_vide()));
    let ecrit = jouer(&mut s, |petit| {
        petit.ecrire_le_texte(ICI, "a", "un autre mot");
        Ok(())
    });
    assert_eq!(ecrit, Ok(()));
    let a = noeud(&s, "a").expect("il est là");
    assert_eq!(a.own_text().as_deref(), Some("un autre mot"));
    assert_eq!(noms(a), ["seul"]);
    assert!(!s.project.boards[0]
        .image("p")
        .expect("la photo")
        .reserve
        .est_vide());
}
