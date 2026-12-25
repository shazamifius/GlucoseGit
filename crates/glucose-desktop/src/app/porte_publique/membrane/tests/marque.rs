//! **La marque sur la membrane** : elle dit qui y travaille, et se touche pour lui reprendre l'accès.

use super::question::{ouverte, AUTORISER};
use super::*;
use crate::interactions::question::tests::repondre;
use crate::params::Pointer;
use crate::ui::question::Reponse as Touche;
use glucose_core::types::{Annotation, Viewport};
use winit::event::MouseButton;

/// Meta a « m », et lit « notes ».
fn marquee(nom: &str) -> Porte {
    let mut porte = ouverte(nom, vec![]);
    let tableau = porte.app.store.project.active_board_id.clone();
    let notes = Annotation::membrane("notes", 1200.0, 0.0, 600.0, 600.0);
    porte.app.store.add_annotation(&tableau, notes);
    let document = porte.app.document_tenu().expect("un numéro");
    let ou = (tableau.clone(), "m".to_string());
    let chez = Chez::neuf(document, ou, vec!["notes".into()]).expect("du hasard");
    let mut g = porte.guichet.lock().expect("le guichet");
    g.etat.accorder(accord(Droits::Membrane(chez)));
    drop(g);
    let vue = Viewport {
        x: 60.0,
        y: 150.0,
        scale: 0.4,
    };
    porte.app.store.set_viewport(&tableau, vue);
    porte.app.suivre_la_porte_publique();
    porte
}

fn textes(porte: &Porte) -> Vec<String> {
    (porte.app.marques_montrees().into_iter())
        .map(|m| m.texte)
        .collect()
}

fn toucher(porte: &mut Porte, rang: usize) {
    let (x, y, l, h) = porte.app.marques_montrees()[rang].place;
    let milieu = (f64::from(x + l / 2.0), f64::from(y + h / 2.0));
    let (w, haut) = porte.app.taille_de_la_fenetre();
    porte
        .app
        .handle_cursor_moved(winit::dpi::PhysicalPosition::new(milieu.0, milieu.1));
    porte.app.handle_mouse_down(MouseButton::Left, w, haut);
    porte.app.handle_mouse_up(MouseButton::Left);
}

#[test]
fn acces_560_la_marque_dit_qui_ecrit_et_qui_lit() {
    let mut porte = marquee("acces-560-marque");
    assert_eq!(
        textes(&porte),
        ["meta.ai lit et écrit ici", "meta.ai lit ici"]
    );
    // Un accès d'un autre document n'est pas ici ; la porte fermée, personne n'entre.
    let mut g = porte.guichet.lock().expect("le guichet");
    let Droits::Membrane(chez) = &mut g.etat.accords[0].droits else {
        panic!("une membrane");
    };
    let le_sien = std::mem::replace(&mut chez.document, "un autre".into());
    drop(g);
    porte.app.suivre_la_porte_publique();
    assert_eq!(textes(&porte), [""; 0]);
    let mut g = porte.guichet.lock().expect("le guichet");
    assert!(g.etat.suivre_le_document("un autre", &le_sien));
    drop(g);
    porte.app.suivre_la_porte_publique();
    assert_eq!(textes(&porte).len(), 2);
    porte.app.lancement.agents.publique = None;
    porte.app.suivre_les_marques();
    assert_eq!(textes(&porte), [""; 0]);
}

/// **Se peint vraiment**, là où elle se touche.
#[test]
fn acces_560_la_marque_se_peint_ou_elle_se_touche() {
    let mut porte = marquee("acces-560-peinte");
    let (x, y, l, h) = porte.app.marques_montrees()[0].place;
    let taille = porte.app.taille_de_la_fenetre();
    let taille = (taille.0 as u32, taille.1 as u32);
    let bande = |app: &GlucoseApp| -> Vec<u8> {
        let p = app.pixmap.as_ref().expect("une image");
        let ligne = |j: u32| (x as u32..(x + l) as u32).map(move |i| (i, j));
        (y as u32..(y + h) as u32)
            .flat_map(ligne)
            .map(|(i, j)| p.pixel(i, j).expect("dans l'image").red())
            .collect()
    };
    porte.app.une_image_sans_fenetre(taille);
    let avec = bande(&porte.app);
    retirer(&porte.guichet);
    porte.app.suivre_la_porte_publique();
    porte.app.une_image_sans_fenetre(taille);
    let sans = bande(&porte.app);
    assert!(
        avec.iter().max() > sans.iter().max(),
        "le texte est plus clair que le canevas"
    );
}

