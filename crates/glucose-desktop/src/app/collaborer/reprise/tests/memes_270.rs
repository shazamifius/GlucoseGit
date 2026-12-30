//! **🐞 270 — le même document revient, quoi qu'il soit arrivé à son fichier ; un autre n'entre pas** : allégé, abîmé puis
//! réparé, continué par une version plus neuve, privé d'un geste par un disque plein. Et le retour, qui attend le réseau,
//! ne se trompe pas de document en route.

use super::*;
use crate::app::collaborer::Corps;
use glucose_core::persist::histoire::{self, nature, Ouvert, ENTETE};

fn entree(app: &GlucoseApp) -> Option<Entree> {
    app.lancement.agents.partage.as_ref().map(|cp| cp.entree)
}

fn lu(chemin: &Path) -> Ouvert {
    histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap()
}

/// Un canevas partagé, un geste de Bob dedans, fermé proprement : son fichier.
fn partage_puis_ferme(d: &Path) -> PathBuf {
    let (mut app, chemin, _) = document_partage(d);
    arrive(&mut app, 2, "b0b-1");
    image_suivante(&mut app);
    assert!(fermer(&mut app));
    chemin
}

/// Ajoute une entrée à la suite de l'histoire, chaînée comme le scribe l'aurait fait.
fn ajouter(chemin: &Path, nature: u8, contenu: &[u8]) {
    let mut o = lu(chemin);
    let mut octets = std::fs::read(chemin).unwrap();
    octets.extend(o.chaine.encadrer(nature, contenu));
    std::fs::write(chemin, octets).unwrap();
}

/// Change un octet, à cette distance du contenu de son dernier geste.
fn abimer(chemin: &Path, ou: i64) {
    let t = lu(chemin).gestes.last().unwrap().tranche;
    let place = usize::try_from(t.offset as i64 + ou).unwrap();
    let mut octets = std::fs::read(chemin).unwrap();
    octets[place] ^= 0x5a;
    std::fs::write(chemin, octets).unwrap();
}

/// Il revient dans sa salle, et rien ne lui reproche d'être un autre.
fn revient(d: &Path, chemin: &Path, quoi: &str) {
    let app = relancer(d);
    assert_eq!(app.project_path.as_deref(), Some(chemin), "{quoi}");
    assert_eq!(entree(&app), Some(Entree::Revient), "{quoi}");
}

#[test]
fn rejoint_270_allege_il_revient() {
    let d = dossier("canevas-270-allege");
    let chemin = partage_puis_ferme(&d);
    let mut app = relancer(&d);
    let e = app.disque.ecriture.as_mut().expect("il s'écrit");
    let fait = e.alleger().recv().expect("le scribe répond");
    assert!(fait.is_ok(), "{:?}", fait.err());
    drop(app);
    revient(&d, &chemin, "allégé");
}

#[test]
fn rejoint_270_repare_ou_continue_par_une_version_plus_neuve_il_revient() {
    let d = dossier("canevas-270-abime");
    let chemin = partage_puis_ferme(&d);
    let intact = std::fs::read(&chemin).unwrap();
    abimer(&chemin, 3 - ENTETE as i64);
    assert_eq!(lu(&chemin).en_tetes_refaits.len(), 1, "l'en-tête se répare");
    revient(&d, &chemin, "un en-tête abîmé");

    std::fs::write(&chemin, &intact).unwrap();
    ajouter(
        &chemin,
        nature::FACULTATIVE | 0x7f,
        b"une version plus neuve",
    );
    revient(&d, &chemin, "une entrée qu'on ne connaît pas");

    std::fs::write(&chemin, &intact).unwrap();
    let projet = lu(&chemin).projet;
    ajouter(
        &chemin,
        nature::INSTANTANE,
        &histoire::contenu_instantane(&projet),
    );
    abimer(&chemin, 12);
    let o = lu(&chemin);
    assert_eq!(o.abimees.len(), 1, "le geste même de la trace est abîmé");
    assert_eq!(o.geste_en_echec, None, "et le fichier s'écrit encore");
    revient(&d, &chemin, "son dernier geste abîmé");
}

/// **Un geste que le disque refuse** (plein, un instant) n'est promis à personne : ni la trace ni le numéro ne montent, la
/// salle le croirait effacé d'ici au retour. Il s'écrit dès qu'il peut (🐞 278), et la borne monte avec lui.
#[test]
fn rejoint_270_un_geste_refuse_par_le_disque_n_est_pas_promis_a_la_salle() {
    let d = dossier("canevas-270-refuse");
    let (mut app, chemin, _) = document_partage(&d);
    app.attendre_la_borne();
    let avant = souvenir(&d, &chemin).expect("retenu");
    let place = |app: &GlucoseApp, p| app.disque.ecriture.as_ref().unwrap().laisser_la_place(p);
    place(&app, Some(0));
    arrive(&mut app, 2, "b0b-1");
    app.attendre_la_borne();
    arrive(&mut app, 3, "b0b-2");
    app.attendre_la_borne();
    assert_eq!(
        souvenir(&d, &chemin).as_ref(),
        Some(&avant),
        "en travaillant"
    );
    app.tenir_la_borne();
    let borne = &app.lancement.agents.partage.as_ref().unwrap().borne;
    assert!(
        borne.en_vol.is_none(),
        "et le disque n'est pas pressé à chaque tour"
    );
    assert!(!fermer(&mut app), "ni en fermant : la croix ne ferme pas");
    assert_eq!(souvenir(&d, &chemin).as_ref(), Some(&avant));
    assert!(avant.trace.expect("une trace").est_dans(&lu(&chemin)));
    place(&app, None);
    assert!(app.disque.ecriture.as_ref().unwrap().synchroniser().is_ok());
    app.attendre_la_borne();
    let apres = souvenir(&d, &chemin).expect("retenu");
    assert_eq!(apres.retenu, 3, "écrits, ils comptent");
    assert!(apres.trace.expect("une trace").est_dans(&lu(&chemin)));
    assert!(fermer(&mut app));
    drop(app);
    revient(&d, &chemin, "rien ne manque");
}

