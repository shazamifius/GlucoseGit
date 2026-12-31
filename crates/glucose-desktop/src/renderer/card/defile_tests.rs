//! **Le texte serré défile**, côté dessin (🐞 192 A, fiche 438) : la fenêtre, le signe, et ce
//! qui arrive aux pixels.

use super::*;
use crate::params::ViewPass;
use crate::renderer::card::signe::{etiquettes, texte, Cote};
use crate::renderer::pass::draw_annotations;
use crate::renderer::PaintKit;
use glucose_core::store::zones::ECART;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, Viewport};
use tiny_skia::{Color, Pixmap};

/// **Le tableau de `store` dessiné** dans une image `(l, h)` à la vue `vp`, au processeur.
pub(crate) fn rendu_du_tableau(
    store: &Store,
    (edition, defilement): (Option<&TextEditSession>, &Defilement),
    ((l, h), vp): ((u32, u32), Viewport),
) -> Pixmap {
    let theme = crate::theme::Theme::dark();
    let typo = Typography::new();
    let math = MathRenderer::new();
    let mut tints = crate::renderer::domain::DomainTints::new();
    tints.refresh(store, &theme);
    let mut pixmap = Pixmap::new(l, h).expect("pixmap");
    pixmap.fill(Color::from_rgba8(13, 14, 18, 255));
    let board = store.active_board().expect("la preuve a un tableau actif");
    let rangs = glucose_core::quadtree::tous_les_rangs(board);
    let mut index = glucose_core::quadtree::SpatialHash::new(1000.0);
    index.index_board(board);
    draw_annotations(
        PaintKit {
            typography: &typo,
            math: &math,
            mises_en_page: &Default::default(),
            tints: &tints,
            theme: &theme,
            sens: &Default::default(),
            defilement,
            prises: None,
        },
        &mut pixmap.as_mut(),
        store,
        (edition, false, crate::renderer::pass::Survols::default()),
        ViewPass {
            board: Some(board),
            vp,
            visibles: &rangs,
            vues: &[],
            index: &index,
            contournement: None,
            header_h: 0.0,
            densite: 1.0,
        },
    );
    pixmap
}

/// Vingt paragraphes dans une carte de 300 × 50 en (0, 0), un mur (une photo verrouillée) dont le
/// haut est à 150 : le tableau, et son défilement, la carte montrant à partir de `premiere`.
fn serre(premiere: usize) -> (Store, Defilement) {
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    serre_a(&corps.join("\n\n"), 150.0, premiere)
}

/// Ce texte dans la même carte, le haut du mur à `mur`.
fn serre_a(corps: &str, mur: f64, premiere: usize) -> (Store, Defilement) {
    let mut store = Store::new("192-a");
    let board = store.project.active_board_id.clone();
    store.add_annotation(
        &board,
        Annotation::Text {
            id: "t".into(),
            x: 0.0,
            y: 0.0,
            width: Some(300.0),
            height: Some(50.0),
            text: corps.into(),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
            libre: false,
        },
    );
    let mut mur = BoardImage::new("mur", 150.0, mur + 50.0, 300.0, 100.0);
    mur.locked = true;
    store.add_image(&board, mur);
    let mut defilement = Defilement::default();
    defilement.poser_les_murs(store.active_board().expect("le tableau"));
    let toutes = Fenetre::entiere(100);
    let voulue = Fenetre { premiere, ..toutes };
    defilement.montrer("t", toutes, voulue);
    (store, defilement)
}

fn pixel(p: &Pixmap, x: u32, y: u32) -> (u8, u8, u8) {
    let c = p.pixel(x, y).expect("dans l'image");
    (c.red(), c.green(), c.blue())
}

const VUE: Viewport = Viewport {
    x: 0.0,
    y: 0.0,
    scale: 1.0,
};

/// **Rien ne passe le mur** : la carte s'arrête à l'écart du mur (150 − `ECART`), et entre les deux,
/// aucun pixel n'est peint — ni son papier, ni une lettre.
#[test]
fn bug_192_le_texte_serre_ne_peint_rien_au_dela_de_sa_place() {
    let (store, defilement) = serre(0);
    let image = rendu_du_tableau(&store, (None, &defilement), ((320, 160), VUE));
    let fond = (13, 14, 18);
    for y in (152 - ECART as u32)..149 {
        for x in 0..300 {
            assert_eq!(pixel(&image, x, y), fond, "peint en ({x}, {y})");
        }
    }
    assert_ne!(pixel(&image, 150, 100), fond, "la carte est là");
}

/// **Défilé, le texte ne déborde pas dans sa marge** : la ligne d'avant la fenêtre est coupée au
/// pixel — la marge du haut ne porte que son papier, à gauche de l'étiquette.
#[test]
fn bug_192_la_ligne_cachee_ne_deborde_pas_dans_la_marge() {
    let (store, defilement) = serre(2);
    let image = rendu_du_tableau(&store, (None, &defilement), ((320, 160), VUE));
    let papier = pixel(&image, 280, 60);
    for y in 2..13 {
        for x in 24..150 {
            assert_eq!(pixel(&image, x, y), papier, "encre en ({x}, {y})");
        }
    }
}

