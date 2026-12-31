use super::*;
use crate::ui::decision::Part;
use tiny_skia::{Color, Paint, Rect, Transform};

/// Peint un rectangle opaque sur les lignes `haut..bas`, sur toute la largeur.
fn bande(haut: u32, bas: u32, gris: u8) -> impl FnMut(&mut PixmapMut) {
    move |p: &mut PixmapMut| {
        let mut peinture = Paint::default();
        peinture.set_color(Color::from_rgba8(gris, gris, gris, 255));
        let rect = Rect::from_ltrb(0.0, haut as f32, p.width() as f32, bas as f32).expect("rect");
        p.fill_rect(rect, &peinture, Transform::identity(), None);
        // Un bord, comme en a tout ce qui se montre : sans lui, le bas serait un fond uni.
        peinture.set_color(Color::from_rgba8(1, 1, 1, 255));
        let bord = Rect::from_ltrb(0.0, bas as f32 - 1.0, p.width() as f32, bas as f32);
        p.fill_rect(bord.expect("rect"), &peinture, Transform::identity(), None);
    }
}

/// **Rien d'écrit, rien à poser** : la carte ne reçoit pas une texture transparente.
#[test]
fn test_rien_d_ecrit_ne_pose_rien() {
    let mut d = Decision::default();
    assert!(d.peindre((40, 30), None, |_| {}).is_none());
    assert!(d.pixels(&d.cle()).is_none());
}

/// **La tranche est exactement ce qui porte de l'encre** : posée à sa première ligne, haute de
/// ce qu'il faut, et ses pixels sont ceux qu'on a peints.
#[test]
fn test_la_tranche_est_ce_qui_porte_de_l_encre() {
    let mut d = Decision::default();
    let posee = d
        .peindre((40, 30), None, bande(10, 20, 200))
        .expect("posée");
    assert_eq!((posee.pose.y, posee.pose.hauteur), (10.0, 10.0));
    assert_eq!(posee.pose.largeur, 40.0);
    assert_eq!(posee.identite, IDENTITE);
    let pixels = d
        .pixels(posee.cle.nom().expect("un nom"))
        .expect("les pixels de cette clé");
    let pixels = pixels.vue();
    assert_eq!((pixels.width(), pixels.height()), (40, 10));
    assert_eq!(pixels.pixel(5, 5).map(|p| p.red()), Some(200));
}

/// **Une image identique garde sa clé** : une question immobile ne repart pas sur le bus. Une
/// image changée en prend une neuve, et l'ancienne clé ne répond plus.
#[test]
fn test_la_cle_ne_change_que_si_les_pixels_changent() {
    let mut d = Decision::default();
    let premiere = d
        .peindre((40, 30), None, bande(10, 20, 200))
        .expect("posée")
        .cle;
    let meme = d
        .peindre((40, 30), None, bande(10, 20, 200))
        .expect("posée")
        .cle;
    assert_eq!(premiere, meme, "les mêmes pixels, la même clé");
    let autre = d
        .peindre((40, 30), None, bande(10, 20, 90))
        .expect("posée")
        .cle;
    assert_ne!(premiere, autre, "d'autres pixels, une autre clé");
    assert!(
        d.pixels(premiere.nom().expect("un nom")).is_none(),
        "l'ancienne clé ne répond plus"
    );
    assert!(d.pixels(autre.nom().expect("un nom")).is_some());
}

/// **Une lettre ne renvoie que ses lignes** (fiche 724) ; et une feuille qui glisse sans changer ne renvoie rien.
#[test]
fn reprise_724_la_carte_ne_recoit_que_ce_qui_change() {
    let mut d = Decision::default();
    let premiere = (d.peindre((40, 60), None, bande(10, 40, 200)))
        .expect("posée")
        .cle;
    let tout = d.pixels(premiere.nom().expect("un nom"));
    assert!(matches!(tout, Some(Pixels::Pretes(_))), "elle part entière");
    let lettre = |p: &mut PixmapMut| {
        bande(10, 40, 200)(p);
        bande(12, 14, 90)(p);
        bande(30, 31, 90)(p);
    };
    let seconde = d.peindre((40, 60), None, lettre).expect("posée").cle;
    match d.pixels(seconde.nom().expect("un nom")) {
        Some(Pixels::Reprises {
            depuis,
            lignes,
            vue,
        }) => {
            assert!(depuis == premiere);
            assert_eq!(lignes, &[2..4, 20..21][..]);
            assert_eq!(vue.pixel(0, 2).map(|p| p.red()), Some(90));
            assert_eq!(vue.pixel(0, 4).map(|p| p.red()), Some(200));
        }
        _ => panic!("toute la feuille repart"),
    }
    let la = d.peindre((40, 60), None, bande(10, 40, 7)).expect("posée");
    let glisse = d.peindre((40, 60), None, bande(15, 45, 7)).expect("posée");
    assert!(glisse.cle == la.cle, "elle repart pour avoir glissé");
    assert_eq!(glisse.pose.y, 15.0);
    // D'une autre taille, elle repart entière.
    let grande = (d.peindre((40, 60), None, bande(15, 50, 7)))
        .expect("posée")
        .cle;
    let tout = d.pixels(grande.nom().expect("un nom"));
    assert!(matches!(tout, Some(Pixels::Pretes(_))));
}

