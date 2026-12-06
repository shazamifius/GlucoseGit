//! Les emphases, les tranches et les genres de bloc (gardes du singe, cargo-mutants) : ce que le
//! rendu ne regardait que par le résultat final.

use glucose_core::text::{BlockKind, Emphasis, Span, SpanRole};

#[test]
fn test_chaque_emphase_est_son_bit_et_se_reconnait_seule() {
    let toutes = [
        (Emphasis::BOLD, 1u8),
        (Emphasis::ITALIC, 2),
        (Emphasis::STRIKE, 4),
        (Emphasis::CODE, 8),
        (Emphasis::LINK, 16),
        (Emphasis::MATH, 32),
    ];
    for (i, (e, _)) in toutes.iter().enumerate() {
        let lues = [
            e.bold(),
            e.italic(),
            e.strike(),
            e.code(),
            e.link(),
            e.math(),
        ];
        for (j, lue) in lues.iter().enumerate() {
            assert_eq!(*lue, i == j, "{e:?} lu comme la {j}e");
        }
        assert!(e.contains(*e) && !e.is_empty());
        assert!(!Emphasis::NONE.contains(*e));
    }
    assert!(Emphasis::NONE.is_empty());
    for (e, _) in toutes {
        assert_eq!(e.union(Emphasis::NONE), e);
    }
}

#[test]
fn test_les_emphases_se_cumulent_et_se_lisent() {
    let gras_code = Emphasis::BOLD | Emphasis::CODE;
    assert!(gras_code.bold() && gras_code.code() && !gras_code.italic());
    assert_eq!(Emphasis::BOLD.union(Emphasis::BOLD), Emphasis::BOLD);
    let mut e = Emphasis::NONE;
    e |= Emphasis::ITALIC;
    e |= Emphasis::MATH;
    assert!(e.italic() && e.math() && !e.bold());
    assert_eq!(format!("{:?}", Emphasis::NONE), "NONE");
    assert_eq!(format!("{gras_code:?}"), "BOLD|CODE");
    assert_eq!(format!("{e:?}"), "ITALIC|MATH");
    assert_eq!(format!("{:?}", Emphasis::LINK), "LINK");
}

#[test]
fn test_une_tranche_est_vide_quand_elle_ne_va_nulle_part() {
    let tranche = |start, end| Span {
        start,
        end,
        emphasis: Emphasis::NONE,
        role: SpanRole::Text,
    };
    assert!(tranche(3, 3).is_empty());
    assert!(tranche(4, 3).is_empty());
    assert!(!tranche(3, 4).is_empty());
}

#[test]
fn test_les_lignes_d_un_tableau_se_disent_du_tableau() {
    assert!(BlockKind::TableRow.in_table());
    assert!(BlockKind::TableRule.in_table());
    assert!(!BlockKind::Rule.in_table());
}

#[test]
fn test_une_selection_a_l_envers_se_lit_du_plus_petit_au_plus_grand() {
    use glucose_core::text::Selection;
    let s = Selection { anchor: 5, head: 2 };
    assert_eq!((s.start(), s.end()), (2, 5));
}

#[test]
fn test_deux_barres_font_une_ligne_de_tableau_et_une_ligne_decalee_garde_sa_liste() {
    use glucose_core::text::blocks;
    let genres = |s: &str| blocks(s).map(|b| b.kind).collect::<Vec<_>>();
    assert_eq!(genres("||"), [BlockKind::TableRow]);
    assert_eq!(genres("|x"), [BlockKind::Body]);
    let g = genres("- a\n  suite\n  - b");
    assert_eq!(
        g[2],
        BlockKind::Bullet { niveau: 1 },
        "la suite décalée laisse la liste ouverte : {g:?}"
    );
}
