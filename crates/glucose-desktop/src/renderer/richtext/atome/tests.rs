//! FORMULE-2 (fiche 246) : la formule au milieu d'une phrase, telle qu'on la voit et la clique.

use crate::renderer::math::MathRenderer;
use crate::renderer::richtext::hit::{offset_to_x, x_to_offset};
use crate::renderer::richtext::place::ouvrir_la_place;
use crate::renderer::richtext::{layout_rich_text, TextBox, TextLayout, TextMode, LINE_FACTOR};
use crate::typography::Typography;

const CORPS: f32 = 14.0;

fn boite(usable: f32) -> TextBox {
    TextBox {
        usable,
        body: CORPS,
        bullet_indent: CORPS,
        line_height: CORPS * LINE_FACTOR,
    }
}

fn pose(source: &str, usable: f32) -> TextLayout {
    // Les polices se chargent une fois par fil, pas à chaque largeur essayée.
    thread_local! {
        static OUTILS: (Typography, MathRenderer) = (Typography::new(), MathRenderer::new());
    }
    OUTILS.with(|(typo, math)| {
        layout_rich_text(typo, math, source, boite(usable), TextMode::Rendered)
    })
}

/// Les tranches de source des formules posées, ligne par ligne.
fn formules<'a>(layout: &TextLayout, source: &'a str) -> Vec<&'a str> {
    (layout.fragments.iter())
        .filter(|f| f.formule.is_some())
        .map(|f| &source[f.start..f.end])
        .collect()
}

/// **FORMULE-2.** Quelle que soit la largeur, une formule — espaces comprises — est posée
/// d'un seul tenant, et aucune ligne ne commence ni ne finit dans son corps.
#[test]
fn test_formule_2_aucune_largeur_ne_coupe_une_formule() {
    for source in [
        "aaa $a + b + c + d$ bbb",
        "abcdefgh$x + y + z$ijkl $u + v$",
        "$a + b + c + d + e + f$.",
        "**gras $x + 1$ gras** et la suite",
        "| a $x + y + z$ | bb |\n|---|---|\n| c | d $u + v$ |",
    ] {
        let attendues = pose(source, 10_000.0);
        let attendues = formules(&attendues, source);
        assert!(!attendues.is_empty(), "{source}");
        for largeur in 15..400 {
            let layout = pose(source, largeur as f32);
            let mut posees = formules(&layout, source);
            posees.sort_unstable();
            let mut voulues = attendues.clone();
            voulues.sort_unstable();
            assert_eq!(posees, voulues, "{source} à {largeur}");
            for f in layout.fragments.iter().filter(|f| f.formule.is_some()) {
                let dans = |o: usize| f.start < o && o < f.end;
                assert!(
                    !(layout.lines.iter()).any(|l| dans(l.start) || dans(l.end)),
                    "{source} à {largeur}"
                );
            }
        }
    }
}

/// **FORMULE-3.** La formule occupe la largeur de son résultat ; un clic sur sa moitié gauche
/// désigne son `$`, sur sa moitié droite la fin de son corps.
#[test]
fn test_formule_3_la_largeur_est_celle_du_resultat_et_le_clic_la_prend_entiere() {
    let source = "ab $\\lambda + \\mu$ cd";
    let layout = pose(source, 600.0);
    let (math, typo) = (MathRenderer::new(), Typography::new());
    let corps = "\\lambda + \\mu";
    let (large, _, _) = math
        .measure(corps, glucose_math::Mode::Inline, CORPS)
        .unwrap();
    let ligne = &layout.lines[0];
    let (a, b) = (4, 4 + corps.len());
    let x = |o| offset_to_x(&typo, &layout, ligne, source, o, CORPS);
    assert!(
        (x(b) - x(a) - large).abs() < 0.01,
        "{} {large}",
        x(b) - x(a)
    );
    assert_eq!(x(a + 3), x(b), "aucune abscisse à l'intérieur");
    let clic = |px| x_to_offset(&typo, &layout, ligne, source, px, CORPS);
    assert_eq!(clic(x(a) + large * 0.25), a - 1);
    assert_eq!(clic(x(a) + large * 0.75), b);
    // Une formule en tête de ligne : à sa gauche, c'est devant son `$`.
    let tete = pose("$x$ z", 600.0);
    assert_eq!(
        x_to_offset(&typo, &tete, &tete.lines[0], "$x$ z", -3.0, CORPS),
        0
    );
}

