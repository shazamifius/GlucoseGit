//! Au téléphone, chaque champ d'une ligne fait sortir le clavier et reçoit ce qu'il écrit.

use super::super::champs::Frappe;
use super::*;
use crate::dock::champ::{Champ as Nombre, Saisie};
use crate::dock::domains::DomainRename;
use crate::dock::TabId;
use crate::interactions::text_entry::TextEntry;

fn tous() -> [Frappe; 6] {
    [
        Frappe::Code,
        Frappe::Jalon,
        Frappe::Discussion,
        Frappe::Nombre(Nombre::StoryDuree),
        Frappe::Onglet("o".into()),
        Frappe::Domaine("d".into()),
    ]
}

/// Ouvre ce champ, vide, comme son geste l'ouvre.
fn ouvrir(app: &mut GlucoseApp, champ: &Frappe) {
    let dock = &mut app.dock_manager;
    match champ {
        Frappe::Code => {
            app.store.select_annotation("c".into(), false);
            assert!(app.ouvrir_la_roue(), "le nœud se colore");
            app.ui.roue.as_mut().unwrap().code = Some(TextEntry::new(""));
        }
        Frappe::Jalon => dock.temps.nom = Some(TextEntry::default()),
        Frappe::Discussion => {
            dock.toggle_tab(TabId::Discussion);
            dock.discussion.tape = true;
        }
        Frappe::Nombre(n) => {
            dock.toggle_tab(n.panneau());
            dock.champ = Some(Saisie::Frappe {
                champ: *n,
                entree: TextEntry::default(),
            });
        }
        Frappe::Onglet(id) => app.ui.onglets.renomme = Some((id.clone(), TextEntry::new(""))),
        Frappe::Domaine(id) => {
            dock.toggle_tab(TabId::Domains);
            dock.domains.rename = Some(DomainRename {
                domain_id: id.clone(),
                entry: TextEntry::new(""),
            });
        }
    }
}

fn un_tour(app: &mut GlucoseApp, faux: &Faux) {
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
}

fn ecrit(app: &GlucoseApp) -> (String, usize) {
    let (_, texte, choisi) = app.champ_tape().expect("le champ reste ouvert");
    (texte.to_string(), choisi.head)
}

/// Le clavier sort sur le champ, et non sur le nœud qui s'écrivait ; une lettre, une suggestion
/// qui remplace le mot, un effacement, le curseur posé au milieu y arrivent.
#[test]
fn clavier_251_chaque_champ_d_une_ligne_recoit_le_clavier() {
    for champ in tous() {
        let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
        ouvrir(&mut app, &champ);
        un_tour(&mut app, &faux);
        assert!(faux.sorti(), "{champ:?}");
        let genre = match champ {
            Frappe::Nombre(_) => Genre::Nombre,
            _ => Genre::Ligne,
        };
        assert_eq!(faux.genre(), Some(genre), "{champ:?}");
        assert_eq!(faux.tient().texte, "", "{champ:?} : le champ, pas le nœud");
        for (texte, curseur) in [
            ("1", 1),
            ("12", 2),
            ("12", 0),
            ("345", 3),
            ("35", 1),
            ("3", 1),
            ("", 0),
        ] {
            faux.taper(texte, curseur);
            un_tour(&mut app, &faux);
            assert_eq!(ecrit(&app), (texte.into(), curseur), "{champ:?}");
        }
        assert_eq!(
            texte_de(&app),
            "le chat dort",
            "{champ:?} : le nœud n'a rien reçu"
        );
    }
}

/// **La touche Entrée valide chacun d'eux** : le champ se ferme. La discussion, sans clé
/// ici, dit ce qui lui manque et garde ce qu'on a écrit.
#[test]
fn clavier_251_entree_valide_chaque_champ_d_une_ligne() {
    let entree = Key::Named(NamedKey::Enter);
    for champ in tous() {
        let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
        ouvrir(&mut app, &champ);
        un_tour(&mut app, &faux);
        faux.taper("12", 2);
        app.frapper(&crate::interactions::shortcuts::Frappe {
            logique: &entree,
            raccourci: entree.clone(),
            appuyee: true,
            texte: None,
            repetee: false,
        });
        let reste = app.champ_tape().map(|(_, texte, _)| texte.to_string());
        let parle = champ == Frappe::Discussion;
        assert_eq!(reste, parle.then(|| "12".to_string()), "{champ:?}");
        let messages = app.dock_manager.discussion.messages.len();
        assert_eq!(messages, usize::from(parle), "{champ:?}");
        assert_eq!(texte_de(&app), "le chat dort", "{champ:?}");
    }
}

/// Un nom qui porte des accents et des espaces ; une lettre qu'un nombre refuse revient au clavier.
#[test]
fn clavier_251_ce_qu_un_champ_refuse_revient_au_clavier() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    ouvrir(&mut app, &Frappe::Jalon);
    un_tour(&mut app, &faux);
    faux.taper("été à la mer", 12);
    un_tour(&mut app, &faux);
    assert_eq!(ecrit(&app).0, "été à la mer");
    app.dock_manager.temps.nom = None;

    ouvrir(&mut app, &Frappe::Nombre(Nombre::StoryDuree));
    un_tour(&mut app, &faux);
    faux.taper("2x,5", 4);
    un_tour(&mut app, &faux);
    assert_eq!(ecrit(&app).0, "2,5");
    assert_eq!(faux.tient().texte, "2,5", "le clavier l'apprend");
}