/// La salle répond enfin : sa base, où Léa avait écrit, et rien après.
fn la_salle_arrive(app: &mut GlucoseApp) {
    let mut salle = glucose_core::store::Store::new("la salle");
    let t = salle.project.active_board_id.clone();
    for (id, texte) in [("lea-1", "le mot de Léa"), ("c1", "à plusieurs")] {
        let texte = glucose_core::types::Annotation::text(id, 0.0, 0.0, texte);
        salle.add_annotation(&t, texte);
    }
    let base = Corps::Base(Box::new(salle.project.clone()));
    app.recueillir(3, "a1b2-1".into(), Main::Humain, base);
    app.revenir_quand_la_salle_est_la(3);
}

/// 🐞 272 — **le document change pendant que la salle se fait attendre** : rien ne part d'un document privé, et il ne reçoit
/// rien. Le retour appartient au document d'où il est parti ; rouvert, celui-ci y revient.
#[test]
fn rejoint_272_un_autre_document_ouvert_pendant_le_retour_n_y_entre_pas() {
    for quoi in ["ouvert", "vierge", "supprimé", "le disque refuse"] {
        let d = dossier(&format!("canevas-272-{quoi}"));
        let chemin = partage_puis_ferme(&d);
        let prive = rejoint::un_document_prive(&d);
        let mut app = relancer(&d);
        assert_eq!(entree(&app), Some(Entree::Revient));
        match quoi {
            "ouvert" => app.open_from(prive),
            "vierge" => app.adopter_un_document_vierge(),
            "supprimé" => app.supprimer_le_document(&chemin),
            _ => {
                let e = app.disque.ecriture.as_ref().unwrap();
                e.faire_tomber(crate::persist::scribe::chute::Lieu::Tour, usize::MAX);
                app.open_from(prive);
            }
        }
        noter(&mut app, "p2", "privé, écrit après");
        let avant = app.store.project.clone();
        la_salle_arrive(&mut app);
        let partis = app.store.prendre_les_sortants();
        assert!(partis.is_empty(), "{quoi}, chez les autres : {partis:?}");
        assert_eq!(
            app.store.project.boards, avant.boards,
            "{quoi} : rien n'y entre"
        );
        assert_eq!(entree(&app), None, "{quoi}");
        assert!(!app.ui.porte_ouverte);
        drop(app);
        if quoi != "supprimé" {
            assert!(souvenir(&d, &chemin).is_some_and(|s| s.dedans));
            let mut app = lancer(&d);
            app.open_from(chemin);
            app.reprendre_le_canevas_partage();
            assert_eq!(entree(&app), Some(Entree::Revient), "l'ancien y revient");
        }
    }
}

/// Le même document sous un autre nom revient toujours ; et qui rejoint attend sa base, quoi qu'il ouvre.
#[test]
fn rejoint_272_renommer_n_arrete_pas_le_retour_ni_ouvrir_celui_qui_rejoint() {
    let d = dossier("canevas-272-renomme");
    partage_puis_ferme(&d);
    let mut app = relancer(&d);
    app.save_to(d.join("sous un autre nom.glucose"));
    assert_eq!(entree(&app), Some(Entree::Revient), "le même document");
    la_salle_arrive(&mut app);
    assert_eq!(entree(&app), Some(Entree::Dedans));
    app.open_from(rejoint::un_document_prive(&d));
    assert_eq!(
        entree(&app),
        None,
        "dedans aussi, le partage suit son document"
    );

    let boite = crate::agents::Boite::nouvelle(Arc::new(|| {}));
    let code = Code::neuf([9; 32]);
    let lien = lien::lancer(
        MORTE,
        code.clone(),
        0,
        boite,
        Default::default(),
        Default::default(),
    );
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("c0c", "Carla", 1);
    let objets = Arc::clone(&app.disque.objets);
    app.lancement.agents.partage = Some(CanevasPartage::neuf(
        lien,
        code,
        qui,
        Entree::AttendLaBase,
        objets,
    ));
    app.adopter_un_document_vierge();
    assert_eq!(entree(&app), Some(Entree::AttendLaBase), "il attend encore");
}

/// 🐞 273 — **« Quitter le partage » quitte, même quand la salle ne répond pas encore** : la relance n'y retourne pas, et ce
/// qu'on a écrit seul reste à soi.
#[test]
fn rejoint_273_quitter_pendant_le_retour_quitte_vraiment() {
    let d = dossier("canevas-273-quitter");
    let chemin = partage_puis_ferme(&d);
    let avant = souvenir(&d, &chemin).expect("retenu");
    let mut app = relancer(&d);
    app.repondre_a_collaborer(QUITTER);
    assert_eq!(entree(&app), None);
    let dehors = Souvenir {
        dedans: false,
        ..avant
    };
    assert_eq!(souvenir(&d, &chemin), Some(dehors), "le reste ne bouge pas");
    assert!(fermer(&mut app));
    drop(app);
    assert_eq!(entree(&relancer(&d)), None, "dehors pour de bon");
}