/// **Ce que l'image précédente avait écrit s'efface** : une question fermée ne reste pas dans
/// le tampon, et la tranche suivante ne la porte pas.
#[test]
fn test_l_image_precedente_s_efface() {
    let mut d = Decision::default();
    d.peindre((40, 60), None, bande(10, 20, 200))
        .expect("posée");
    let posee = d
        .peindre((40, 60), None, bande(40, 50, 200))
        .expect("posée");
    assert_eq!((posee.pose.y, posee.pose.hauteur), (40.0, 10.0));
    assert!(
        d.peindre((40, 60), None, |_| {}).is_none(),
        "plus rien d'écrit"
    );
}

/// **Une fenêtre qui s'ouvre sur un message passe avant les nœuds qui attendent leur texture** : la
/// carte tient encore la tranche du message, et l'étirerait sur tout l'écran jusqu'à leur dernier.
#[test]
fn decision_243_une_fenetre_ne_montre_pas_le_message_etire() {
    let Some((peripherique, file)) = crate::present::banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let mut envoi = crate::present::envoi::Envoi::nouveau(&peripherique, &file);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut scene = crate::present::scene_gpu::SceneGpu::nouvelle(&peripherique, format);
    let mut d = Decision::default();
    let mut image = |a_poser: &[APoser]| {
        scene.ouvrir();
        // Sans budget, une seule texture par image : le téléphone.
        let demandes = (a_poser, &[][..], std::time::Duration::ZERO);
        scene.assurer(&peripherique, &mut envoi, demandes, &|_| {
            Pixmap::new(4, 4).map(crate::present::scene_gpu::Pixels::Rendues)
        });
        let decision = a_poser.last().expect("la décision, posée en dernier");
        scene.connait(&decision.identite, &decision.cle)
    };
    let message = d
        .peindre((40, 60), None, bande(40, 50, 200))
        .expect("posée");
    assert!(image(&[message]), "le message, seul");
    let fenetre = d.peindre((40, 60), None, bande(0, 60, 90)).expect("posée");
    let noeud = |i: usize| APoser {
        saisie: false,
        identite: format!("noeud{i}").as_str().into(),
        cle: format!("noeud{i}@0").as_str().into(),
        ..fenetre.clone()
    };
    let mut a_poser: Vec<APoser> = (0..5).map(noeud).collect();
    a_poser.push(fenetre);
    assert!(
        image(&a_poser),
        "la fenêtre, dans l'image même où elle s'ouvre"
    );
}

/// **Retirer**, c'est ne plus rien prêter à la carte.
#[test]
fn test_retirer_ne_prete_plus_rien() {
    let mut d = Decision::default();
    let cle_posee = d
        .peindre((40, 30), None, bande(10, 20, 200))
        .expect("posée")
        .cle;
    d.retirer();
    assert!(d.pixels(cle_posee.nom().expect("un nom")).is_none());
}

/// Le groupe entier, comme les deux voies le peignent.
fn peindre_le_groupe(
    d: &mut Decision,
    app: &mut crate::app::GlucoseApp,
    taille: (u32, u32),
) -> Option<APoser> {
    let montre = (app.renderer).image_des_barres(&app.store, &app.ui, (taille, Part::Tout));
    let (renderer, store, ui) = (&mut app.renderer, &app.store, &app.ui);
    let main = crate::params::Pointer::NULLE_PART;
    d.peindre(taille, montre, |vue| {
        renderer.poser_ce_qui_attend_une_decision(vue, store, ui, main)
    })
}

type Geste = fn(&mut crate::app::GlucoseApp);

/// Ce qui change les barres : chacun doit les repeindre, et l'image gardée d'après être la leur.
const CHANGEMENTS: [(&str, Geste); 9] = [
    ("un second nœud choisi", |a| {
        a.store.select_annotation("b".into(), true)
    }),
    ("une flèche choisie", |a| {
        a.store.select_annotation("f".into(), false)
    }),
    ("une image choisie", |a| {
        a.store.select_image("i".into(), false)
    }),
    ("son verrou", |a| {
        let b = a.store.active_board_mut().expect("un tableau");
        b.images.iter_mut().for_each(|i| i.locked = true);
    }),
    ("rien que « a »", |a| {
        a.store.select_annotation("a".into(), false)
    }),
    ("le thème", |a| {
        a.renderer.theme.text_muted = tiny_skia::Color::from_rgba8(9, 200, 90, 255)
    }),
    ("l'échelle", |a| a.ui.scale_factor = 1.5),
    ("une marge de l'écran", |a| a.ui.marges.droite = 200.0),
    // Entier dès sa première image : en plein fondu, deux images d'un même message n'ont pas les mêmes points.
    ("un message", |a| {
        a.ui.current_toast = Some(crate::ui::Toast::pendant_un_travail("Enregistré"))
    }),
];

