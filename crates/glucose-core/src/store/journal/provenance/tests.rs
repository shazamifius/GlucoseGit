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
    suivre_l_ecriture(
        &mut p,
        &geste(None, Some(&eau)),
        Some(&Auteur::d_un_agent("proteo")),
        10,
    );
    let pluie = Annotation::text("a", 0.0, 0.0, "Eau et pluie");
    suivre_l_ecriture(&mut p, &geste(Some(&eau), Some(&pluie)), None, 20);
    suivre_l_ecriture(
        &mut p,
        &geste(Some(&pluie), Some(&eau)),
        Some(&Auteur::d_un_agent("proteo")),
        30,
    );
    let par = vec!["agent proteo".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "a"), Some((par.clone(), 30)));

    let deplacee = Annotation::text("a", 500.0, 500.0, "Eau");
    suivre_l_ecriture(
        &mut p,
        &geste(Some(&eau), Some(&deplacee)),
        Some(&Auteur::d_un_agent("rangeur")),
        40,
    );
    assert_eq!(de(&p, "a"), Some((par, 30)), "déplacer n'est pas écrire");

    suivre_l_ecriture(&mut p, &geste(Some(&deplacee), None), None, 50);
    suivre_l_ecriture(&mut p, &geste(None, Some(&pluie)), None, 60);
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
        Some(&Auteur::d_un_agent("claude-code")),
        10,
    );
    suivre_l_ecriture(&mut p, &geste(Some(&question), None), None, 20);
    suivre_l_ecriture(&mut p, &geste(None, Some(&question)), None, 30);
    let chef = vec!["agent claude-code".to_string()];
    assert_eq!(de(&p, "q"), Some((chef, 10)), "refaire n'est pas écrire");

    let reponse = Annotation::text("q", 0.0, 0.0, "Entrer dans une membrane ? Oui.");
    suivre_l_ecriture(&mut p, &geste(Some(&question), Some(&reponse)), None, 40);
    let deux = vec!["agent claude-code".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "q"), Some((deux, 40)), "l'écrire ensuite compte");
}

/// **Ranger dans un dossier n'est pas écrire** (🐞 225) : ses notes disaient « écrit par l'agent » qui
/// les avait rangées. Le vrai geste, son `Ctrl+Z`, puis des mots changés en chemin, qui comptent.
#[test]
fn bug_225_ranger_dans_un_dossier_garde_les_mains() {
    use crate::store::Store;
    use crate::types::CanvasFolder;
    let mut store = Store::new("ranger");
    let ici = store.project.active_board_id.clone();
    store.create_folder(&ici, CanvasFolder::new("", "Archive", ""));
    let porte = &store.active_board().expect("un tableau").folders[0];
    let (dossier, dedans) = (porte.id.clone(), porte.child_board_id.clone());
    let mut p = Provenances::new();
    let mut suivre = |store: &mut Store, qui: Option<&Auteur>, instant| {
        for t in store.journal.prendre_les_ecrits() {
            suivre_l_ecriture(&mut p, &t, qui, instant);
        }
        let mains = |tableau: &str| {
            let n = p.get(tableau).and_then(|b| b.get("a"));
            n.map(|n| (n.par.join(", "), n.le, n.retire.is_some()))
        };
        (mains(&ici), mains(&dedans))
    };
    let humain = Auteur::d_un_participant("marque", "Aigle Émeraude");
    let aigle = |retire| Some(("Aigle Émeraude".to_string(), 10, retire));

    store.add_annotation(&ici, Annotation::text("a", 0.0, 300.0, "Eau"));
    assert_eq!(suivre(&mut store, Some(&humain), 10), (aigle(false), None));
    let rangee = store.ranger_dans_un_dossier(&ici, &dossier, &["a"]);
    rangee.expect("rangée");
    assert_eq!(
        suivre(&mut store, Some(&Auteur::d_un_agent("rangeur")), 20),
        (aigle(true), aigle(false))
    );
    assert!(store.undo());
    assert_eq!(suivre(&mut store, None, 30), (aigle(false), aigle(true)));

    // Partie d'un tableau, arrivée sur l'autre avec d'autres mots : la main qui les écrit compte.
    let case = |board: &str, slot| Edit::Annotation {
        board: board.to_string(),
        slot,
    };
    let recrite = Transaction {
        edits: vec![
            case(
                "x",
                Slot::removed(0, Annotation::text("b", 0.0, 0.0, "Eau")),
            ),
            case(
                "y",
                Slot::inserted(0, Annotation::text("b", 0.0, 0.0, "Feu")),
            ),
        ],
    };
    let mut p = Provenances::new();
    let pose = Transaction {
        edits: vec![case(
            "x",
            Slot::inserted(0, Annotation::text("b", 0.0, 0.0, "Eau")),
        )],
    };
    suivre_l_ecriture(&mut p, &pose, Some(&humain), 10);
    suivre_l_ecriture(&mut p, &recrite, Some(&Auteur::d_un_agent("proteo")), 20);
    let b = &p["y"]["b"];
    assert_eq!((b.par.join(", "), b.le), ("agent proteo".to_string(), 20));
}

/// **Les autres mains se suivent à part, par ce qu'elles sont** (fiche 486) : un invité qui se nomme « humain » n'est pas
/// l'humain d'ici, son retour change l'instant, et déplacer n'est toujours pas écrire.
#[test]
fn script_disque_3_un_invite_nomme_humain_reste_un_autre() {
    let (eau, feu) = (
        Annotation::text("a", 0.0, 0.0, "Eau"),
        Annotation::text("a", 0.0, 0.0, "Feu"),
    );
    let mut p = Provenances::new();
    let mut ecrire = |avant: Option<&Annotation>, apres: &Annotation, qui: Option<&Auteur>, le| {
        suivre_l_ecriture(&mut p, &geste(avant, Some(apres)), qui, le);
        let n = p.values().find_map(|b| b.get("a")).expect("suivi");
        n.autres
            .iter()
            .map(|(a, le)| (a.id, *le))
            .collect::<Vec<_>>()
    };
    let invite = Auteur::d_un_participant("marque", HUMAIN);
    assert_eq!(ecrire(None, &eau, None, 10), [], "la main d'ici");
    assert_eq!(
        ecrire(Some(&eau), &feu, Some(&invite), 20),
        [(invite.id, 20)]
    );
    assert_eq!(ecrire(Some(&feu), &eau, None, 30), [(invite.id, 20)]);
    assert_eq!(
        ecrire(Some(&eau), &feu, Some(&invite), 40),
        [(invite.id, 40)]
    );
    let loin = Annotation::text("a", 500.0, 0.0, "Feu");
    assert_eq!(
        ecrire(Some(&feu), &loin, Some(&invite), 50),
        [(invite.id, 40)]
    );
}
