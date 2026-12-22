//! MCP-MINIMISEE-1 (🐞 231) : ce qu'une minimisée porte a sa place dans son dedans, et ne se compare qu'à lui.

use super::super::place::Maison;
use super::super::{Lien, Sorte};
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

const M: Rect = Rect {
    left: 0.0,
    top: 0.0,
    width: 600.0,
    height: 400.0,
};

fn texte(id: &str, x: f64, y: f64, membrane: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, x, y, "un mot");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(300.0), Some(100.0));
    }
    t.set_membrane_id(membrane.map(str::to_string));
    t
}

/// « m » (600 × 400) porte « pres » et « loin » ; « voisin » est dans le monde, juste où « loin » a sa place vraie.
fn tableau(mode: MembraneMode) -> (Store, String) {
    let mut store = Store::new("cadres");
    let b = store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", M.left, M.top, M.width, M.height);
    if let Annotation::Membrane { mode: le_sien, .. } = &mut m {
        *le_sien = mode;
    }
    let noeuds = [
        m,
        texte("pres", 60.0, 60.0, Some("m")),
        texte("loin", 3_000.0, 2_000.0, Some("m")),
        texte("voisin", 3_050.0, 2_050.0, None),
    ];
    // Les membranes nommées sont celles-là : posés un à un, la géométrie les redonnerait.
    let tableau = store.project.boards.iter_mut().find(|t| t.id == b);
    tableau.expect("le tableau").annotations.extend(noeuds);
    (store, b)
}

fn boite(store: &Store, b: &str, id: &str) -> Rect {
    store.boite_d_un_noeud(b, id).expect("le nœud")
}

fn membrane_de(store: &Store, b: &str, id: &str) -> Option<String> {
    let a = store.project.annotation(b, id).expect("le nœud");
    a.membrane_id().map(str::to_string)
}

/// Une IA l'apprend de la membrane qui tasse son contenu, et d'elle seule.
#[test]
fn bug_231_une_ia_sait_quelle_membrane_tasse_son_contenu() {
    let dites = |store: &Store, b: &str| -> Vec<String> {
        let decrits = store.decrire_pour_un_agent(b).expect("le tableau");
        (decrits.into_iter().filter(|d| d.minimisee))
            .inspect(|d| assert_eq!(d.sorte, Sorte::Membrane))
            .map(|d| d.id)
            .collect()
    };
    let (mut store, b) = tableau(MembraneMode::Minimized);
    assert_eq!(dites(&store, &b), ["m"]);
    // Entré dedans, l'humain la voit en grand ; ce qu'une IA lit du document ne change pas.
    store.focus = Some("m".into());
    assert_eq!(dites(&store, &b), ["m"]);
    // Assez large pour ce qu'elle porte, elle ne tasse rien.
    store.update_annotation(&b, "loin", |a| a.translate(-2_940.0, -1_800.0));
    assert!(dites(&store, &b).is_empty());
    let (store, b) = tableau(MembraneMode::Stretched);
    assert!(dites(&store, &b).is_empty());
}

/// Une minimisée bien rangée est un tableau propre ; étirée, les mêmes places sont un désordre.
#[test]
fn bug_231_verifier_juge_chaque_cadre_a_part() {
    let (mut store, b) = tableau(MembraneMode::Minimized);
    let constat = store.verifier_le_tableau(&b).expect("le tableau");
    assert!(constat.est_propre(), "{constat:?}");
    // Dans le dedans, deux nœuds l'un sur l'autre se voient toujours.
    store.update_annotation(&b, "pres", |a| a.translate(2_960.0, 1_960.0));
    let constat = store.verifier_le_tableau(&b).expect("le tableau");
    assert_eq!(constat.chevauchements, [("pres".into(), "loin".into())]);
    let (store, b) = tableau(MembraneMode::Stretched);
    let constat = store.verifier_le_tableau(&b).expect("le tableau");
    assert_eq!(constat.chevauchements, [("loin".into(), "voisin".into())]);
    assert_eq!(constat.appartenances.len(), 1, "« loin » est dehors");
}

