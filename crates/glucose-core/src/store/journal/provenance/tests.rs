//! MCP-AUTEUR — qui a écrit quoi, et quand (fiche 181).

use super::*;
use crate::store::journal::{Edit, Slot};
use crate::types::Annotation;

fn geste(avant: Option<&Annotation>, apres: Option<&Annotation>) -> Transaction {
    Transaction {
        edits: vec![Edit::Annotation {
            board: "b".to_string(),
            slot: Slot {
                index: 0,
                before: avant.cloned().map(Box::new),
                after: apres.cloned().map(Box::new),
            },
        }],
    }
}

fn de(p: &Provenances, id: &str) -> Option<(Vec<String>, i64)> {
    let n = p.get("b")?.get(id)?;
    Some((n.par.clone(), n.le))
}

/// **Écrire, c'est poser ou changer son texte** : chaque main une fois, la première d'abord, et
/// l'instant de la dernière fois ; le déplacer n'est pas l'écrire ; retiré puis revenu avec
/// les mêmes mots, il garde ses mains ; reposé avec d'autres, il repart de qui le pose.
#[test]
fn mcp_auteur_qui_a_ecrit_quoi_et_quand() {
    let mut p = Provenances::new();
    let eau = Annotation::text("a", 0.0, 0.0, "Eau");
    suivre_l_ecriture(&mut p, &geste(None, Some(&eau)), "agent proteo", 10);
    let pluie = Annotation::text("a", 0.0, 0.0, "Eau et pluie");
    suivre_l_ecriture(&mut p, &geste(Some(&eau), Some(&pluie)), HUMAIN, 20);
    suivre_l_ecriture(&mut p, &geste(Some(&pluie), Some(&eau)), "agent proteo", 30);
    let par = vec!["agent proteo".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "a"), Some((par.clone(), 30)));

    let deplacee = Annotation::text("a", 500.0, 500.0, "Eau");
    suivre_l_ecriture(
        &mut p,
        &geste(Some(&eau), Some(&deplacee)),
        "agent rangeur",
        40,
    );
    assert_eq!(de(&p, "a"), Some((par, 30)), "déplacer n'est pas écrire");

    suivre_l_ecriture(&mut p, &geste(Some(&deplacee), None), HUMAIN, 50);
    suivre_l_ecriture(&mut p, &geste(None, Some(&pluie)), HUMAIN, 60);
    let humain = vec![HUMAIN.to_string()];
    assert_eq!(de(&p, "a"), Some((humain, 60)), "reposé avec d'autres mots");
}

/// **Le reste du 🐞 49** : le 07/12, le chef pose une question ; un `Ctrl+Z` la retire, un
/// `Ctrl+Maj+Z` la remet — deux gestes de l'humain — et `glucose_lire` la disait écrite par
/// « humain » seul. Revenue avec ses mots, elle garde les mains qui les ont écrits, et leur heure ;
/// changée ensuite, elle compte la main qui la change.
#[test]
fn mcp_auteur_defaire_puis_refaire_n_est_pas_ecrire() {
    let mut p = Provenances::new();
    let question = Annotation::text("q", 0.0, 0.0, "Entrer dans une membrane ?");
    suivre_l_ecriture(
        &mut p,
        &geste(None, Some(&question)),
        "agent claude-code",
        10,
    );
    suivre_l_ecriture(&mut p, &geste(Some(&question), None), HUMAIN, 20);
    suivre_l_ecriture(&mut p, &geste(None, Some(&question)), HUMAIN, 30);
    let chef = vec!["agent claude-code".to_string()];
    assert_eq!(de(&p, "q"), Some((chef, 10)), "refaire n'est pas écrire");

    let reponse = Annotation::text("q", 0.0, 0.0, "Entrer dans une membrane ? Oui.");
    suivre_l_ecriture(&mut p, &geste(Some(&question), Some(&reponse)), HUMAIN, 40);
    let deux = vec!["agent claude-code".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "q"), Some((deux, 40)), "l'écrire ensuite compte");
}