/// **FORMULE-4.** Une formule fausse montre sa source avec ses signes ; pendant l'édition,
/// aucune formule n'est un atome ; un prix reste un prix.
#[test]
fn test_formule_4_fausse_ou_en_edition_la_source_se_lit() {
    let faux = "a $\\frac{$ b";
    let layout = pose(faux, 600.0);
    assert!(formules(&layout, faux).is_empty());
    let lu: String = (layout.fragments.iter())
        .map(|f| &faux[f.start..f.end])
        .collect();
    assert_eq!(lu, faux);
    // Et elle seule est en rouge, signes compris.
    let rouge: String = (layout.fragments.iter())
        .filter(|f| f.fausse)
        .map(|f| &faux[f.start..f.end])
        .collect();
    assert_eq!(rouge, "$\\frac{$");
    let theme = crate::theme::Theme::default();
    let ink = crate::renderer::richtext::Ink::of(glucose_core::text::BlockKind::Body, &theme);
    for f in &layout.fragments {
        let couleur = crate::renderer::richtext::fragment_style(f, CORPS, ink).color;
        assert_eq!(couleur == theme.danger, f.fausse);
    }
    let (math, typo) = (MathRenderer::new(), Typography::new());
    let juste = "a $x$ b";
    let edition = layout_rich_text(&typo, &math, juste, boite(600.0), TextMode::Source);
    assert!(formules(&edition, juste).is_empty());
    assert!(formules(&pose("5 $ et 6 $", 600.0), "5 $ et 6 $").is_empty());
}

/// **FORMULE-12 (🐞 440).** Une formule fausse qui prend tout un paragraphe se lit jusqu'à son dernier signe : elle va à la
/// ligne dans son bloc, au PC comme à la largeur d'un téléphone, et chaque ligne compte dans la hauteur du bloc.
#[test]
fn test_formule_12_une_formule_fausse_se_lit_jusqu_au_bout() {
    let imbriquee = format!("$${}x{}$$", "\\frac{".repeat(60), "}{y}".repeat(60));
    let sans_fin = "$$a = \\frac{un numérateur assez long}{et la suite, jamais fermée$$";
    let en_ligne = format!("${}$", "{".repeat(300));
    for faux in [imbriquee.as_str(), sans_fin, en_ligne.as_str()] {
        for usable in [560.0, 240.0, 90.0] {
            let page = pose(faux, usable);
            assert!(page.lines.len() > 1 || usable > 500.0, "une seule ligne");
            let lu: String = (page.fragments.iter())
                .map(|f| &faux[f.start..f.end])
                .collect();
            // Une espace où la ligne se coupe ne se dessine pas, comme dans tout paragraphe.
            let signes = |t: &str| t.replace(' ', "");
            assert_eq!(signes(&lu), signes(faux), "ni un signe, ni la fin");
            assert!(page.fragments.iter().all(|f| f.fausse), "tout en rouge");
            for l in &page.lines {
                assert!(l.largeur <= usable, "{} dépasse {usable}", l.largeur);
                assert_eq!(l.kind, glucose_core::text::BlockKind::Body);
            }
        }
    }
    let juste = pose("$$a^2 + b^2$$", 560.0);
    assert!(
        juste.fragments.iter().all(|f| !f.fausse),
        "une juste se compose"
    );
}

/// **FORMULE-5.** Une formule haute réserve des rangs autour de sa ligne ; une formule
/// courante n'en réserve aucun.
#[test]
fn test_formule_5_seule_une_formule_haute_reserve_des_rangs() {
    for basse in [
        "a $x^2$ b",
        "a $\\frac{a}{b}$ b",
        "a $\\int_0^1 f$",
        "$\\sqrt{x^2}$.",
    ] {
        assert_eq!(pose(basse, 600.0).lines.len(), 1, "{basse}");
    }
    let haute = "a $\\begin{pmatrix}a\\\\b\\end{pmatrix}$ b";
    let layout = pose(haute, 600.0);
    assert_eq!(layout.lines.len(), 3);
    assert!(layout.lines[1].first && layout.lines[1].fragments.len() == 3);
    assert!(!layout.lines[0].first && layout.lines[0].fragments.is_empty());
}

/// **FORMULE-6.** Un passage qui prend un morceau d'une formule l'éclaire entière, sans la
/// couper.
#[test]
fn test_formule_6_un_passage_ne_coupe_pas_une_formule() {
    let source = "ab $x + y$ cd";
    let layout = pose(source, 600.0);
    let typo = Typography::new();
    for plage in [(0, 7), (6, 13), (4, 9), (5, 6)] {
        let ouverte = ouvrir_la_place(&layout, &typo, (source, boite(600.0)), &[plage], 3.0);
        let f: Vec<_> = (ouverte.fragments.iter())
            .filter(|f| f.formule.is_some())
            .collect();
        assert_eq!(f.len(), 1, "{plage:?}");
        assert!(
            f[0].eclaire && (f[0].start, f[0].end) == (4, 9),
            "{plage:?}"
        );
    }
}

/// **FORMULE-9.** L'export vectoriel dessine la formule elle aussi : son dessin porte sa
/// source, et ce n'est pas un blanc — le même nœud sans elle écrit un dessin plus court.
#[test]
fn test_formule_9_l_export_dessine_la_formule() {
    use glucose_core::types::{Annotation, Viewport};
    let exporter = |texte: &str| {
        let mut app = crate::app::GlucoseApp::new();
        let tableau = app.store.project.active_board_id.clone();
        app.store
            .add_annotation(&tableau, Annotation::text("c", 0.0, 0.0, texte));
        let vue = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
        app.renderer
            .rendre_en_svg((&app.store, &mut app.ui), vue, (1200, 800), &mut |_| None)
    };
    let avec = exporter("Soit $\\lambda$ ici");
    assert!(
        avec.contains("\\lambda"),
        "le dessin porte sa source, cherchable"
    );
    let sans = exporter("Soit  ici");
    assert!(
        avec.len() > sans.len() + 200,
        "{} {}",
        avec.len(),
        sans.len()
    );
}

