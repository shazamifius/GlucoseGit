//! Les épreuves de la repeinture partielle (🐞 185, fiche 422).

use super::super::Regime;
use super::*;
use crate::renderer::{Regard, Renderer};
use glucose_core::types::Viewport;

const LARGEUR: f32 = 420.0;

/// Une formule plus haute que sa ligne : ce qui déborde d'une ligne changée se repeint aussi.
/// Des accents empilés, au-dessus et au-dessous d'une lettre : ils débordent de sa ligne.
const EMPILE: &str =
    "e\u{301}\u{301}\u{301}\u{301}\u{323}\u{323}\u{323}\u{323}\u{323}\u{323}\u{323}\u{323} ";

const FORMULE: &str = "$\\frac{\\frac{a}{b}}{\\frac{c}{d}}$ ";

/// Un long texte : des paragraphes de phrases, avec du gras et du penché, et entre eux ce qui
/// se peint autrement qu'une ligne ordinaire — un titre, une puce, une citation, du code, du
/// LaTeX en ligne et à part, un tableau.
fn long(signes: usize) -> String {
    let phrase =
        "Une phrase ordinaire, avec **du gras** et un peu de *penché*, qui revient à la ligne. ";
    let blocs = [
        "# Un titre\n\n",
        "- une puce\n- une autre, avec `du code`\n\n",
        "> une citation qui dure assez pour revenir à la ligne une fois au moins\n\n",
        "Du LaTeX : $x^2 + \\frac{a}{b}$ dans la phrase.\n\n$$\\int_0^1 f(t)\\,dt$$\n\n",
        "| a | b |\n|---|---|\n| un | deux |\n\n",
    ];
    let mut t = String::new();
    let mut k = 0;
    while t.chars().count() < signes {
        t.push_str(phrase);
        if t.len() % 900 < phrase.len() {
            t.push_str("\n\n");
            t.push_str(blocs[k % blocs.len()]);
            k += 1;
        }
    }
    t
}

/// La carte en saisie qui montre `corps`, à sa hauteur, le curseur à sa fin.
fn carte(renderer: &Renderer, regime: &Regime, corps: &str) -> Composant {
    let fin = glucose_core::text::Selection::at(corps.len());
    carte_choisie(renderer, regime, corps, (fin, LARGEUR))
}

/// La carte en saisie qui montre `corps` à la largeur `largeur`, `selection` choisie.
fn carte_choisie(
    renderer: &Renderer,
    regime: &Regime,
    corps: &str,
    (selection, largeur): (glucose_core::text::Selection, f32),
) -> Composant {
    let kit = renderer.kit();
    let lignes = kit
        .mises_en_page
        .de(
            (kit.typography, kit.math),
            corps,
            largeur,
            crate::renderer::richtext::TextMode::Source,
        )
        .lines
        .len();
    let hauteur = CardLayout::text_card(largeur, 0.0, lignes).height;
    carte_haute(renderer, regime, corps, (selection, largeur, hauteur))
}

/// La carte en saisie qui montre `corps`, sa boîte haute de `hauteur` : d'une page au plus, elle y
/// défile.
fn carte_haute(
    renderer: &Renderer,
    regime: &Regime,
    corps: &str,
    (selection, largeur, hauteur): (glucose_core::text::Selection, f32, f32),
) -> Composant {
    let e = crate::renderer::TextEditSession {
        ann_id: "c".to_string(),
        buffer: corps.to_string(),
        selection,
        goal_x: None,
        blink_timer: std::time::Instant::now(),
        curseur_visible: true,
    };
    regime
        .carte(
            renderer.kit(),
            "c",
            (30.0, 20.0, largeur, hauteur),
            (corps, (96, 165, 250)),
            (Some(&e), None),
        )
        .and_then(|p| p.posee)
        .expect("une carte posée")
}