/// La hauteur de `n` lignes et des deux marges, en unités monde.
fn hauteur_de(n: usize) -> f32 {
    CardLayout::text_card(300.0, 0.0, n).height
}

/// **L'étiquette dit les lignes cachées**, en haut comme en bas ; sur un texte qui tient, aucun
/// signe. La fenêtre ne défile pas au-delà de la dernière ligne.
#[test]
fn bug_192_l_etiquette_dit_les_lignes_cachees() {
    let place = |premiere| Defile {
        plafond: hauteur_de(4) + 0.5,
        premiere,
    };
    let dix = CardLayout::text_card(300.0, 50.0, 10);
    let cotes = |l: CardLayout| -> Vec<(Cote, usize)> {
        etiquettes(&l).into_iter().map(|(c, n, _)| (c, n)).collect()
    };
    assert_eq!(cotes(dix.dans_sa_place(place(0))), [(Cote::Bas, 6)]);
    let milieu = dix.dans_sa_place(place(3));
    assert_eq!(cotes(milieu), [(Cote::Haut, 3), (Cote::Bas, 3)]);
    assert_eq!(milieu.fenetre.visibles, 4);
    assert_eq!(cotes(dix.dans_sa_place(place(99))), [(Cote::Haut, 6)]);
    let tient = CardLayout::text_card(300.0, 50.0, 4).dans_sa_place(place(2));
    assert!(cotes(tient).is_empty(), "il tient : aucun signe");
    assert_eq!(texte(Cote::Bas, 3), "↓ 3 LIGNES");
    assert_eq!(texte(Cote::Haut, 1), "↑ 1 LIGNE");
}

/// **Sans mur, rien ne change** : une machine aux polices plus larges trouve plus de lignes que la
/// boîte enregistrée n'en tient — la carte s'étire comme avant (TEXT-FIT-1). Un mur dessous l'arrête
/// à son écart, et elle défile.
#[test]
fn bug_192_sans_mur_la_carte_s_etire_comme_avant() {
    let boite = Rect::new(0.0, 0.0, 300.0, 50.0);
    let libre = Defilement::default().de("t", boite);
    let etiree = CardLayout::text_card(300.0, 50.0, 10).dans_sa_place(libre);
    assert_eq!(etiree.height, hauteur_de(10));
    assert!(!etiree.fenetre.coupee());
    let (_, defilement) = serre(0);
    let arretee = CardLayout::text_card(300.0, 50.0, 10).dans_sa_place(defilement.de("t", boite));
    assert_eq!(arretee.height, (150.0 - ECART) as f32);
    assert!(arretee.fenetre.coupee());
}

/// **Le curseur d'une ligne cachée ne se pose pas** : on a fait défiler le texte qu'on écrit, son
/// curseur est sur la ligne juste au-dessus de la fenêtre — la marge du haut n'en porte rien.
#[test]
fn bug_192_le_curseur_d_une_ligne_cachee_ne_se_pose_pas() {
    let (store, defilement) = serre(3);
    let ann = (store
        .project
        .annotation(&store.project.active_board_id, "t"))
    .expect("le texte");
    let Annotation::Text { text, .. } = ann else {
        panic!("un texte");
    };
    // En saisie, chaque paragraphe et chaque ligne vide est une ligne : la 2ᵉ est « ligne 2 ».
    let session = TextEditSession {
        ann_id: "t".into(),
        buffer: text.clone(),
        selection: glucose_core::text::Selection::at(text.find("ligne 2").expect("ligne 2")),
        goal_x: None,
        blink_timer: std::time::Instant::now(),
        curseur_visible: true,
    };
    let image = rendu_du_tableau(&store, (Some(&session), &defilement), ((320, 160), VUE));
    let papier = pixel(&image, 280, 60);
    // Sous l'anneau de la saisie, qui longe le bord du haut.
    for y in 5..13 {
        for x in 20..34 {
            assert_eq!(pixel(&image, x, y), papier, "un curseur en ({x}, {y})");
        }
    }
}

/// **Le curseur suit le défilement** : sur la première ligne montrée, il se pose sous le haut de la
/// boîte — ce qu'il change à l'image tient dans cette ligne.
#[test]
fn bug_192_le_curseur_suit_le_defilement() {
    // En saisie, la 5ᵉ ligne (rang 4) est « ligne 3 » : on montre à partir d'elle.
    let (store, defilement) = serre(4);
    let ann = (store
        .project
        .annotation(&store.project.active_board_id, "t"))
    .expect("le texte");
    let Annotation::Text { text, .. } = ann else {
        panic!("un texte");
    };
    let fin = text.find("ligne 3").expect("ligne 3") + "ligne 3".len();
    let session = |curseur_visible| TextEditSession {
        ann_id: "t".into(),
        buffer: text.clone(),
        selection: glucose_core::text::Selection::at(fin),
        goal_x: None,
        blink_timer: std::time::Instant::now(),
        curseur_visible,
    };
    let (avec, sans) = (session(true), session(false));
    let vue = |s| rendu_du_tableau(&store, (Some(s), &defilement), ((320, 160), VUE));
    let (a, b) = (vue(&avec), vue(&sans));
    let lh = CardLayout::text_card(300.0, 0.0, 1).line_height;
    let mut change = 0;
    for y in 0..160 {
        for x in 0..320 {
            if pixel(&a, x, y) != pixel(&b, x, y) {
                change += 1;
                assert!((y as f32) < 16.0 + lh + 2.0, "le curseur en ({x}, {y})");
            }
        }
    }
    assert!(change > 0, "aucun curseur");
}

