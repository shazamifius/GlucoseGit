//! Le singe sur `domains.rs` (fiche 230 § 4) : les orphelins se disent, et la date d'un domaine
//! d'avant ne bouge pas quand on change sa couleur.

use crate::store::Store;
use crate::types::{Annotation, Domain, DomainAssignment};

fn domaine(id: &str, nom: &str) -> Domain {
    Domain {
        id: id.into(),
        name: nom.into(),
        color: "#60a5fa".into(),
        icon: "SCI".into(),
        defini_a: 7,
    }
}

#[test]
fn test_les_references_sans_domaine_se_disent_une_fois() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.try_add_domain(domaine("connu", "Connu")).unwrap();
    assert!(s.orphan_domain_references().is_empty());
    for (i, d) in ["perdu", "connu", "perdu", "autre"].iter().enumerate() {
        let id = format!("t{i}");
        s.add_annotation(&b, Annotation::text(id.clone(), 0.0, 0.0, "t"));
        let board = s.project.boards.iter_mut().find(|x| x.id == b).unwrap();
        let a = board.annotations.iter_mut().find(|a| a.id() == id).unwrap();
        a.domains_mut().push(DomainAssignment {
            domain_id: (*d).into(),
            weight: 1.0,
        });
    }
    assert_eq!(
        s.orphan_domain_references(),
        vec!["perdu".to_string(), "autre".to_string()]
    );
}

#[test]
fn test_changer_la_couleur_d_un_domaine_d_avant_garde_sa_date() {
    let mut s = Store::new("singe");
    s.try_add_domain(domaine("domain-3", "Vieux")).unwrap();
    s.try_add_domain(domaine("neuf-id", "Neuf")).unwrap();
    let patch = || {
        crate::store::DomainPatch::new()
            .with_color("#f472b6")
            .at(999)
    };
    s.try_update_domain("domain-3", patch()).unwrap();
    s.try_update_domain("neuf-id", patch()).unwrap();
    let get = |s: &Store, id: &str| {
        s.project
            .domains
            .iter()
            .find(|d| d.id == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        get(&s, "domain-3").defini_a,
        7,
        "un domaine d'avant garde sa date"
    );
    assert_eq!(get(&s, "domain-3").color, "#f472b6");
    assert_eq!(get(&s, "neuf-id").defini_a, 999);
}