/// Une frappe : `(où, combien d'octets retirer, quoi mettre)`.
type Frappe = (usize, usize, &'static str);

/// **Après chaque frappe d'une suite mêlée** — insérer à la fin et au milieu, effacer, coller,
/// une ligne ajoutée au milieu puis retirée —, la texture repeinte en partie est identique au
/// pixel à la texture rendue en entier. Et la bande est étroite quand la frappe ne change
/// qu'une ligne : sans quoi l'égalité ne prouverait rien.
#[test]
fn bug_185_la_texture_repeinte_en_partie_est_la_texture_entiere() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let vp = Viewport {
        scale: 1.6,
        x: 20.5,
        y: 10.25,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 4000), 0.0);
    // En tête : une ligne où poser une formule plus haute que sa ligne, et un barré ouvert
    // qu'une frappe fermera — ses lignes gardent leur texte et changent de style.
    let raye = format!("~~{}~", "mot ".repeat(60).trim_end());
    let tete = format!("Avant.\n\nFormule : ici.\n\nAprès.\n\n{raye}\n\n");
    let ici = tete.find("ici").unwrap_or(0);
    let fin_du_raye = tete.find("~\n\n").map_or(0, |i| i + 1);
    let mut corps = tete + &long(4_000);
    let milieu = corps.len() / 2;
    let milieu = (0..=milieu)
        .rev()
        .find(|&i| corps.is_char_boundary(i))
        .unwrap_or(0);
    let suite: Vec<(Frappe, bool)> = vec![
        ((usize::MAX, 0, "a"), true),
        ((usize::MAX, 0, "b"), true),
        ((milieu, 0, "x"), true),
        ((milieu, 1, ""), true),
        ((usize::MAX, 1, ""), true),
        (
            (
                milieu,
                0,
                "un collage de plusieurs mots au milieu du texte, ",
            ),
            false,
        ),
        ((milieu, 0, "\n"), false),
        ((milieu, 1, ""), false),
        ((milieu, 0, "**"), false),
        ((milieu, 2, ""), false),
        ((0, 0, "y"), false),
        ((0, 1, ""), false),
        ((usize::MAX, 0, " fin"), true),
        ((ici, 0, FORMULE), true),
        ((ici, FORMULE.len(), ""), true),
        ((ici, 0, EMPILE), true),
        ((ici, EMPILE.len(), ""), true),
        ((ici, 1, "z"), true),
        ((fin_du_raye, 0, "~"), false),
    ];
    let mut ancien = carte(&renderer, &regime, &corps);
    let mut pixels = ancien.rendre(kit).expect("une texture");
    let mut etroites = 0;
    for ((ou, retirer, mettre), une_ligne) in suite {
        let ou = ou
            .min(corps.len())
            .saturating_sub(if ou == usize::MAX { retirer } else { 0 });
        corps.replace_range(ou..ou + retirer, mettre);
        let neuf = carte(&renderer, &regime, &corps);
        let rangees =
            bande(kit, &ancien, &neuf).expect("deux cartes qui ne diffèrent que d'une frappe");
        let entiere = neuf.rendre(kit).expect("la texture entière");
        assert!(
            repeindre(kit, &ancien, &mut pixels, &neuf),
            "repeinte en partie"
        );
        assert_eq!(
            (pixels.width(), pixels.height()),
            (entiere.width(), entiere.height())
        );
        let ligne = pixels.width() as usize * 4;
        let fausses: Vec<usize> = (0..pixels.height() as usize)
            .filter(|y| pixels.data()[y * ligne..][..ligne] != entiere.data()[y * ligne..][..ligne])
            .collect();
        assert!(
            fausses.is_empty(),
            "après {mettre:?} en {ou} : la texture repeinte en partie n'est pas l'entière, \
             rangées {:?} à {:?} fausses, bande {rangees:?}",
            fausses.first(),
            fausses.last()
        );
        if une_ligne {
            assert!(
                rangees.len() * 4 < neuf.pixels.1 as usize,
                "une frappe d'une ligne repeint {rangees:?} sur {}",
                neuf.pixels.1
            );
            etroites += 1;
        }
        ancien = neuf;
    }
    assert!(etroites >= 6);
}