/// **FORMULE-10.** Une formule haute réserve aussi ses rangs dans une cellule de tableau, sans
/// déplacer le filet ; et davantage dans un titre, dont le corps est plus grand que le rang.
#[test]
fn test_formule_10_les_rangs_dans_un_tableau_et_un_titre() {
    let matrice = "$\\begin{pmatrix}a\\\\b\\end{pmatrix}$";
    let table = format!("| h |\n|---|\n| a |\n| {matrice} |");
    let layout = pose(&table, 600.0);
    let formule = (layout.lines.iter())
        .position(|l| layout.fragments_of(l).iter().any(|f| f.formule.is_some()))
        .expect("sa ligne");
    assert!(layout.lines[formule - 1].fragments.is_empty());
    assert!(layout.lines[formule + 1].fragments.is_empty());
    assert!(layout.separe_une_rangee(formule - 1));
    assert!(!layout.separe_une_rangee(formule));
    assert_eq!(layout.lines.iter().filter(|l| l.first).count(), 4);
    // Une intégrale tient dans un rang de texte, pas dans celui d'un titre.
    let integrale = "a $\\int_0^1 f$";
    assert_eq!(pose(integrale, 600.0).lines.len(), 1);
    assert!(pose(&format!("# {integrale}"), 600.0).lines.len() > 1);
}

/// **FORMULE-11.** Une formule plus large que sa place rapetisse jusqu'à y tenir, dans une
/// phrase comme dans une cellule ; la plume qui la dessine rapetisse d'autant.
#[test]
fn test_formule_11_trop_large_elle_rapetisse() {
    let phrase = "a $a + b + c + d + e + f + g + h + i + j$ b";
    for source in [phrase.to_string(), format!("| {phrase} | autre |")] {
        let layout = pose(&source, 90.0);
        let f = (layout.fragments.iter())
            .find(|f| f.formule.is_some())
            .expect("la formule");
        let large = f.formule.unwrap_or_default() * CORPS;
        assert!(large <= 90.0 + 0.01, "{source} : {large}");
        let math = MathRenderer::new();
        let corps = &source[f.start..f.end];
        let plume = crate::renderer::richtext::draw::plume_de_formule(
            &math,
            (corps, f.formule.unwrap_or_default()),
            (0.0, 0.0),
            CORPS,
        );
        let (dessinee, _, _) = math
            .measure(corps, glucose_math::Mode::Inline, plume.font_size)
            .unwrap();
        assert!((dessinee - large).abs() < 0.1, "{dessinee} {large}");
    }
}

/// **Chaque octet trouve sa formule, ou aucune** (🐞 585) : la recherche par dichotomie dit ce que dirait un parcours entier, entre
/// deux formules, à leurs bords, et pour une formule fausse au milieu des justes.
#[test]
fn formule_585_chaque_octet_trouve_sa_formule() {
    let math = MathRenderer::new();
    let source = "$a$ et $b + c$$d$, $\\frac{$ puis $e$";
    let mut spans = glucose_core::text::inline::inline_spans(source);
    let atomes = super::Atomes::mesurer(&math, source, &mut spans);
    assert!(atomes.0.len() >= 3, "{atomes:?}");
    for at in 0..=source.len() {
        let parcours = atomes.0.iter().find(|a| a.start <= at && at < a.end);
        let trouve = atomes.autour(at);
        assert_eq!(trouve.map(|a| a.start), parcours.map(|a| a.start), "{at}");
        assert_eq!(atomes.fausse(at), atomes.1.contains(&at), "{at}");
    }
}

/// **Banc** (à lancer en `--release -- --ignored --nocapture`) : la mise en page d'un long texte,
/// sans formule puis avec une par ligne.
#[test]
#[ignore = "un banc : il mesure, il ne juge pas"]
fn banc_formule_la_mise_en_page_d_un_long_texte() {
    let phrase = "la longueur d'onde de la lumière visible vaut quelques centaines de nanomètres";
    for (nom, ligne) in [
        ("sans formule", format!("{phrase} environ\n")),
        ("une par ligne", format!("{phrase} $\\lambda + x^2$\n")),
    ] {
        let source = ligne.repeat(1000);
        pose(&source, 600.0);
        let mut ms: Vec<f64> = (0..15)
            .map(|_| {
                let debut = std::time::Instant::now();
                std::hint::black_box(pose(&source, 600.0));
                debut.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!(
            "BANC {nom} : {} octets, médiane {:.2} ms",
            source.len(),
            ms[7]
        );
    }
}