/// **La toucher demande** ; laisser ne change rien, reprendre ferme à la seconde, sur le disque aussi.
#[test]
fn acces_560_la_marque_se_touche_pour_reprendre_l_acces() {
    for reprendre in [false, true] {
        let mut porte = marquee("acces-560-touchee");
        // Même celle d'une membrane qu'elle ne fait que lire.
        toucher(&mut porte, usize::from(reprendre));
        let (q, _) = porte.app.ui.question.as_ref().expect("la question");
        assert_eq!(q.titre, "Meta (meta.ai) travaille dans « Missions »");
        assert_eq!(
            q.choix[q.focus].1,
            Touche::Annuler,
            "Entrée lui laisse l'accès"
        );
        repondre(
            &mut porte.app,
            if reprendre {
                AUTORISER
            } else {
                Touche::Annuler
            },
        );
        assert_eq!(textes(&porte).is_empty(), reprendre);
        let dit = porte.appeler("glucose_lire", &Json::objet([]));
        assert_eq!(dit.starts_with("401"), reprendre, "{dit}");
        let garde = accords::charger(&porte.app.disque.porte_publique).expect("lu");
        assert!(!reprendre || garde.accords.is_empty());
    }
    // À côté de la marque, le clic va au canevas.
    let mut porte = marquee("acces-560-a-cote");
    let (x, y, ..) = porte.app.marques_montrees()[0].place;
    assert!(!porte.app.cliquer_une_marque(Pointer { x: x - 2.0, y }));
    assert!(porte.app.ui.question.is_none());
}

/// **Montrer ce qu'elle a posé** : ses nœuds, où qu'on les ait mis sur ce tableau ; pas celui où l'utilisateur a
/// écrit depuis, ni ce qu'elle n'a fait que déplacer. Rien ne s'efface.
#[test]
fn acces_560_montrer_ce_qu_elle_a_pose() {
    let mut porte = marquee("acces-560-montrer");
    let poser = |porte: &mut Porte, id: &str| {
        let n = Json::objet([
            ("id", Json::from(id)),
            ("texte", Json::from(format!("De {id}."))),
        ]);
        let dit = porte.appeler("glucose_poser_texte", &n);
        assert!(
            dit.starts_with("200") && !dit.contains("isError\":true"),
            "{dit}"
        );
    };
    for id in ["un", "deux", "trois"] {
        poser(&mut porte, id);
    }
    let app = &mut porte.app;
    app.consigner();
    let tableau = app.store.project.active_board_id.clone();
    let siens: Vec<String> = (app.store.poses_par("Meta (meta.ai)", &tableau)).ici;
    assert_eq!(siens.len(), 3, "{siens:?}");
    // Il récrit l'un, et sort l'autre de la membrane.
    app.store
        .ecrire_le_texte(&tableau, &siens[0], "De moi, maintenant.");
    app.consigner();
    app.store.select_annotation(siens[1].clone(), false);
    app.store.move_selected(&tableau, 5000.0, 5000.0);
    app.store.clear_selection();
    app.consigner();
    let version = app.store.version;
    toucher(&mut porte, 0);
    repondre(&mut porte.app, Touche::Choix(0));
    let app = &porte.app;
    let mut choisis: Vec<&String> = app.store.selected_annotation_ids.iter().collect();
    choisis.sort();
    let mut voulus: Vec<&String> = siens[1..].iter().collect();
    voulus.sort();
    assert_eq!(choisis, voulus);
    assert_eq!(app.store.version, version, "rien n'a changé");
    let dit = app.ui.toast_message().expect("un mot");
    assert!(
        dit.contains("2 nœuds") && dit.contains("Laissé de côté : 1 nœud"),
        "{dit}"
    );
}
