//! Deux documents qui se rencontrent : ce qui se réunit, ce qui se demande, ce qui entre.

use super::super::super::Store;
use super::*;
use crate::types::{Annotation, Project};

fn domaine(id: &str, nom: &str, defini_a: i64) -> Domain {
    Domain {
        id: id.into(),
        name: nom.into(),
        color: "#0af".into(),
        icon: "X".into(),
        defini_a,
    }
}

/// Un document qui porte ces domaines, tous sur un seul texte, à ces poids.
fn document(domaines: &[(Domain, f64)]) -> Project {
    let mut p = Project::new("autre");
    let mut t = Annotation::text("t", 0.0, 0.0, "un texte");
    *t.domains_mut() = domaines
        .iter()
        .map(|(d, weight)| DomainAssignment {
            domain_id: d.id.clone(),
            weight: *weight,
        })
        .collect();
    p.boards[0].annotations = vec![t];
    p.domains = domaines.iter().map(|(d, _)| d.clone()).collect();
    p
}

fn ici(domaines: &[Domain]) -> Store {
    let mut s = Store::new("ici");
    s.project.domains = domaines.to_vec();
    s
}

fn repondre(sujets: &[(&str, Sujet)]) -> Reponses {
    let sujets = sujets.iter().map(|(id, s)| (id.to_string(), s.clone()));
    Reponses {
        instant: 100,
        sujets: sujets.collect(),
    }
}

fn autre(nom: &str) -> Sujet {
    Sujet::Autre(nom.into())
}

/// Les noms et identités du catalogue, et ce que porte le texte importé en dernier.
type Etat = (Vec<(String, String)>, Vec<(String, f64)>);

fn etat(s: &Store) -> Etat {
    let catalogue = &s.project.domains;
    let texte = &s.project.boards.last().expect("un tableau").annotations[0];
    (
        catalogue
            .iter()
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect(),
        texte
            .domains()
            .iter()
            .map(|d| (d.domain_id.clone(), d.weight))
            .collect(),
    )
}

fn dits(paires: &[(&str, &str)]) -> Vec<(String, String)> {
    let deux = |(a, b): &(&str, &str)| (a.to_string(), b.to_string());
    paires.iter().map(deux).collect()
}

/// **La même naissance se réunit sans question**, même renommée depuis, et même sous l'identifiant
/// d'avant, qui ne veut rien dire hors de son document.
#[test]
fn sujets_504_la_meme_naissance_se_reunit_sans_question() {
    let mut s = ici(&[domaine("eau@5", "Eau", 5), domaine("domain-3", "Feu", 7)]);
    let doc = document(&[
        (domaine("eau@5", "Eau douce", 9), 0.5),
        (domaine("domain-1", "feu", 7), 0.25),
    ]);
    let entre = s.importer_un_document(doc, "Autre", &Reponses::default(), |_| {});
    assert_eq!(entre.map(|o| o.len()), Ok(1));
    let (catalogue, portes) = etat(&s);
    assert_eq!(catalogue, dits(&[("eau@5", "Eau"), ("domain-3", "Feu")]));
    assert_eq!(portes, [("eau@5".into(), 0.5), ("domain-3".into(), 0.25)]);
}

/// **Un domaine qui entre garde son identité** : le même document importé deux fois ne la double pas,
/// et `domain-3`, d'ici, n'est pas pris pour celui de là-bas.
#[test]
fn sujets_504_un_domaine_qui_entre_garde_sa_naissance() {
    let mut s = ici(&[domaine("domain-3", "Feu", 7)]);
    let doc = document(&[
        (domaine("domain-3", "Air", 8), 1.0),
        (domaine("mer@2", "Mer", 2), 1.0),
    ]);
    for _ in 0..2 {
        let entre = s.importer_un_document(doc.clone(), "Autre", &Reponses::default(), |_| {});
        assert!(entre.is_ok());
        let (catalogue, portes) = etat(&s);
        let attendu = [("domain-3", "Feu"), ("air@8", "Air"), ("mer@2", "Mer")];
        assert_eq!(catalogue, dits(&attendu));
        assert_eq!(portes, [("air@8".into(), 1.0), ("mer@2".into(), 1.0)]);
    }
}

/// **Le même nom, deux naissances** : rien n'entre, tous les noms sont rendus d'un coup ; un nom
/// qu'aucun ne partage n'est pas demandé.
#[test]
fn sujets_504_deux_naissances_rien_n_entre_avant_la_reponse() {
    let mut s = ici(&[domaine("eau@5", "Eau", 5), domaine("domain-3", "Feu", 7)]);
    let doc = document(&[
        (domaine("eau@6", " eau ", 6), 1.0),
        (domaine("mer@2", "Mer", 2), 1.0),
        (domaine("domain-3", "FEU", 8), 1.0),
    ]);
    let avant = s.project.clone();
    // Une seule réponse sur deux : toujours rien.
    for (r, n) in [
        (repondre(&[]), 2),
        (repondre(&[("eau@6", Sujet::LeMeme)]), 1),
    ] {
        let attendent = s.homonymes_a_l_import(&doc.domains, &r);
        assert_eq!(attendent.len(), n);
        let entre = s.importer_un_document(doc.clone(), "Autre", &r, |_| {});
        assert_eq!(entre, Err(attendent));
        assert_eq!(s.project, avant);
        assert!(!s.undo(), "aucun geste");
    }
}

