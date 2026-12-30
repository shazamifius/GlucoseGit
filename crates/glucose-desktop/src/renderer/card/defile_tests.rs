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
    let mut store = Store::new("192-a");
    let board = store.project.active_board_id.clone();
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    store.add_annotation(
        &board,
        Annotation::Text {
            id: "t".into(),
            x: 0.0,
            y: 0.0,
            width: Some(300.0),
            height: Some(50.0),
            text: corps.join("\n\n"),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            libre: false,
        },
    );
    let mut mur = BoardImage::new("mur", 150.0, 200.0, 300.0, 100.0);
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