/// Une flèche du monde vers le dedans va où l'œil voit son bout : elle ne traverse pas ce qui est à sa place vraie.
#[test]
fn bug_231_une_fleche_va_au_bout_que_l_on_voit() {
    let (mut store, b) = tableau(MembraneMode::Minimized);
    store.add_annotation(&b, texte("depart", 3_050.0, 0.0, None));
    let lien = Lien {
        id: "f",
        source: "depart",
        cible: "loin",
        passage_source: None,
        passage_cible: None,
        relation: None,
        texte: None,
    };
    store.relier_pour_un_agent(&b, lien).expect("la flèche");
    let traces = store.traces_juges(&b).expect("les tracés");
    let arrivee = traces[0].1.last().expect("un bout");
    assert!(
        arrivee.0 <= M.right() && arrivee.1 <= M.bottom(),
        "{arrivee:?}"
    );
    let constat = store.verifier_le_tableau(&b).expect("le tableau");
    assert!(constat.traversees.is_empty(), "{constat:?}");
}

/// Dans le monde, la place vraie d'un nœud tassé est libre ; dans la minimisée, elle est prise, et la membrane ne grandit
/// pas pour ce qu'on y pose.
#[test]
fn bug_231_une_place_se_cherche_dans_son_cadre() {
    let (mut store, b) = tableau(MembraneMode::Minimized);
    let loin = boite(&store, &b, "loin");
    let coin = Rect::new(loin.left - 100.0, loin.top - 60.0, 120.0, 80.0);
    let monde = store.place_libre(&b, coin, Maison::OuIlTombe, &["neuf"]);
    let monde = monde.expect("une place");
    assert_eq!((monde.x, monde.y), (coin.left, coin.top));
    let dedans = store.place_libre(&b, coin, Maison::Dite("m"), &["neuf"]);
    let dedans = dedans.expect("une place");
    assert!(dedans.libre);
    assert!(!Rect::new(dedans.x, dedans.y, 120.0, 80.0).overlaps(loin));
    store
        .agrandir_la_membrane_pour(&b, "m", loin)
        .expect("la membrane");
    assert_eq!(boite(&store, &b, "m"), M);
    assert_eq!(store.cadre_tenu(&b, "m", M).expect("un cadre"), M);
    // À droite de tout ce que l'œil voit dans le monde : « voisin », même si « loin » a sa place vraie bien après lui.
    store.update_annotation(&b, "loin", |a| a.translate(5_000.0, 0.0));
    let (x, _) = store.place_pour_un_agent(&b, None).expect("une place");
    assert_eq!(x, boite(&store, &b, "voisin").right() + super::super::ECART);
}

/// Déplacé dans le dedans, un nœud y reste, et la place dite est celle qu'une lecture rendra.
#[test]
fn bug_231_deplacer_dans_le_dedans_y_reste() {
    let (mut store, b) = tableau(MembraneMode::Minimized);
    let p = store.deplacer_pour_un_agent(&b, "loin", (3_100.0, 1_500.0));
    let p = p.expect("déplacé");
    assert_eq!((p.x, p.y, p.libre), (3_100.0, 1_500.0, true));
    assert_eq!(membrane_de(&store, &b, "loin").as_deref(), Some("m"));
    // Du monde vers la boîte de la minimisée : il y tombe, et sa place se dit dans le dedans.
    let p = store.deplacer_pour_un_agent(&b, "voisin", (250.0, 250.0));
    let p = p.expect("déplacé");
    let la = boite(&store, &b, "voisin");
    assert_eq!((p.x, p.y), (la.left, la.top));
}

/// Lâché là où l'on voit un autre nœud de la minimisée, il se pose à côté de lui, pas dessus : la boîte de la membrane est
/// libre dans le monde, son dedans non (vu au pilote, sur une copie de son document).
#[test]
fn bug_231_tombe_dans_une_minimisee_il_ne_couvre_personne() {
    let (mut store, b) = tableau(MembraneMode::Minimized);
    let mut petit = texte("petit", -500.0, 0.0, None);
    if let Annotation::Text { width, height, .. } = &mut petit {
        (*width, *height) = (Some(40.0), Some(20.0));
    }
    store.add_annotation(&b, petit);
    let cadres = store.cadres(&b).expect("les cadres");
    let vu = cadres.vue_de(None, "loin", boite(&store, &b, "loin"));
    let la = (
        vu.left + vu.width / 2.0 - 20.0,
        vu.top + vu.height / 2.0 - 10.0,
    );
    let p = store.deplacer_pour_un_agent(&b, "petit", la);
    let p = p.expect("déplacé");
    assert_eq!(membrane_de(&store, &b, "petit").as_deref(), Some("m"));
    let la = boite(&store, &b, "petit");
    assert_eq!((p.x, p.y, p.libre), (la.left, la.top, true));
    assert!(!la.overlaps(boite(&store, &b, "loin")), "{la:?}");
    let constat = store.verifier_le_tableau(&b).expect("le tableau");
    assert!(constat.chevauchements.is_empty(), "{constat:?}");
}
