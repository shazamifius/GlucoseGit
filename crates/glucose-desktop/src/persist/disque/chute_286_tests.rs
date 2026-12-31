//! **🐞 286 — une faute de Glucose n'arrête plus le fil d'écriture** (fiches 545 § 10 et 548) : où qu'elle tombe, le fichier se
//! relit entier, rien n'y est double, rien n'y manque ; ce qui tombe toujours se dit, et « Enregistrer sous » rend tout.

use super::super::alleger_331_tests::{attendre, ranges, un_document};
use super::*;
use crate::persist::close::Apres;
use crate::persist::scribe::chute::{preparer, Lieu, NE_S_ECRIT_PAS};
use crate::persist::scribe::essais_au_bout;
use crate::ui::question::Reponse;
use std::time::{Duration, Instant};

const TOUJOURS: usize = usize::MAX;

/// Une autre version, sans rien de commun, prend la place de ce document ; rend ses octets.
fn un_autre_prend_sa_place(d: &Path, chemin: &Path) -> Vec<u8> {
    let la = d.join("eux");
    std::fs::create_dir_all(&la).unwrap();
    let mut autre = application(&la);
    noter(&mut autre, "leur", "venu d'ailleurs");
    autre.save_to(la.join("autre.glucose"));
    assert!(autre.fermer_le_document());
    std::fs::rename(la.join("autre.glucose"), chemin).unwrap();
    std::fs::read(chemin).unwrap()
}

/// `Ctrl+S`, et la réponse du scribe.
fn jalon(app: &mut GlucoseApp) -> Result<(), String> {
    let e = app.disque.ecriture.as_mut().expect("il s'écrit");
    e.jalon(&app.store.project, histoire::Genre::Enregistrement, "", 0)
}

fn toutes_les_photos_se_lisent(app: &GlucoseApp) {
    for i in app.store.project.toutes_les_images() {
        let cle = i.src.as_ref().expect("une photo");
        assert!(app.disque.objets.lire(cle).is_some(), "{cle}");
    }
}

/// **Une faute qui ne se répète pas ne se voit pas** : avant une écriture, au milieu, une fois faite, entre une photo et son
/// lien, au bout du tour. Rien ne se dit, tout est sur le disque dans l'ordre, une fois.
#[test]
fn chute_286_une_faute_passagere_ne_se_voit_pas() {
    use Lieu::{Apres, Avant, Lien, Milieu, Tour};
    let cas: [&[Lieu]; 6] = [
        &[Avant],
        &[Milieu],
        &[Apres],
        &[Lien],
        &[Tour],
        &[Avant, Milieu, Lien, Tour],
    ];
    for (i, lieux) in cas.into_iter().enumerate() {
        let (mut app, d, chemin) = nomme(&format!("chute-286-passe-{i}"));
        let (photo, _) = photo(&d, "photo.png", 24);
        let relache = e(&app).retenir();
        noter(&mut app, "un", "un");
        app.consigner();
        for ici in lieux {
            e(&app).faire_tomber(*ici, 1);
        }
        noter(&mut app, "deux", "deux");
        app.importer_des_fichiers(std::slice::from_ref(&photo));
        noter(&mut app, "trois", "trois");
        app.consigner();
        relache.send(()).unwrap();
        e(&app)
            .synchroniser()
            .unwrap_or_else(|e| panic!("{lieux:?} : {e}"));
        assert_eq!(e(&app).en_attente(), 0, "{lieux:?}");
        assert!(!app.un_changement_ne_s_ecrit_pas(), "{lieux:?}");
        let tout = ["avant", "un", "deux", "trois"];
        // Le fichier tel qu'il est, avant qu'une fermeture n'y remette quoi que ce soit.
        let copie = d.join("tue.glucose");
        std::fs::copy(&chemin, &copie).unwrap();
        std::fs::remove_file(&photo).unwrap();
        let relue = relu(&d, &copie, &tout, &format!("{lieux:?}"));
        toutes_les_photos_se_lisent(&relue);
        assert_eq!(relue.store.project.toutes_les_images().count(), 1);
        noter(&mut app, "apres", "après");
        assert!(app.fermer_le_document());
        let tout = ["avant", "un", "deux", "trois", "apres"];
        relu(&d, &chemin, &tout, &format!("{lieux:?}, puis un geste"));
    }
}

