//! 🐞 408 : la salle a été vidée, puis remplie par un autre. Son administrateur y revient seul, par le code d'écriture que contient le
//! sien, et l'écran dit avec quel droit il est entré.

use super::*;
use crate::agents::publique::lien::EtatDuLien;
use crate::app::collaborer::retrouver::Trousseau;
use glucose_core::salle::code::Code;

fn administre() -> Code {
    Code::neuf_administre([5; 32])
}

/// Le document qu'Alice administre, sa salle ouverte.
fn partage_administre(d: &Path) -> (GlucoseApp, PathBuf) {
    let boite = crate::agents::Boite::nouvelle(Arc::new(|| {}));
    let lien = lien::lancer(
        MORTE,
        administre(),
        0,
        boite,
        Default::default(),
        Default::default(),
    );
    let (app, chemin, _) = document_partage_par(d, lien, administre());
    (app, chemin)
}

fn le_code(app: &GlucoseApp) -> &Code {
    &app.lancement.agents.partage.as_ref().expect("partagé").code
}

/// Ce que la salle répond, et ce qu'on en fait.
fn la_salle(app: &mut GlucoseApp, etat: EtatDuLien) {
    let cp = app.lancement.agents.partage.as_ref().expect("partagé");
    cp.lien.poser_l_etat(etat);
    app.presenter_un_autre_code();
}

fn refuse() -> EtatDuLien {
    EtatDuLien::Hors("le serveur refuse l'ouverture : HTTP/1.1 403 Forbidden".into())
}

fn dit(app: &GlucoseApp) -> String {
    (app.ui.current_toast.as_ref()).map_or_else(String::new, |t| t.message.clone())
}

/// **Rouvert, refusé, il entre pour écrire** : le code d'administration reste retenu tant que la salle n'a pas ouvert.
#[test]
fn salle_408_l_administrateur_refuse_revient_pour_ecrire() {
    let d = dossier("408-relance");
    let (mut app, chemin) = partage_administre(&d);
    fermer(&mut app);
    let mut app = relancer(&d);
    assert!(le_code(&app).peut_administrer(), "le plus fort d'abord");
    la_salle(&mut app, refuse());
    assert!(!le_code(&app).peut_administrer() && le_code(&app).peut_ecrire());
    let admin = administre();
    let garde = || souvenir(&d, &chemin).unwrap().code;
    assert_eq!(garde(), admin.texte_admin().unwrap(), "pas encore choisi");
    la_salle(&mut app, refuse());
    assert!(le_code(&app).peut_ecrire(), "il n'essaie pas de regarder");
    la_salle(&mut app, EtatDuLien::Relie);
    assert_eq!(garde(), admin.texte_ecrire().unwrap(), "relié : c'est lui");
    assert!(
        dit(&app).contains("le droit d'y travailler"),
        "{}",
        dit(&app)
    );
}

/// **Accepté, il administre comme avant**, et rien ne se dit.
#[test]
fn salle_408_accepte_il_administre() {
    let d = dossier("408-accepte");
    let (mut app, _) = partage_administre(&d);
    app.ui.current_toast = None;
    la_salle(&mut app, EtatDuLien::Relie);
    assert!(le_code(&app).peut_administrer());
    assert_eq!(dit(&app), "");
}

/// **La salle se vide pendant qu'il y est** : refusé en se reconnectant, il y revient aussi, avec tout ce qu'il a écrit.
#[test]
fn salle_408_refuse_en_y_etant_il_revient() {
    let d = dossier("408-dedans");
    let (mut app, chemin) = partage_administre(&d);
    la_salle(&mut app, EtatDuLien::Relie);
    noter(&mut app, "seul", "écrit entre-temps");
    la_salle(&mut app, refuse());
    let cp = app.lancement.agents.partage.as_ref().expect("il revient");
    assert_eq!(cp.entree, Entree::Revient);
    assert!(cp.code.peut_ecrire() && !cp.code.peut_administrer());
    assert!(app.store.partage.is_none(), "la salle d'avant est quittée");
    assert!(souvenir(&d, &chemin).unwrap().dedans);
    let t = app.store.active_board_id().to_string();
    assert!(app.store.project.annotation(&t, "seul").is_some());
}

/// **« Rejoindre » avec un code d'administrateur qui n'ouvre plus** : le même document vide attend, avec le code d'écriture.
#[test]
fn salle_408_rejoindre_essaie_aussi_le_code_contenu() {
    let mut app = lancer(&dossier("408-rejoindre"));
    app.commencer_a_rejoindre(administre());
    la_salle(&mut app, refuse());
    let cp = app.lancement.agents.partage.as_ref().expect("il attend");
    assert_eq!(cp.entree, Entree::AttendLaBase);
    assert!(cp.code.peut_ecrire() && !cp.code.peut_administrer());
}

/// **Un code d'écriture refusé ne devient pas un code pour regarder** : ce qu'on a écrit quitterait l'écran.
#[test]
fn salle_408_un_code_d_ecriture_n_essaie_rien_de_lui_meme() {
    let ecrire = Code::neuf([7; 32]);
    assert_eq!(Trousseau::de(&ecrire, None).combien(), 0);
    let regarder = Code::lire_le_texte(&ecrire.texte_lire());
    assert_eq!(Trousseau::de(&ecrire, regarder).combien(), 1, "donné, si");
    assert_eq!(Trousseau::de(&ecrire, Some(ecrire.clone())).combien(), 0);
    let lire = Code::lire_le_texte(&administre().texte_lire());
    assert_eq!(Trousseau::de(&administre(), lire).combien(), 2);
}
