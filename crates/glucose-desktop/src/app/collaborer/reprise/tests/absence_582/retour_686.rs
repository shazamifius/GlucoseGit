//! **Ce qu'un retour ne doit pas mêler** (fiche 686) : un autre document, une salle effacée, des codes changés, la réglette.

use super::annonce::{annonce, mener, on_voit, rouvert};
use super::*;

/// Un autre document s'ouvre pendant un retour, et il a sa salle : le numéro du premier ne vaut rien pour lui. Tant que sa salle n'a pas
/// tout donné, il n'y rentre pas.
#[test]
fn retour_686_un_autre_document_n_herite_pas_du_retour() {
    let d = dossier("retour-686-autre");
    let (_, base) = alice_s_absente(&d);
    let mut app = rouvert(&d, base.clone(), cinq_gestes);
    app.attendre_la_relecture();
    // Le partage d'avant s'arrête et le neuf part avant l'image suivante : c'est l'ordre d'une ouverture.
    app.le_partage_s_arrete_avec_son_document();
    app.reprendre_le_canevas_partage();
    let nom =
        (app.lancement.agents.partage.as_ref()).map_or_else(String::new, |cp| cp.salle.clone());
    let premier = cinq_gestes(&base).remove(0);
    let Envoi::Geste(geste) = premier.envoi else {
        panic!("un geste");
    };
    // La base et une lettre sur cinq ; la salle ne dit pas « à jour ».
    let (_salle, _) = la_salle_envoie(&mut app, (nom, base), vec![(premier.id, geste)]);
    for _ in 0..500 {
        app.suivre_le_canevas_partage();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(entree(&app), Some(Entree::Revient), "elle n'a pas tout dit");
}

/// Le canevas s'efface du relais pendant que le retour se joue : ce que la salle avait donné est posé avant qu'on en sorte. Personne ne
/// le redira.
#[test]
fn retour_686_une_salle_effacee_pose_d_abord_ce_qu_elle_a_donne() {
    let mut app = annonce(&dossier("retour-686-effacee"), cinq_gestes);
    app.lancement
        .agents
        .partage
        .as_mut()
        .expect("il revient")
        .a_tout_donne = true;
    app.une_nouvelle(lien::Nouvelle::Effacee);
    let debut = std::time::Instant::now();
    while app.lancement.agents.partage.is_some() {
        assert!(debut.elapsed().as_secs() < 60, "il n'en sort pas");
        app.suivre_le_canevas_partage();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    on_voit(&app, &["abs1", "abs2"]);
}

/// Changer les codes pendant un retour partirait dans la salle neuve sans ce que les autres ont fait : rien ne change, et cela se dit.
#[test]
fn retour_686_on_ne_change_pas_les_codes_avant_d_etre_revenu() {
    let mut app = annonce(&dossier("retour-686-codes"), cinq_gestes);
    let code = |app: &GlucoseApp| {
        let partage = app.lancement.agents.partage.as_ref();
        partage.and_then(|cp| cp.code.texte_ecrire())
    };
    let avant = code(&app);
    app.changer_les_codes();
    assert_eq!(entree(&app), Some(Entree::Revient));
    assert_eq!(code(&app), avant);
    mener(&mut app);
    on_voit(&app, &["abs1", "abs2"]);
}

/// La mémoire des textes poussés, relue sur son fil, attend que le retour se pose : sa copie ne l'avait pas, et l'effacerait.
#[test]
fn retour_686_les_textes_pousses_attendent_le_retour() {
    let mut app = annonce(&dossier("retour-686-poussees"), cinq_gestes);
    let (envoi, recu) = std::sync::mpsc::channel();
    envoi.send(Default::default()).expect("la file");
    app.disque.poussees_du_passe = Some(recu);
    app.recevoir_les_poussees();
    assert!(app.disque.poussees_du_passe.is_some(), "pas encore");
    mener(&mut app);
    app.recevoir_les_poussees();
    assert!(app.disque.poussees_du_passe.is_none(), "maintenant");
}

/// La réglette de la Time Machine compte chaque geste une fois, qu'il soit écrit avant le tour ou par lui.
#[test]
fn retour_686_la_reglette_compte_chaque_geste_une_fois() {
    let d = dossier("retour-686-reglette");
    let mut app = annonce(&d, cinq_gestes);
    let chez = |app: &mut GlucoseApp| {
        let e = app.disque.ecriture.as_mut().expect("un fichier");
        (e.gestes_ecrits(), e.prendre_les_gestes_ecrits())
    };
    let (avant, _) = chez(&mut app);
    noter(&mut app, "tot", "écrit au départ du tour");
    app.suivre_le_canevas_partage();
    app.consigner();
    // L'image a compté le mien pendant que le tour se jouait.
    let (_, mut comptes) = chez(&mut app);
    assert_eq!(comptes, 1, "le mien");
    mener(&mut app);
    let (apres, reste) = chez(&mut app);
    comptes += reste;
    assert_eq!(comptes, apres - avant);
}
