//! **Le panneau ne cache jamais quelqu'un qui peut lire** : seul, dans un partage ou sorti de lui, la porte des IA ouverte ou non, un
//! programme d'ici autorisé ou non.

use super::*;
use crate::agents::publique::{accords, lien as porte};
use crate::app::collaborer::reprise::tests::document_partage_par;
use crate::persist::disque::tests::dossier;
use crate::typography::{Face, Typography};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Partage {
    Jamais,
    Dedans,
    Invite,
    Quitte,
}

fn ouvrir_la_porte(app: &mut GlucoseApp) {
    app.lancement.agents.publique = Some(porte::lancer(
        "http://127.0.0.1:9",
        accords::Etat::neuf().expect("un secret"),
        dossier("qui-lit-732").join("porte.json"),
        crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})),
    ));
}

fn dans(etat: Partage) -> GlucoseApp {
    match etat {
        Partage::Jamais => neuve(),
        Partage::Dedans => administre(vec![]),
        Partage::Invite => partage(Code::neuf([7; 32]), &[]),
        Partage::Quitte => {
            let d = dossier("qui-lit-732-quitte");
            let (mut app, _, _) =
                document_partage_par(&d, lien::d_epreuve().0, Code::neuf([7; 32]));
            app.repondre_a_collaborer(QUITTER);
            app
        }
    }
}

#[test]
fn partager_732_le_panneau_ne_cache_aucun_lecteur() {
    let typo = Typography::new();
    for etat in [
        Partage::Jamais,
        Partage::Dedans,
        Partage::Invite,
        Partage::Quitte,
    ] {
        for (ia, accord) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut app = dans(etat);
            if ia {
                ouvrir_la_porte(&mut app);
            }
            if accord {
                let accords = &mut app.lancement.agents.accords;
                accords.insert("claude-code".into(), true);
            }
            let dit = app.dire_le_partage();
            let cas = format!(
                "{etat:?}, IA {ia}, accord {accord} : {} {}",
                dit.titre, dit.phrase
            );
            assert_eq!(dit.titre.contains("IA"), ia, "{cas}");
            let lignes = dit.groupes.iter().flat_map(|g| &g.lignes);
            let des_ia = lignes.filter(|l| l.mot == "Une IA").map(|l| &*l.phrase);
            let des_ia = des_ia.collect::<String>();
            let seul = matches!(etat, Partage::Jamais | Partage::Quitte);
            let programmes = match seul {
                true => dit.phrase.contains("à qui tu as dit oui"),
                false => des_ia.contains("ton oui") || des_ia.contains("est ouvert"),
            };
            assert_eq!(programmes, accord || (ia && !seul), "{cas} {des_ia}");
            if ia || etat != Partage::Jamais {
                let faux = ["Personne d'autre ne le voit", "Rien ne part", "Sauf"];
                let tout = format!("{} {}", dit.titre, dit.phrase);
                assert!(!faux.iter().any(|f| tout.contains(f)), "{cas}");
            }
            if etat == Partage::Quitte {
                assert!(!dit.phrase.contains("ne part plus"), "{cas}");
                let ils_voient = dit.groupes.iter().any(|g| g.nom.contains("Ils voient"));
                assert!(!ils_voient, "{cas}");
                assert!(mots(&dit).contains(&"Y revenir"), "{cas}");
            }
            let large = typo.measure_text(&dit.phrase, 12.5, Face::Regular).0;
            assert!(large <= 316.0, "{cas} : {large}");
            let large = typo.measure_text(&des_ia, 12.5, Face::Regular).0;
            assert!(large <= 278.0, "{des_ia} : {large}");
        }
    }
}

/// **Des Glucose sans nom, et une IA** : le titre dit les deux.
#[test]
fn partager_732_sans_nom_ne_cache_pas_l_ia() {
    let mut app = administre(vec![]);
    let cp = app.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("sa liste").anonymes = 1;
    ouvrir_la_porte(&mut app);
    assert_eq!(
        app.dire_le_partage().titre,
        "Quelqu'un et une IA y ont accès"
    );
}