/// **Un changement qui tombe toujours** : rien de lui dans le fichier, les suivants derrière, le témoin et la question le
/// disent, et l'abri les a. « Enregistrer sous » écrit tout ce qu'on voit ; l'ancien fichier ne bouge plus.
#[test]
fn chute_286_ce_qui_tombe_toujours_se_dit_et_s_enregistre_ailleurs() {
    for ici in [Lieu::Avant, Lieu::Milieu, Lieu::Apres] {
        let (mut app, d, chemin) = nomme(&format!("chute-286-toujours-{ici:?}"));
        let (photo, _) = photo(&d, "photo.png", 24);
        app.importer_des_fichiers(std::slice::from_ref(&photo));
        app.consigner();
        e(&app).synchroniser().unwrap();
        let sain = std::fs::read(&chemin).unwrap();
        e(&app).faire_tomber(ici, TOUJOURS);
        noter(&mut app, "tombe", "ne s'écrit pas");
        noter(&mut app, "suivant", "derrière lui");
        app.consigner();
        let dit = e(&app).synchroniser().unwrap_err();
        assert!(dit.contains(NE_S_ECRIT_PAS), "{dit}");
        assert_eq!(
            std::fs::read(&chemin).unwrap(),
            sain,
            "{ici:?}, rien de lui"
        );
        assert_eq!(e(&app).en_attente(), 2, "{ici:?}");
        assert!(e(&app).a_l_abri(), "{ici:?}");
        app.suivre_le_canevas_partage();
        assert_eq!(app.ui.synchro, Some(Synchro::PasEcrit(2, true)));
        app.fermer_puis(Apres::Quitter);
        let (question, _) = app.ui.question.take().expect("la question vient");
        assert!(question.texte.contains("n'arrive pas à écrire"));
        let sous = d.join("sous.glucose");
        app.save_to(sous.clone());
        app.suivre_le_canevas_partage();
        assert_eq!(app.ui.synchro, None, "{ici:?}, de nouveau enregistré");
        noter(&mut app, "ensuite", "ensuite");
        assert!(app.fermer_le_document(), "{ici:?}");
        std::fs::remove_file(&photo).unwrap();
        let tout = ["avant", "tombe", "suivant", "ensuite"];
        let relue = relu(&d, &sous, &tout, "ailleurs, tout y est");
        toutes_les_photos_se_lisent(&relue);
        assert_eq!(std::fs::read(&chemin).unwrap(), sain, "l'ancien, intact");
    }
}

/// La faute passée, ce qu'elle retenait part à la première demande, sans attendre la fin du repos.
#[test]
fn chute_286_la_faute_passee_tout_part_a_la_demande() {
    let (mut app, d, chemin) = nomme("chute-286-passee");
    e(&app).faire_tomber(Lieu::Milieu, TOUJOURS);
    noter(&mut app, "tombe", "ne s'écrit pas");
    app.consigner();
    // Assez de demandes pour que le repos dure des dizaines de secondes.
    for _ in 0..6 {
        assert!(e(&app).synchroniser().is_err());
    }
    e(&app).faire_tomber(Lieu::Milieu, 0);
    noter(&mut app, "suivant", "derrière lui");
    app.consigner();
    e(&app).synchroniser().expect("tout part");
    assert!(!app.un_changement_ne_s_ecrit_pas());
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "tombe", "suivant"], "dans l'ordre");
}

