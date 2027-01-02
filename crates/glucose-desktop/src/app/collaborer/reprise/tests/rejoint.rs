//! **🐞 263 — un canevas qu'on vient de rejoindre ne s'oublie pas** : Glucose tué aussitôt, le
//! lancement suivant y revient, avec ce qu'on y tapait.

use super::*;
use crate::app::collaborer::rejoindre::CODE_GARDE;
use crate::app::collaborer::revenir::UNE_AUTRE_SALLE;
use crate::app::collaborer::{Corps, REJOINDRE};
use crate::interactions::text_edit::keys::Command;
use crate::persist::close::Ensuite;
use crate::ui::question::Suite;

/// Glucose, son travail d'avant rangé sous un nom, qui a donné le code d'une salle et attend sa base ; et cette base.
fn attend_la_base(d: &Path) -> (GlucoseApp, glucose_core::types::Project) {
    let mut app = lancer(d);
    noter(&mut app, "c1", "le document d'avant");
    app.save_to(d.join("avant.glucose"));
    image_suivante(&mut app);
    let code = Code::neuf([8; 32]);
    let boite = crate::agents::Boite::nouvelle(Arc::new(|| {}));
    let lien = lien::lancer(
        MORTE,
        code.clone(),
        0,
        boite,
        Default::default(),
        Default::default(),
    );
    app.adopter_un_document_vierge();
    let objets = Arc::clone(&app.disque.objets);
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("c0c", "Carla", 1);
    app.lancement.agents.partage = Some(CanevasPartage::neuf(
        lien,
        code,
        qui,
        Entree::AttendLaBase,
        objets,
    ));
    let mut salle = glucose_core::store::Store::new("salle");
    let t = salle.project.active_board_id.clone();
    let texte = glucose_core::types::Annotation::text("s1", 0.0, 0.0, "dans la salle");
    salle.add_annotation(&t, texte);
    (app, salle.project.clone())
}

/// Le même, qui vient d'y entrer.
fn entre(d: &Path) -> GlucoseApp {
    let (mut app, base) = attend_la_base(d);
    app.entrer_par_la_base(3, "base".into(), base);
    app
}

/// 🐞 279 — **ce qu'on écrit en attendant la salle ne cède pas sa place à la base** : dans un brouillon que le disque prend, il se
/// range d'abord ; dans un brouillon qu'il refuse ensuite, la question vient, et tout est encore là.
#[test]
fn naissance_279_la_base_d_une_salle_ne_remplace_pas_ce_qu_on_ecrit() {
    for refuse in [false, true] {
        let d = dossier(&format!("naissance-279-salle-{refuse}"));
        let (mut app, base) = attend_la_base(&d);
        noter(&mut app, "un", "un");
        app.consigner();
        let brouillon = app.disque.ecriture.as_ref().expect("un brouillon");
        assert!(brouillon.synchroniser().is_ok());
        if refuse {
            brouillon.laisser_la_place(Some(0));
        }
        noter(&mut app, "deux", "deux");
        app.entrer_par_la_base(3, "base".into(), base);
        let demande = matches!(&app.ui.question, Some((_, Suite::Laisser(_))));
        assert_eq!(demande, refuse, "rien d'autre ne demande");
        assert_eq!(texte_de(&app, "s1"), None);
        if !refuse {
            let range = app.disque.documents.join("un.glucose");
            drop(app);
            app = crate::persist::disque::tests::rouvrir(&d, &range);
        }
        assert_eq!(texte_de(&app, "un").as_deref(), Some("un"));
        assert_eq!(texte_de(&app, "deux").as_deref(), Some("deux"));
    }
}

pub(super) fn texte_de(app: &GlucoseApp, id: &str) -> Option<String> {
    let p = &app.store.project;
    (p.annotation(&p.active_board_id, id)).and_then(glucose_core::types::Annotation::own_text)
}

/// Rien d'écrit, tué : le canevas rejoint se rouvre, et revient dans sa salle.
#[test]
fn rejoint_263_tue_sans_rien_ecrire_il_se_rouvre_dans_sa_salle() {
    let d = dossier("canevas-rejoint-tue");
    drop(entre(&d));
    let relance = relancer(&d);
    assert_eq!(texte_de(&relance, "s1").as_deref(), Some("dans la salle"));
    assert_eq!(entree(&relance), Some(Entree::Revient));
}

