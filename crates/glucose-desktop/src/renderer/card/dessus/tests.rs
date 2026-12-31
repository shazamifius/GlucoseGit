//! **Où se pose le curseur** (COMPOSANT-3) : sur la ligne qui porte sa position, à sa place
//! dans la ligne — lu sur l'image, par différence entre le curseur allumé et éteint.
//!
//! L'épreuve des deux voies ne le peut pas : elles peignent le curseur par la même fonction,
//! et un curseur décalé d'une ligne l'est des deux côtés. Trouvé en sabotant : décaler le
//! curseur d'une ligne ne faisait rien tomber.

use super::super::{draw_text_card, CardLayout, TextCard};
use crate::renderer::pass::{Clip, Pass};
use crate::renderer::scale::WorldScale;
use crate::renderer::{Renderer, TextEditSession};
use glucose_core::text::Selection;
use glucose_core::types::Viewport;
use tiny_skia::Pixmap;

const LARGEUR: f32 = 300.0;
const ECRAN: (u32, u32) = (400, 300);

/// Une vue de la carte : son zoom, et l'abscisse d'écran où elle commence.
#[derive(Clone, Copy)]
struct Vue {
    zoom: f64,
    x: f64,
}

/// La carte à l'échelle 1, collée au bord gauche de l'écran.
const PRES: Vue = Vue { zoom: 1.0, x: 0.0 };

/// Une boîte de pixels `(x0, y0, x1, y1)`, bornes comprises.
type Boite = (u32, u32, u32, u32);

/// La carte en saisie, entière, telle que le processeur la peint.
fn rendu(corps: &str, tete: usize, vue: Vue, curseur_visible: bool) -> Pixmap {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let ctx = Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: Viewport {
            scale: vue.zoom,
            x: vue.x,
            y: 0.0,
        },
        scale: WorldScale::new(vue.zoom, 1.0),
        clip: Clip::nouveau(
            (ECRAN.0 as f32, ECRAN.1 as f32),
            0.0,
            WorldScale::new(vue.zoom, 1.0),
        ),
        poignees: true,
    };
    let saisie = TextEditSession {
        ann_id: "c".into(),
        buffer: corps.into(),
        selection: Selection::at(tete),
        goal_x: None,
        blink_timer: std::time::Instant::now(),
        curseur_visible,
    };
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    let carte = TextCard {
        origin: (0.0, 0.0),
        size: (LARGEUR, 60.0),
        body: corps,
        tint: (96, 165, 250),
        encre: None,
        bord: Default::default(),
        fond: crate::renderer::card::papier(&crate::theme::Theme::dark()).sous(false),
        eclaires: None,
        selected: false,
        editing: Some(&saisie),
        defile: Default::default(),
    };
    draw_text_card(&ctx, &mut pixmap.as_mut(), carte);
    pixmap
}

