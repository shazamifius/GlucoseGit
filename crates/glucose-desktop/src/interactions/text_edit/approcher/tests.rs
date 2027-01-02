//! Fiche 756 : on écrit de loin, et l'on se voit écrire ; fini, la vue est celle d'avant, au pixel.

use super::*;
use glucose_core::membrane_focus::ScreenSize;
use glucose_core::types::Annotation;

/// Deux textes vus de loin, le second juste sous le premier.
fn de_loin(echelle: f64) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    app.store.project.boards[0].annotations.clear();
    for (id, y) in [("un", 1500.0), ("deux", 1620.0)] {
        let mut a = Annotation::text(id, 2400.0, y, "Nour, mécanicienne");
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(300.0), Some(52.0));
        }
        app.store.add_annotation(&tableau, a);
    }
    app.store.clear_selection();
    let vue = Viewport {
        x: 31.25,
        y: 47.5,
        scale: echelle * app.densite(),
    };
    app.store.set_viewport(&tableau, vue);
    app
}

fn ecrire(app: &mut GlucoseApp, id: &str) {
    app.start_text_edit(id.into(), "Nour, mécanicienne".into());
    assert_eq!(app.attente_de_la_saisie(), None);
}

/// Les images passent jusqu'à ce que la vue soit posée ; rend combien.
fn voler(app: &mut GlucoseApp) -> usize {
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = ScreenSize {
        width: f64::from(l),
        height: f64::from(h),
    };
    let tableau = app.store.project.active_board_id.clone();
    for n in 0..600 {
        let Some(vue) = app.vol.avancer(app.store.viewport(), ecran, 1.0 / 60.0) else {
            return n;
        };
        app.store.set_viewport(&tableau, vue);
    }
    panic!("elle n'arrive jamais");
}

/// Il finit, et le temps d'un second clic passe.
fn finir(app: &mut GlucoseApp) {
    app.commit_editing();
    let avant = app.ou_va_la_vue();
    assert!(app.attente_de_la_saisie().is_some_and(|ms| ms <= 400));
    assert_eq!(app.ou_va_la_vue(), avant, "pas avant un second clic");
    if let Some(a) = app.attentes.approcher.aller.as_mut() {
        a.finie = a.finie.and_then(|t| t.checked_sub(DOUBLE_CLIC));
    }
    app.attente_de_la_saisie();
}

/// Le bloc qu'on écrit est entier dans ce qui se voit.
fn se_voit(app: &GlucoseApp, id: &str) -> bool {
    let (droite, bas) = app.ce_qui_se_voit();
    let r = app.emprise_vue(id).expect("le bloc");
    let vue = app.store.viewport();
    let (a, b) = (
        vue.vers_l_ecran((r.left, r.top)),
        vue.vers_l_ecran((r.right(), r.bottom())),
    );
    a.0 >= 0.0
        && a.1 >= f64::from(app.ui.header_height())
        && b.0 <= f64::from(droite)
        && b.1 <= f64::from(bas)
}

#[test]
fn approcher_613_on_se_voit_ecrire_puis_tout_revient_au_pixel() {
    for clavier in [0.0, 400.0] {
        let mut app = de_loin(0.3);
        app.ui.marges.clavier = clavier;
        let avant = app.store.viewport();
        ecrire(&mut app, "un");
        assert!(voler(&mut app) > 5, "elle glisse, elle ne saute pas");
        assert_eq!(app.store.viewport().scale, app.densite());
        assert!(se_voit(&app, "un"), "clavier {clavier}");
        finir(&mut app);
        voler(&mut app);
        assert_eq!(app.store.viewport(), avant, "au pixel");
        assert_eq!(app.attente_de_la_saisie(), None);
        assert!(app.attentes.approcher.aller.is_none(), "plus rien à rendre");
    }
}

