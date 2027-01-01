//! Ce qu'une ligne peut dessiner hors de sa boîte (LIGNE-1, fiche 73 § 7).

mod rangees;

use super::carte_en_vecteurs;
use crate::renderer::card::TextCard;
use crate::renderer::pass::{Clip, Pass};
use crate::renderer::richtext::draw::CODE_PAD_Y;
use crate::renderer::richtext::{font_of, LINE_FACTOR};
use crate::renderer::scale::WorldScale;
use crate::renderer::vectoriel::{Releve, Vectoriel};
use crate::typography::{toutes_les_polices, Face, Police, Typography};
use glucose_core::membrane_forme::Arrondi;
use glucose_core::text::BlockKind;
use glucose_math::Forme;
use tiny_skia::Color;

/// **LIGNE-1 — rien de ce qu'une ligne dessine ne sort de plus d'une hauteur de ligne de sa
/// boîte**, vérifié sur les tables de toutes les polices embarquées, à toutes les tailles de
/// ligne.
///
/// Le corps vaut 1 et la ligne `[0, LINE_FACTOR]` ; une lettre de taille `f` a sa ligne de base
/// en `f`. Son encre va de `f − yMax·f` à `f − yMin·f` (la boîte de la police, sa table `head`,
/// en em) : elle doit rester dans `[−LINE_FACTOR, 2·LINE_FACTOR]`. La plaque d'un `code` en
/// ligne va de `f − (montante + marge)·f` à `f − (descente − marge)·f` : de même.
#[test]
fn test_ligne_1_rien_ne_sort_d_une_ligne_de_plus_d_une_ligne() {
    let (haut, bas) = (-LINE_FACTOR, 2.0 * LINE_FACTOR);
    let tailles: Vec<f32> = [
        BlockKind::Heading(1),
        BlockKind::Heading(2),
        BlockKind::Small,
        BlockKind::Quote,
    ]
    .into_iter()
    .map(|genre| font_of(genre, 1.0))
    .collect();
    assert!(
        tailles.iter().any(|&f| f > 1.0),
        "l'épreuve doit voir un titre"
    );
    for police in toutes_les_polices() {
        let face = ttf_parser::Face::parse(police.octets, 0).expect("une police embarquée");
        let (b, u) = (face.global_bounding_box(), f32::from(face.units_per_em()));
        let (y_min, y_max) = (f32::from(b.y_min) / u, f32::from(b.y_max) / u);
        for &f in &tailles {
            let encre = (f - y_max * f, f - y_min * f);
            assert!(
                encre.0 >= haut && encre.1 <= bas,
                "{} à {f} : son encre va de {} à {} (ligne de 0 à {LINE_FACTOR})",
                police.nom,
                encre.0,
                encre.1
            );
        }
    }
    let typo = Typography::new();
    for face in Face::ALL {
        let m = typo
            .font(face)
            .horizontal_line_metrics(1.0)
            .expect("les métriques d'une police embarquée");
        for &f in &tailles {
            let plaque = (
                f - (m.ascent + CODE_PAD_Y) * f,
                f - (m.descent - CODE_PAD_Y) * f,
            );
            assert!(
                plaque.0 >= haut && plaque.1 <= bas,
                "{face:?} à {f} : la plaque d'un code va de {} à {}",
                plaque.0,
                plaque.1
            );
        }
    }
}

/// Le relevé, sans LIGNE-1 : chaque ligne se parcourt, et seul le relevé écarte ce qui ne touche
/// pas l'écran — la référence.
struct SansLigne1(Releve);

