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

/// Le découpage d'une source, chaque tranche dite par son texte, son emphase et son rôle (`m` : un signe).
fn decoupe(source: &str) -> Vec<String> {
    glucose_core::text::inline_spans(source)
        .iter()
        .map(|s| {
            let m = if s.role == SpanRole::Marker { "m" } else { "" };
            format!("{}|{:?}{m}", s.slice(source), s.emphasis)
        })
        .collect()
}

#[test]
fn test_un_tiret_bas_colle_a_des_lettres_n_est_pas_un_delimiteur() {
    assert_eq!(decoupe("snake_case_ici"), ["snake_case_ici|NONE"]);
    // Ni un ouvrant collé à une lettre qui le précède, ni un fermant collé à celle qui le suit.
    assert_eq!(decoupe("a_b c_"), ["a_b c_|NONE"]);
    assert_eq!(decoupe("_a b_c"), ["_a b_c|NONE"]);
    assert_eq!(decoupe("a _it_ b").len(), 5, "{:?}", decoupe("a _it_ b"));
    assert!(decoupe("a _it_ b").contains(&"it|ITALIC".to_string()));
}

#[test]
fn test_les_signes_du_code_et_de_la_formule_sont_bien_places() {
    assert_eq!(decoupe("`co`"), ["`|NONEm", "co|CODE", "`|NONEm"]);
    assert_eq!(decoupe("$x$"), ["$|NONEm", "x|MATH", "$|NONEm"]);
}

#[test]
fn test_une_formule_s_echappe_et_ne_ferme_pas_devant_un_chiffre() {
    let d = decoupe(r"$x\$y$");
    assert!(d.contains(&r"x\$y|MATH".to_string()), "{d:?}");
    assert_eq!(decoupe("$a$1"), ["$a$1|NONE"]);
}

#[test]
fn test_un_lien_s_echappe_et_demande_ses_parentheses() {
    let d = decoupe(r"[a\]b](u)");
    assert!(d.iter().any(|t| t.starts_with("](u)")), "{d:?}");
    let d = decoupe(r"[a](b\)c)");
    assert!(d.iter().any(|t| t.starts_with(r"](b\)c)|")), "{d:?}");
    assert!(
        decoupe("[a] b)").iter().all(|t| !t.contains("LINK")),
        "sans parenthèse collée, ce n'est pas un lien"
    );
}

#[test]
fn test_ce_que_ferme_le_code_ou_la_formule_ne_se_relit_pas() {
    // Le signe fermant d'un code ou d'une formule n'ouvre rien, et ce qu'ils contiennent ne ferme
    // rien de ce qui les entoure.
    assert_eq!(
        decoupe("`a`b`"),
        ["`|NONEm", "a|CODE", "`|NONEm", "b`|NONE"]
    );
    assert_eq!(
        decoupe("$x$y$"),
        ["$|NONEm", "x|MATH", "$|NONEm", "y$|NONE"]
    );
    for source in ["*a `b*` c*", "*a $b*$ c*"] {
        let d = decoupe(source);
        assert_eq!(d.first().map(String::as_str), Some("*|NONEm"), "{d:?}");
        assert_eq!(d.last().map(String::as_str), Some("*|NONEm"), "{d:?}");
    }
}