/// **Une faute qui revient toujours n'occupe pas la machine** : entre deux essais, un repos, que les gestes ne lèvent pas.
#[test]
fn chute_286_entre_deux_essais_il_se_repose() {
    let (mut app, _d, chemin) = nomme("chute-286-repos");
    e(&app).faire_tomber(Lieu::Milieu, TOUJOURS);
    noter(&mut app, "tombe", "ne s'écrit pas");
    app.consigner();
    for _ in 0..4 {
        assert!(e(&app).synchroniser().is_err());
    }
    let avant = essais_au_bout(&chemin);
    for i in 0..20 {
        noter(&mut app, &format!("n{i}"), "un geste");
        app.consigner();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        essais_au_bout(&chemin),
        avant,
        "aucun essai pendant le repos"
    );
}

/// **Le bout du tour tombe toujours** : tous ceux qui attendaient ont leur réponse, tout de suite, et elle est honnête. Un
/// travail long aussi.
#[test]
fn chute_286_qui_attend_a_sa_reponse() {
    let (mut app, d, chemin) = nomme("chute-286-reponses");
    e(&app).faire_tomber(Lieu::Tour, TOUJOURS);
    noter(&mut app, "tombe", "attend");
    app.consigner();
    let debut = Instant::now();
    let dit = e(&app).synchroniser().unwrap_err();
    assert!(dit.contains(NE_S_ECRIT_PAS), "{dit}");
    assert!(jalon(&mut app).is_err(), "enregistrer");
    assert!(
        app.disque.ecriture.as_mut().unwrap().histoire().is_none(),
        "les textes"
    );
    assert!(
        app.un_changement_ne_s_ecrit_pas(),
        "il lui faut un autre nom"
    );
    assert!(debut.elapsed() < Duration::from_secs(4), "sans attente");
    e(&app).faire_tomber(Lieu::Tour, 0);
    e(&app).synchroniser().expect("la faute passée, tout part");
    e(&app).faire_tomber(Lieu::AvantLeNom, 1);
    app.alleger_le_fichier();
    attendre(&mut app);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "tombe"], "rien n'y manque");
}

/// **Une photo qui tombe toujours n'arrête personne** : elle se dit, et le texte posé après elle est écrit.
#[test]
fn chute_286_une_photo_qui_tombe_n_arrete_personne() {
    let (mut app, d, chemin) = nomme("chute-286-photo");
    let (photo, _) = photo(&d, "photo.png", 24);
    e(&app).faire_tomber(Lieu::Lien, TOUJOURS);
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    noter(&mut app, "suivant", "derrière elle");
    app.consigner();
    let histoire = app.disque.ecriture.as_mut().unwrap().histoire();
    assert!(histoire.is_some(), "les textes passent");
    // Ils ne l'attendent plus (🐞 562) : son tour vient après eux.
    e(&app).synchroniser().unwrap();
    let dit = e(&app).prendre_l_erreur().unwrap_or_default();
    assert!(dit.contains("image non incorporée"), "{dit}");
    e(&app).faire_tomber(Lieu::Lien, 0);
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "suivant"], "rien d'à moitié");
}

/// **Ce qu'on voit ne s'écrit pas non plus** : « Enregistrer sous » échoue et le dit, l'écran garde tout ; ce qui le faisait
/// tomber annulé, il s'écrit, une seule fois.
#[test]
fn chute_286_ce_qu_on_voit_tombe_aussi_puis_s_annule() {
    let (mut app, d, chemin) = nomme("chute-286-base");
    let sain = std::fs::read(&chemin).unwrap();
    e(&app).faire_tomber(Lieu::Avant, TOUJOURS);
    noter(&mut app, "garde", "à garder");
    noter(&mut app, "fautif", "ne s'écrit pas");
    preparer(Lieu::Base, TOUJOURS);
    let sous = d.join("sous.glucose");
    app.save_to(sous.clone());
    assert!(!sous.exists(), "rien à moitié");
    assert_eq!(std::fs::read(&chemin).unwrap(), sain, "l'ancien, intact");
    assert_eq!(textes(&app), ["avant", "garde", "fautif"], "l'écran a tout");
    app.suivre_le_canevas_partage();
    assert!(app.ui.synchro.is_some(), "et ne se dit pas enregistré");
    noter(&mut app, "depuis", "écrit depuis");
    app.consigner();
    app.store.undo();
    app.store.undo();
    preparer(Lieu::Base, 0);
    app.save_to(sous.clone());
    noter(&mut app, "ensuite", "ensuite");
    assert!(app.fermer_le_document());
    relu(&d, &sous, &["avant", "garde", "ensuite"], "ce qu'on voyait");
}

