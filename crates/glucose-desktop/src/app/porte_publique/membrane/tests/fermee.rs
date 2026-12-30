//! **Une porte fermée le reste** (🐞 467), même quand le disque refuse d'écrire la fermeture.

use super::question::ouverte;
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

/// Le dossier des accords refuse d'écrire, ou l'accepte.
fn le_disque_refuse(porte: &Porte, refuse: bool) {
    let dossier = porte
        .app
        .disque
        .porte_publique
        .parent()
        .expect("un dossier");
    let mode = if refuse { 0o555 } else { 0o755 };
    std::fs::set_permissions(dossier, std::fs::Permissions::from_mode(mode)).expect("les droits");
}

/// Ce que le lancement suivant lira : la porte se rouvre-t-elle, et combien d'IA y ont leur place ?
fn au_lancement(porte: &Porte) -> (bool, usize) {
    let etat = accords::charger(&porte.app.disque.porte_publique).expect("lisible");
    (etat.ouverte, etat.accords.len())
}

fn dit(porte: &Porte) -> String {
    porte.app.ui.toast_message().unwrap_or_default().to_string()
}

#[test]
fn bug_467_le_disque_refuse_la_fermeture_glucose_le_dit_et_la_reecrit() {
    let mut porte = ouverte("fermee-467", vec![]);
    let mut etat = accords::charger(&porte.app.disque.porte_publique).expect("lisible");
    etat.ouverte = true;
    accords::enregistrer(&porte.app.disque.porte_publique, &etat).expect("écrit");
    porte.guichet.lock().expect("le guichet").etat.ouverte = true;
    le_disque_refuse(&porte, true);
    porte.app.fermer_la_porte_publique();
    assert!(porte.app.lancement.agents.publique.is_none(), "fermée");
    assert!(dit(&porte).contains("se rouvrirait"), "{}", dit(&porte));
    porte.app.reecrire_la_fermeture(Duration::ZERO);
    assert!(
        au_lancement(&porte).0,
        "le montage : le disque refuse encore"
    );

    le_disque_refuse(&porte, false);
    porte.app.reecrire_la_fermeture(Duration::from_secs(60));
    assert!(au_lancement(&porte).0, "le dernier essai est trop récent");
    porte.app.reecrire_la_fermeture(Duration::ZERO);
    assert_eq!(au_lancement(&porte), (false, etat.accords.len()));
    assert!(dit(&porte).contains("restera fermée"), "{}", dit(&porte));
    porte.app.ui.current_toast = None;
    porte.app.reecrire_la_fermeture(Duration::ZERO);
    assert_eq!(dit(&porte), "", "retenue une fois, plus rien à réécrire");
}

/// Partir sans attendre l'essai suivant : Glucose le fait en partant.
#[test]
fn bug_467_en_partant_la_fermeture_s_ecrit() {
    let mut porte = ouverte("fermee-467-fin", vec![]);
    porte.guichet.lock().expect("le guichet").etat.ouverte = true;
    let mut etat = accords::charger(&porte.app.disque.porte_publique).expect("lisible");
    etat.ouverte = true;
    accords::enregistrer(&porte.app.disque.porte_publique, &etat).expect("écrit");
    le_disque_refuse(&porte, true);
    porte.app.fermer_la_porte_publique();
    le_disque_refuse(&porte, false);
    porte.app.finir();
    assert!(!au_lancement(&porte).0);
}

/// Rouverte exprès pendant que la fermeture attend : rien ne la referme.
#[test]
fn bug_467_rouverte_expres_elle_le_reste() {
    let mut porte = ouverte("fermee-467-rouverte", vec![]);
    porte.app.lancement.agents.relais = Some("http://127.0.0.1:9".into());
    le_disque_refuse(&porte, true);
    porte.app.fermer_la_porte_publique();
    porte.app.ouvrir_la_porte_publique();
    assert!(
        dit(&porte).contains("ne s'est pas ouverte"),
        "{}",
        dit(&porte)
    );
    le_disque_refuse(&porte, false);
    porte.app.ouvrir_la_porte_publique();
    porte.app.reecrire_la_fermeture(Duration::ZERO);
    assert!(au_lancement(&porte).0, "ouverte, et retenue ouverte");
}
