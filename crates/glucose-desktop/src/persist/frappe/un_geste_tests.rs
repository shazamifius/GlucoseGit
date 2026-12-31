//! **Une saisie, un seul geste dans le fichier** (fiche 326 ; les deux épreuves, 11/12
//! 6 h 06), par la vraie application. Un arrêt brutal est une application qu'on lâche sans la
//! fermer : ce qui a été confié au scribe est sur le disque, rien d'autre.

use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::persist::disque::tests::{application, dossier, image_suivante, noter, rouvrir};
use glucose_core::geometry::Rect;
use glucose_core::persist::histoire;
use glucose_core::types::Annotation;
use std::path::Path;

fn gestes(chemin: &Path) -> usize {
    let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    o.gestes.len()
}

/// Les gestes du fichier à partir du rang `depuis`, en mots : ce qu'une épreuve qui tombe doit
/// dire (🐞 136, tombée deux fois sur la CI Linux, jamais ici).
fn en_mots(chemin: &Path, depuis: usize) -> Vec<Vec<String>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(chemin).unwrap();
    let o = histoire::ouvrir(&mut f).unwrap();
    (o.gestes.iter().skip(depuis))
        .map(|r| {
            let mut contenu = vec![0u8; r.tranche.longueur as usize];
            f.seek(SeekFrom::Start(r.tranche.offset)).unwrap();
            f.read_exact(&mut contenu).unwrap();
            histoire::lire_geste(&contenu)
                .unwrap()
                .transaction
                .en_mots()
        })
        .collect()
}

fn note(app: &GlucoseApp) -> (String, Rect) {
    let p = &app.store.project;
    let a = p
        .annotation(&p.active_board_id, "neuve")
        .expect("le nœud neuf est là");
    (
        a.own_text().unwrap_or_default(),
        a.rect().expect("une boîte"),
    )
}

/// Un document nommé, un nœud neuf écrit, ouvert en édition, puis `lignes` lignes tapées, une
/// image après chacune — comme on tape. Rend aussi combien de gestes le fichier avait avant la
/// saisie.
fn taper_une_note(d: &Path, lignes: usize) -> (GlucoseApp, usize) {
    let mut app = application(d);
    // Ces épreuves comptent des octets : ceux de la carte d'accueil n'en sont pas.
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.save_to(d.join("note.glucose"));
    noter(&mut app, "neuve", "titre");
    image_suivante(&mut app);
    let avant = gestes(&d.join("note.glucose"));
    app.start_text_edit("neuve".into(), "titre".into());
    for i in 1..=lignes {
        let ligne = format!("\nligne {i}");
        app.apply_text_command(Command::Insert(ligne), false);
        image_suivante(&mut app);
    }
    (app, avant)
}

fn texte_tape(lignes: usize) -> String {
    let mut t = "titre".to_string();
    for i in 1..=lignes {
        t.push_str(&format!("\nligne {i}"));
    }
    t
}

/// Une note tapée en 105 lignes laisse un seul geste dans le fichier, avec le même texte ; la
/// réglette de la Time Machine compte ce qui est écrit.
#[test]
fn une_note_tapee_en_105_lignes_laisse_un_seul_geste() {
    let d = dossier("saisie-un-geste");
    let chemin = d.join("note.glucose");
    let (mut app, avant) = taper_une_note(&d, 105);
    app.commit_editing();
    image_suivante(&mut app);
    assert_eq!(
        gestes(&chemin),
        avant + 1,
        "un seul geste pour toute la saisie"
    );
    assert_eq!(
        app.dock_manager.temps.gestes.len(),
        gestes(&chemin),
        "la réglette"
    );
    let ecrite = note(&app);
    assert_eq!(ecrite.0, texte_tape(105));
    assert!(app.fermer_le_document());
    drop(app);
    assert_eq!(note(&rouvrir(&d, &chemin)), ecrite, "relue à l'identique");
}

/// Glucose tué au milieu d'une saisie : à la réouverture, le nœud neuf et le texte tapé jusqu'au
/// dernier pas sont là — et, validé, il a la place que la saisie sans arrêt lui aurait donnée.
#[test]
fn tue_au_milieu_d_une_saisie_le_noeud_et_le_texte_reviennent() {
    let d = dossier("saisie-un-geste-arret");
    let (app, _) = taper_une_note(&d, 12);
    drop(app);
    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    let session = relance
        .editing_session
        .as_ref()
        .expect("la note est en édition");
    assert_eq!(session.ann_id, "neuve");
    assert_eq!(session.buffer, texte_tape(12));
    relance.commit_editing();
    image_suivante(&mut relance);

    let temoin_d = dossier("saisie-un-geste-temoin");
    let (mut temoin, _) = taper_une_note(&temoin_d, 12);
    temoin.commit_editing();
    image_suivante(&mut temoin);
    assert_eq!(
        note(&relance),
        note(&temoin),
        "le même texte, la même place"
    );
}

