use super::*;

#[test]
fn l_heure_de_fin_est_en_millisecondes_unix_apres_maintenant() {
    let t0 = UNIX_EPOCH + Duration::from_secs(1_000);
    assert_eq!(heure_de_fin(t0, Duration::from_secs(3600)), 4_600_000);
}

#[test]
fn les_messages_sont_ceux_que_la_salle_lit() {
    assert_eq!(dire_expire(42), r#"{"t":"expire","a":42}"#);
    assert_eq!(dire_fermer(), r#"{"t":"fermer"}"#);
}

use crate::app::collaborer::{CanevasPartage, Entree};
use crate::salle::lien::{self, Ordre};
use glucose_core::salle::code::Code;
use std::sync::{mpsc, Arc};

fn dedans(app: &mut GlucoseApp, code: Code) -> mpsc::Receiver<Ordre> {
    let (fil, _salle, confies) = lien::a_l_ecoute();
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0);
    let objets = Arc::clone(&app.disque.objets);
    app.lancement.agents.partage =
        Some(CanevasPartage::neuf(fil, code, qui, Entree::Dedans, objets));
    confies
}

fn admin_parti(confies: &mpsc::Receiver<Ordre>) -> Option<String> {
    confies.try_iter().find_map(|o| match o {
        Ordre::Admin(t) => Some(t),
        _ => None,
    })
}

#[test]
fn l_administrateur_limite_le_lien_un_travailleur_n_envoie_rien() {
    let mut app = GlucoseApp::new();
    let confies = dedans(&mut app, Code::neuf_administre([5; 32]));
    assert!(app.limiter_le_lien(UN_JOUR));
    let t = admin_parti(&confies).expect("l'ordre part");
    assert!(t.starts_with(r#"{"t":"expire","a":"#), "{t}");
    assert!(!app.limiter_le_lien(Reponse::Choix(99)), "pas pour lui");

    let confies = dedans(&mut app, Code::neuf([5; 32]));
    assert!(app.limiter_le_lien(UN_JOUR));
    assert_eq!(admin_parti(&confies), None, "un travailleur n'envoie rien");
}