/// Le même, sans rien demander : le brouillon qui naît enfin part de ce qu'on voit, chaque geste une seule fois.
#[test]
fn chute_286_un_brouillon_tombe_nait_de_ce_qu_on_voit() {
    let d = dossier("chute-286-brouillon");
    let mut app = application(&d);
    preparer(Lieu::Base, TOUJOURS);
    noter(&mut app, "garde", "à garder");
    noter(&mut app, "fautif", "ne s'écrit pas");
    app.consigner();
    assert!(app.disque.ecriture.is_none());
    app.store.undo();
    app.consigner();
    preparer(Lieu::Base, 0);
    noter(&mut app, "depuis", "écrit depuis");
    app.consigner();
    noter(&mut app, "ensuite", "ensuite");
    app.consigner();
    e(&app).synchroniser().unwrap();
    let copie = d.join("tue.glucose");
    std::fs::copy(&e(&app).chemin, &copie).unwrap();
    relu(
        &d,
        &copie,
        &["garde", "depuis", "ensuite"],
        "une fois chacun",
    );
}

/// **Une poussée ratée, et le retour en arrière qui tombe à son tour** : il reste dû. Ce que la poussée a pu perdre se récrit,
/// au lieu de passer pour écrit à la poussée suivante.
#[test]
fn chute_286_un_retour_tombe_reste_du() {
    let (mut app, d, chemin) = nomme("chute-286-retour");
    e(&app).pousser_au_plus(Some(0));
    e(&app).faire_tomber(Lieu::Retour, TOUJOURS);
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(e(&app).en_attente() > 0);
    let avant = essais_au_bout(&chemin);
    e(&app).pousser_au_plus(None);
    e(&app).faire_tomber(Lieu::Retour, 0);
    e(&app).synchroniser().expect("tout part");
    assert_eq!(essais_au_bout(&chemin), avant + 1, "récrit");
    assert!(app.fermer_le_document());
    relu(&d, &chemin, &["avant", "refuse"], "une fois");
}

/// **Tombé pendant que le fichier se remplace**, juste avant le renommage, juste après, en le relisant : il le reprend, entier,
/// l'ancien ou le neuf ; aucun voisin ne traîne ; les photos se lisent, et un geste de plus s'écrit.
#[test]
fn chute_286_autour_du_remplacement() {
    use Lieu::{ApresLeNom, AvantLeNom, Relu};
    let cas: [&[Lieu]; 5] = [
        &[AvantLeNom],
        &[ApresLeNom],
        &[Relu],
        &[AvantLeNom, Relu],
        &[ApresLeNom, Relu],
    ];
    for (i, lieux) in cas.into_iter().enumerate() {
        let d = dossier(&format!("chute-286-remplace-{i}"));
        let (mut app, chemin, (cle, octets)) = un_document(&d, "lourd.glucose");
        let original = std::fs::read(&chemin).unwrap();
        for ici in lieux {
            e(&app).faire_tomber(*ici, 1);
        }
        let relache = e(&app).retenir();
        app.alleger_le_fichier();
        noter(&mut app, "pendant", "tapé pendant");
        app.consigner();
        relache.send(()).unwrap();
        attendre(&mut app);
        assert_eq!(e(&app).en_attente(), 0, "{lieux:?}");
        assert_eq!(ranges(&d), vec![original.clone()], "{lieux:?}, rangé");
        let voisins = std::fs::read_dir(&d).unwrap().flatten();
        let voisins = voisins.filter(|f| f.path().is_file()).count();
        assert_eq!(voisins, 1, "{lieux:?}, aucun voisin ne traîne");
        let lue = app.disque.objets.lire(&cle);
        assert_eq!(lue.as_deref(), Some(&octets[..]), "{lieux:?}");
        noter(&mut app, "apres", "écrit après");
        app.consigner();
        e(&app).synchroniser().unwrap();
        let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
        assert_eq!((o.fin_ignoree, o.geste_en_echec), (0, None), "{lieux:?}");
        assert!(o.abimees.is_empty(), "{lieux:?}");
        assert!(app.fermer_le_document());
        let relue = rouvrir(&d, &chemin);
        assert_eq!(relue.store.project, app.store.project, "{lieux:?}");
        assert_eq!(relue.disque.objets.lire(&cle).as_deref(), Some(&octets[..]));
    }
}