/// **Les deux réponses** : le même rejoint celui d'ici ; l'autre entre sous son nom précisé, daté de
/// maintenant, avec sa naissance. Un seul `Ctrl+Z` retire tout.
#[test]
fn sujets_504_les_deux_reponses_en_un_seul_geste() {
    let mut s = ici(&[domaine("python@5", "Python", 5), domaine("eau@5", "Eau", 5)]);
    let doc = document(&[
        (domaine("eau@6", "Eau", 6), 0.5),
        (domaine("python@6", "Python", 6), 1.0),
    ]);
    let avant = s.project.clone();
    let r = repondre(&[
        ("eau@6", Sujet::LeMeme),
        ("python@6", autre("  Python   serpent ")),
    ]);
    let entre = s.importer_un_document(doc.clone(), "Autre", &r, |_| {});
    assert!(entre.is_ok());
    let (catalogue, portes) = etat(&s);
    let attendu = [
        ("python@5", "Python"),
        ("eau@5", "Eau"),
        ("python@6", "Python serpent"),
    ];
    assert_eq!(catalogue, dits(&attendu));
    assert_eq!(portes, [("eau@5".into(), 0.5), ("python@6".into(), 1.0)]);
    assert_eq!(s.project.domains[2].defini_a, 100);
    // Réimporté, le serpent se reconnaît ; l'eau, réunie, garde deux naissances : elle se redemande.
    let encore = s.homonymes_a_l_import(&doc.domains, &Reponses::default());
    assert_eq!(encore.len(), 1);
    assert_eq!(encore[0].id, "eau@6");
    assert!(s.undo());
    assert_eq!(s.project, avant);
    assert!(!s.undo(), "un seul geste");
}

/// **Un nom précisé déjà pris se refuse, et dit pourquoi** : ici, ou par un autre du même document.
#[test]
fn sujets_504_un_nom_precise_doit_etre_libre() {
    let s = ici(&[domaine("eau@5", "Eau", 5), domaine("feu@5", "Feu", 5)]);
    let domaines = [domaine("eau@6", "Eau", 6), domaine("mer@6", "Mer", 6)];
    let pris = |n: &str| Some(CoreError::NomDeDomainePris(n.into()));
    for (nom, refus) in [
        ("eau", pris("Eau")),
        ("feu", pris("Feu")),
        ("MER", pris("Mer")),
        ("  ", Some(CoreError::NomDeDomaineVide)),
    ] {
        let attendent = s.homonymes_a_l_import(&domaines, &repondre(&[("eau@6", autre(nom))]));
        assert_eq!(attendent.len(), 1, "{nom}");
        assert_eq!(attendent[0].refus, refus);
    }
    let libre = repondre(&[("eau@6", autre("eau de mer"))]);
    assert!(s.homonymes_a_l_import(&domaines, &libre).is_empty());
}

/// **Un domaine sans naissance** (un canevas écrit ailleurs ne porte qu'un nom) naît ici ; deux
/// canevas du même nom ne parlent pas forcément du même sujet, même dans le même instant.
#[test]
fn sujets_504_un_domaine_sans_naissance_nait_ici() {
    let mut s = ici(&[]);
    let doc = document(&[(domaine("Eau", "Eau", 0), 1.0)]);
    let r = repondre(&[]);
    assert!(s
        .importer_un_document(doc.clone(), "Un", &r, |_| {})
        .is_ok());
    assert_eq!(etat(&s).0, dits(&[("eau@100", "Eau")]));
    assert_eq!(s.project.domains[0].defini_a, 100);
    assert_eq!(s.homonymes_a_l_import(&doc.domains, &r).len(), 1);
    let r = repondre(&[("Eau", autre("Eau de jeu"))]);
    assert!(s.importer_un_document(doc, "Deux", &r, |_| {}).is_ok());
    let attendu = [("eau@100", "Eau"), ("eau de jeu@100", "Eau de jeu")];
    assert_eq!(etat(&s).0, dits(&attendu));
    // Le nom rendu depuis, la même milliseconde : la naissance suivante.
    s.project.domains[0].name = "Pluie".into();
    let doc = document(&[(domaine("Eau", "Eau", 0), 1.0)]);
    let entre = s.importer_un_document(doc, "Trois", &repondre(&[]), |_| {});
    assert!(entre.is_ok());
    assert_eq!(etat(&s).0[2], ("eau@101".into(), "Eau".into()));
}

/// **Deux domaines devenus un seul** : le nœud le porte une fois, au plus fort des deux poids, et ses
/// domaines suivent l'ordre du catalogue d'ici (DOM-2).
#[test]
fn sujets_504_un_noeud_ne_porte_pas_deux_fois_le_meme() {
    let mut s = ici(&[domaine("feu@5", "Feu", 5), domaine("eau@5", "Eau", 5)]);
    let doc = document(&[
        (domaine("eau@5", "Onde", 5), 0.25),
        (domaine("eau@6", "Eau", 6), 0.75),
        (domaine("feu@5", "Feu", 5), 0.5),
    ]);
    let r = repondre(&[("eau@6", Sujet::LeMeme)]);
    assert!(s.importer_un_document(doc, "Autre", &r, |_| {}).is_ok());
    let portes = etat(&s).1;
    assert_eq!(portes, [("feu@5".into(), 0.5), ("eau@5".into(), 0.75)]);
}

/// **Un document d'avant porte parfois deux fois le même nom** (l'import le faisait) : il se demande
/// aussi. Deux domaines sans nom, eux, ne se confondent pas.
#[test]
fn sujets_504_un_document_qui_se_repete_se_demande_aussi() {
    let s = ici(&[]);
    let domaines = [domaine("domain-1", "Eau", 1), domaine("domain-2", "Eau", 2)];
    let attendent = s.homonymes_a_l_import(&domaines, &Reponses::default());
    let ids: Vec<&str> = attendent.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["domain-2"]);
    let anonymes = [domaine("domain-1", "", 1), domaine("domain-2", " ", 2)];
    assert!(s
        .homonymes_a_l_import(&anonymes, &Reponses::default())
        .is_empty());
}