/// Une page qui porte les trois sortes de lignes nues — un trait, le filet d'un tableau, les rangs que réserve une
/// formule haute, dans une phrase et dans une cellule —, chacune entre deux textes, et la dernière au bout.
const LIGNES_NUES: &str = "un\n\n---\n\ndeux\n\n| a | b |\n|---|---|\n\
    | c | $\\begin{pmatrix}a\\\\b\\end{pmatrix}$ |\n\n\
    haute $\\begin{pmatrix}c\\\\d\\end{pmatrix}$ ici\n\ntrois\n\n---";

/// **Une fenêtre porte ses lignes, où qu'elle se pose** (🐞 535) : à chaque hauteur et à chaque défilement, chaque ligne
/// montrée garde les morceaux qu'elle a dans la page entière — aucun pour une ligne nue. Lue, et en saisie.
#[test]
fn bug_535_une_fenetre_garde_les_morceaux_de_ses_lignes() {
    use glucose_core::text::BlockKind::{self, Body, Rule, TableRow, TableRule};
    let (typo, math) = (Typography::new(), MathRenderer::new());
    let memoire = MisesEnPage::default();
    for mode in [TextMode::Rendered, TextMode::Source] {
        let page = memoire.de((&typo, &math), LIGNES_NUES, 300.0, mode);
        // Une ligne nue de cette sorte, seule ou rangée avec le texte de son paragraphe.
        let nue = |sorte: BlockKind, avec_du_texte: bool| {
            let ecrit = |au: usize| {
                let mut du_meme = page.lines.iter().filter(|m| m.paragraph_start == au);
                du_meme.any(|m| !m.fragments.is_empty())
            };
            (page.lines.iter()).any(|l| {
                l.kind == sorte
                    && l.fragments.is_empty()
                    && ecrit(l.paragraph_start) == avec_du_texte
            })
        };
        assert!(nue(Rule, false) && nue(TableRule, false), "les filets");
        if mode == TextMode::Rendered {
            assert!(nue(TableRow, true) && nue(Body, true), "les formules");
        }
        let n = page.line_count();
        for places in 1..n {
            for premiere in 0..=n - places {
                let montree = fenetree(&page, Fenetre::dans(n, places, premiere));
                assert_eq!(montree.line_count(), places);
                for (rang, ligne) in montree.lines.iter().enumerate() {
                    assert_eq!(
                        montree.fragments_of(ligne),
                        page.fragments_of(&page.lines[premiere + rang]),
                        "{mode:?}, {places} lignes depuis {premiere}, la {rang}"
                    );
                }
            }
        }
    }
}

/// **Par les deux chemins qui coupent la page** (🐞 535) — vue de loin (`de_loin.rs`), et en formes (`vecteurs.rs`, que le
/// SVG prend) — : la carte se dessine à chaque hauteur que le mur lui laisse, défilée partout.
#[test]
fn bug_535_une_carte_serree_se_dessine_a_chaque_hauteur() {
    let (mut store, _) = serre_a(LIGNES_NUES, 150.0, 0);
    let board = store.project.active_board_id.clone();
    let mut moteur = crate::renderer::Renderer::new();
    let mut ui = crate::ui::UiState::new();
    let outils = (&moteur.typography, &moteur.math);
    let page = (moteur.mises_en_page).de(outils, LIGNES_NUES, 300.0, TextMode::Rendered);
    let n = page.line_count();
    let boite = Rect::new(0.0, 0.0, 300.0, 50.0);
    let ligne = CardLayout::text_card(300.0, 0.0, 1).line_height;
    let de_loin = Viewport { scale: 0.1, ..VUE };
    let mut loin = Pixmap::new(80, 200).expect("pixmap");
    for places in 1..n {
        let haut = f64::from(hauteur_de(places) + ligne / 2.0) + ECART;
        store.update_image(&board, "mur", |i| i.y = haut + 50.0);
        for premiere in 0..=n - places {
            let toutes = Fenetre::entiere(n);
            let voulue = Fenetre { premiere, ..toutes };
            moteur.defilement.montrer("t", toutes, voulue);
            moteur.rendre_pour_l_export(&mut loin.as_mut(), &store, &mut ui, de_loin);
            moteur.rendre_en_svg((&store, &mut ui), VUE, (320, 900), &mut |_| None);
            let f = moteur.defilement.fenetre("t", boite, n);
            // La boîte écrite tient deux lignes : le mur ne la coupe pas plus court.
            assert!(f.coupee(), "le mur à {haut} la coupe");
            assert_eq!(f.premiere, premiere.min(n - f.visibles), "{places} lignes");
        }
    }
}