/// **🐞 475 : un bloc court qui grandit garde un fond de la forme de son contour.** Trop bas pour ses coins, il les a plus
/// petits ; une ligne de plus les agrandit, une de moins les réduit. Ceux du haut restaient de l'ancienne taille : le fond
/// dépassait du ruban. À dix zooms et trois densités.
#[test]
fn bug_475_un_bloc_court_qui_grandit_change_ses_quatre_coins() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let mut du_haut = 0;
    for zoom in [0.7, 0.9, 1.0, 1.2, 1.6, 2.0, 2.3, 3.0, 4.1, 6.0] {
        for densite in [1.0, 1.5, 2.0] {
            let vp = Viewport {
                scale: zoom,
                x: 20.5,
                y: 10.25,
            };
            let regime = Regime::de((vp, densite), Regard::immobile(), (3000, 3000), 0.0);
            let mut ancien = carte(&renderer, &regime, "bon");
            let mut pixels = ancien.rendre(kit).expect("une texture");
            for corps in ["bon\n", "bon\nb", "bon\nb\n\n\nc", "bon\nb\n", "bon", ""] {
                let neuf = carte(&renderer, &regime, corps);
                let rangees = bande(kit, &ancien, &neuf).expect("une frappe les sépare");
                assert!(repeindre(kit, &ancien, &mut pixels, &neuf), "en partie");
                let entiere = neuf.rendre(kit).expect("la texture entière");
                assert!(
                    pixels.data() == entiere.data(),
                    "{corps:?} à {zoom} × {densite} : la bande {rangees:?} laisse un coin d'avant"
                );
                du_haut += usize::from(rangees.start == 0);
                ancien = neuf;
            }
        }
    }
    assert!(du_haut >= 60, "aveugle : {du_haut} fois les coins du haut");
}

/// **Un pointillé se compte sur tout le tour** (CONTOUR-1) : une ligne de plus, et chaque tiret bouge. La bande part alors du haut ;
/// tant que la hauteur ne change pas, elle reste étroite. Un carré, lui, ne change que par le bas.
#[test]
fn contour_709_la_bande_suit_le_contour() {
    use crate::renderer::card::contour::Bord;
    use crate::renderer::card::Couleurs;
    let renderer = Renderer::new();
    let kit = renderer.kit();
    for (contour, entiere_si_elle_grandit) in [(Contour::Pointille, true), (Contour::Carre, false)]
    {
        for zoom in [0.7, 1.0, 1.6, 2.3, 4.1] {
            let vp = Viewport {
                scale: zoom,
                x: 20.5,
                y: 10.25,
            };
            let regime = Regime::de((vp, 1.5), Regard::immobile(), (3000, 3000), 0.0);
            let en_saisie = |corps: &str| {
                let mut c = carte(&renderer, &regime, corps);
                let mut contenu = (*c.contenu).clone();
                if let Contenu::Carte { teinte, .. } = &mut contenu {
                    let mut bord = Bord::default();
                    bord.tour.contour = contour;
                    *teinte = Couleurs { bord, ..*teinte };
                }
                c.contenu = Arc::new(contenu);
                c
            };
            let mut ancien = en_saisie("un\ndeux\ntrois\nquatre");
            let mut pixels = ancien.rendre(kit).expect("une texture");
            for (corps, grandit) in [
                ("un\ndeux\ntroi\nquatre", false),
                ("un\ndeux\ntroi\nquatre\ncinq", true),
                ("un\ndeux\ntroi\nquatre\ncinq\nsix", true),
                ("un\ndeux\ntroi\nquatre", true),
            ] {
                let neuf = en_saisie(corps);
                let rangees = bande(kit, &ancien, &neuf).expect("une frappe les sépare");
                assert_eq!(rangees.start == 0, grandit && entiere_si_elle_grandit);
                assert!(repeindre(kit, &ancien, &mut pixels, &neuf));
                let entiere = neuf.rendre(kit).expect("la texture entière");
                assert!(
                    pixels.data() == entiere.data(),
                    "{contour:?}, {corps:?} à {zoom} : la bande {rangees:?} laisse un tiret d'avant"
                );
                ancien = neuf;
            }
        }
    }
}

/// **Deux mises en page partagent leurs lignes de bord** : une lettre au milieu d'un long texte
/// laisse en commun tout ce qui précède sa ligne, et tout ce qui suit son paragraphe.
#[test]
fn bug_185_les_lignes_partagees() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let mise_en_page = |t: &str| {
        kit.mises_en_page.de(
            (kit.typography, kit.math),
            t,
            LARGEUR,
            crate::renderer::richtext::TextMode::Source,
        )
    };
    let a = long(2_000);
    let mut b = a.clone();
    b.insert(1000, 'x');
    let (la, lb) = (mise_en_page(&a), mise_en_page(&b));
    let (debut, fin) = lignes_partagees((&la, &a), (&lb, &b));
    let n = la.lines.len();
    assert!(
        debut > 0 && fin > 0 && debut + fin < n,
        "{debut} + {fin} sur {n}"
    );
    assert!(
        debut + fin + 3 >= n,
        "une lettre ne change pas plus de trois lignes : {debut} + {fin} sur {n}"
    );
    assert_eq!(lignes_partagees((&la, &a), (&la, &a)), (n, 0));
}

