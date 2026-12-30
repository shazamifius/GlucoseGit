//! **Changer un passage d'un nœud sans le récrire** : ces mots-là, présents une seule fois, et rien d'autre.

use super::{Lien, Refus};
use crate::store::Store;
use crate::text_anchors::resolve_text_sel;
use crate::types::Annotation;

const DOC: &str = "# Les numéros\n- 451 : ouvert\n- 452 : ouvert, l'été\n";

/// Un document, et une flèche partie de « l'été », sa dernière ligne.
fn un_document() -> (Store, String) {
    let mut store = Store::new("passage");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("doc", 0.0, 0.0, DOC));
    store.add_annotation(&board, Annotation::text("autre", 900.0, 0.0, "ailleurs"));
    let lien = Lien {
        id: "f",
        source: "doc",
        cible: "autre",
        passage_source: Some("l'été"),
        ..Lien::default()
    };
    (store.geste_d_agent(|s| s.relier_pour_un_agent(&board, lien))).expect("relié");
    store.journal.clear();
    (store, board)
}

fn texte(store: &Store, board: &str, id: &str) -> String {
    let noeud = store.project.annotation(board, id).expect("le nœud");
    noeud.own_text().unwrap_or_default()
}

fn changer(s: &mut Store, board: &str, passage: &str, texte: &str) -> Result<(), Refus> {
    s.geste_d_agent(|s| s.remplacer_pour_un_agent(board, "doc", passage, texte))
}

/// Ce que la flèche désigne encore, dans le texte d'aujourd'hui.
fn designe(store: &Store, board: &str) -> Option<String> {
    let Annotation::Arrow {
        source_text_sel, ..
    } = store.project.annotation(board, "f")?
    else {
        return None;
    };
    let texte = texte(store, board, "doc");
    let plage = *resolve_text_sel(&texte, source_text_sel.as_ref()).first()?;
    Some(texte[plage.start..plage.end].to_string())
}

/// Plus long, plus court, vide, accentué : le reste ne bouge pas d'une lettre, la flèche tient, et un Ctrl+Z rend tout.
#[test]
fn passage_1_ces_mots_la_et_rien_d_autre_en_un_geste() {
    for (passage, neuf) in [
        ("451 : ouvert", "451 : réparé, et vu à l'écran"),
        ("- 451 : ouvert\n", ""),
        ("numéros", "№"),
        ("# Les", "# Tous les"),
    ] {
        let (mut store, board) = un_document();
        changer(&mut store, &board, passage, neuf).expect("changé");
        let attendu = DOC.replacen(passage, neuf, 1);
        assert_eq!(texte(&store, &board, "doc"), attendu);
        assert_eq!(designe(&store, &board).as_deref(), Some("l'été"), "{neuf}");
        assert_eq!(store.undo_depth(), 1, "un seul geste");
        assert!(store.undo());
        assert_eq!(texte(&store, &board, "doc"), DOC);
        assert_eq!(designe(&store, &board).as_deref(), Some("l'été"));
    }
}

/// Absent, répété — même à cheval sur lui-même —, vide, ou dans un nœud qui n'est pas là : rien ne s'écrit, et le refus dit pourquoi.
#[test]
fn passage_2_absent_ou_repete_rien_ne_s_ecrit() {
    let (mut store, board) = un_document();
    let refus = |s: &mut Store, p: &str| changer(s, &board, p, "x").expect_err(p).to_string();
    assert!(refus(&mut store, "453").contains("« 453 »"));
    assert!(refus(&mut store, "ouvert").contains("2 fois"));
    assert!(refus(&mut store, "OUVERT").contains("mot pour mot"));
    assert!(refus(&mut store, "").contains("mot pour mot"));
    store.ecrire_le_texte(&board, "autre", "aaa");
    let a_cheval = store.geste_d_agent(|s| s.remplacer_pour_un_agent(&board, "autre", "aa", "b"));
    let deux = Refus::PassageRepete {
        noeud: "autre".into(),
        fois: 2,
    };
    assert_eq!(a_cheval, Err(deux));
    assert_eq!(texte(&store, &board, "autre"), "aaa");
    let inconnu = store.geste_d_agent(|s| s.remplacer_pour_un_agent(&board, "zz", "a", "b"));
    assert!(inconnu.is_err_and(|e| e.to_string().contains("zz")));
    assert_eq!(texte(&store, &board, "doc"), DOC);
}

/// **Deux IA, un même nœud, lu avant qu'aucune n'écrive** : chacune change sa ligne, aucune n'efface l'autre.
#[test]
fn passage_3_deux_ia_changent_chacune_sa_ligne() {
    let (mut store, board) = un_document();
    changer(&mut store, &board, "451 : ouvert", "451 : réparé").expect("la première");
    changer(&mut store, &board, "452 : ouvert", "452 : en cours").expect("la seconde");
    assert_eq!(
        texte(&store, &board, "doc"),
        "# Les numéros\n- 451 : réparé\n- 452 : en cours, l'été\n"
    );
    let trop_tard = changer(&mut store, &board, "451 : ouvert", "451 : perdu");
    assert!(trop_tard.is_err(), "l'autre l'a changé depuis sa lecture");
}