impl Vectoriel for SansLigne1 {
    fn rectangle(&mut self, boite: (f32, f32, f32, f32), rayon: f32, c: Color) {
        self.0.rectangle(boite, rayon, c);
    }
    fn rectangle_net(&mut self, boite: (f32, f32, f32, f32), c: Color) {
        self.0.rectangle_net(boite, c);
    }
    fn anneau(&mut self, milieu: Arrondi, demi: f32, c: Color) {
        self.0.anneau(milieu, demi, c);
    }
    fn anneau_en_tirets(&mut self, milieu: Arrondi, demi: f32, tiret: f32, c: Color) {
        self.0.anneau_en_tirets(milieu, demi, tiret, c);
    }
    fn disque(&mut self, centre: (f32, f32), rayon: f32, c: Color) {
        self.0.disque(centre, rayon, c);
    }
    fn groupe(&mut self, mots: &str, encre: Color) {
        self.0.groupe(mots, encre);
    }
    fn fin_du_groupe(&mut self) {
        self.0.fin_du_groupe();
    }
    fn glyphe(&mut self, glyphe: (Police, u16), plume: (f32, f32), corps: f32) {
        self.0.glyphe(glyphe, plume, corps);
    }
    fn forme(&mut self, f: &Forme, boite: (f32, f32, f32, f32), t: Option<f32>, c: Color) {
        self.0.forme(f, boite, t, c);
    }
}

/// **LIGNE-1 ne change jamais le relevé** : qu'une ligne se parcoure ou non, les primitives qui
/// partent à la carte sont les mêmes — à toutes les places d'un nœud qui entre par le bas de
/// l'écran et sort par le haut, par pas de treize pixels : un titre dont l'encre sort de sa
/// ligne par en haut (« Ǻ », le plus haut glyphe d'Inter SemiBold, 1,105 em : 37 pixels ici) et
/// par en bas (« ① », −0,32 em : 70 pixels), une formule haute qui se dessine depuis sa première
/// ligne sur celles qu'elle réserve, une puce, du code, un emoji.
#[test]
fn test_ligne_1_ne_change_jamais_le_releve() {
    let renderer = crate::renderer::Renderer::new();
    let kit = renderer.kit();
    let texte =
        "# Gggyyy jpq \u{1FA}\u{2460}gy\n\n$$\\sum_{i=1}^{n} \\frac{a_i}{b_i} \\int_0^1 f$$\n\n\
                 - une puce gy\n\n`code` et \u{1F600} fin";
    let ecran = (800.0f32, 600.0f32);
    let echelle = 20.0;
    let mut comparees = 0;
    let mut dernier_releve = 0;
    for pas in 0..380 {
        let vp = glucose_core::types::Viewport {
            x: -100.0,
            y: 600.0 - f64::from(pas) * 13.0,
            scale: echelle,
        };
        let ctx = Pass {
            typography: kit.typography,
            math: kit.math,
            mises_en_page: kit.mises_en_page,
            tints: kit.tints,
            theme: kit.theme,
            vp,
            scale: WorldScale::new(echelle, 1.0),
            clip: Clip::nouveau(ecran, 0.0, WorldScale::new(echelle, 1.0)),
            poignees: true,
        };
        let carte = || TextCard {
            origin: (0.0, 0.0),
            size: (240.0, 0.0),
            body: texte,
            tint: (120, 160, 220),
            encre: None,
            bord: Default::default(),
            fond: Some((20, 16, 16)),
            eclaires: None,
            selected: false,
            editing: None,
            defile: Default::default(),
        };
        let mut avec = Releve::nouveau(ecran);
        carte_en_vecteurs(&ctx, carte(), &mut avec);
        let mut sans = SansLigne1(Releve::nouveau(ecran));
        carte_en_vecteurs(&ctx, carte(), &mut sans);
        let lire = |r: &Releve| format!("{:?}", r.primitives);
        assert_eq!(
            lire(&avec),
            lire(&sans.0),
            "a la place {pas}, LIGNE-1 change le releve"
        );
        comparees += usize::from(!avec.primitives.is_empty());
        dernier_releve = avec.primitives.len();
    }
    // L'épreuve a vu le nœud entrer par le bas de l'écran, le traverser, et sortir tout entier
    // par le haut — là où LIGNE-1 écarte toutes ses lignes.
    assert!(
        comparees > 200,
        "le nœud n'a presque jamais été vu ({comparees})"
    );
    assert_eq!(
        dernier_releve, 0,
        "le balayage s'arrête avant que le nœud sorte"
    );
}