/// Un mot tapé, pas validé, tué à l'image suivante : il est encore là, et la salle aussi.
#[test]
fn rejoint_263_le_mot_tape_juste_avant_revient_avec_la_salle() {
    let d = dossier("canevas-rejoint-mot");
    let mut app = entre(&d);
    noter(&mut app, "m1", "");
    app.start_text_edit("m1".into(), String::new());
    app.apply_text_command(Command::Insert("un mot".into()), false);
    image_suivante(&mut app);
    drop(app);
    let relance = relancer(&d);
    let tape = (relance.editing_session.as_ref()).map(|s| (s.ann_id.as_str(), s.buffer.as_str()));
    assert_eq!(tape, Some(("m1", "un mot")));
    assert_eq!(entree(&relance), Some(Entree::Revient));
}

/// Le document rangé d'office par [`quitter`], et ce qu'il laisse ouvert.
fn quitter(app: &mut GlucoseApp, d: &Path) -> PathBuf {
    app.disque.documents = d.join("documents");
    let avant = d.join("avant.glucose");
    app.laisser_puis(Ensuite::Ouvrir(avant.clone()));
    assert!(app.ui.question.is_none(), "rien ne se demande");
    assert_eq!(app.project_path.as_deref(), Some(avant.as_path()));
    let ranges = std::fs::read_dir(d.join("documents")).unwrap();
    let range = ranges.flatten().next().expect("rangé").path();
    assert!(
        souvenir(d, &range).is_some_and(|s| s.dedans),
        "son code le suit"
    );
    range
}

/// **Rien écrit, rien demandé** (fiche 530) : le quitter pour un autre document le range, son code
/// avec lui, au bureau comme au téléphone — même quand un autre y a écrit entre-temps, et même
/// après une relance. Il ne passe jamais devant le document qu'on a ouvert.
#[test]
fn rejoint_530_le_quitter_sans_y_avoir_ecrit_le_range_sans_question() {
    for telephone in [false, true] {
        let d = dossier(&format!("canevas-rejoint-range-{telephone}"));
        let mut app = entre(&d);
        app.ui.documents_ranges = telephone;
        let geste = geste_de_bob(&app.store.project, "b0b-1");
        let main = Main::Participant {
            marque: "b0b".into(),
            nom: "Bob".into(),
        };
        let (n, id) = (4, "b0b-1".into());
        app.store.recevoir(Arrivee { n, id, main, geste });
        let version = app.store.version;
        app.suivre_le_canevas_partage();
        assert_ne!(app.store.version, version, "Bob a écrit");
        assert!(!app.is_dirty(), "le geste d'un autre n'est pas le mien");
        drop(app);
        let mut app = relancer(&d);
        assert!(!app.is_dirty(), "rouvert, rien n'y est d'ici");
        app.ui.documents_ranges = telephone;
        let range = quitter(&mut app, &d);
        drop(app);
        let mut relance = relancer(&d);
        let avant = d.join("avant.glucose");
        assert_eq!(relance.project_path.as_deref(), Some(avant.as_path()));
        relance.laisser_puis(Ensuite::Ouvrir(range));
        drop(relance);
        assert_eq!(entree(&relancer(&d)), Some(Entree::Revient), "sa salle");
    }
}

/// Fermer Glucose non plus ne demande rien, et le lancement suivant y revient.
#[test]
fn rejoint_530_fermer_glucose_sans_y_avoir_ecrit_ne_demande_rien() {
    let d = dossier("canevas-rejoint-ferme");
    let mut app = entre(&d);
    app.fermer_puis(crate::persist::close::Apres::Quitter);
    assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
    drop(app);
    assert_eq!(entree(&relancer(&d)), Some(Entree::Revient));
}

/// **Fermé sans réseau après y avoir écrit, la liste le dit** : rien d'autre ne le dira, la question n'existe plus. Ce qu'on n'a pas
/// touché n'attend personne. Et Glucose tué, qui ne sait pas, ne laisse pas croire que tout est parti.
#[test]
fn rejoint_743_la_liste_dit_ce_que_les_autres_n_ont_pas() {
    use super::super::attend::pas_tout_envoyes;
    use crate::persist::recents::{PAS_ENVOYE, PAS_SUR};
    for (cas, attendu) in [
        ("ecrit", Some(PAS_ENVOYE)),
        ("lu", None),
        ("tue", Some(PAS_SUR)),
    ] {
        let d = dossier(&format!("canevas-rejoint-liste-{cas}"));
        let mut app = entre(&d);
        if cas != "lu" {
            noter(&mut app, "m1", "un mot");
            app.suivre_le_canevas_partage();
        }
        if cas == "tue" {
            let la = d.join("partage.glucose");
            app.save_to(la.clone());
            app.suivre_le_canevas_partage();
            drop(app);
            let dit = pas_tout_envoyes(&d.join(FICHIER));
            assert_eq!(dit.get(&la).copied(), attendu, "{cas}");
            continue;
        }
        let range = quitter(&mut app, &d);
        app.choisir_un_document();
        let Some((_, Suite::Palette(etat))) = &app.ui.question else {
            panic!("la liste");
        };
        let lui = etat.documents.iter().find(|d| d.chemin == range);
        assert_eq!(lui.map(|d| d.pas_envoye), Some(attendu), "{cas}");
    }
}