/// **Ce qui ne se compare pas se rend en entier** : une sélection peinte sous le texte, une
/// autre largeur. La bande n'existe pas, et `repeindre` rend l'ancienne texture telle quelle
/// pour qu'on la refasse entière.
#[test]
fn bug_185_ce_qui_ne_se_compare_pas_se_rend_en_entier() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let regime = Regime::de(
        (
            Viewport {
                scale: 1.0,
                x: 0.0,
                y: 0.0,
            },
            1.0,
        ),
        Regard::immobile(),
        (1080, 4000),
        0.0,
    );
    let corps = long(1_000);
    let ancien = carte(&renderer, &regime, &corps);
    let fin = glucose_core::text::Selection::at(corps.len());
    let choisie = |s, l| carte_choisie(&renderer, &regime, &corps, (s, l));
    let selection = choisie(glucose_core::text::Selection::spanning(10, 40), LARGEUR);
    // Une autre largeur, aux mêmes pixels de large : seule la garde de la largeur la refuse.
    let large = [0.1, -0.1, 0.25, -0.25, 0.5, -0.5]
        .into_iter()
        .map(|d| choisie(fin, LARGEUR + d))
        .find(|c| c.pixels.0 == ancien.pixels.0)
        .expect("une largeur voisine aux mêmes pixels");
    assert!(bande(kit, &ancien, &selection).is_none());
    assert!(bande(kit, &selection, &ancien).is_none());
    assert!(bande(kit, &ancien, &large).is_none());
    // Une échelle voisine, aux mêmes pixels de large et à la même phase (la vue compense le
    // coin de la carte, en (30, 20)) : seule la garde de l'échelle la refuse.
    let voisine = [1.0005, 0.9995, 1.001, 0.999]
        .into_iter()
        .map(|scale| {
            let vp = Viewport {
                scale,
                x: 30.0 - 30.0 * scale,
                y: 20.0 - 20.0 * scale,
            };
            let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 4000), 0.0);
            carte(&renderer, &regime, &corps)
        })
        .find(|c| c.pixels.0 == ancien.pixels.0 && c.phase == ancien.phase)
        .expect("une échelle voisine aux mêmes pixels, à la même phase");
    assert!(bande(kit, &ancien, &voisine).is_none());
    assert!(bande(kit, &ancien, &choisie(fin, LARGEUR)).is_some());
    let mut pixels = ancien.rendre(kit).expect("une texture");
    let avant = pixels.clone();
    assert!(!repeindre(kit, &ancien, &mut pixels, &selection));
    assert!(pixels == avant, "un refus ne touche pas la texture");
}

/// **Deux lignes au même texte et aux mêmes bornes, mais d'un autre style, ne se partagent
/// pas** : un style ouvert plus haut (un barré, un lien) se lit dans les fragments, pas dans le
/// texte de la ligne.
#[test]
fn bug_185_un_style_seul_change_la_ligne() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let a = long(2_000);
    let la = kit.mises_en_page.de(
        (kit.typography, kit.math),
        &a,
        LARGEUR,
        crate::renderer::richtext::TextMode::Source,
    );
    let n = la.lines.len();
    let mut lb = TextLayout::clone(&la);
    let k = lb.lines[n / 2].fragments.start;
    lb.fragments[k].emphasis = lb.fragments[k]
        .emphasis
        .union(glucose_core::text::Emphasis::STRIKE);
    let (debut, fin) = lignes_partagees((&la, &a), (&lb, &a));
    assert_eq!((debut, fin), (n / 2, n - n / 2 - 1));
}

/// L'écran des épreuves par le vrai chemin.
const ECRAN: (u32, u32) = (1_080, 2_400);

/// Les pixels de la texture de la carte `id`, telle que la carte graphique la recevrait.
fn texture(app: &mut crate::app::GlucoseApp, id: &str) -> Vec<u8> {
    app.une_image_par_la_carte(ECRAN)
        .into_iter()
        .find(|(identite, _, _)| identite.contains(id))
        .map(|(_, _, pixels)| pixels)
        .expect("la texture de la carte")
}

