//! **Deux IA du même nom, sur deux ordinateurs d'un même canevas partagé** (fiche 559), donnent le même nom à un
//! nœud, au même moment : les deux textes restent, et chacune retrouve le sien.

use super::*;
use crate::agents::publique::accords::Chez;
use glucose_core::store::enclos::Acces;
use glucose_core::store::journal::Main;
use glucose_core::types::Annotation;

const META: &str = "Meta (meta.ai)";

/// L'accès que ce Glucose donne à Meta, sur la membrane « m ».
fn acces(g: &Dedans) -> Acces {
    let ou = (g.app.store.project.active_board_id.clone(), "m".to_string());
    let chez = Chez::neuf("un fichier".into(), ou, Vec::new()).expect("du hasard");
    Acces {
        signature: META.into(),
        ..chez.acces
    }
}

fn appeler(g: &mut Dedans, a: &Acces, outil: &str, arguments: &str) -> String {
    let arguments = Json::lire(arguments).expect("du JSON");
    let encore = |_: &GlucoseApp| Ok(a.clone());
    let fait = (g.app).signer_du_nom_de(META, |app| {
        app.executer_dans_un_enclos(a, &encore, outil, &arguments)
    });
    fait.expect(outil).ecrire()
}

/// Les textes de la membrane, triés : le nom vrai de chaque nœud, et ce qu'il dit.
fn dans_m(g: &Dedans) -> Vec<(String, String)> {
    let b = g.app.store.board(&g.app.store.project.active_board_id);
    let mut dits: Vec<(String, String)> = (b.expect("là").annotations.iter())
        .filter(|a| a.membrane_id() == Some("m"))
        .filter_map(|a| Some((a.id().to_string(), a.own_text()?)))
        .collect();
    dits.sort();
    dits
}

#[test]
fn acces_559_deux_ia_du_meme_nom_ne_se_marchent_pas_dessus() {
    let (mut alice, mut bob) = alice_et_bob("acces-559-deux-ia");
    let ici = alice.app.store.project.active_board_id.clone();
    let m = Annotation::membrane("m", 2000.0, 2000.0, 900.0, 900.0);
    alice.app.store.add_annotation(&ici, m);
    une_image(&mut alice);
    donner(&mut bob, 2, &partis(&alice));
    let (chez_alice, chez_bob) = (acces(&alice), acces(&bob));
    // Chacune pose « rapport » avant d'avoir reçu ce que fait l'autre.
    let dire = |ou: &str| format!(r#"{{"id":"rapport","texte":"Vu chez {ou}."}}"#);
    for (g, a, ou) in [
        (&mut alice, &chez_alice, "Alice"),
        (&mut bob, &chez_bob, "Bob"),
    ] {
        let dit = appeler(g, a, "glucose_poser_texte", &dire(ou));
        assert!(dit.starts_with(r#"{"id":"rapport""#), "{dit}");
        une_image(g);
    }
    let (d_alice, de_bob) = (partis(&alice), partis(&bob));
    // La salle range Alice d'abord ; chacun reçoit l'autre, et sa propre lettre numérotée.
    let ordre: Vec<_> = d_alice.into_iter().chain(de_bob).collect();
    donner(&mut alice, 3, &ordre);
    donner(&mut bob, 3, &ordre);
    let lus = dans_m(&alice);
    assert_eq!(lus, dans_m(&bob), "les deux documents sont les mêmes");
    let mut textes: Vec<&str> = lus.iter().map(|(_, t)| t.as_str()).collect();
    textes.sort_unstable();
    assert_eq!(textes, ["Vu chez Alice.", "Vu chez Bob."]);
    // Chacune relit le sien sous le nom qu'elle lui a donné.
    for (g, a, ou) in [
        (&mut alice, &chez_alice, "Alice"),
        (&mut bob, &chez_bob, "Bob"),
    ] {
        let lu = appeler(g, a, "glucose_lire", r#"{"ids":["rapport"]}"#);
        assert!(lu.contains(&format!("Vu chez {ou}.")), "{ou} : {lu}");
        assert_eq!(lu.matches("Vu chez").count(), 1, "{ou} : {lu}");
    }
}

/// Le nom qui signe n'est pas celui de l'utilisateur.
#[test]
fn acces_559_chacune_signe_ce_qu_elle_pose() {
    let (mut alice, _) = alice_et_bob("acces-559-signe");
    let ici = alice.app.store.project.active_board_id.clone();
    let m = Annotation::membrane("m", 2000.0, 2000.0, 900.0, 900.0);
    alice.app.store.add_annotation(&ici, m);
    une_image(&mut alice);
    partis(&alice);
    let a = acces(&alice);
    appeler(
        &mut alice,
        &a,
        "glucose_poser_texte",
        r#"{"texte":"Fait."}"#,
    );
    une_image(&mut alice);
    let mains: Vec<Main> = partis(&alice).into_iter().map(|(_, l)| l.main).collect();
    assert_eq!(mains, [Main::Agent(META.into())]);
}