/// **Une image dont le scribe a fini d'écrire** avant que l'application ne lise son drapeau
/// d'instantané : ce que voit un fil principal lent (la CI, 🐞 136), rendu déterministe.
fn image_apres_le_scribe(app: &mut GlucoseApp) {
    let e = app.disque.ecriture.as_ref().expect("écrit");
    e.synchroniser().expect("le scribe répond");
    image_suivante(app);
}

/// Le scribe en avance, son drapeau levé à chaque image : une saisie reste un seul geste — un
/// instantané dû attend sa fin, il ne la coupe pas (🐞 136).
#[test]
fn le_scribe_en_avance_ne_coupe_pas_une_saisie() {
    let d = dossier("saisie-un-geste-scribe");
    let chemin = d.join("note.glucose");
    let (mut app, _) = taper_une_note(&d, 3);
    app.commit_editing();
    noter(&mut app, "autre", "autre");
    image_apres_le_scribe(&mut app);
    let avant = gestes(&chemin);
    app.start_text_edit("autre".into(), "autre".into());
    for i in 1..=40 {
        app.apply_text_command(Command::Insert(format!("\nligne {i}")), false);
        image_apres_le_scribe(&mut app);
    }
    app.commit_editing();
    image_apres_le_scribe(&mut app);
    assert_eq!(
        gestes(&chemin),
        avant + 1,
        "un seul geste pour la saisie, depuis le rang {avant} : {:?}",
        en_mots(&chemin, avant)
    );
}

/// Ce que le fichier dit de son dernier instantané : les octets écrits depuis, et sa taille.
fn depuis_l_instantane(chemin: &Path) -> (usize, u64, u64) {
    let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    let t = o.taille_de_l_instantane;
    (o.instantanes.len(), o.octets_depuis_l_instantane, t)
}

/// **Tué pendant une saisie dont l'instantané est retenu** : l'instantané
/// était dû et attendait la fin de la saisie ; à la réouverture, chaque lettre est là.
#[test]
fn tue_pendant_un_instantane_retenu_chaque_lettre_revient() {
    let d = dossier("saisie-instantane-retenu");
    let chemin = d.join("note.glucose");
    let (mut app, _) = taper_une_note(&d, 3);
    app.commit_editing();
    // Des gestes jusqu'à ce que l'instantané soit dû : l'image d'après le poserait, la saisie s'ouvre avant elle.
    let mut autre = String::new();
    for n in 0.. {
        autre = format!("autre-{n}");
        noter(&mut app, &autre, "titre");
        image_apres_le_scribe(&mut app);
        let ecriture = app.disque.ecriture.as_ref().expect("écrit");
        ecriture.synchroniser().expect("le scribe répond");
        let (_, depuis, taille) = depuis_l_instantane(&chemin);
        if depuis >= taille {
            break;
        }
    }
    app.start_text_edit(autre.clone(), "titre".into());
    for i in 1..=60 {
        app.apply_text_command(Command::Insert(format!("\nligne {i}")), false);
        image_apres_le_scribe(&mut app);
    }
    let (_, depuis, taille) = depuis_l_instantane(&chemin);
    assert!(
        depuis >= taille,
        "un instantané dû ({depuis} ≥ {taille}), retenu"
    );
    drop(app);
    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    let session = relance.editing_session.as_ref().expect("en édition");
    assert_eq!(session.buffer, texte_tape(60), "chaque lettre");
}

/// **Une saisie laissée ouverte, d'autres gestes qui s'écrivent** (une IA qui travaille la nuit) :
/// chacun libère les pas retenus, et l'instantané passe — le journal ne grandit pas sans lui.
#[test]
fn une_saisie_laissee_ouverte_n_empeche_pas_l_instantane() {
    let d = dossier("saisie-ouverte-la-nuit");
    let chemin = d.join("note.glucose");
    let (mut app, _) = taper_une_note(&d, 2);
    image_apres_le_scribe(&mut app);
    let avant = depuis_l_instantane(&chemin).0;
    for i in 0..30 {
        noter(
            &mut app,
            &format!("ia-{i}"),
            "une note de l'IA, pendant la nuit",
        );
        image_apres_le_scribe(&mut app);
    }
    let (apres, depuis, taille) = depuis_l_instantane(&chemin);
    assert!(apres > avant, "un instantané posé ({avant} → {apres})");
    assert!(
        depuis < 2 * taille,
        "le journal borné : {depuis} octets pour {taille}"
    );
    assert!(app.editing_session.is_some(), "la saisie toujours ouverte");
}

/// Deux saisies dans la même image — valider une note, en ouvrir une autre, y taper — restent
/// deux gestes : seuls les pas d'une même saisie se fondent.
#[test]
fn deux_saisies_font_deux_gestes() {
    let d = dossier("saisie-un-geste-deux");
    let chemin = d.join("note.glucose");
    let (mut app, _) = taper_une_note(&d, 3);
    noter(&mut app, "autre", "autre");
    image_suivante(&mut app);
    let avant = gestes(&chemin);
    app.apply_text_command(Command::Insert("\nencore\nune".into()), false);
    app.commit_editing();
    app.start_text_edit("autre".into(), "autre".into());
    app.apply_text_command(Command::Insert("\nlà\naussi".into()), false);
    image_suivante(&mut app);
    app.commit_editing();
    image_suivante(&mut app);
    assert_eq!(
        gestes(&chemin),
        avant + 2,
        "depuis le rang {avant} : {:?}",
        en_mots(&chemin, avant)
    );
}

