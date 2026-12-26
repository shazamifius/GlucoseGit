//! MAIN-1 : une flèche qui suit ses nœuds reste à qui l'a posée (fiche 593).

use super::*;
use crate::store::journal::Bouts;
use crate::types::{ArrowPredicate, Point2D};

fn fleche() -> Annotation {
    let mut f = Annotation::arrow("f", 0.0, 0.0, 100.0, 50.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        text,
        waypoints,
        ..
    } = &mut f
    {
        *source_id = Some("a".into());
        *target_id = Some("b".into());
        *text = Some("réponse".into());
        *waypoints = vec![Point2D { x: 10.0, y: 5.0 }, Point2D { x: 20.0, y: 9.0 }];
    }
    f
}

/// Un geste de l'humain qui change cette flèche ainsi, et déplace ou non un de ses bouts : est-elle encore à l'agent ?
fn encore_a_l_agent(changer: impl FnOnce(&mut Annotation), bouge: Option<u32>) -> bool {
    let mut apres = fleche();
    changer(&mut apres);
    let bouts = Bouts {
        origine: true,
        cible: false,
    };
    let mut edits: Vec<Edit> = (bouge.iter())
        .map(|rang| Edit::Translation {
            board: "t".into(),
            delta: (5.0, 5.0),
            images: vec![],
            annotations: vec![],
            folders: vec![],
            bouts: vec![(*rang, bouts)],
        })
        .collect();
    edits.push(Edit::Annotation {
        board: "t".into(),
        slot: Slot::changed(3, fleche(), apres),
    });
    let mut des_agents = HashSet::from(["f".to_string()]);
    let repris = suivre_les_mains(&mut des_agents, &Transaction { edits }, false);
    assert_eq!(repris.is_empty(), des_agents.contains("f"));
    des_agents.contains("f")
}

fn plier(a: &mut Annotation) {
    if let Annotation::Arrow { waypoints, .. } = a {
        waypoints[0].x += 30.0;
    }
}

/// **Retournée par « Ranger », ou emportée par ses nœuds, elle reste à l'agent.**
#[test]
fn main_593_une_fleche_qui_suit_ses_noeuds_ne_change_pas_de_main() {
    assert!(encore_a_l_agent(retourner, None), "retournée");
    let toutes = |a: &mut Annotation| {
        retourner(a);
        plier(a);
    };
    assert!(encore_a_l_agent(toutes, Some(3)), "retournée et emportée");
    assert!(encore_a_l_agent(plier, Some(3)), "ses points ont suivi");
}

/// **La main qui la prend, elle, en fait un jugement** : un trait plié, un bout tiré ailleurs, un mot, une relation, même
/// pendant que ses nœuds bougent.
#[test]
fn main_593_la_main_qui_la_prend_en_fait_un_jugement() {
    assert!(!encore_a_l_agent(plier, None), "pliée");
    assert!(
        !encore_a_l_agent(plier, Some(2)),
        "une autre flèche a bougé"
    );
    let ailleurs = |a: &mut Annotation| {
        if let Annotation::Arrow { target_id, .. } = a {
            *target_id = Some("c".into());
        }
    };
    let mot = |a: &mut Annotation| {
        retourner(a);
        if let Annotation::Arrow { text, .. } = a {
            *text = Some("non".into());
        }
    };
    let relation = |a: &mut Annotation| {
        if let Annotation::Arrow { predicate, .. } = a {
            *predicate = Some(ArrowPredicate::ALL[0]);
        }
    };
    for bouge in [None, Some(3)] {
        assert!(!encore_a_l_agent(ailleurs, bouge), "un bout tiré ailleurs");
        assert!(!encore_a_l_agent(mot, bouge), "un mot changé");
        assert!(!encore_a_l_agent(relation, bouge), "une relation changée");
    }
}
