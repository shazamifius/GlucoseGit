//! 🐞 399 : ce que j'ai retiré avant de fermer Glucose, et où un autre écrivait encore.

use super::*;

/// Bob récrit le texte qu'Alice vient de retirer ; elle a déjà fermé. **À son retour, l'histoire montre ce texte un instant**, avec
/// les mots de Bob, puis son retrait à elle. Rien ne part, et le document ne bouge pas.
#[test]
fn absence_582_ce_que_j_avais_retire_porte_ses_mots_un_instant() {
    let d = dossier("absence-582-399");
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    app.attendre_la_borne();
    let t = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&t, &["c1"]);
    app.store.partager_les_gestes();
    // La première est la base, partie avec le partage.
    let mut lettres = app.store.prendre_les_sortants().split_off(1);
    lettres.extend(bob_fait(
        &base,
        &[&|s, t| s.ecrire_le_texte(t, "c1", "les mots de Bob")],
    ));
    assert!(fermer(&mut app));
    drop(app);
    let avant = relu(&chemin).gestes.len();
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &lettres);
    app.attendre_la_borne();
    let o = relu(&chemin);
    assert_eq!(mains(&o)[avant..], ["Bob", "toi"], "{}", en_mots(&chemin));
    let mut f = std::fs::File::open(&chemin).unwrap();
    let mut lu = |g| format!("{:?}", crate::agents::executer::temps::relire(&mut f, g));
    assert!(lu(o.gestes[avant]).contains("les mots de Bob"));
    assert!(app
        .store
        .project
        .boards
        .iter()
        .all(|b| b.annotation("c1").is_none()));
    assert!(app.store.prendre_les_sortants().is_empty(), "rien ne part");
    let s = souvenir(&d, &chemin).unwrap();
    assert_eq!(s.absences.iter().map(|a| a.combien).sum::<usize>(), 2);
}