/// Une note et son voisin dessous, la note ouverte, six lignes tapées, puis un instantané au
/// milieu de la saisie.
fn instantane_en_tapant(d: &Path) -> GlucoseApp {
    let mut app = application(d);
    app.save_to(d.join("note.glucose"));
    let b = app.store.project.active_board_id.clone();
    let carte = crate::interactions::resize::tests::text_card;
    app.store
        .add_annotation(&b, carte("neuve", 30.0, 40.0, 240.0, "titre"));
    app.fit_text_card_height("neuve");
    let bas = note(&app).1.bottom();
    app.store
        .add_annotation(&b, carte("dessous", 30.0, bas + 10.0, 240.0, "voisin"));
    image_suivante(&mut app);
    app.start_text_edit("neuve".into(), "titre".into());
    for i in 1..=6 {
        let ligne = format!("\nligne {i}");
        app.apply_text_command(Command::Insert(ligne), false);
        image_suivante(&mut app);
    }
    let projet = app.store.project.clone();
    app.disque
        .ecriture
        .as_mut()
        .expect("écrit")
        .instantane(&projet);
    image_suivante(&mut app);
    app
}

fn voisin(app: &GlucoseApp) -> Option<f64> {
    let p = &app.store.project;
    p.annotation(&p.active_board_id, "dessous")
        .and_then(Annotation::rect)
        .map(|r| r.top)
}

/// Un instantané au milieu d'une saisie s'écrit après ses pas, qu'il contient déjà : sinon le
/// rejeu les appliquerait deux fois — le voisin qu'elle écarte descendrait deux fois.
#[test]
fn un_instantane_au_milieu_d_une_saisie_suit_ses_pas() {
    let d = dossier("saisie-un-geste-instantane");
    let mut app = instantane_en_tapant(&d);
    app.commit_editing();
    image_suivante(&mut app);
    let ecarte = voisin(&app);
    assert!(app.fermer_le_document());
    drop(app);
    let relu = rouvrir(&d, &d.join("note.glucose"));
    assert_eq!(voisin(&relu), ecarte, "le voisin écarté une fois");
}

/// Après cet instantané, la saisie, raccrochée après les pas écrits, survit encore à un arrêt.
#[test]
fn un_instantane_au_milieu_d_une_saisie_la_garde() {
    let d = dossier("saisie-un-geste-instantane-arret");
    let app = instantane_en_tapant(&d);
    drop(app);
    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    let session = (relance.editing_session.as_ref()).expect("la note est en édition");
    assert_eq!(session.buffer, texte_tape(6));
}

/// **Un geste, un pas de saisie et un autre geste, venus dans la même image, s'écrivent dans l'ordre où ils se sont faits** (🐞 407) :
/// les gestes partent ensemble, le pas attend la fin de sa saisie.
#[test]
fn trois_gestes_d_une_meme_image_s_ecrivent_dans_leur_ordre() {
    use glucose_core::store::journal::Etiquette;
    let d = dossier("saisie-dans-l-ordre");
    let chemin = d.join("ordre.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    let depuis = gestes(&chemin);
    let b = app.store.project.active_board_id.clone();
    let pose = |app: &mut GlucoseApp, id: &str| {
        app.store
            .add_annotation(&b, Annotation::text(id, 0.0, 900.0, id));
    };
    pose(&mut app, "premier");
    app.store.begin_live_edit();
    app.store.ecrire_le_texte(&b, "premier", "premier, récrit");
    app.store.end_live_edit_etiquete(Etiquette::Saisie(7));
    pose(&mut app, "dernier");
    let ecrits = app.store.ecrits_a_consigner();
    let ecriture = app.disque.ecriture.as_mut().expect("un fichier");
    let rangs = ecriture.consigner(ecrits, &app.store.project, &app.disque.objets, 1, false);
    assert_eq!(rangs, [depuis, depuis + 1, depuis + 2], "leurs rangs");
    image_suivante(&mut app);
    app.disque
        .ecriture
        .as_ref()
        .unwrap()
        .synchroniser()
        .unwrap();
    let mots = en_mots(&chemin, depuis);
    assert_eq!(mots.len(), 3, "{mots:?}");
    let pose_de = |rang: usize, id: &str| mots[rang].iter().any(|m| m.contains(id));
    assert!(pose_de(0, "premier") && pose_de(1, "premier"), "{mots:?}");
    assert!(pose_de(2, "dernier"), "{mots:?}");
    let relu = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert_eq!(
        relu.projet.boards[0].annotations,
        app.store.project.boards[0].annotations
    );
}