/// **Après un geste**, la texture que le vrai chemin refait depuis la texture gardée est celle
/// qu'il rendrait en entier, au pixel ; la texture gardée reste celle du chemin. Rend si la carte
/// d'avant et celle d'après se comparaient — si la frappe a pu ne repeindre que sa bande.
fn apres(app: &mut crate::app::GlucoseApp, id: &str, geste: &str) -> bool {
    let avant = app.renderer.frappe.prendre();
    app.renderer.frappe.remettre(avant.clone());
    let refaite = texture(app, id);
    let gardee = app.renderer.frappe.prendre();
    let entiere = texture(app, id);
    app.renderer.frappe.remettre(gardee.clone());
    assert!(
        refaite == entiere,
        "après {geste} : la texture refaite depuis la gardée n'est pas l'entière"
    );
    match (avant, gardee) {
        (Some((a, _)), Some((n, _))) => bande(app.renderer.kit(), &a, &n).is_some(),
        _ => false,
    }
}

/// **Un texte plus haut qu'une page se repeint par bande lui aussi** : la ligne qu'on y ajoute, puis qu'on retire, change
/// jusqu'où il peut descendre, et rien d'autre au-dessus d'elle.
#[test]
fn bug_363_une_ligne_ajoutee_a_un_long_texte_ne_repeint_que_sa_bande() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let vp = Viewport {
        scale: 1.0,
        x: 20.0,
        y: 10.0,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 9000), 0.0);
    let court = long(6_000);
    let ou = court[..court.len() / 2].rfind(". ").expect("une phrase") + 2;
    let mut allonge = court.clone();
    allonge.insert(ou, '\n');
    let page = glucose_core::store::pousser::hauteur_de_page(f64::from(LARGEUR));
    for (avant, apres) in [(&court, &allonge), (&allonge, &court)] {
        let ancien = carte(&renderer, &regime, avant);
        let neuf = carte(&renderer, &regime, apres);
        assert!(f64::from(neuf.pixels.1) > page, "plus haut qu'une page");
        let mut pixels = ancien.rendre(kit).expect("une texture");
        let rangees = bande(kit, &ancien, &neuf).expect("deux cartes qui se comparent");
        assert!(
            rangees.start > neuf.pixels.1 / 3,
            "la moitié du haut ne se repeint pas : {rangees:?}"
        );
        assert!(repeindre(kit, &ancien, &mut pixels, &neuf));
        let entiere = neuf.rendre(kit).expect("la texture entière");
        assert!(pixels.data() == entiere.data());
    }
}

/// **🐞 185, A1, par le vrai chemin** : après chaque geste — une
/// frappe, une ligne, Ctrl+Z, Ctrl+Y, un collage, un zoom, un thème, une largeur, une autre carte
/// qui entre en saisie puis revient, un texte récrit de loin pendant la saisie —, la texture que
/// `Confie::pixels` rend est identique au pixel à la texture rendue en entier. Ce qui ne change
/// que le texte se refait depuis la texture gardée ; le reste se rend en entier. Fermer la saisie
/// libère la texture gardée.
#[test]
fn bug_185_la_texture_gardee_suit_chaque_geste() {
    use crate::interactions::resize::tests::text_card;
    use crate::interactions::text_edit::keys::Command;
    use glucose_core::types::Annotation;
    let mut app = crate::app::GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            scale: 1.0,
            x: 0.0,
            y: 0.0,
        };
    }
    let corps = long(1_500);
    app.store.add_annotation(
        &board,
        text_card("frappe-t", 30.0, 20.0, f64::from(LARGEUR), &corps),
    );
    app.fit_text_card_height("frappe-t");
    (app.store).add_annotation(
        &board,
        text_card("frappe-u", 500.0, 20.0, 300.0, "une autre carte"),
    );
    app.start_text_edit("frappe-t".into(), corps.clone());
    let t = "frappe-t";
    let ecrire = |app: &mut crate::app::GlucoseApp, c: Command| app.apply_text_command(c, false);
    let _ = apres(&mut app, t, "l'entrée en saisie");
    ecrire(&mut app, Command::Insert("x".into()));
    assert!(
        apres(&mut app, t, "une frappe"),
        "une frappe se refait en partie"
    );
    ecrire(&mut app, Command::Insert("\n".into()));
    assert!(apres(&mut app, t, "une ligne ajoutée"));
    ecrire(&mut app, Command::Undo);
    assert!(apres(&mut app, t, "Ctrl+Z"));
    ecrire(&mut app, Command::Redo);
    assert!(apres(&mut app, t, "Ctrl+Y"));
    // Ce qu'un collage écrit, par le même `write_text` que `Command::Paste`.
    ecrire(
        &mut app,
        Command::Insert("collé :\n\n- un\n- deux\n\n".into()),
    );
    assert!(apres(&mut app, t, "un collage"));
    app.store.project.boards[0].viewport.scale = 0.8;
    assert!(!apres(&mut app, t, "un zoom"), "un zoom se rend en entier");
    ecrire(&mut app, Command::Insert("y".into()));
    assert!(apres(&mut app, t, "une frappe au zoom"));
    app.renderer.theme.text_primary = tiny_skia::Color::from_rgba8(250, 200, 120, 255);
    assert!(
        !apres(&mut app, t, "un thème"),
        "un thème se rend en entier"
    );
    app.store.update_annotation(&board, t, |a| {
        if let Annotation::Text { width, height, .. } = a {
            // Plus étroit, donc plus haut : sa boîte suit, comme sous la main, et il ne défile pas.
            (*width, *height) = (Some(f64::from(LARGEUR) - 40.0), height.map(|h| h * 1.5));
        }
    });
    assert!(!apres(&mut app, t, "une largeur"), "une largeur aussi");
    app.start_text_edit("frappe-u".into(), "une autre carte".into());
    ecrire(&mut app, Command::Insert("!".into()));
    let _ = apres(&mut app, "frappe-u", "l'autre carte");
    assert_eq!(
        app.renderer
            .frappe
            .gardee()
            .as_deref()
            .map(|i| i.contains("frappe-u")),
        Some(true)
    );
    let texte = (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == t))
        .and_then(Annotation::own_text)
        .expect("son texte");
    app.start_text_edit(t.into(), texte);
    assert!(!apres(&mut app, t, "le retour sur la carte"));
    ecrire(&mut app, Command::Insert("z".into()));
    assert!(apres(&mut app, t, "une frappe au retour"));
    app.store.update_annotation(&board, t, |a| {
        if let Annotation::Text { text, .. } = a {
            text.insert_str(0, "Récrit de loin. ");
        }
    });
    let _ = apres(&mut app, t, "un texte récrit de loin");
    ecrire(&mut app, Command::Commit);
    let _ = app.une_image_par_la_carte(ECRAN);
    assert_eq!(
        app.renderer.frappe.gardee(),
        None,
        "la saisie fermée libère la texture gardée"
    );
}