/// Lisible, rien ne bouge, ni à l'aller ni au retour.
#[test]
fn approcher_613_lisible_rien_ne_bouge() {
    let mut app = de_loin(0.8);
    let avant = app.store.viewport();
    ecrire(&mut app, "un");
    assert!(!app.vol.en_cours());
    app.commit_editing();
    assert_eq!(app.attente_de_la_saisie(), None);
    assert!(!app.vol.en_cours());
    assert_eq!(app.store.viewport(), avant);
}

/// **La main a bougé la vue : elle y reste**, d'un pixel comme d'un vol qu'elle a demandé.
#[test]
fn approcher_613_la_main_a_choisi() {
    for par_un_vol in [false, true] {
        let mut app = de_loin(0.3);
        ecrire(&mut app, "un");
        voler(&mut app);
        let tableau = app.store.project.active_board_id.clone();
        let mut vue = app.store.viewport();
        vue.x += 1.0;
        match par_un_vol {
            true => app.vol.voler_vers(vue),
            false => app.store.set_viewport(&tableau, vue),
        }
        app.commit_editing();
        assert_eq!(app.attente_de_la_saisie(), None);
        assert!(app.attentes.approcher.aller.is_none());
        voler(&mut app);
        assert_eq!(app.store.viewport(), vue);
    }
}

/// **Deux textes de suite : un aller, un retour**, que le second s'ouvre avant ou après que la vue reparte.
#[test]
fn approcher_613_deux_textes_de_suite_un_seul_aller_retour() {
    for reparti in [false, true] {
        let mut app = de_loin(0.3);
        let avant = app.store.viewport();
        ecrire(&mut app, "un");
        voler(&mut app);
        let pres = app.store.viewport();
        if reparti {
            finir(&mut app);
            assert_eq!(app.ou_va_la_vue(), avant);
        }
        ecrire(&mut app, "deux");
        voler(&mut app);
        assert_eq!(app.store.viewport().scale, app.densite());
        assert!(reparti || app.store.viewport() == pres, "il se voyait déjà");
        finir(&mut app);
        voler(&mut app);
        assert_eq!(app.store.viewport(), avant, "reparti : {reparti}");
    }
}

/// **Taper pendant que la vue arrive, ou contre le bord**, ne la rend pas à la main : elle revient quand même.
#[test]
fn approcher_613_la_frappe_ne_perd_pas_le_retour() {
    let mut app = de_loin(0.3);
    let avant = app.store.viewport();
    ecrire(&mut app, "un");
    for _ in 0..40 {
        let tape = super::super::keys::Command::Insert("et encore\n".into());
        app.apply_text_command(tape, false);
        app.attente_de_la_saisie();
    }
    voler(&mut app);
    assert_eq!(app.store.viewport().scale, app.densite());
    finir(&mut app);
    voler(&mut app);
    assert_eq!(app.store.viewport(), avant);
}

/// Un bouton encore posé, rien ne bouge sous lui ; un nœud qu'on emporte ensuite : il travaille ici.
#[test]
fn approcher_613_la_main_posee_attend_et_la_main_qui_emporte_reste() {
    let mut app = de_loin(0.3);
    app.toucher.doigts.seul = true;
    ecrire(&mut app, "un");
    assert!(!app.vol.en_cours(), "le doigt est encore là");
    app.toucher.doigts.seul = false;
    app.attente_de_la_saisie();
    voler(&mut app);
    let pres = app.store.viewport();
    app.commit_editing();
    app.attente_de_la_saisie();
    app.is_dragging_item = true;
    assert_eq!(app.attente_de_la_saisie(), None);
    app.is_dragging_item = false;
    app.attente_de_la_saisie();
    assert!(!app.vol.en_cours());
    assert_eq!(app.store.viewport(), pres);
}

