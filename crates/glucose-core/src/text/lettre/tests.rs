use super::*;

fn coupe(texte: &str) -> Vec<&str> {
    lettres(texte).map(|(_, l)| l).collect()
}

/// **Une lettre est ce que l'œil compte**, dans les cas que quelqu'un tape vraiment.
#[test]
fn test_lettre_1_ce_que_l_oeil_compte() {
    let famille = "👨\u{200D}👩\u{200D}👧";
    for seule in [
        "a",
        "é",
        "e\u{301}",
        "👍🏽",
        "🇫🇷",
        "1\u{FE0F}\u{20E3}",
        "❤\u{FE0F}",
        "❤\u{FE0F}\u{200D}🔥",
        "👩🏽\u{200D}🚀",
        "🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
        famille,
    ] {
        assert_eq!(coupe(seule), [seule]);
        let entoure = format!("a{seule}{seule}b");
        assert_eq!(coupe(&entoure), ["a", seule, seule, "b"], "{seule}");
    }
    assert_eq!(
        coupe("🇫🇷🇧🇪🇨"),
        ["🇫🇷", "🇧🇪", "🇨"],
        "les drapeaux vont par deux"
    );
    assert_eq!(
        coupe("a\u{200D}b"),
        ["a\u{200D}", "b"],
        "deux lettres ne se joignent pas"
    );
    assert_eq!(
        coupe("\n\u{301}"),
        ["\n", "\u{301}"],
        "une ligne finit toujours"
    );
    assert_eq!(coupe(""), [""; 0]);
}

/// **Toutes les suites de cinq signes** : les lettres rendent le texte entier, et le début se retrouve
/// depuis chaque frontière de caractère, comme si l'on avait compté depuis le début du texte.
#[test]
fn test_lettre_2_le_debut_se_retrouve_de_partout() {
    const SIGNES: [&str; 8] = [
        "a",
        "\n",
        "🇫",
        "🇷",
        "\u{200D}",
        "👨",
        "\u{1F3FD}",
        "\u{301}",
    ];
    for n in 0..SIGNES.len().pow(5) {
        let texte: String = (0..5)
            .map(|rang| SIGNES[n / SIGNES.len().pow(rang) % SIGNES.len()])
            .collect();
        let debuts: Vec<usize> = lettres(&texte).map(|(i, _)| i).collect();
        assert_eq!(coupe(&texte).concat(), texte);
        for a in (0..texte.len()).filter(|&a| texte.is_char_boundary(a)) {
            let attendu = debuts.iter().rev().find(|&&d| d <= a);
            assert_eq!(
                Some(&debut_de_lettre(&texte, a)),
                attendu,
                "{a} dans {texte:?}"
            );
        }
        assert_eq!(debut_de_lettre(&texte, texte.len()), texte.len());
    }
}