/// **Le relevé voit une bande dès qu'elle touche l'écran** — en haut, au milieu, en bas, à
/// cheval sur un bord ; et ne voit pas celle qui passe tout entière au-dessus ou au-dessous. À
/// une échelle où les lignes sont grandes, la marge de LIGNE-1 cachait une règle qui ne voyait
/// que la moitié de l'écran ; à une autre, elle aurait effacé des lignes.
#[test]
fn test_le_releve_voit_toute_bande_qui_touche_l_ecran() {
    let releve = Releve::nouveau((800.0, 600.0));
    for (haut, bas) in [
        (-50.0, 10.0),
        (100.0, 120.0),
        (290.0, 310.0),
        (550.0, 599.0),
        (590.0, 700.0),
        (-10.0, 700.0),
    ] {
        assert!(
            releve.voit_la_bande(haut, bas),
            "[{haut}, {bas}] touche l'écran"
        );
    }
    for (haut, bas) in [(-80.0, -1.0), (601.0, 900.0)] {
        assert!(
            !releve.voit_la_bande(haut, bas),
            "[{haut}, {bas}] est dehors"
        );
    }
}

/// Un peintre qui ne retient que le centre de chaque puce.
#[derive(Default)]
struct Puces(Vec<(f32, f32)>);

impl Vectoriel for Puces {
    fn rectangle(&mut self, _: (f32, f32, f32, f32), _: f32, _: Color) {}
    fn rectangle_net(&mut self, _: (f32, f32, f32, f32), _: Color) {}
    fn anneau(&mut self, _: Arrondi, _: f32, _: Color) {}
    fn anneau_en_tirets(&mut self, _: Arrondi, _: f32, _: f32, _: Color) {}
    fn disque(&mut self, centre: (f32, f32), _: f32, _: Color) {
        self.0.push(centre);
    }
    fn groupe(&mut self, _: &str, _: Color) {}
    fn fin_du_groupe(&mut self) {}
    fn glyphe(&mut self, _: (Police, u16), _: (f32, f32), _: f32) {}
    fn forme(&mut self, _: &Forme, _: (f32, f32, f32, f32), _: Option<f32>, _: Color) {}
}

/// **LISTE-1, en vecteurs** (fiche 123) : la puce d'un enfant est posée un retrait plus loin que
/// celle d'un frère — ce que le SVG et la carte graphique reçoivent. Le sabotage de cette place
/// passait (fiche 125) : aucune épreuve ne lisait la puce dessinée en vecteurs.
#[test]
fn test_liste_1_vecteur_la_puce_d_un_enfant_est_un_retrait_plus_loin() {
    let renderer = crate::renderer::Renderer::new();
    let kit = renderer.kit();
    let ctx = Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: glucose_core::types::Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        },
        scale: WorldScale::new(1.0, 1.0),
        clip: Clip::nouveau((800.0, 600.0), 0.0, WorldScale::new(1.0, 1.0)),
        poignees: true,
    };
    let puces = |texte: &str| {
        let mut p = Puces::default();
        let carte = TextCard {
            origin: (0.0, 0.0),
            size: (400.0, 0.0),
            body: texte,
            tint: (120, 160, 220),
            encre: None,
            bord: Default::default(),
            fond: Some((20, 16, 16)),
            eclaires: None,
            selected: false,
            editing: None,
            defile: Default::default(),
        };
        carte_en_vecteurs(&ctx, carte, &mut p);
        p.0
    };
    let (freres, famille) = (puces("- a\n- b"), puces("- a\n  - b"));
    assert_eq!((freres.len(), famille.len()), (2, 2), "deux puces chacune");
    assert_eq!(freres[0], famille[0], "la première puce ne bouge pas");
    let retrait = famille[1].0 - freres[1].0;
    assert!(
        (retrait - 14.0).abs() < 1e-3,
        "la puce de l'enfant est un retrait (14) plus loin : {retrait}"
    );
}

/// Un peintre qui ne retient que les rectangles nets (les filets).
#[derive(Default)]
struct Filets(Vec<(f32, f32, f32, f32)>);

