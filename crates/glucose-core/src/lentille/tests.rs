//! LENTILLE-1 et DOMAINE-1 : la présence d'un nœud sous le domaine regardé, graduée par son poids ;
//! deux lentilles combinées par le minimum ; une relation qui suit ce qu'elle relie ; ce qu'une
//! membrane donne à ce qu'elle contient (🐞 544).

use super::*;
use crate::store::Store;

fn eau(poids: f64) -> Vec<DomainAssignment> {
    vec![DomainAssignment {
        domain_id: "eau".into(),
        weight: poids,
    }]
}

/// Un nœud sans date, de ces domaines.
fn noeud(domaines: &[DomainAssignment]) -> Regard<'_> {
    Regard {
        id: "n",
        date: None,
        domaines,
        membrane: None,
    }
}

/// L'eau regardée, qu'aucune membrane ne donne.
fn l_eau() -> Option<Domaine<'static>> {
    Some(Domaine {
        id: "eau",
        donne: Arc::default(),
    })
}

/// **DOMAINE-1 — la présence suit l'appartenance** : pleine pour un poids de 1, [`ESTOMPE`] pour
/// un nœud qui ne porte pas le domaine regardé (ou en porte un autre), en ligne droite entre les
/// deux ; un poids de 0,05 — sous le seuil de Tauri (0,1) — compte déjà : aucun seuil. Sans
/// lentille, tout est plein.
#[test]
fn domaine_1_la_presence_suit_l_appartenance() {
    let regarde = l_eau();
    let presence =
        |domaines: &[DomainAssignment]| dans_un_domaine(noeud(domaines), regarde.as_ref());
    assert_eq!(presence(&eau(1.0)), 1.0);
    assert_eq!(presence(&[]), ESTOMPE);
    let moitie = presence(&eau(0.5));
    assert!(
        (moitie - (ESTOMPE + (1.0 - ESTOMPE) * 0.5)).abs() < 1e-6,
        "{moitie}"
    );
    assert!(presence(&eau(0.2)) < presence(&eau(0.4)));
    assert!(presence(&eau(0.05)) > ESTOMPE, "aucun seuil");
    let feu = vec![DomainAssignment {
        domain_id: "feu".into(),
        weight: 1.0,
    }];
    assert_eq!(presence(&feu), ESTOMPE, "un autre domaine");
    assert_eq!(dans_un_domaine(noeud(&[]), None), 1.0, "sans lentille");
}

/// **LENTILLE-1 — deux lentilles se combinent par le minimum** : un nœud de la Révolution, hors
/// de l'eau, sous la frise de la Grande Guerre et le domaine de l'eau, reste à [`ESTOMPE`] — leur
/// produit l'aurait mis sous 2 % : caché. Un nœud de l'eau sans date est plein ; de l'eau mais de
/// la Révolution, la frise l'écarte ; à moitié de l'eau, il est entre les deux.
#[test]
fn lentille_1_le_minimum_des_lentilles() {
    let guerre = Some(TemporalFilter {
        start: 1914,
        end: 1918,
    });
    let revolution = TemporalAnchor {
        start: 1789,
        end: 1799,
        label: None,
    };
    let l = Lentilles {
        periode: guerre,
        domaine: l_eau(),
        allumes: None,
    };
    let ecarte = Regard {
        id: "n",
        date: Some(&revolution),
        domaines: &[],
        membrane: None,
    };
    assert_eq!(l.presence(ecarte), ESTOMPE);
    const { assert!(ESTOMPE * ESTOMPE < 0.02, "le produit l'aurait caché") };
    let dedans = eau(1.0);
    assert_eq!(l.presence(noeud(&dedans)), 1.0);
    let date_ecartee = Regard {
        id: "n",
        date: Some(&revolution),
        domaines: &dedans,
        membrane: None,
    };
    assert_eq!(l.presence(date_ecartee), ESTOMPE);
    let moitie = eau(0.5);
    let p = l.presence(noeud(&moitie));
    assert!(p > ESTOMPE && p < 1.0, "{p}");
    assert_eq!(Lentilles::default().presence(ecarte), 1.0, "sans lentille");
}

