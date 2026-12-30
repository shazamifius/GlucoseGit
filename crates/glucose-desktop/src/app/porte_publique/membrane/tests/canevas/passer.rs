//! PASSER-1 (fiche 648) : une IA passe de la porte de cet appareil à celle du canevas, et ne perd l'ancienne qu'une fois la neuve
//! servie.

use super::ecran::{a_jour, a_l_ecran, demander_la_porte, echanger, fenetre, s_inscrire, toucher};
use super::*;
use crate::agents::publique::oauth::inscrire;
use crate::app::porte_publique::tests::RETOUR;
use crate::ui::question::Reponse as Touche;

/// L'identité que Claude reçoit à toute porte où il s'inscrit : elle ne tient que de ce qu'il y dit.
fn identite_de_claude() -> String {
    let retours = Json::Liste(vec![Json::from(RETOUR)]);
    let dit = Json::objet([
        ("client_name", Json::from("Claude")),
        ("redirect_uris", retours),
    ]);
    let inscrit = inscrire(&dit).expect("inscrit");
    let id = inscrit.get("client_id").and_then(Json::as_str);
    id.expect("une identité").into()
}

/// Claude tient de cet appareil la membrane « m » ; sa porte du canevas est ouverte par « Copier la nouvelle adresse ».
fn qui_passe(d: &Path) -> (Scene, String, String) {
    let mut s = a_jour(d);
    let client = identite_de_claude();
    let tenu = s.porte.app.document_tenu().expect("un numéro");
    let ou = (enclos::T.to_string(), "m".to_string());
    let chez = Chez::neuf(tenu, ou, Vec::new()).expect("du hasard");
    let a = Accord {
        client_id: client.clone(),
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        ..accord(Droits::Membrane(chez))
    };
    let guichet = Arc::clone(&s.porte.guichet);
    guichet.lock().expect("libre").etat.accords = vec![a];
    fenetre(&mut s);
    toucher(&mut s, "Faire passer Claude (claude.ai) par ce canevas…");
    let texte = &a_l_ecran(&s).texte;
    assert!(texte.ends_with("L'ancienne marche jusque-là."), "{texte}");
    toucher(&mut s, "Copier la nouvelle adresse");
    crate::interactions::question::tests::repondre(&mut s.porte.app, Touche::Annuler);
    s.jusqu_a("la porte s'ouvre", |s| s.tour() == Some(Tour::Ici));
    let porte = s.porte_du_canevas();
    (s, porte, client)
}

/// Combien d'IA tiennent encore leur accès de cet appareil.
fn sur_l_appareil(s: &Scene) -> usize {
    let etat = s.porte.app.etat_de_la_porte().expect("lisible");
    etat.accords.len()
}

/// **D'un bout à l'autre** : sa membrane est déjà choisie, l'ancienne clé vaut tant que la neuve n'a pas servi, puis plus.
#[test]
fn passer_648_l_ancien_acces_part_apres_le_neuf() {
    let d = dossier("passer-648");
    let (mut s, porte, client) = qui_passe(&d);
    assert_eq!(s_inscrire(&mut s, &porte), client);
    let demande = demander_la_porte(&mut s, &porte, &client);
    s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
    toucher(&mut s, "Autoriser dans « Missions »");
    let cle = echanger(&mut s, &porte, &client, demande);
    s.tourner();
    assert_eq!(sur_l_appareil(&s), 1, "elle n'a pas encore travaillé");
    assert_eq!(s.ecrit(&porte, &cle, " par le canevas"), 200.0);
    s.tourner();
    assert_eq!(sur_l_appareil(&s), 0);
    assert_eq!(s.ecrit(&porte, &cle, " encore"), 200.0);
}

/// **La même identité, branchée par quelqu'un d'autre**, ne retire rien ici : seule compte la demande que l'utilisateur a acceptée.
#[test]
fn passer_648_une_autre_du_meme_nom_ne_retire_rien() {
    let d = dossier("passer-648-autre");
    let (mut s, porte, client) = qui_passe(&d);
    let reglage = Reglage {
        client_id: client,
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        depuis: 1,
        membranes: vec![Permis {
            tableau: enclos::T.into(),
            membrane: "m".into(),
            ecrire: true,
        }],
    };
    let fait = s.registre().regler(&sha256(b"une-autre"), &reglage, &[]);
    fait.expect("une entrée").expect("gardée");
    s.jusqu_a("la porte la sert", |s| s.registre().en_route().is_empty());
    assert_eq!(s.ecrit(&porte, "une-autre", " par une autre"), 200.0);
    s.tourner();
    assert_eq!(sur_l_appareil(&s), 1);
}

/// **Un appel que Glucose refuse n'est pas du travail** : l'ancien accès attend un geste qui aboutit.
#[test]
fn passer_648_un_appel_refuse_ne_retire_rien() {
    let d = dossier("passer-648-refus");
    let (mut s, porte, client) = qui_passe(&d);
    let demande = demander_la_porte(&mut s, &porte, &client);
    s.jusqu_a("la question", |s| s.porte.app.ui.question.is_some());
    toucher(&mut s, "Autoriser dans « Missions »");
    let cle = echanger(&mut s, &porte, &client, demande);
    // Elle vise un nœud caché : pour elle, il n'existe pas.
    let vraie = std::mem::replace(&mut s.vise, "cache-0");
    s.ecrit(&porte, &cle, " raté");
    s.tourner();
    assert_eq!(sur_l_appareil(&s), 1);
    s.vise = vraie;
    s.ecrit(&porte, &cle, " réussi");
    s.tourner();
    assert_eq!(sur_l_appareil(&s), 0);
}

/// Une IA dont la membrane est dans un autre document n'a rien à faire passer ici.
#[test]
fn passer_648_celle_d_un_autre_document_ne_se_propose_pas() {
    let d = dossier("passer-648-ailleurs");
    let mut s = a_jour(&d);
    let boutons = |s: &mut Scene| {
        fenetre(s);
        let choix = &a_l_ecran(s).choix;
        choix
            .iter()
            .any(|(dit, _)| dit.starts_with("Faire passer Meta"))
    };
    assert!(boutons(&mut s));
    let ou = (enclos::T.to_string(), "m".to_string());
    let chez = Chez::neuf("un-autre".into(), ou, Vec::new()).expect("du hasard");
    let guichet = Arc::clone(&s.porte.guichet);
    guichet.lock().expect("libre").etat.accords = vec![accord(Droits::Membrane(chez))];
    assert!(!boutons(&mut s));
}