impl Vectoriel for Filets {
    fn rectangle(&mut self, _: (f32, f32, f32, f32), _: f32, _: Color) {}
    fn rectangle_net(&mut self, boite: (f32, f32, f32, f32), _: Color) {
        self.0.push(boite);
    }
    fn anneau(&mut self, _: Arrondi, _: f32, _: Color) {}
    fn anneau_en_tirets(&mut self, _: Arrondi, _: f32, _: f32, _: Color) {}
    fn disque(&mut self, _: (f32, f32), _: f32, _: Color) {}
    fn groupe(&mut self, _: &str, _: Color) {}
    fn fin_du_groupe(&mut self) {}
    fn glyphe(&mut self, _: (Police, u16), _: (f32, f32), _: f32) {}
    fn forme(&mut self, _: &Forme, _: (f32, f32, f32, f32), _: Option<f32>, _: Color) {}
}

/// **TABLE-4, en vecteurs** (fiche 125) : le SVG et la carte graphique reçoivent le filet entre
/// deux rangées, une ligne et demie sous celui de l'en-tête, de la même largeur.
#[test]
fn test_table_4_vecteur_le_filet_passe_entre_deux_rangees() {
    let renderer = crate::renderer::Renderer::new();
    let kit = renderer.kit();
    let ctx = Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: glucose_core::types::Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        },
        scale: WorldScale::new(1.0, 1.0),
        clip: Clip::nouveau((800.0, 600.0), 0.0, WorldScale::new(1.0, 1.0)),
        poignees: true,
    };
    let filets = |texte: &str| {
        let mut f = Filets::default();
        let carte = TextCard {
            origin: (0.0, 0.0),
            size: (400.0, 0.0),
            body: texte,
            tint: (120, 160, 220),
            encre: None,
            bord: Default::default(),
            fond: Some((20, 16, 16)),
            eclaires: None,
            selected: false,
            editing: None,
            defile: Default::default(),
        };
        carte_en_vecteurs(&ctx, carte, &mut f);
        f.0
    };
    let deux = filets("| a | b |\n|---|---|\n| x | y |");
    let trois = filets("| a | b |\n|---|---|\n| x | y |\n| z | w |");
    assert_eq!(deux.len(), 1, "l'en-tête seul a son filet : {deux:?}");
    assert_eq!(
        trois.len(),
        2,
        "et un filet entre « x » et « z » : {trois:?}"
    );
    let (entete, rangee) = (trois[0], trois[1]);
    let centre = |b: (f32, f32, f32, f32)| b.1 + b.3 / 2.0;
    let pas = 14.0 * LINE_FACTOR;
    assert!(
        (centre(rangee) - centre(entete) - 1.5 * pas).abs() < 1.0,
        "{entete:?} puis {rangee:?}"
    );
    assert!((rangee.2 - entete.2).abs() < 1e-3, "de la même largeur");
}

/// **FORMULE-8.** La bande d'une ligne couvre les rangs que sa formule s'est réservés : sans
/// cela, une haute formule disparaissait dès que sa ligne de texte sortait de l'écran.
#[test]
fn test_formule_8_la_bande_couvre_les_rangs_reserves() {
    let (typo, math) = (
        Typography::new(),
        crate::renderer::math::MathRenderer::new(),
    );
    let bx = crate::renderer::card::text_box(900.0);
    let source = "a $\\begin{pmatrix}1\\\\2\\\\3\\\\4\\\\5\\\\6\\end{pmatrix}$ b";
    let mode = crate::renderer::richtext::TextMode::Rendered;
    let texte = crate::renderer::richtext::layout_rich_text(&typo, &math, source, bx, mode);
    let rang = texte.lines.iter().position(|l| l.first).expect("sa ligne");
    let apres = texte.lines.len() - rang - 1;
    assert!(rang >= 2 && apres >= 2, "{rang} {apres}");
    let (haut, bas) = super::bande_d_une_ligne(&texte.lines, rang, 100.0, 10.0);
    assert!(haut <= 100.0 - rang as f32 * 10.0, "{haut}");
    assert!(bas >= 100.0 + (apres + 1) as f32 * 10.0, "{bas}");
}