/// La boîte des pixels que `garde` retient, ou `None` s'il n'y en a aucun.
fn boite_ou(retenu: impl Fn(usize, u32, u32) -> bool) -> Option<Boite> {
    let mut boite: Option<Boite> = None;
    let pixels = (ECRAN.0 * ECRAN.1) as usize;
    for i in (0..pixels).filter(|&i| retenu(i, i as u32 % ECRAN.0, i as u32 / ECRAN.0)) {
        let (x, y) = (i as u32 % ECRAN.0, i as u32 / ECRAN.0);
        boite = Some(match boite {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    boite
}

/// La boîte des pixels que le curseur allumé change, ou `None` s'il ne se pose nulle part.
fn curseur(corps: &str, tete: usize) -> Option<Boite> {
    curseur_dans(corps, tete, PRES)
}

fn curseur_dans(corps: &str, tete: usize, vue: Vue) -> Option<Boite> {
    let (allume, eteint) = (
        rendu(corps, tete, vue, true),
        rendu(corps, tete, vue, false),
    );
    boite_ou(|i, _, _| allume.pixels()[i] != eteint.pixels()[i])
}

/// La boîte de l'encre posée à droite de l'abscisse `x` — là où une pastille de formule se
/// pose, hors de la carte.
fn encre_a_droite_de(image: &Pixmap, x: u32) -> Option<Boite> {
    boite_ou(|i, px, _| px > x && image.pixels()[i].alpha() > 0)
}

/// Le haut de la ligne `rang` et la marge gauche du texte, à l'échelle 1.
fn ligne(rang: usize) -> (f32, f32) {
    let carte = CardLayout::text_card(LARGEUR, 60.0, 1);
    (carte.pad_y + rang as f32 * carte.line_height, carte.pad_x)
}

/// Le curseur se pose en haut de la ligne attendue, à un pixel près (il est calé sur la
/// grille), et à l'abscisse demandée.
fn sur_la_ligne(corps: &str, tete: usize, rang: usize) -> Boite {
    let boite = curseur(corps, tete).expect("le curseur allume doit se voir");
    let (haut, _) = ligne(rang);
    assert!(
        (boite.1 as f32 - haut).abs() <= 1.0,
        "{corps:?}, position {tete} : le curseur commence a {} au lieu de la ligne {rang} ({haut})",
        boite.1
    );
    boite
}

#[test]
fn test_composant_3_le_curseur_se_pose_sur_la_ligne_de_sa_position() {
    let corps = "un\ndeux\ntrois";
    let (_, gauche) = ligne(0);
    // Au début d'un paragraphe : la marge gauche de sa ligne.
    let debut = sur_la_ligne(corps, 3, 1);
    assert!(
        (debut.0 as f32 - gauche).abs() <= 1.0,
        "au debut de « deux », le curseur est a {} et non a la marge ({gauche})",
        debut.0
    );
    // À la fin du texte : après le dernier mot, sur la dernière ligne.
    let fin = sur_la_ligne(corps, corps.len(), 2);
    assert!(
        fin.0 as f32 > gauche + 20.0,
        "au bout de « trois », le curseur est a {}, sur la marge",
        fin.0
    );
    // Au milieu d'un mot, entre les deux.
    let milieu = sur_la_ligne(corps, 5, 1);
    assert!(debut.0 < milieu.0, "« de|ux » se pose apres « |deux »");
}

/// **Un paragraphe vide a sa ligne**, et le curseur qui s'y trouve s'y pose : c'est le cas
/// d'une carte qu'on vient de passer à la ligne.
#[test]
fn test_composant_3_le_curseur_d_une_ligne_neuve_se_pose_sur_elle() {
    let corps = "abc\n";
    let boite = sur_la_ligne(corps, corps.len(), 1);
    let (_, gauche) = ligne(1);
    assert!((boite.0 as f32 - gauche).abs() <= 1.0);
}

/// **Sur une ligne refluée, la coupe appartient à la ligne qu'elle termine.**
#[test]
fn test_composant_3_le_curseur_suit_le_reflux() {
    let corps = "Une phrase assez longue pour se replier sur une seconde ligne de la carte.";
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let lignes = super::super::card_text_layout(
        kit.typography,
        kit.math,
        corps,
        LARGEUR,
        crate::renderer::richtext::TextMode::Source,
    )
    .lines;
    assert!(lignes.len() >= 2, "le texte d'epreuve doit se replier");
    let coupe = lignes[1].start;
    sur_la_ligne(corps, coupe, 1);
    sur_la_ligne(corps, lignes[0].end, 0);
}

/// **Toute position du texte appartient à une ligne**, en mode source — celui où l'on écrit.
///
/// C'est ce qui garantit qu'un curseur a toujours où se poser, quel que soit le bloc qu'il
/// traverse. Un corpus de chaque genre de bloc, et chaque frontière de caractère.
#[test]
fn test_composant_3_toute_position_du_texte_a_sa_ligne() {
    let corpus = [
        "",
        "\n",
        "abc\n",
        "\n\n\n",
        "# Titre\nTexte",
        "> citation\n> suite",
        "- un\n- deux\n  - trois",
        "1. un\n2. deux",
        "- [ ] a faire\n- [x] fait",
        "```\ncode\n```",
        "```rust\nfn f() {}\n```\n",
        "---\n",
        "| a | b |\n|---|---|\n| 1 | 2 |\n",
        "$$x^2$$",
        concat!("$$\n", r"\frac{a}{b}", "\n$$\nsuite"),
        "Une phrase assez longue pour se replier sur une seconde ligne, puis   \n",
        "**gras** et *italique* et `code` et [lien](https://exemple.fr)",
        "é à ç — « guillemets »\n",
    ];
    let renderer = Renderer::new();
    let kit = renderer.kit();
    for corps in corpus {
        let lignes = super::super::card_text_layout(
            kit.typography,
            kit.math,
            corps,
            LARGEUR,
            crate::renderer::richtext::TextMode::Source,
        )
        .lines;
        for (c, _) in corps.char_indices().chain([(corps.len(), ' ')]) {
            assert!(
                lignes.iter().any(|l| l.start <= c && c <= l.end),
                "{corps:?} : la position {c} n'appartient a aucune ligne ({:?})",
                lignes.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>()
            );
        }
    }
}

/// **Sous le seuil de détail, une carte n'a ni curseur ni pastille** (SCALE-2) : elle n'est
/// plus que son cadre, sans texte, et rien de ce qui suit le curseur n'y aurait de sens.
///
/// Le curseur et la pastille vivaient dans le contenu, que le seuil coupe ; sortis du contenu
/// (COMPOSANT-3), ils se peignaient sur une carte vide — trouvé en relisant, aucune épreuve ne
/// le voyait.
#[test]
fn test_composant_3_sous_le_seuil_de_detail_la_carte_n_a_ni_curseur_ni_pastille() {
    let seuil = f64::from(WorldScale::SIMPLIFIED_BELOW);
    let (dessus, dessous) = (
        Vue {
            zoom: seuil * 1.25,
            x: 0.0,
        },
        Vue {
            zoom: seuil * 0.75,
            x: 0.0,
        },
    );
    // Au-dessus du seuil, les deux se voient : sans ces témoins, l'épreuve serait aveugle.
    assert!(curseur_dans("abc", 1, dessus).is_some());
    let bord = |vue: Vue| (f64::from(LARGEUR) * vue.zoom) as u32 + 1;
    let formule = |vue: Vue| rendu("$$x^2$$", 3, vue, false);
    assert!(
        encre_a_droite_de(&formule(dessus), bord(dessus)).is_some(),
        "au-dessus du seuil, la pastille de la formule se voit"
    );
    assert_eq!(
        curseur_dans("abc", 1, dessous),
        None,
        "sous le seuil, la carte n'est qu'un cadre : pas de curseur"
    );
    assert_eq!(
        encre_a_droite_de(&formule(dessous), bord(dessous)),
        None,
        "sous le seuil, pas de pastille"
    );
}

/// **Basculée à gauche, la pastille garde l'écart qu'elle a à droite.**
///
/// Elle se pose à droite de la carte, et bascule à gauche quand le bord de l'écran approche.
/// L'écart de droite suivait le corps du texte, celui de gauche restait au corps de
/// référence : au demi-zoom, basculée, elle se collait deux fois plus près. Un seul écart
/// désormais, calculé une fois.
#[test]
fn test_composant_3_la_pastille_basculee_a_gauche_garde_son_ecart() {
    // Au demi-zoom, la carte finit sur le bord droit de l'écran : la pastille bascule.
    let vue = Vue {
        zoom: 0.5,
        x: f64::from(ECRAN.0) - f64::from(LARGEUR) * 0.5,
    };
    let image = rendu("$$x^2 + y^2 + z^2 = r^2$$", 3, vue, false);
    let gauche = vue.x as u32;
    let pastille = boite_ou(|i, px, _| px + 1 < gauche && image.pixels()[i].alpha() > 0)
        .expect("la pastille doit basculer a gauche de la carte");
    // Son filet d'un pixel déborde d'un demi-pixel du bord de la plaque.
    let attendu = vue.x - f64::from(super::PREVIEW_GAP) * vue.zoom + 0.5;
    let bord = f64::from(pastille.2) + 1.0;
    assert!(
        (bord - attendu).abs() <= 1.0,
        "la pastille finit a {bord}, et non a l'ecart attendu de la carte ({attendu})"
    );
    // **Et à hauteur de la ligne qu'on écrit** — ici la première : l'œil n'a pas à chercher
    // le lien entre les deux.
    let haut = CardLayout::text_card(LARGEUR, 60.0, 1).pad_y * vue.zoom as f32 - 0.5;
    assert!(
        (pastille.1 as f32 - haut).abs() <= 1.0,
        "la pastille commence a {}, et non a la hauteur de sa ligne ({haut})",
        pastille.1
    );
}

/// Une carte sans saisie, dont le coin est à `(40, 40)` de l'écran, sélectionnée ou non.
fn carte_posee(selectionnee: bool) -> Pixmap {
    carte_de_taille(selectionnee, (LARGEUR, 60.0))
}

/// La même, de cette taille à l'écran.
fn carte_de_taille(selectionnee: bool, taille: (f32, f32)) -> Pixmap {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let ctx = Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: Viewport {
            scale: 1.0,
            x: 40.0,
            y: 40.0,
        },
        scale: WorldScale::new(1.0, 1.0),
        clip: Clip::nouveau(
            (ECRAN.0 as f32, ECRAN.1 as f32),
            0.0,
            WorldScale::new(1.0, 1.0),
        ),
        poignees: true,
    };
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    let carte = TextCard {
        origin: (0.0, 0.0),
        size: taille,
        body: "Une carte.",
        tint: (96, 165, 250),
        encre: None,
        bord: Default::default(),
        fond: crate::renderer::card::papier(&crate::theme::Theme::dark()).sous(false),
        eclaires: None,
        selected: selectionnee,
        editing: None,
        defile: Default::default(),
    };
    draw_text_card(&ctx, &mut pixmap.as_mut(), carte);
    pixmap
}

/// **L'anneau d'une carte sélectionnée se pose sur son bord** (COMPOSANT-4), et nulle part
/// ailleurs dans la carte.
///
/// Il a quitté la texture pour les ornements : les deux voies le peignent par la même fonction,
/// donc leur épreuve d'accord ne dirait rien s'il disparaissait. Lu au quart du bord haut, là
/// où aucune poignée ne se pose.
#[test]
fn test_composant_4_l_anneau_d_une_carte_selectionnee_se_pose_sur_son_bord() {
    let (avec, sans) = (carte_posee(true), carte_posee(false));
    let pixel = |p: &Pixmap, x: u32, y: u32| p.pixels()[(y * ECRAN.0 + x) as usize];
    let x = 40 + (LARGEUR / 4.0) as u32;
    assert!(
        (39..=40).any(|y| pixel(&avec, x, y) != pixel(&sans, x, y)),
        "l'anneau doit passer sur le bord haut de la carte"
    );
    assert_eq!(
        pixel(&avec, x, 70),
        pixel(&sans, x, 70),
        "dedans, la selection ne change rien : la carte reste la meme"
    );
}

/// Ce que la sélection change au plus sur un pixel du bord haut, entre `x0` et `x1`.
fn ecart_au_bord_haut(taille: (f32, f32), (x0, x1): (u32, u32)) -> u8 {
    let (avec, sans) = (
        carte_de_taille(true, taille),
        carte_de_taille(false, taille),
    );
    let ecart = |y: u32, x: u32| {
        let (a, b) = (
            avec.pixels()[(y * ECRAN.0 + x) as usize],
            sans.pixels()[(y * ECRAN.0 + x) as usize],
        );
        a.red().abs_diff(b.red()).max(a.green().abs_diff(b.green()))
    };
    (38..=41)
        .flat_map(|y| (x0..x1).map(move |x| (y, x)))
        .map(|(y, x)| ecart(y, x))
        .max()
        .unwrap_or(0)
}

/// **POIGNEE-1 — l'anneau suit la place de la carte à l'écran** : plein autour d'une carte qu'on
/// lit, une trace autour d'une carte de dix pixels — où il faisait la même grille blanche que
/// le cadre des photos.
#[test]
fn test_poignee_1_l_anneau_d_une_carte_minuscule_s_estompe() {
    let grande = ecart_au_bord_haut((LARGEUR, 60.0), (60, 200));
    let minuscule = ecart_au_bord_haut((12.0, 10.0), (41, 51));
    assert!(grande >= 100, "l'anneau d'une grande carte : {grande}");
    assert!(
        minuscule < grande / 3,
        "l'anneau d'une carte de 12 px garde {minuscule} contre {grande}"
    );
}