/// **Une relation suit ce qu'elle relie** sous le domaine regardé : entre deux nœuds de l'eau,
/// pleine ; vers un nœud hors de l'eau, estompée ; un bout libre ne retire rien ; celle qui porte
/// l'eau elle-même suit son propre poids, quels que soient ses bouts. La preuve à l'envers : sa
/// seule appartenance la disait estompée.
#[test]
fn lentille_1_une_relation_suit_ce_qu_elle_relie() {
    let l = Lentilles {
        periode: None,
        domaine: l_eau(),
        allumes: None,
    };
    let (dedans, dehors, peu) = (eau(1.0), Vec::new(), eau(0.25));
    let relation = |propre: &[DomainAssignment],
                    a: Option<&[DomainAssignment]>,
                    b: Option<&[DomainAssignment]>| {
        l.presence_d_une_relation(noeud(propre), [a.map(noeud), b.map(noeud)])
    };
    assert_eq!(relation(&dehors, Some(&dedans), Some(&dedans)), 1.0);
    assert_eq!(relation(&dehors, Some(&dedans), Some(&dehors)), ESTOMPE);
    assert_eq!(relation(&dehors, Some(&dedans), None), 1.0, "un bout libre");
    assert_eq!(
        relation(&dedans, Some(&dehors), Some(&dehors)),
        1.0,
        "la sienne d'abord"
    );
    assert_eq!(
        relation(&peu, Some(&dedans), Some(&dedans)),
        dans_un_domaine(noeud(&peu), l_eau().as_ref())
    );
    assert_eq!(l.presence(noeud(&dehors)), ESTOMPE, "sa seule appartenance");
}

/// Un article, sa section, leurs textes, et un texte dehors : « q » porte déjà l'eau, à 0,3.
fn un_article() -> Store {
    let mut store = Store::new("article");
    let board = store.project.active_board_id.clone();
    let domaine = crate::types::Domain {
        id: "eau".into(),
        name: "Eau".into(),
        color: "#38bdf8".into(),
        icon: "EAU".into(),
        defini_a: 0,
    };
    store.try_add_domain(domaine).expect("un nom libre");
    let mut dans = |mut a: Annotation, m: Option<&str>, poids: Option<f64>| {
        let id = a.id().to_string();
        a.set_membrane_id(m.map(str::to_string));
        // Tel qu'un fichier le dit : la pose, elle, le rangerait d'après sa place.
        store.project.boards[0].annotations.push(a);
        if let Some(poids) = poids {
            (store.try_assign_domain_to_node(&board, &id, "eau", poids)).expect("assigné");
        }
    };
    let membrane = |id: &str| Annotation::membrane(id, 0.0, 0.0, 2000.0, 2000.0);
    let texte = |id: &str| Annotation::text(id, 100.0, 100.0, "La mer.");
    // La section d'abord : l'ordre du document ne dit pas qui contient qui.
    dans(membrane("section"), Some("article"), None);
    dans(membrane("article"), None, Some(1.0));
    dans(texte("p"), Some("section"), None);
    dans(texte("q"), Some("section"), Some(0.3));
    dans(texte("r"), Some("article"), None);
    dans(texte("dehors"), None, None);
    store
}

/// **🐞 544 : un domaine posé sur une membrane fait rester ce qu'elle contient**, sa section comprise.
/// Un texte qui le porte garde son propre poids ; ce qui est dehors pâlit. Avant, tout pâlissait : la
/// lentille ne lisait que ce que chaque nœud porte lui-même.
#[test]
fn bug_544_le_domaine_d_une_membrane_vaut_pour_ce_qu_elle_contient() {
    let mut store = un_article();
    store.set_domaine_regarde(Some("eau".into()));
    let presence = |store: &Store, id: &str| {
        let board = store.active_board().expect("un tableau");
        let a = board.annotations.iter().find(|a| a.id() == id);
        store.presence(a.expect("un nœud").regard())
    };
    for dedans in ["article", "section", "p", "r"] {
        assert_eq!(presence(&store, dedans), 1.0, "{dedans}");
    }
    let q = presence(&store, "q");
    assert!((q - (ESTOMPE + (1.0 - ESTOMPE) * 0.3)).abs() < 1e-6, "{q}");
    assert_eq!(presence(&store, "dehors"), ESTOMPE);

    // La section le porte à son tour : la plus proche l'emporte, dès que le document le dit.
    let board = store.project.active_board_id.clone();
    (store.try_assign_domain_to_node(&board, "section", "eau", 0.5)).expect("assigné");
    let p = presence(&store, "p");
    assert!((p - (ESTOMPE + (1.0 - ESTOMPE) * 0.5)).abs() < 1e-6, "{p}");
    assert_eq!(presence(&store, "r"), 1.0, "pas dans la section");
}

/// **L'écran et ce qu'une IA lit disent le même poids**, pour chaque nœud : deux lectures de la même
/// règle (DOM-6) finiraient par se contredire.
#[test]
fn bug_544_l_ecran_et_une_ia_lisent_le_meme_poids() {
    let mut store = un_article();
    store.set_domaine_regarde(Some("eau".into()));
    let board = store.active_board().expect("un tableau");
    let decrits = store.decrire_pour_un_agent(&board.id).expect("décrit");
    for a in &board.annotations {
        let dit = decrits.iter().find(|d| d.id == a.id()).expect("décrit");
        let poids = dit.poids_dans("eau").map_or(0.0, |(p, _)| p) as f32;
        let voulue = ESTOMPE + (1.0 - ESTOMPE) * poids;
        let vue = store.presence(a.regard());
        assert!((vue - voulue).abs() < 1e-6, "{} : {vue}, {voulue}", a.id());
    }
}