fn trois_noeuds() -> crate::app::GlucoseApp {
    use glucose_core::types::{Annotation, BoardImage};
    let mut app = crate::app::GlucoseApp::new();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    for (id, x) in [("a", 0.0), ("b", 400.0)] {
        app.store
            .add_annotation(&board, Annotation::text(id, x, 0.0, "un texte"));
    }
    app.store
        .add_annotation(&board, Annotation::arrow("f", 0.0, 0.0, 200.0, 100.0));
    app.store
        .add_image(&board, BoardImage::new("i", 0.0, 400.0, 100.0, 100.0));
    app.store.select_annotation("a".into(), false);
    app
}

/// **Un bloc choisi, et la barre ne se repeint pas** (fiche 636) : la vue peut bouger, rien d'elle n'a changé. Ce qui la change
/// la repeint, une fois. Que l'image gardée soit la bonne, [`super::assert_la_meme_image`] le dit à chaque image gardée.
#[test]
fn barre_636_elle_ne_se_repeint_que_changee() {
    let (mut app, mut d) = (trois_noeuds(), Decision::default());
    let taille = (1280, 720);
    let premiere = peindre_le_groupe(&mut d, &mut app, taille).expect("la barre se montre");
    for pas in 1..5 {
        app.store.active_board_mut().expect("un tableau").viewport.x += f64::from(pas);
        let gardee = peindre_le_groupe(&mut d, &mut app, taille).expect("elle se montre encore");
        assert_eq!(
            (gardee.cle, gardee.pose),
            (premiere.cle.clone(), premiere.pose)
        );
    }
    assert_eq!(d.releves, 1, "elle s'est repeinte pour les mêmes points");
    for (nom, geste) in CHANGEMENTS {
        let avant = d.releves;
        geste(&mut app);
        let montree = peindre_le_groupe(&mut d, &mut app, taille).expect(nom);
        assert_eq!(d.releves, avant + 1, "{nom} : elle se repeint");
        let mut neuve = Decision::default();
        let attendue = peindre_le_groupe(&mut neuve, &mut app, taille).expect(nom);
        assert_eq!(montree.pose, attendue.pose, "{nom}");
        assert!(
            d.posee == neuve.posee,
            "{nom} : les points d'une image neuve"
        );
    }
    app.ui.current_toast = None;
    let avant = d.releves;
    peindre_le_groupe(&mut d, &mut app, taille);
    peindre_le_groupe(&mut d, &mut app, taille);
    assert_eq!(
        d.releves,
        avant + 1,
        "le message parti, elle se garde de nouveau"
    );
    peindre_le_groupe(&mut d, &mut app, (1000, 720));
    assert_eq!(d.releves, avant + 2, "une fenêtre d'une autre taille");
}

/// Retirée puis revenue telle quelle, elle se repose.
#[test]
fn barre_636_retiree_elle_revient() {
    let (mut app, mut d) = (trois_noeuds(), Decision::default());
    let premiere = peindre_le_groupe(&mut d, &mut app, (1280, 720)).expect("la barre se montre");
    d.retirer();
    let revenue = peindre_le_groupe(&mut d, &mut app, (1280, 720)).expect("elle revient");
    assert_eq!(revenue.pose, premiere.pose);
}

/// Ce que la carte montre, composé comme elle : chaque texture à sa place, l'une sur l'autre.
fn composer(taille: (u32, u32), d: &Decision, poses: &[APoser]) -> Pixmap {
    let mut image = Pixmap::new(taille.0, taille.1).expect("une image");
    image.fill(tiny_skia::Color::from_rgba8(90, 140, 60, 255));
    for a in poses {
        let texture = d.pixels(a.cle.nom().expect("un nom")).expect("ses pixels");
        let texture = texture.vue();
        let echelle = |pose: f32, texture: u32| pose / texture as f32;
        let (sx, sy) = (
            echelle(a.pose.largeur, texture.width()),
            echelle(a.pose.hauteur, texture.height()),
        );
        let place = tiny_skia::Transform::from_row(sx, 0.0, 0.0, sy, a.pose.x, a.pose.y);
        let peinture = tiny_skia::PixmapPaint {
            opacity: a.pose.opacite,
            ..Default::default()
        };
        image.draw_pixmap(0, 0, texture, &peinture, place, None);
    }
    image
}