/// **Le mot d'une flèche** : aussi petit que le reste, il s'approche et revient pareil.
#[test]
fn approcher_613_le_mot_d_une_fleche_aussi() {
    let mut app = de_loin(0.3);
    let tableau = app.store.project.active_board_id.clone();
    let mut f = Annotation::arrow("f", 2400.0, 1000.0, 2400.0, 1400.0);
    if let Annotation::Arrow { text, .. } = &mut f {
        *text = Some("déteste".into());
    }
    app.store.add_annotation(&tableau, f);
    app.store.clear_selection();
    let avant = app.store.viewport();
    app.start_text_edit("f".into(), "déteste".into());
    app.attente_de_la_saisie();
    voler(&mut app);
    let vue = app.store.viewport();
    assert_eq!(vue.scale, app.densite());
    let (x, y) = vue.vers_l_ecran((2400.0, 1200.0));
    let (droite, bas) = app.ce_qui_se_voit();
    assert!(x > 0.0 && x < f64::from(droite), "{x}");
    assert!(y > f64::from(app.ui.header_height()) && y < f64::from(bas));
    finir(&mut app);
    voler(&mut app);
    assert_eq!(app.store.viewport(), avant);
}

/// **Le clavier sort une fois la vue approchée** : le bloc remonte, et une ligne d'air le sépare du clavier ; le retour n'est pas
/// perdu.
#[test]
fn approcher_613_le_clavier_qui_sort_laisse_de_l_air() {
    for en_route in [false, true] {
        let mut app = de_loin(0.3);
        let tableau = app.store.project.active_board_id.clone();
        // Le texte touché, tout en bas de l'écran.
        let (_, h) = app.taille_de_la_fenetre();
        let mut vue = app.store.viewport();
        vue.y += f64::from(h) - 60.0 - vue.vers_l_ecran((0.0, 1_500.0)).1;
        app.store.set_viewport(&tableau, vue);
        ecrire(&mut app, "un");
        if !en_route {
            voler(&mut app);
        }
        app.ui.marges.clavier = 400.0;
        app.garder_la_ligne_en_vue();
        voler(&mut app);
        let bas = app.emprise_vue("un").expect("le bloc").bottom();
        let bas = app.store.viewport().vers_l_ecran((0.0, bas)).1;
        let libre = f64::from(app.ce_qui_se_voit().1) - bas;
        assert!(libre > 8.0, "en route {en_route} : {libre} pixels d'air");
        app.ui.marges.clavier = 0.0;
        finir(&mut app);
        voler(&mut app);
        assert_eq!(app.store.viewport(), vue);
    }
}

/// **617 et 613 ensemble : quelqu'un range le bloc qu'on écrit de tout près** : il reste où il était à l'écran, à la même échelle, même si
/// la vue volait encore ; fini, l'échelle d'avant revient, autour de lui ; et « Revenir » ramène à la vue qu'on connaissait, pas à
/// celle de la frappe.
#[test]
fn approcher_617_le_bloc_range_pendant_qu_on_l_ecrit_de_pres() {
    use crate::agents::json::Json;
    for en_vol in [false, true] {
        let mut app = de_loin(0.2);
        let (ici, connue) = (
            app.store.project.active_board_id.clone(),
            app.store.viewport(),
        );
        let a_l_ecran = |app: &GlucoseApp, vue: Viewport| {
            let b = app.store.active_board().expect("un tableau");
            let r = b.annotation("un").and_then(Annotation::rect).expect("lui");
            vue.vers_l_ecran((r.left, r.top))
        };
        ecrire(&mut app, "un");
        if !en_vol {
            voler(&mut app);
        }
        let pres = app.ou_va_la_vue();
        let (avant, de_loin) = (a_l_ecran(&app, pres), a_l_ecran(&app, connue));
        assert!(pres.scale > connue.scale);

        let ranger = Json::lire(r#"{"ids":["un"],"nouveau":"Archives"}"#).expect("du JSON");
        (app.executer_pour_un_agent("glucose_ranger", &ranger)).expect("rangé");
        app.suivre_la_saisie_delogee();
        let la = app.store.project.active_board_id.clone();
        assert!(la != ici && app.editing_session.is_some(), "il l'y suit");
        assert!(!app.vol.prendre_le_depart(), "un seul lieu où revenir");
        let pareil = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
                "{a:?} {b:?}"
            );
        };
        assert_eq!(app.ou_va_la_vue().scale, pres.scale, "en vol : {en_vol}");
        pareil(a_l_ecran(&app, app.ou_va_la_vue()), avant);

        assert_eq!(app.attente_de_la_saisie(), None);
        finir(&mut app);
        voler(&mut app);
        assert_eq!(app.store.viewport().scale, connue.scale, "l'échelle connue");
        pareil(a_l_ecran(&app, app.store.viewport()), de_loin);

        assert!(app.revenir(true), "il y a où revenir");
        voler(&mut app);
        let b = app.store.active_board().expect("un tableau");
        assert_eq!((b.id.as_str(), b.viewport), (ici.as_str(), connue));
    }
}