/// **Une ligne insérée renumérote celles d'après** (CODE-3) : leur code n'a pas changé, leur numéro si — et la centième ligne
/// resserre aussi les numéros d'avant. La texture repeinte en partie est l'entière.
///
/// Le cas qui compte est Entrée dans une ligne **repliée** : autant de rangées avant qu'après, donc rien ne se décale et la
/// suite se garderait telle quelle, ses anciens numéros dessous. Quand le compte change, tout le bas se repeint de toute façon.
#[test]
fn code_3_une_ligne_inseree_renumerote_la_suite() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let vp = Viewport {
        scale: 1.0,
        x: 20.0,
        y: 10.0,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 4000), 0.0);
    let replie = format!("{} {}", "a".repeat(30), "b".repeat(30));
    for (lignes, insere, repliee) in [
        (20, "\ny = 00", false),
        (99, "\ny = 00", false),
        (20, "\n", true),
    ] {
        // Toutes différentes : pareilles, une ligne insérée au milieu ne se distinguerait pas d'une ajoutée à la fin.
        let mut script: Vec<String> = (0..lignes).map(|k| format!("x = {k:02}")).collect();
        if repliee {
            script[10].clone_from(&replie);
        }
        let mut corps = format!("### a.py\n\n```python\n{}\n```", script.join("\n"));
        let ancien = carte(&renderer, &regime, &corps);
        let mut pixels = ancien.rendre(kit).expect("une texture");
        if repliee {
            let espace = corps.find(" b").expect("le pli");
            corps.replace_range(espace..=espace, insere);
        } else {
            let milieu = corps.find("\nx = 10").expect("la onzième ligne");
            corps.insert_str(milieu, insere);
        }
        let neuf = carte(&renderer, &regime, &corps);
        assert_eq!(
            ancien.pixels == neuf.pixels,
            repliee,
            "seule la ligne repliée garde le compte des rangées"
        );
        assert!(repeindre(kit, &ancien, &mut pixels, &neuf));
        let entiere = neuf.rendre(kit).expect("la texture entière");
        assert!(
            pixels.data() == entiere.data(),
            "à {lignes} lignes, repliée : {repliee}"
        );
    }
}

#[path = "frappe_defile_tests.rs"]
mod defile;