/// **Le voile posé par la carte montre ce que le processeur peignait** (fiche 708), à un niveau près : un message et une barre
/// s'assombrissent, la question reste nette, une feuille du téléphone aussi. Et rien ne repart quand rien ne change.
#[test]
fn neuve_708_le_voile_de_la_carte_est_celui_du_processeur() {
    use crate::ui::question::{Question, Reponse, Suite};
    let taille = (400, 800);
    for feuille in [false, true] {
        let mut app = trois_noeuds();
        app.ui.current_toast = Some(crate::ui::Toast::pendant_un_travail("Un message"));
        if feuille {
            app.basculer_l_interface();
            app.ui.neuve.as_mut().expect("allumée").etroite = true;
            app.ouvrir_le_menu_du_nom();
        } else {
            let choix = vec![("Oui".to_string(), Reponse::Oui)];
            let question = Question {
                titre: "Vraiment ?".into(),
                choix,
                ..Default::default()
            };
            app.ui.question = Some((question, Suite::Reglages));
        }
        app.ui.current_toast = Some(crate::ui::Toast::pendant_un_travail("Un message"));
        let main = crate::params::Pointer::NULLE_PART;
        let mut attendue = Pixmap::new(taille.0, taille.1).expect("une image");
        attendue.fill(tiny_skia::Color::from_rgba8(90, 140, 60, 255));
        let (renderer, store, ui) = (&mut app.renderer, &app.store, &app.ui);
        renderer.poser_ce_qui_attend_une_decision(&mut attendue.as_mut(), store, ui, main);
        let mut d = Decision::default();
        let mut poses = |d: &mut Decision| {
            let mut poses = Vec::new();
            let mut dessus = Pixmap::new(taille.0, taille.1).expect("une couche");
            crate::app::peinture::poser_la_decision(
                (&mut dessus, d),
                &mut poses,
                (renderer, store, ui, main),
            );
            poses
        };
        let premiere = poses(&mut d);
        let noms: Vec<_> = premiere.iter().filter_map(|a| a.identite.nom()).collect();
        // La feuille descend jusqu'au bord : son bas, vide, est une ligne que la carte étire.
        let voulus = ["derriere", "voile", "decision", "decision-fond"];
        assert_eq!(noms, voulus[..3 + usize::from(feuille)]);
        let image = composer(taille, &d, &premiere);
        let pire = image
            .data()
            .iter()
            .zip(attendue.data())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(pire <= Some(2), "feuille : {feuille}, {pire:?} niveaux");
        let suivante = poses(&mut d);
        let cles = |p: &[APoser]| p.iter().map(|a| a.cle.clone()).collect::<Vec<_>>();
        assert_eq!(cles(&suivante), cles(&premiere), "rien ne repart");
        let feuille_seule = d
            .pixels(premiere[2].cle.nom().expect("un nom"))
            .expect("ses pixels");
        let hauteur = feuille_seule.vue().height();
        assert!(hauteur < taille.1, "tout l'écran repart encore");
        if let Some(fond) = premiere.get(3) {
            let ligne = d.pixels(fond.cle.nom().expect("un nom")).expect("elle");
            assert_eq!(ligne.vue().height(), 1);
            assert_eq!(fond.pose.y + fond.pose.hauteur, taille.1 as f32);
            assert_eq!(premiere[2].pose.y + hauteur as f32, fond.pose.y);
        }
        d.retirer();
        assert!(d.le_fond().is_none());
    }
}

/// **« Chercher », ouvert au téléphone, n'envoie que ce qui s'y lit** (fiche 724) : dessous, la feuille est vide jusqu'au bord.
#[test]
fn reprise_724_le_bas_vide_de_la_feuille_est_une_ligne() {
    let (mut app, taille) = (trois_noeuds(), (1080, 2400));
    app.basculer_l_interface();
    app.ui.scale_factor = 2.75;
    app.ui.neuve.as_mut().expect("allumée").etroite = true;
    app.executer(crate::commandes::Commande::Chercher);
    let mut d = Decision::default();
    let mut dessus = Pixmap::new(taille.0, taille.1).expect("une couche");
    let mut poses = Vec::new();
    let main = crate::params::Pointer::NULLE_PART;
    let (renderer, store, ui) = (&mut app.renderer, &app.store, &app.ui);
    let vers = (&mut dessus, &mut d);
    crate::app::peinture::poser_la_decision(vers, &mut poses, (renderer, store, ui, main));
    let (_, haute) = d.posee.as_ref().expect("la feuille");
    let fond = d.le_fond().expect("son bas").pose;
    assert_eq!(fond.y + fond.hauteur, taille.1 as f32);
    assert!(haute.height() * 2 < taille.1, "{} lignes", haute.height());
}