/// Tant d'images, comme la boucle les fait : c'est le temps qui passe qui fait avancer un vol.
fn images(app: &mut GlucoseApp, n: usize) {
    let periode = Duration::from_micros(16_667);
    app.horloge.accorder(periode);
    let mut t = app
        .horloge
        .derniere_presentation()
        .unwrap_or_else(Instant::now);
    for _ in 0..n {
        t += periode;
        app.horloge.presentee(t, true);
        app.bouger_la_camera(1_440, 900);
    }
}

/// **On touche un autre onglet pendant que la vue s'approche, ou revient** (🐞 673) : il garde la sienne, et celui qu'on quitte retrouve
/// celle d'avant. Le vol emportait l'onglet qu'on venait d'ouvrir, qui pouvait paraître vide.
#[test]
fn approcher_673_changer_d_onglet_n_emporte_pas_l_autre() {
    let quand_et_ordre = [
        ("en s'approchant", 6, false),
        ("en s'approchant", 6, true),
        ("en écrivant", 600, false),
        ("en écrivant", 600, true),
        ("en revenant", 6, false),
        ("en revenant", 6, true),
    ];
    for (quand, combien, boucle_d_abord) in quand_et_ordre {
        let mut app = de_loin(0.3);
        let (un, avant) = (
            app.store.project.active_board_id.clone(),
            app.store.viewport(),
        );
        let deux = app.store.add_board("Deux");
        let la_bas = Viewport {
            x: -700.0,
            y: 900.0,
            scale: 2.0,
        };
        app.store.set_viewport(&deux, la_bas);
        app.store.set_active_board_id(&un);
        ecrire(&mut app, "un");
        if quand == "en revenant" {
            voler(&mut app);
            finir(&mut app);
        }
        let partie = app.store.viewport();
        images(&mut app, combien);
        assert_ne!(app.store.viewport(), partie, "{quand} : elle vole");
        app.commit_editing();
        app.store.set_active_board_id(&deux);
        // La boucle regarde la saisie avant l'image, ou après.
        for _ in 0..5 {
            if boucle_d_abord {
                app.attente_de_la_saisie();
            }
            images(&mut app, 1);
            app.attente_de_la_saisie();
        }
        assert_eq!(app.store.viewport(), la_bas, "{quand} : l'autre onglet");
        let vue = app.store.board(&un).expect("le premier").viewport;
        assert_eq!(vue, avant, "{quand} : celui qu'on quitte");
    }
}

/// **Aucun vol ne part sans son tableau** : la seule porte est [`GlucoseApp::voler`].
#[test]
fn approcher_673_tous_les_vols_passent_par_la_meme_porte() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut piles, mut dehors) = (vec![src], Vec::new());
    while let Some(d) = piles.pop() {
        for p in std::fs::read_dir(d)
            .expect("lisible")
            .flatten()
            .map(|e| e.path())
        {
            let nom = p.to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                piles.push(p);
            } else if nom.ends_with(".rs")
                && !nom.contains("test")
                && !nom.ends_with("interactions/vol.rs")
            {
                let dit = std::fs::read_to_string(&p).expect("lisible");
                let prod = dit.split("#[cfg(test)]").next().unwrap_or_default();
                let seul = ["voler_vers(", "viser(", "arriver("]
                    .iter()
                    .any(|f| prod.contains(&format!("self.vol.{f}")));
                dehors.extend(seul.then_some(nom));
            }
        }
    }
    assert!(dehors.is_empty(), "{dehors:?}");
}