/// **Le croisement avec le 281** : tombé pendant le remplacement, et un autre programme prend le nom au même moment. Rien ne
/// s'écrit chez lui ; il se dit ; « Enregistrer sous » emporte la nôtre, tout ce qui attendait compris.
#[test]
fn chute_286_un_autre_prend_le_nom_pendant_la_chute() {
    for ici in [Lieu::AvantLeNom, Lieu::ApresLeNom] {
        let d = dossier(&format!("chute-286-pris-{ici:?}"));
        let (mut app, chemin, (cle, octets)) = un_document(&d, "lourd.glucose");
        e(&app).faire_tomber(ici, 1);
        e(&app).faire_tomber(Lieu::Relu, TOUJOURS);
        app.alleger_le_fichier();
        assert!(e(&app).synchroniser().is_err(), "{ici:?}, pas repris");
        let leur = un_autre_prend_sa_place(&d, &chemin);
        e(&app).faire_tomber(Lieu::Relu, 0);
        // Rien n'attend encore : seul le nom dit que ce fichier n'est plus le nôtre.
        let histoire = app.disque.ecriture.as_mut().unwrap().histoire();
        assert!(histoire.is_none(), "relue par son nom, celle d'un autre");
        noter(&mut app, "apres", "écrit après");
        app.consigner();
        let dit = e(&app).synchroniser().unwrap_err();
        assert!(dit.contains("un autre programme"), "{ici:?} : {dit}");
        assert!(app.son_nom_est_pris(), "{ici:?}");
        assert_eq!(app.disque.objets.lire(&cle).as_deref(), Some(&octets[..]));
        assert_eq!(std::fs::read(&chemin).unwrap(), leur, "la leur, intacte");
        let sous = d.join("sous.glucose");
        app.save_to(sous.clone());
        app.suivre_l_allegement();
        assert!(!app.son_nom_est_pris(), "{ici:?}");
        noter(&mut app, "ensuite", "ensuite");
        assert!(app.fermer_le_document(), "{ici:?}");
        assert_eq!(std::fs::read(&chemin).unwrap(), leur, "la leur, encore");
        let relue = rouvrir(&d, &sous);
        assert_eq!(relue.store.project, app.store.project, "{ici:?}");
        assert!(textes(&relue).contains(&"apres".to_string()));
        assert_eq!(relue.disque.objets.lire(&cle).as_deref(), Some(&octets[..]));
    }
}

/// **Un texte en cours de frappe confié pendant un allègement** s'accroche au neuf : Glucose tué net, il revient.
#[test]
fn chute_286_la_frappe_suit_le_fichier_allege() {
    let d = dossier("chute-286-frappe");
    let (mut app, chemin, _) = un_document(&d, "lourd.glucose");
    let relache = e(&app).retenir();
    app.start_text_edit("t11".into(), "une idée".into());
    let taper = crate::interactions::text_edit::keys::Command::Insert(" que je tape".into());
    app.apply_text_command(taper, false);
    app.consigner();
    app.alleger_le_fichier();
    relache.send(()).unwrap();
    attendre(&mut app);
    std::mem::forget(app); // Tué net : rien ne se ferme, et le verrou reste à ce programme.
    let copie = d.join("tue.glucose");
    std::fs::copy(&chemin, &copie).unwrap();
    let ou = |c: &Path| crate::persist::scribe::chemin_de_saisie(&d.join("brouillons"), c);
    std::fs::copy(ou(&chemin), ou(&copie)).unwrap();
    let relue = rouvrir(&d, &copie);
    let tape = relue.editing_session.as_ref().map(|s| s.buffer.clone());
    assert!(
        tape.is_some_and(|t| t.contains("que je tape")),
        "elle revient"
    );
}

