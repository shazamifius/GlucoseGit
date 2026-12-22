//! Quand un programme de cette machine a servi pour la dernière fois, dit dans la liste des accès.

use super::*;

#[test]
fn chaque_programme_dit_son_dernier_passage() {
    let (mut app, boite) = app_et_boite();
    autoriser(&mut app, &boite, "claude-code");
    let _ = appeler(&boite, "claude-code", "glucose_lire", "{}");
    app.suivre_les_agents();
    let jour = crate::plateforme::heure::date_locale(super::super::a_present()).expect("une date");
    assert_eq!(
        app.qui_a_ton_accord(),
        [format!("« claude-code » (dernier passage le {jour})")]
    );
    // Un accord que rien n'a encore utilisé le dit : c'est lui qu'on retire sans rien casser.
    app.lancement.agents.accords.insert("autre".into(), true);
    assert_eq!(
        app.qui_a_ton_accord()[0],
        "« autre » (aucun passage depuis l'ouverture de Glucose)"
    );
    // L'accord de tout programme nomme le dernier venu.
    app.lancement.agents.servis.insert("ancien".into(), 0);
    let identite = app.store.identite.clone();
    app.lancement.agents.toujours.retenir(&identite);
    let durable = app.qui_a_ton_accord().remove(0);
    let dit = format!("(le dernier : « claude-code », dernier passage le {jour})");
    assert!(durable.ends_with(&dit), "{durable}");
}
