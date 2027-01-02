//! **Un document ajusté à l'ouverture se rejoue comme on l'a vu** (🐞 239). Ouvrir remesure les textes et
//! allonge leurs membranes, hors du journal ; le premier geste s'écrivait comme si rien n'avait changé.
//! Le texte sorti de sa membrane, elle revenait courte à la relecture : un déplacement n'écrit que son
//! vecteur, et plus rien ne la repoussait.

use super::tests::{application, dossier, image_suivante, rouvrir};
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::{self, Ouvert};
use glucose_core::types::Annotation;
use std::path::{Path, PathBuf};

fn carte(app: &GlucoseApp, id: &str, y: f64, texte: &str) -> Annotation {
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    crate::interactions::tools::text_card(typo, math, id, 0.0, y, texte)
}

fn hauteur_de(app: &GlucoseApp, id: &str) -> f64 {
    let b = app.store.active_board().expect("un tableau");
    let a = b.annotations.iter().find(|a| a.id() == id);
    a.and_then(Annotation::rect).expect("ce nœud").height
}

fn relu(chemin: &Path) -> Ouvert {
    let f = std::fs::File::open(chemin).expect("le fichier");
    histoire::ouvrir(&mut std::io::BufReader::new(f)).expect("se relit")
}

/// La membrane, telle qu'une version qui mesurait plus court l'a laissée.
const COURTE: f64 = 90.0;

/// Un document de cette version-là : deux cents lignes dans une boîte de vingt, et sa membrane autour. Fermé.
///
/// Long, pour que l'état pèse plus que les quelques gestes d'une épreuve : le scribe n'en écrit pas un de
/// lui-même.
fn un_document_mesure_trop_court(d: &Path) -> PathBuf {
    let chemin = d.join("court.glucose");
    let mut app = application(d);
    app.save_to(chemin.clone());
    let b = app.store.project.active_board_id.clone();
    let membrane = Annotation::membrane("m", -30.0, -40.0, 900.0, COURTE);
    app.store.add_annotation(&b, membrane);
    let mut long = carte(&app, "long", 0.0, &"une ligne\n".repeat(200));
    if let Annotation::Text { height, .. } = &mut long {
        *height = Some(20.0);
    }
    app.store.add_annotation(&b, long);
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    chemin
}

fn glisser(app: &mut GlucoseApp, id: &str, dx: f64, dy: f64) {
    let b = app.store.project.active_board_id.clone();
    app.store.set_selected_annotation_ids(vec![id.into()]);
    app.store.move_selected(&b, dx, dy);
    image_suivante(app);
}

#[test]
fn test_239_la_membrane_allongee_a_l_ouverture_le_reste_quand_son_texte_en_sort() {
    let d = dossier("ajuste-239-membrane");
    let chemin = un_document_mesure_trop_court(&d);
    let mut app = rouvrir(&d, &chemin);
    assert!(hauteur_de(&app, "m") > COURTE, "le cas n'est pas exercé");
    let ajuste = app.store.project.boards.clone();
    glisser(&mut app, "long", 3000.0, 5.0);
    let vivant = app.store.project.boards.clone();
    assert!(app.fermer_le_document());

    let o = relu(&chemin);
    assert_eq!(o.projet.boards, vivant, "le fichier rejoue ce qu'on a vu");
    let mut f = std::fs::File::open(&chemin).unwrap();
    let avant = histoire::etat_au_geste(&mut f, &o, o.gestes.len() - 1).expect("l'état d'avant");
    assert_eq!(
        avant.boards, ajuste,
        "la Time Machine montre l'avant du geste tel qu'il était"
    );
    assert_eq!(rouvrir(&d, &chemin).store.project.boards, vivant);
}

/// Regarder n'écrit pas d'état ; toucher en écrit un, et l'ouverture suivante n'a plus rien à ajuster.
#[test]
fn test_239_l_etat_ajuste_s_ecrit_une_fois_et_seulement_si_l_on_touche() {
    let d = dossier("ajuste-239-une-fois");
    let chemin = un_document_mesure_trop_court(&d);
    let combien = || relu(&chemin).instantanes.len();
    let au_depart = combien();
    assert!(rouvrir(&d, &chemin).fermer_le_document());
    assert_eq!(combien(), au_depart, "regarder n'écrit pas d'état");
    for tour in 0..2 {
        let mut app = rouvrir(&d, &chemin);
        glisser(&mut app, "long", 3.0, 0.0);
        glisser(&mut app, "long", 3.0, 0.0);
        assert!(app.fermer_le_document());
        assert_eq!(combien(), au_depart + 1, "au tour {tour}");
    }
}

/// Taper dans un texte ajusté à l'ouverture part de l'état qu'on a vu, comme un glisser.
#[test]
fn test_239_une_frappe_part_aussi_de_l_etat_ajuste() {
    use crate::interactions::text_edit::keys::Command;
    let d = dossier("ajuste-239-frappe");
    let chemin = un_document_mesure_trop_court(&d);
    let mut app = rouvrir(&d, &chemin);
    let b = app.store.project.active_board_id.clone();
    let long = (app.store.project.annotation(&b, "long")).and_then(Annotation::own_text);
    app.start_text_edit("long".into(), long.expect("son texte"));
    app.apply_text_command(Command::Insert("de plus".into()), false);
    app.commit_editing();
    image_suivante(&mut app);
    let vivant = app.store.project.boards.clone();
    assert!(app.fermer_le_document());
    assert_eq!(relu(&chemin).projet.boards, vivant);
}