/// La frappe qui tombe ne retient pas le document, et se dit ; la croix part sans question.
#[test]
fn chute_286_la_frappe_qui_tombe_se_dit() {
    let (mut app, d, chemin) = nomme("chute-286-frappe-tombe");
    e(&app).faire_tomber(Lieu::Frappe, TOUJOURS);
    app.start_text_edit("avant".into(), "écrit avant".into());
    let taper = crate::interactions::text_edit::keys::Command::Insert(" encore".into());
    app.apply_text_command(taper, false);
    app.consigner();
    jalon(&mut app).expect("le document est écrit");
    let dit = e(&app).prendre_l_erreur().unwrap_or_default();
    assert!(dit.contains("ce que tu tapes"), "{dit}");
    app.fermer_puis(Apres::Quitter);
    assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
    relu(&d, &chemin, &["avant"], "le document est entier");
}

/// **Se mettre à l'abri tombe aussi**, pour les textes comme pour une photo : le scribe vit, ne promet pas l'abri, et écrit tout
/// quand le disque accepte.
#[test]
fn chute_286_l_abri_tombe_et_rien_ne_se_promet() {
    let (mut app, d, chemin) = nomme("chute-286-abri");
    let (photo, _) = photo(&d, "photo.png", 24);
    e(&app).laisser_la_place(Some(0));
    e(&app).faire_tomber(Lieu::Abri, TOUJOURS);
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.consigner();
    noter(&mut app, "refuse", "refusé");
    app.consigner();
    assert!(e(&app).synchroniser().is_err());
    assert!(!e(&app).a_l_abri());
    e(&app).laisser_la_place(None);
    e(&app).synchroniser().expect("le scribe vit");
    assert!(app.fermer_le_document());
    std::fs::remove_file(&photo).unwrap();
    let relue = relu(&d, &chemin, &["avant", "refuse"], "tout y est");
    toutes_les_photos_se_lisent(&relue);
}

/// Le document a changé de nom, et la frappe qui devait le suivre tombe : il a changé de nom quand même, et s'écrit là.
#[test]
fn chute_286_changer_de_nom_ne_depend_pas_de_la_frappe() {
    let (mut app, d, chemin) = nomme("chute-286-nom");
    e(&app).faire_tomber(Lieu::Ailleurs, 1);
    let sous = d.join("sous.glucose");
    app.save_to(sous.clone());
    assert_eq!(e(&app).chemin, sous);
    noter(&mut app, "ensuite", "ensuite");
    assert!(app.fermer_le_document());
    relu(&d, &sous, &["avant", "ensuite"], "sous son nouveau nom");
    relu(&d, &chemin, &["avant"], "l'ancien");
}

/// La réponse « Enregistrer sous » de la question, choisie : tout part ailleurs, et la fenêtre se ferme.
#[test]
fn chute_286_la_question_mene_a_un_autre_fichier() {
    let (mut app, d, _) = nomme("chute-286-question");
    e(&app).faire_tomber(Lieu::Avant, TOUJOURS);
    noter(&mut app, "tombe", "ne s'écrit pas");
    app.fermer_puis(Apres::Quitter);
    let sous = d.join("sous.glucose");
    crate::dialogue::epreuve::choisir(Some(vec![sous]));
    app.repondre_a_la_question(Some(Reponse::Oui));
    app.suivre_les_fichiers_choisis();
    assert!(app.ui.fermer_la_fenetre);
    relu(
        &d,
        &d.join("sous.glucose"),
        &["avant", "tombe"],
        "tout y est",
    );
}