/// Un nom proposé, choisi en entier : la première lettre le remplace ; l'effacer le vide.
#[test]
fn clavier_251_un_nom_choisi_se_remplace() {
    for (ecrit_par, attendu) in [("M", "M"), ("", "")] {
        let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
        ouvrir(&mut app, &Frappe::Domaine("d".into()));
        let nom = app.dock_manager.domains.rename.as_mut().unwrap();
        nom.entry = TextEntry::new_choisi("Domaine 1");
        un_tour(&mut app, &faux);
        assert_eq!(faux.tient().selection, (0, 9), "choisi au clavier aussi");
        faux.taper(ecrit_par, ecrit_par.len());
        un_tour(&mut app, &faux);
        assert_eq!(ecrit(&app).0, attendu);
    }
}

/// Le geste retour a rentré le clavier : toucher l'écran sans fermer le champ le ressort.
#[test]
fn clavier_251_toucher_un_champ_ouvert_ressort_le_clavier() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    ouvrir(&mut app, &Frappe::Jalon);
    un_tour(&mut app, &faux);
    faux.rentrer();
    app.redemander_pour_un_champ();
    un_tour(&mut app, &faux);
    assert!(faux.sorti());
}

/// Une valeur choisie en entier se présente vide au clavier, et le premier chiffre la remplace :
/// un chiffre tapé sur une sélection ferait perdre le suivant.
#[test]
fn clavier_251_une_valeur_a_remplacer_se_presente_vide() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    ouvrir(&mut app, &Frappe::Nombre(Nombre::OrdonnerTaille));
    app.dock_manager.champ = Some(Saisie::Frappe {
        champ: Nombre::OrdonnerTaille,
        entree: TextEntry::new_choisi("280"),
    });
    un_tour(&mut app, &faux);
    let tient = faux.tient();
    assert_eq!((tient.texte.as_str(), tient.selection), ("", (0, 0)));
    faux.taper("3", 1);
    un_tour(&mut app, &faux);
    faux.taper("35", 2);
    un_tour(&mut app, &faux);
    assert_eq!(ecrit(&app), ("35".into(), 2));
}

/// **Toucher ailleurs ferme un champ sur tout ce qui s'y est tapé** (🐞 334) : la dernière lettre,
/// que personne n'a encore lue, est dans le nom.
#[test]
fn clavier_334_toucher_ailleurs_garde_la_derniere_lettre() {
    let (mut app, faux) = sur_petit_ecran("le chat dort", 0.0);
    let onglet = app.store.project.active_board_id.clone();
    ouvrir(&mut app, &Frappe::Onglet(onglet.clone()));
    un_tour(&mut app, &faux);
    faux.taper("Recette", 7);
    un_tour(&mut app, &faux);
    faux.taper("Recettes", 8);
    let (w, h) = app.taille_de_la_fenetre();
    let milieu = (f64::from(w) / 2.0, f64::from(h) / 2.0);
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(milieu.0, milieu.1));
    app.handle_mouse_down(winit::event::MouseButton::Left, w, h);
    assert!(app.champ_tape().is_none(), "le champ se ferme");
    let nom = app.store.active_board().map(|b| b.name.to_string());
    assert_eq!(nom.as_deref(), Some("Recettes"));
}

/// **La scène du 557** : dans un nom d'onglet, de domaine, effacer un « é » décomposé, un emoji à teinte, un drapeau n'efface qu'eux ;
/// le clavier qui ne retire que l'accent laisse la lettre.
#[test]
fn neuve_557_effacer_une_lettre_n_en_mange_pas_deux() {
    let noms = |c: &Frappe| matches!(c, Frappe::Onglet(_) | Frappe::Domaine(_));
    for champ in tous().into_iter().filter(noms) {
        for lettre in ["e\u{301}", "\u{1F44D}\u{1F3FD}", "\u{1F1EB}\u{1F1F7}"] {
            let (mut app, faux) = sur_petit_ecran("un nœud", 0.0);
            ouvrir(&mut app, &champ);
            un_tour(&mut app, &faux);
            let entier = format!("ab{lettre}");
            faux.taper(&entier, entier.encode_utf16().count());
            un_tour(&mut app, &faux);
            assert_eq!(ecrit(&app), (entier.clone(), entier.len()), "{champ:?}");
            faux.taper("ab", 2);
            un_tour(&mut app, &faux);
            assert_eq!(
                ecrit(&app),
                ("ab".into(), 2),
                "{champ:?} : {lettre:?} seul s'en va"
            );
        }
        let (mut app, faux) = sur_petit_ecran("un nœud", 0.0);
        ouvrir(&mut app, &champ);
        un_tour(&mut app, &faux);
        for (texte, ou) in [("abe\u{301}", 4), ("abe", 3), ("abe\u{301}", 4)] {
            faux.taper(texte, ou);
            un_tour(&mut app, &faux);
            assert_eq!(ecrit(&app), (texte.into(), texte.len()), "{champ:?}");
        }
    }
}
