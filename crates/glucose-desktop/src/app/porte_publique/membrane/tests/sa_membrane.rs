//! ACCES-7 — **le canevas rouvert dans un autre fichier** (🐞 432) : l'utilisateur voit qui attend, et rend la membrane
//! d'un clic ; l'IA n'apprend rien du document ouvert, et rien ne se donne seul.

use super::question::{posee, REPRENDRE};
use super::un_document::document;
use super::*;
use crate::interactions::question::tests::repondre;
use crate::ui::question::Reponse as Touche;

const RENDRE: Touche = Touche::Oui;

/// Meta et sa membrane « m », puis le même canevas ouvert dans un autre fichier.
fn rejoint(nom: &str) -> (Porte, PathBuf) {
    let d = dossier(nom);
    let mut app = application(&d);
    let ici = d.join("carnet.glucose");
    app.save_to(ici.clone());
    enclos::remplir(&mut app, true);
    image_suivante(&mut app);
    let mut porte = Porte::sur_m(app, &d);
    assert!(lire(&mut porte).contains("Un mot de musique."));
    let autre = d.join("rejoint.glucose");
    std::fs::copy(&ici, &autre).expect("le même canevas");
    porte.app.open_from(autre.clone());
    (porte, d)
}

fn lire(porte: &mut Porte) -> String {
    porte.appeler("glucose_lire", &Json::objet([]))
}

fn marque(porte: &Porte) -> String {
    match &porte.etat().accords[0].droits {
        Droits::Membrane(chez) => chez.marque.clone(),
        Droits::Tout { .. } | Droits::Canevas(_) => panic!("pas une membrane"),
    }
}

#[test]
fn acces_432_rejoint_par_le_code_il_rend_la_membrane_d_un_clic() {
    let (mut porte, d) = rejoint("acces-432-rejoint");
    let marque_d_avant = marque(&porte);
    for _ in 0..3 {
        let dit = lire(&mut porte);
        assert!(
            dit.contains(PAS_OUVERT) && !dit.contains("musique"),
            "{dit}"
        );
    }
    let q = posee(&porte.app);
    assert_eq!(q.titre, "meta.ai attend sa membrane");
    assert!(q.texte.contains("rejoint"), "{}", q.texte);
    assert_eq!(
        q.choix[q.focus].1,
        Touche::Annuler,
        "l'évidence ne donne rien"
    );
    assert!(q.venue_seule, "Entrée n'y répond pas");
    repondre(&mut porte.app, RENDRE);
    assert!(lire(&mut porte).contains("Un mot de musique."));
    assert_eq!(
        marque(&porte),
        marque_d_avant,
        "ce qu'elle y avait posé reste à elle"
    );
    let relu = accords::charger(&porte.app.disque.porte_publique).expect("lu");
    assert_eq!(relu.accords, porte.etat().accords, "le disque l'a noté");
    // L'ancien fichier ne l'ouvre plus.
    porte.app.open_from(d.join("carnet.glucose"));
    assert!(lire(&mut porte).contains(PAS_OUVERT));
}

#[test]
fn acces_432_pas_ici_se_tait_et_la_liste_repose_la_question() {
    let (mut porte, _) = rejoint("acces-432-pas-ici");
    lire(&mut porte);
    repondre(&mut porte.app, Touche::Annuler);
    for _ in 0..3 {
        assert!(lire(&mut porte).contains(PAS_OUVERT));
        assert!(porte.app.ui.question.is_none(), "elle ne revient pas seule");
    }
    porte.app.montrer_les_ia();
    let (dit, repondre_a) = posee(&porte.app).choix[0].clone();
    assert_eq!(dit, "Répondre à Meta (meta.ai)");
    repondre(&mut porte.app, repondre_a);
    assert_eq!(posee(&porte.app).titre, "meta.ai attend sa membrane");
    repondre(&mut porte.app, REPRENDRE);
    assert!(porte.etat().accords.is_empty());
}

/// Un document sans cette membrane : rien à rendre, et l'utilisateur sait quand même qui attend, une fois.
#[test]
fn acces_432_sans_la_membrane_une_phrase_dit_qui_attend() {
    let (mut porte, d) = rejoint("acces-432-sans");
    porte
        .app
        .open_from(document(&d, "Journal", "le mot de Journal"));
    let avec = lire(&mut porte);
    assert!(
        avec.contains(PAS_OUVERT),
        "la même réponse, membrane ou pas : {avec}"
    );
    assert!(porte.app.ui.question.is_none());
    let toast = |p: &Porte| {
        let la = p.app.ui.current_toast.as_ref();
        la.map(|t| t.message.clone()).unwrap_or_default()
    };
    assert!(
        toast(&porte).contains("meta.ai attend"),
        "{}",
        toast(&porte)
    );
    porte.app.ui.current_toast = None;
    lire(&mut porte);
    assert!(porte.app.ui.current_toast.is_none(), "une seule fois");
    // Le canevas arrive ensuite dans ce même document, avec sa membrane : la question vient.
    enclos::remplir(&mut porte.app, true);
    image_suivante(&mut porte.app);
    lire(&mut porte);
    assert_eq!(posee(&porte.app).titre, "meta.ai attend sa membrane");
}

/// Le document change pendant la question : rien ne se donne.
#[test]
fn acces_432_un_autre_document_pendant_la_question_ne_donne_rien() {
    let (mut porte, d) = rejoint("acces-432-change");
    lire(&mut porte);
    let avant = porte.etat().accords;
    std::fs::copy(d.join("carnet.glucose"), d.join("tiers.glucose")).expect("copié");
    let question = porte.app.ui.question.take();
    porte.app.open_from(d.join("tiers.glucose"));
    porte.app.ui.question = question;
    repondre(&mut porte.app, RENDRE);
    assert_eq!(porte.etat().accords, avant);
}