/// **Le jour de la mise à jour, la liste se tait** : un partage que la 57 a fermé, ou qu'elle a récrit après nous, ne dit rien. Elle
/// posait la question en fermant.
#[test]
fn rejoint_743_un_souvenir_d_avant_ne_dit_rien() {
    use super::super::attend::pas_tout_envoyes;
    use crate::persist::recents::{PAS_ENVOYE, PAS_SUR};
    let d = dossier("canevas-rejoint-57");
    let fichier = d.join(FICHIER);
    // Les clés qu'une 57 écrit en fermant ; les deux derniers sont de cette version.
    let de_la_57 = r#""code":"c","retenu":4,"dedans":true,"salle":"s","par_champ":true,"sans_blocs":true,"intact":false,"trace":"","absences":[]"#;
    let lignes = [
        ("/57", String::new()),
        ("/tue", r#","ouvert":true"#.to_string()),
        ("/ferme", r#","ouvert":false,"attendaient":2"#.to_string()),
    ];
    let lignes = lignes.map(|(doc, plus)| format!("\"{doc}\":{{{de_la_57}{plus}}}"));
    std::fs::write(&fichier, format!("{{{}}}", lignes.join(","))).unwrap();
    let dit = pas_tout_envoyes(&fichier);
    let de = |doc: &str| dit.get(Path::new(doc)).copied();
    assert_eq!(
        (de("/57"), de("/tue"), de("/ferme")),
        (None, Some(PAS_SUR), Some(PAS_ENVOYE))
    );
}

/// **Jeté ou quitté, il ne promet plus rien** : jeté, il n'est plus dans la liste, et qui prend son nom n'hérite pas de sa marque ;
/// repris, il la retrouve ; quitté, rien n'y partira plus.
#[test]
fn rejoint_743_jete_ou_quitte_la_liste_se_tait() {
    use super::super::attend::pas_tout_envoyes;
    use crate::persist::documents::jeter::REPRENDRE;
    use crate::persist::recents::PAS_ENVOYE;
    let d = dossier("canevas-rejoint-jete-743");
    let mut app = entre(&d);
    noter(&mut app, "m1", "un mot");
    app.suivre_le_canevas_partage();
    let range = quitter(&mut app, &d);
    let dit = || pas_tout_envoyes(&d.join(FICHIER)).get(&range).copied();
    assert_eq!(dit(), Some(PAS_ENVOYE), "fermé");
    app.jeter_le_document(&range);
    if !crate::plateforme::corbeille::tests::la_corbeille_a_refuse(&range) {
        assert_eq!(dit(), None, "jeté");
        app.repondre_a_la_question(Some(REPRENDRE));
        assert!(range.exists());
        assert_eq!(dit(), Some(PAS_ENVOYE), "repris");
    }
    let s = souvenir(&d, &range).expect("son partage");
    let quitte = Souvenir { dedans: false, ..s };
    let nom = range.display().to_string();
    retenir(&d.join(FICHIER), &nom, Some(&quitte)).unwrap();
    assert_eq!(dit(), None, "quitté");
}

/// **Rouvert sans réseau, puis refermé** : on sait ce qu'on savait, tant que rien ne s'y est écrit.
#[test]
fn rejoint_743_rouvert_loin_de_la_salle_on_ne_promet_que_ce_qu_on_sait() {
    use super::super::attend::pas_tout_envoyes;
    for ecrit in [false, true] {
        let d = dossier(&format!("canevas-rejoint-loin-{ecrit}"));
        let mut app = entre(&d);
        let range = quitter(&mut app, &d);
        drop(app);
        let mut app = relancer(&d);
        app.laisser_puis(Ensuite::Ouvrir(range.clone()));
        app.reprendre_le_canevas_partage();
        assert_eq!(entree(&app), Some(Entree::Revient), "la prémisse");
        if ecrit {
            noter(&mut app, "m2", "écrit loin d'eux");
            image_suivante(&mut app);
        }
        app.laisser_puis(Ensuite::Ouvrir(d.join("avant.glucose")));
        let dit = pas_tout_envoyes(&d.join(FICHIER)).get(&range).copied();
        let attendu = ecrit.then_some(crate::persist::recents::PAS_SUR);
        assert_eq!(dit, attendu, "écrit : {ecrit}");
    }
}

/// **Un canevas rejoint encore vide n'est pas un travail vide** : lui seul sait revenir dans sa salle.
#[test]
fn rejoint_743_un_canevas_vide_garde_sa_salle() {
    let d = dossier("canevas-rejoint-vide");
    let (mut app, mut base) = attend_la_base(&d);
    base.boards[0].annotations.clear();
    app.entrer_par_la_base(3, "base".into(), base);
    app.fermer_puis(crate::persist::close::Apres::Quitter);
    assert!(app.ui.question.is_none() && app.ui.fermer_la_fenetre);
    drop(app);
    assert_eq!(entree(&relancer(&d)), Some(Entree::Revient));
}

/// Un mot écrit d'ici que la salle n'a pas ne se demande pas non plus : il se range avec son code, et part au retour.
#[test]
fn rejoint_743_un_mot_ecrit_le_range_avec_sa_salle() {
    let d = dossier("canevas-rejoint-ecrit");
    let mut app = entre(&d);
    noter(&mut app, "m1", "un mot");
    app.suivre_le_canevas_partage();
    let range = quitter(&mut app, &d);
    app.laisser_puis(Ensuite::Ouvrir(range));
    drop(app);
    let revenu = relancer(&d);
    assert_eq!(texte_de(&revenu, "m1").as_deref(), Some("un mot"));
    assert_eq!(entree(&revenu), Some(Entree::Revient));
}

/// **🐞 269 — un nom donné pendant que des lettres attendent les garde, et la salle avec elles** :
/// au bureau comme au téléphone, relié à une salle muette ou tout juste relancé. Ce qui attend est
/// dans le fichier ; la borne ne monte pas, donc le retour dans la salle les y portera.
#[test]
fn rejoint_269_un_nom_donne_hors_ligne_garde_la_salle_et_ce_qui_attend() {
    for (relance, telephone) in [(false, false), (false, true), (true, false), (true, true)] {
        let d = dossier(&format!("canevas-269-{relance}-{telephone}"));
        let mut app = entre(&d);
        let code = code_en_cours(&app).expect("dans la salle");
        noter(&mut app, "m1", "une lettre qui attend");
        app.suivre_le_canevas_partage();
        image_suivante(&mut app);
        if relance {
            drop(app);
            app = relancer(&d);
        }
        app.disque.documents = d.join("documents");
        let chemin = match telephone {
            true => {
                assert!(app.ranger_dans_les_documents());
                app.project_path.clone().expect("rangé")
            }
            false => {
                app.save_to(d.join("nomme.glucose"));
                d.join("nomme.glucose")
            }
        };
        image_suivante(&mut app);
        drop(app);
        let s = souvenir(&d, &chemin).expect("la salle suit le nom");
        assert!(s.dedans && s.retenu <= 3, "la borne n'a pas monté : {s:?}");
        let revenu = relancer(&d);
        assert_eq!(revenu.project_path.as_deref(), Some(chemin.as_path()));
        assert_eq!(entree(&revenu), Some(Entree::Revient));
        assert_eq!(code_en_cours(&revenu), Some(code), "la même salle");
        let attend = texte_de(&revenu, "m1");
        assert_eq!(attend.as_deref(), Some("une lettre qui attend"));
    }
}

/// Un canevas rejoint, écrit, rangé sous le nom qu'il avait chez l'autre comme au téléphone, puis quitté.
fn range_puis_quitte(d: &Path) -> (GlucoseApp, PathBuf) {
    let mut app = entre(d);
    app.ui.documents_ranges = true;
    app.disque.documents = d.join("documents");
    noter(&mut app, "m1", "un mot");
    app.laisser_puis(Ensuite::Ouvrir(d.join("avant.glucose")));
    let range = d.join("documents").join("salle.glucose");
    assert!(souvenir(d, &range).is_some_and(|s| s.dedans));
    (app, range)
}

/// 🐞 269 — **renommé fermé, un document garde sa salle**, et l'ancien nom n'en a plus.
#[test]
fn rejoint_269_renommer_un_document_ferme_garde_sa_salle() {
    let d = dossier("canevas-269-ferme");
    let (mut app, range) = range_puis_quitte(&d);
    app.renommer_le_document(&range, "Chez Bob");
    let cible = d.join("documents").join("Chez Bob.glucose");
    assert!(souvenir(&d, &cible).is_some_and(|s| s.dedans));
    assert_eq!(souvenir(&d, &range), None);
}

/// 🐞 270 — **un nom libéré n'emmène personne dans la salle de l'ancien** : supprimé ou renommé,
/// il se redonne au document suivant, qui n'est partagé avec personne. Le souvenir est d'une
/// version d'avant, sans trace : lui seul irait encore demander la salle.
#[test]
fn rejoint_270_un_nom_repris_n_entre_pas_dans_la_salle_de_l_ancien() {
    for supprime in [true, false] {
        let d = dossier(&format!("canevas-270-{supprime}"));
        let (mut app, range) = range_puis_quitte(&d);
        sans_trace(&d, &range);
        match supprime {
            true => app.jeter_le_document(&range),
            // Effacé par une autre application : rien ne nous l'a dit.
            false => std::fs::remove_file(&range).unwrap(),
        }
        app.ui.question = None;
        app.adopter_un_document_vierge();
        noter(&mut app, "p1", "rien qu'à moi");
        app.store.project.name = "salle".into();
        assert!(app.ranger_dans_les_documents());
        assert_eq!(app.project_path.as_deref(), Some(range.as_path()));
        image_suivante(&mut app);
        drop(app);
        let relance = relancer(&d);
        assert_eq!(texte_de(&relance, "p1").as_deref(), Some("rien qu'à moi"));
        assert_eq!(entree(&relance), None, "partagé avec personne");
    }
}

/// **Un document jeté retrouve sa salle s'il revient** (jeter_732), même sous un autre nom ; tant qu'il est jeté, rien ne la donne à
/// qui prend son nom.
#[test]
fn jeter_732_repris_il_retrouve_sa_salle() {
    let d = dossier("canevas-jete-732");
    let (mut app, range) = range_puis_quitte(&d);
    app.jeter_le_document(&range);
    if crate::plateforme::corbeille::tests::la_corbeille_a_refuse(&range) {
        return assert!(
            souvenir(&d, &range).is_some_and(|s| s.dedans),
            "sa salle aussi"
        );
    }
    assert_eq!(souvenir(&d, &range), None);
    std::fs::write(&range, "un autre").unwrap();
    app.repondre_a_la_question(Some(crate::persist::documents::jeter::REPRENDRE));
    let place = range.with_file_name("salle 2.glucose");
    assert!(place.exists());
    app.open_from(place.clone());
    assert!(souvenir(&d, &place).is_some_and(|s| s.dedans));
}

/// Un document privé, écrit et fermé : son fichier.
pub(super) fn un_document_prive(d: &Path) -> PathBuf {
    let ailleurs = d.join("ailleurs");
    std::fs::create_dir_all(&ailleurs).unwrap();
    let mut app = application(&ailleurs);
    noter(&mut app, "p1", "rien qu'à moi");
    let prive = d.join("prive.glucose");
    app.save_to(prive.clone());
    image_suivante(&mut app);
    prive
}

/// Il n'est dans aucune salle, et rien n'en part ; Glucose le dit.
fn reste_prive(app: &mut GlucoseApp) {
    assert_eq!(texte_de(app, "p1").as_deref(), Some("rien qu'à moi"));
    assert_eq!(entree(app), None, "aucun fil vers la salle");
    assert!(app.store.partage.is_none());
    assert!(app.store.prendre_les_sortants().is_empty(), "rien ne part");
    let (question, _) = app.ui.question.as_ref().expect("Glucose le dit");
    assert!(question.texte.contains(PAS_LE_MEME), "{}", question.texte);
    let boutons: Vec<&str> = question.choix.iter().map(|(b, _)| b.as_str()).collect();
    let attendus = ["Rejoindre…", UNE_AUTRE_SALLE];
    assert_eq!(boutons[..2], attendus, "une seconde salle se dit");
    assert_eq!(
        crate::ui::question::reponse_en_evidence(question),
        Some(REJOINDRE),
        "Entrée n'en ouvre pas une"
    );
}

/// 🐞 354 — **« Rejoindre » connaît déjà le code** : une copie du fichier d'un autre appareil a pris la place de celui-ci. Sans
/// ce souvenir, « Partager ce canevas » reste le premier.
#[test]
fn rejoint_354_le_canevas_d_avant_se_rejoint_d_une_touche() {
    let d = dossier("canevas-354");
    let (app, range) = range_puis_quitte(&d);
    drop(app);
    let ancien = code_garde(&d, &range.display().to_string());
    std::fs::copy(un_document_prive(&d), &range).unwrap();
    let mut app = lancer(&d);
    app.open_from(range);
    app.reprendre_le_canevas_partage();
    reste_prive(&mut app);
    app.demander_le_code();
    let (question, _) = app.ui.question.as_ref().expect("la question du code");
    let champ = question.champ.as_ref().expect("un champ");
    assert_eq!(Some(champ.texte.clone()), ancien);
    assert!(question.texte.contains(CODE_GARDE), "{}", question.texte);
    app.ui.question = None;
    app.adopter_un_document_vierge();
    assert_eq!(app.seul().1[0].0, "Partager ce document");
}

/// 🐞 270 — **remplacé depuis l'explorateur, un autre document n'entre pas** : ni au lancement, ni
/// par « Partager », qui ouvre une salle neuve. Le vrai remis à sa place retrouve la sienne.
#[test]
fn rejoint_270_un_fichier_remplace_n_entre_pas_et_le_vrai_revient() {
    let d = dossier("canevas-270-remplace");
    let (app, range) = range_puis_quitte(&d);
    drop(app);
    let vrai = d.join("le-vrai.glucose");
    std::fs::rename(&range, &vrai).unwrap();
    std::fs::copy(un_document_prive(&d), &range).unwrap();

    let mut app = lancer(&d);
    app.open_from(range.clone());
    app.reprendre_le_canevas_partage();
    reste_prive(&mut app);
    app.ui.question = None;
    let ancien = code_garde(&d, &format!("{}{DE_COTE}", range.display()));
    app.partager_ce_canevas();
    assert_eq!(entree(&app), Some(Entree::Partage), "une salle neuve");
    let neuf = app.code_du_partage();
    assert!(neuf.is_some() && neuf != ancien, "pas l'ancienne");
    drop(app);

    std::fs::rename(&vrai, &range).unwrap();
    let mut app = lancer(&d);
    app.open_from(range.clone());
    app.reprendre_le_canevas_partage();
    assert_eq!(texte_de(&app, "m1").as_deref(), Some("un mot"));
    assert_ne!(app.code_du_partage(), neuf, "pas la salle de l'autre");
}

/// 🐞 270 — **une vieille copie remise à la main n'entre pas** : la salle croirait effacé ici tout
/// ce que cette copie n'a pas encore.
#[test]
fn rejoint_270_une_copie_plus_vieille_n_entre_pas() {
    let d = dossier("canevas-270-vieille");
    let (mut app, chemin, _) = document_partage(&d);
    image_suivante(&mut app);
    let vieille = d.join("vieille");
    app.disque
        .ecriture
        .as_ref()
        .unwrap()
        .synchroniser()
        .unwrap();
    std::fs::copy(&chemin, &vieille).unwrap();
    arrive(&mut app, 2, "b0b-1");
    image_suivante(&mut app);
    assert!(fermer(&mut app));
    drop(app);
    let neuve = d.join("neuve");
    std::fs::rename(&chemin, &neuve).unwrap();
    std::fs::rename(&vieille, &chemin).unwrap();
    assert_eq!(entree(&relancer(&d)), None, "elle s'arrête avant la borne");
    std::fs::rename(&neuve, &chemin).unwrap();
    assert_eq!(entree(&relancer(&d)), Some(Entree::Revient), "la vraie");
}

/// Son souvenir, tel qu'une version d'avant l'écrivait.
fn sans_trace(d: &Path, document: &Path) {
    let (fichier, document) = (d.join(FICHIER), document.display().to_string());
    let mut s = lire(&fichier, &document).expect("son souvenir");
    s.trace = None;
    retenir(&fichier, &document, Some(&s)).unwrap();
}

fn code_garde(d: &Path, document: &str) -> Option<String> {
    lire(&d.join(FICHIER), document).map(|s| s.code)
}

/// 🐞 270 — **un souvenir d'une version d'avant n'a pas de trace** : le contenu décide, avant que
/// rien ne parte. Le document de la salle y revient seul ; un autre, sous son nom, n'entre pas,
/// même si la salle est vide et qu'il pourrait la remplir.
#[test]
fn rejoint_270_sans_trace_le_contenu_decide() {
    let mut salle = glucose_core::store::Store::new("salle");
    let t = salle.project.active_board_id.clone();
    // « m1 » là où `noter` le pose.
    let noeuds = [
        ("s1", 0.0, "dans la salle"),
        ("m1", 10.0, "un mot"),
        ("s2", 0.0, "depuis"),
    ];
    for (id, x, texte) in noeuds {
        let texte = glucose_core::types::Annotation::text(id, x, 20.0, texte);
        salle.add_annotation(&t, texte);
    }
    for (prive, vide) in [(false, false), (true, false), (true, true)] {
        let d = dossier(&format!("canevas-270-avant-{prive}-{vide}"));
        let (app, range) = range_puis_quitte(&d);
        drop(app);
        sans_trace(&d, &range);
        if prive {
            std::fs::copy(un_document_prive(&d), &range).unwrap();
        }
        let mut app = lancer(&d);
        app.open_from(range);
        app.reprendre_le_canevas_partage();
        assert_eq!(entree(&app), Some(Entree::Revient), "elle demande la salle");
        if !vide {
            let base = Corps::Base(Box::new(salle.project.clone()));
            app.recueillir(3, "base".into(), Main::Humain, base);
        }
        app.revenir_quand_la_salle_est_la(if vide { 0 } else { 3 });
        match prive {
            true => reste_prive(&mut app),
            false => assert_eq!(entree(&app), Some(Entree::Dedans), "le sien y revient seul"),
        }
    }
}

/// Partager un document où rien n'est écrit, tué aussitôt : la salle ne s'oublie pas non plus.
#[test]
fn rejoint_263_un_document_vierge_partage_revient_dans_sa_salle() {
    let d = dossier("canevas-vierge-partage");
    let mut app = lancer(&d);
    app.partager_ce_canevas();
    let code = code_en_cours(&app).expect("partagé");
    drop(app);
    let relance = relancer(&d);
    assert_eq!(code_en_cours(&relance), Some(code), "la même salle");
}

/// **Ce qui naît loin de la salle porte une marque** (🐞 282) : après « Quitter le partage », et dès que le document se
/// rouvre, avant tout réseau ; neuve à chaque fois. Un document sans salle n'en a pas, même ouvert après celui-là.
#[test]
fn marque_282_ce_qui_nait_loin_de_la_salle_la_porte() {
    let d = dossier("canevas-marque-282");
    let (mut app, _, _) = document_partage(&d);
    let nait = |app: &mut GlucoseApp| {
        let id = app.store.generate_id("txt");
        let morceaux: Vec<String> = id.split('-').map(String::from).collect();
        (morceaux.len() == 3).then(|| morceaux[1].clone())
    };
    let dedans = nait(&mut app).expect("dans la salle");
    app.repondre_a_collaborer(QUITTER);
    assert_eq!(nait(&mut app), Some(dedans.clone()), "quittée");
    assert!(fermer(&mut app));
    drop(app);
    let mut relance = lancer(&d);
    relance.retrouver_le_travail(None);
    assert!(
        relance.store.partage.is_none(),
        "aveugle : déjà dans la salle"
    );
    let loin = nait(&mut relance).expect("rouvert, loin de la salle");
    assert_ne!(loin, dedans, "neuve");
    relance.adopter_un_document_vierge();
    assert_eq!(nait(&mut relance), None, "un document sans salle");
    relance.open_from(un_document_prive(&d));
    assert_eq!(nait(&mut relance), None, "un fichier sans salle, rouvert");
}

/// Ce que dit le fichier de ce canevas, une fois tout écrit.
fn l_histoire(app: &mut GlucoseApp) -> std::sync::Arc<glucose_core::persist::histoire::Ouvert> {
    app.lire_l_histoire().expect("une histoire")
}

/// Un geste de Bob arrive de la salle.
fn bob_ecrit(app: &mut GlucoseApp, n: u64, id: &str) {
    let geste = geste_de_bob(&app.store.project, id);
    let main = Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    };
    let id = id.to_string();
    app.store.recevoir(Arrivee { n, id, main, geste });
}

/// **Le jour de l'arrivée s'écrit quand la salle a tout donné**, après chaque geste d'avant, et une seule fois : ni le réseau qui
/// revient, ni une relance n'y touchent.
#[test]
fn arrivee_2_elle_s_ecrit_une_fois_apres_ce_qui_s_etait_fait() {
    let d = dossier("arrivee-une-fois");
    let mut app = entre(&d);
    bob_ecrit(&mut app, 4, "b0b-1");
    assert_eq!(l_histoire(&mut app).arrivee, None, "la salle donne encore");
    app.salle_a_jour(4);
    assert_eq!(l_histoire(&mut app).arrivee, None, "un geste attend encore");
    app.suivre_le_canevas_partage();
    let o = l_histoire(&mut app);
    let arrivee = o.arrivee.expect("arrivé");
    assert!(!o.gestes.is_empty(), "le geste de Bob s'est écrit");
    assert!(o.gestes.iter().all(|g| g.instant <= arrivee));

    std::thread::sleep(std::time::Duration::from_millis(3));
    bob_ecrit(&mut app, 5, "b0b-2");
    app.salle_a_jour(5);
    app.suivre_le_canevas_partage();
    let o = l_histoire(&mut app);
    assert_eq!(o.arrivee, Some(arrivee), "le réseau revient : rien de neuf");
    assert!(o.gestes.last().expect("le second").instant > arrivee);
    let entrees = |app: &GlucoseApp| {
        let e = app.disque.ecriture.as_ref().expect("un fichier");
        assert!(e.synchroniser().is_ok());
        combien_d_arrivees(&e.chemin)
    };
    assert_eq!(entrees(&app), 1);
    image_suivante(&mut app);
    drop(app);
    let mut relance = relancer(&d);
    relance.salle_a_jour(0);
    assert_eq!(l_histoire(&mut relance).arrivee, Some(arrivee));
    assert_eq!(entrees(&relance), 1, "y revenir n'est pas y arriver");
}

/// **Une salle encore vide, dont la base vient ensuite** : on y est dès qu'elle est là, et ce qui la suit se fait devant nous.
#[test]
fn arrivee_3_la_base_venue_apres_le_reste() {
    let d = dossier("arrivee-salle-vide");
    let (mut app, base) = attend_la_base(&d);
    app.salle_a_jour(0);
    app.entrer_par_la_base(3, "base".into(), base);
    app.consigner();
    assert!(l_histoire(&mut app).arrivee.is_some());
}

/// Son propre canevas partagé, où l'on revient : personne n'y arrive.
#[test]
fn arrivee_4_partager_le_sien_n_est_pas_arriver() {
    let d = dossier("arrivee-le-sien");
    let (mut app, _, _) = document_partage(&d);
    app.salle_a_jour(1);
    app.consigner();
    assert_eq!(l_histoire(&mut app).arrivee, None);
}

/// **Quitté avant que l'arrivée ait pu s'écrire** : le document ouvert ensuite n'en hérite pas.
#[test]
fn arrivee_5_elle_ne_passe_pas_au_document_suivant() {
    let d = dossier("arrivee-suivant");
    let mut app = entre(&d);
    bob_ecrit(&mut app, 4, "b0b-1");
    app.salle_a_jour(4);
    assert!(app.disque.arrivee_a_dire, "aveugle : rien n'attendait");
    app.open_from(un_document_prive(&d));
    app.store.add_board("Neuf");
    app.consigner();
    let o = l_histoire(&mut app);
    assert!(!o.gestes.is_empty(), "aveugle : rien ne s'est écrit");
    assert_eq!(o.arrivee, None, "il est né ici");
}

/// Combien d'entrées d'arrivée ce fichier porte : la lecture n'en garde qu'une, leur en-tête les compte toutes.
fn combien_d_arrivees(chemin: &Path) -> usize {
    use glucose_core::persist::histoire::nature::ARRIVEE;
    let entete = [ARRIVEE, 0, 0, 0, 8, 0, 0, 0];
    let octets = std::fs::read(chemin).unwrap();
    octets.windows(8).filter(|w| **w == entete).count()
}

/// 🐞 406 — **Mis de côté, le document est encore sur le disque** : sa salle garde la copie de ses lettres, pour le jour où le vrai
/// revient. Disparu, elle se rend.
#[test]
fn rejoint_406_mis_de_cote_garde_la_copie_de_ses_lettres() {
    let d = dossier("canevas-406");
    let (app, range) = range_puis_quitte(&d);
    drop(app);
    let code = code_garde(&d, &range.display().to_string()).expect("retenu");
    let salle = Code::lire_le_texte(&code).expect("son code").salle();
    std::fs::copy(un_document_prive(&d), &range).unwrap();
    lancer(&d).open_from(range.clone());
    let document = range.display().to_string();
    assert!(lire(&d.join(FICHIER), &document).is_none(), "mis de côté");
    assert_eq!(salles_encore_la(&d.join(FICHIER)), [salle]);
    std::fs::remove_file(&range).unwrap();
    assert!(salles_encore_la(&d.join(FICHIER)).is_empty());
}
