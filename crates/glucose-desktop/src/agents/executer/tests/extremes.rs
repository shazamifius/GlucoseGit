//! **Ce qu'une IA envoie n'est pas de confiance** : des nombres finis mais démesurés (1e300,
//! 1,7e308, le plus petit des positifs) en position et en taille. L'outil réussit ou refuse — il ne
//! panique pas, et il ne laisse jamais dans le document une boîte qui n'est pas finie : le
//! quadrillage, la mise en page et l'enregistrement la prendraient pour du vrai.

use super::{args, board};
use crate::app::GlucoseApp;

const EXTREMES: [&str; 8] = [
    "1e300",
    "-1e300",
    "1.7976931348623157e308",
    "-1.7976931348623157e308",
    "1e18",
    "1.7e38",
    "5e-324",
    "-0",
];

fn vide() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app
}

fn tout_est_fini(app: &GlucoseApp, apres: &str) -> usize {
    let b = board(app);
    let ids: Vec<String> = app
        .store
        .active_board()
        .map(|t| t.annotations.iter().map(|a| a.id().to_string()).collect())
        .unwrap_or_default();
    let n = ids.len();
    for id in ids {
        let r = app.store.boite_d_un_noeud(&b, &id).expect("le nœud");
        assert!(
            r.left.is_finite()
                && r.top.is_finite()
                && (r.left + r.width).is_finite()
                && (r.top + r.height).is_finite(),
            "boîte non finie ({r:?}) après {apres}"
        );
    }
    n
}

#[test]
fn des_nombres_demesures_ne_font_ni_paniquer_ni_entrer_une_boite_non_finie() {
    let (mut poses, mut refus) = (0, 0);
    // Une taille ordinaire en plus : sans elle, toutes les tailles extrêmes sont refusées.
    for x in EXTREMES {
        for l in EXTREMES.iter().copied().chain(["400"]) {
            for (outil, corps) in [
                (
                    "glucose_poser_texte",
                    format!(r#"{{"id":"t","texte":"a","x":{x},"y":{x},"largeur":{l}}}"#),
                ),
                (
                    "glucose_poser_membrane",
                    format!(
                        r#"{{"id":"m","titre":"M","x":{x},"y":{x},"largeur":{l},"hauteur":{l}}}"#
                    ),
                ),
            ] {
                let mut app = vide();
                // Posé, ou refusé avec la règle — jamais tenu pour absent en silence (fiche 409).
                if let Err(e) = app.executer_pour_un_agent(outil, &args(&corps)) {
                    let dit = e.contains("hors du monde") || e.contains("n'est pas une taille");
                    assert!(dit, "{corps} : refus sans sa règle : {e}");
                    refus += 1;
                }
                poses += tout_est_fini(&app, &corps);
                // Ce qu'un agent lit ensuite, et ce qu'il range, ne panique pas non plus.
                let _ =
                    app.executer_pour_un_agent("glucose_lire", &args(r#"{"niveau":"complet"}"#));
                let _ =
                    app.executer_pour_un_agent("glucose_disposer", &args(r#"{"ids":["t","m"]}"#));
                tout_est_fini(&app, &format!("{corps} puis lire et disposer"));
            }
        }
    }
    assert!(
        poses >= 4 && refus > 50,
        "{poses} nœuds posés, {refus} refus : l'épreuve tourne à vide"
    );
}
