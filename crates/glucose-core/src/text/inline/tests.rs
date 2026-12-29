//! Ce que l'analyse inline garantit — et ce qu'elle refuse de faire.

use super::*;
use crate::text::plain_text;

/// Un corpus qui couvre le nominal, les pièges connus et les entrées dégénérées. Il sert de
/// base à l'invariant SPAN-1, qui doit tenir sur **toutes** ces entrées sans exception.
const CORPUS: &[&str] = &[
    "",
    "du texte",
    "la longueur $\\lambda$ vaut",
    "5 $ et 6 $ et $a*b$",
    "**gras**",
    "*italique*",
    "_italique_",
    "~~barré~~",
    "`code`",
    "***gras italique***",
    "2 * 3 * 4",
    "snake_case_name",
    "un *mot* et **deux** et ~~trois~~ et `quatre`",
    "*a **b** c*",
    "**a *b**",
    "*non fermé",
    "fermé sans ouverture*",
    "`a **b** c`",
    "\\*pas une étoile\\*",
    "****",
    "*",
    "**",
    "``",
    "a`b",
    "~simple~",
    "~~~trois~~~",
    "l'été à Genève — **déjà** ?",
    "$E = mc^2$ et **après**",
    "**", // volontairement deux fois : l'analyse ne garde pas d'état entre appels
];

/// La concaténation des tranches, et l'enchaînement de leurs bornes.
fn partition_holds(source: &str) -> Result<(), String> {
    let spans = inline_spans(source);
    let mut at = 0usize;
    let mut rebuilt = String::new();
    for s in &spans {
        if s.start != at {
            return Err(format!("trou ou recouvrement à {at} (tranche {s:?})"));
        }
        if s.end <= s.start {
            return Err(format!("tranche vide émise : {s:?}"));
        }
        rebuilt.push_str(s.slice(source));
        at = s.end;
    }
    if at != source.len() {
        return Err(format!("la partition s'arrête à {at} / {}", source.len()));
    }
    if rebuilt != source {
        return Err(format!("reconstruit {rebuilt:?} au lieu de {source:?}"));
    }
    Ok(())
}

/// **SPAN-1.** Les tranches couvrent la source exactement : bout à bout, sans trou, sans
/// chevauchement, et leur concaténation rend le texte d'origine. C'est ce qui permet à un
/// curseur, à une sélection et à une ancre de flèche de se placer par un simple `start <= i`.
#[test]
fn test_spans_partition_the_source_exactly() {
    for source in CORPUS {
        if let Err(e) = partition_holds(source) {
            panic!("SPAN-1 rompu sur {source:?} : {e}");
        }
    }
}

/// Le texte lu, tranche par tranche, avec son emphase — les signes exclus.
fn lu(source: &str) -> Vec<(&str, Emphasis)> {
    inline_spans(source)
        .into_iter()
        .filter(|s| s.role == SpanRole::Text)
        .map(|s| (s.slice(source), s.emphasis))
        .collect()
}

#[test]
fn test_the_four_inline_emphases_are_recognised() {
    assert_eq!(lu("**gras**"), [("gras", Emphasis::BOLD)]);
    assert_eq!(lu("*italique*"), [("italique", Emphasis::ITALIC)]);
    assert_eq!(lu("_italique_"), [("italique", Emphasis::ITALIC)]);
    assert_eq!(lu("~~barré~~"), [("barré", Emphasis::STRIKE)]);
    assert_eq!(lu("`code`"), [("code", Emphasis::CODE)]);
    assert_eq!(
        lu("***tout***"),
        [("tout", Emphasis::BOLD | Emphasis::ITALIC)]
    );
}

/// Les emphases se cumulent en s'imbriquant, et un signe intérieur reste du signe.
#[test]
fn test_emphases_nest() {
    assert_eq!(
        lu("*a **b** c*"),
        [
            ("a ", Emphasis::ITALIC),
            ("b", Emphasis::ITALIC | Emphasis::BOLD),
            (" c", Emphasis::ITALIC),
        ]
    );
}

/// **Une multiplication n'est pas une italique.** `strip_inline_markdown` effaçait toutes
/// les étoiles de la chaîne ; ici, une étoile entourée d'espaces n'ouvre ni ne ferme rien.
#[test]
fn test_arithmetic_is_not_emphasis() {
    assert_eq!(lu("2 * 3 * 4"), [("2 * 3 * 4", Emphasis::NONE)]);
    assert_eq!(plain_text("2 * 3 * 4"), "2 * 3 * 4");
}

/// **`snake_case` n'est pas de l'italique.** Un tiret bas collé à des lettres des deux côtés
/// n'est pas un délimiteur — c'est la seule différence de traitement entre `_` et `*`.
#[test]
fn test_underscores_inside_a_word_are_not_emphasis() {
    assert_eq!(lu("snake_case_name"), [("snake_case_name", Emphasis::NONE)]);
    assert_eq!(lu("_mot_"), [("mot", Emphasis::ITALIC)]);
    // Une étoile, elle, coupe à l'intérieur d'un mot : c'est ce que fait CommonMark.
    assert_eq!(
        lu("a*b*c"),
        [
            ("a", Emphasis::NONE),
            ("b", Emphasis::ITALIC),
            ("c", Emphasis::NONE)
        ]
    );
}

/// Un délimiteur qui ne trouve pas son pendant est du texte, pas un style silencieux.
#[test]
fn test_an_unclosed_delimiter_stays_a_character() {
    assert_eq!(lu("*non fermé"), [("*non fermé", Emphasis::NONE)]);
    assert_eq!(
        lu("fermé sans ouverture*"),
        [("fermé sans ouverture*", Emphasis::NONE)]
    );
    // Dans `**a *b**`, l'étoile solitaire est abandonnée quand `**` se referme.
    assert_eq!(lu("**a *b**"), [("a *b", Emphasis::BOLD)]);
}

/// **Le code est opaque.** Entre deux accents graves, aucun autre signe n'est lu : c'est le
/// sens même de la syntaxe, et c'est ce qui permet d'écrire `**` dans du code.
#[test]
fn test_code_hides_every_other_sign() {
    assert_eq!(lu("`a **b** c`"), [("a **b** c", Emphasis::CODE)]);
    assert_eq!(plain_text("`a **b** c`"), "a **b** c");
}

/// Une suite de `n` accents graves ne se ferme que par `n` : c'est ce qui permet de montrer
/// un accent grave dans du code.
#[test]
fn test_backtick_runs_match_by_length() {
    assert_eq!(lu("``a`b``"), [("a`b", Emphasis::CODE)]);
    assert_eq!(lu("a`b"), [("a`b", Emphasis::NONE)]);
}

/// `\*` montre une étoile. Le `\` est un signe : il disparaît au repos, l'étoile reste.
#[test]
fn test_a_backslash_disarms_the_next_sign() {
    assert_eq!(
        lu("\\*pas une étoile\\*"),
        [("*pas une étoile", Emphasis::NONE), ("*", Emphasis::NONE)]
    );
    assert_eq!(plain_text("\\*pas une étoile\\*"), "*pas une étoile*");
    // Hors de la liste, un `\` reste un `\`.
    assert_eq!(lu("C:\\dossier"), [("C:\\dossier", Emphasis::NONE)]);
}

/// **La limite assumée** : ouverture et fermeture doivent avoir la même longueur. CommonMark
/// accepte `***a** b*` ; ici le résultat serait imprévisible à la lecture, donc rien n'est
/// stylé. Ce test existe pour que le choix soit visible, pas pour le figer à jamais.
#[test]
fn test_mismatched_run_lengths_style_nothing() {
    assert_eq!(lu("***a** b*"), [("***a** b*", Emphasis::NONE)]);
}

/// Une suite trop longue pour être un délimiteur est du texte : `****` sépare, il ne style pas.
#[test]
fn test_runs_longer_than_three_are_text() {
    assert_eq!(lu("****"), [("****", Emphasis::NONE)]);
    assert_eq!(lu("~~~trois~~~"), [("~~~trois~~~", Emphasis::NONE)]);
}

/// Un marqueur porte l'emphase de ce qui l'entoure, jamais la sienne : pendant l'édition,
/// le `**` grisé d'un mot en italique est en italique, mais il n'est pas en gras.
#[test]
fn test_a_marker_wears_the_style_around_it_not_its_own() {
    let source = "*a **b** c*";
    let markers: Vec<_> = inline_spans(source)
        .into_iter()
        .filter(|s| s.role == SpanRole::Marker)
        .map(|s| (s.slice(source), s.emphasis))
        .collect();
    assert_eq!(
        markers,
        [
            ("*", Emphasis::NONE),
            ("**", Emphasis::ITALIC),
            ("**", Emphasis::ITALIC),
            ("*", Emphasis::NONE),
        ]
    );
}

/// Une source sans le moindre signe n'alloue qu'une tranche : le cas courant est le cas
/// rapide, puisque l'analyse tourne à chaque frame sur chaque carte visible.
#[test]
fn test_plain_text_yields_a_single_span() {
    assert_eq!(inline_spans("une phrase ordinaire").len(), 1);
    assert!(inline_spans("").is_empty());
}

// ── Les liens (fiche 12 § 1.A.7) ─────────────────────────────────────────────

#[test]
fn test_un_lien_ne_laisse_lire_que_son_texte() {
    assert_eq!(
        lu("[Glucose](https://exemple.fr)"),
        vec![("Glucose", Emphasis::LINK)],
        "l'adresse est un signe : elle disparaît au repos comme un `**`"
    );
    assert_eq!(
        plain_text("va voir [là](https://a.b) demain"),
        "va voir là demain"
    );
}

#[test]
fn test_un_lien_peut_porter_du_style() {
    assert_eq!(
        lu("[**gras**](u)"),
        vec![("gras", Emphasis::LINK.union(Emphasis::BOLD))],
        "l'intérieur d'un lien reste analysé"
    );
}

/// L'adresse n'est pas du Markdown : un `*` dedans n'ouvre rien.
#[test]
fn test_ladresse_dun_lien_nest_pas_analysee() {
    assert_eq!(lu("[t](a*b*c)"), vec![("t", Emphasis::LINK)]);
    assert_eq!(lu("[t](a_b_c)"), vec![("t", Emphasis::LINK)]);
}

/// Crochets et parenthèses s'imbriquent : on compte, on ne s'arrête pas au premier fermant.
#[test]
fn test_les_crochets_et_parentheses_simbriquent() {
    assert_eq!(lu("[a [b] c](u)"), vec![("a [b] c", Emphasis::LINK)]);
    assert_eq!(lu("[t](a(b)c)"), vec![("t", Emphasis::LINK)]);
}

/// Ce qui n'est pas un lien reste du texte, sans rien perdre.
#[test]
fn test_ce_qui_ressemble_a_un_lien_sans_en_etre_un_reste_intact() {
    for source in [
        "[pas de parenthèse]",
        "[a] (espace avant)",
        "[jamais fermé](u",
        "[",
        "]",
        "()",
        "un [tableau] de valeurs",
    ] {
        let texte: String = lu(source).iter().map(|(t, _)| *t).collect();
        assert_eq!(texte, source, "{source:?} a perdu quelque chose");
        assert!(
            lu(source).iter().all(|(_, e)| !e.link()),
            "{source:?} ne doit pas devenir un lien"
        );
    }
}

/// Un crochet échappé n'ouvre pas de lien.
#[test]
fn test_un_crochet_echappe_nouvre_rien() {
    assert!(lu("\\[a](u)").iter().all(|(_, e)| !e.link()));
}

/// **SPAN-1, sans corpus choisi à la main.** Toutes les chaînes de six signes tirés des
/// délimiteurs, du lien, de l'échappement, d'une lettre, d'une espace, d'un accent et d'une
/// lettre accentuée (un octet multiple : une coupe hors frontière paniquerait) : 13⁶ entrées,
/// exhaustives, donc déterministes. L'analyse ne doit ni paniquer ni rompre la partition.
#[test]
fn test_la_partition_tient_sur_toutes_les_chaines_courtes() {
    const SIGNES: [&str; 13] = [
        "$", "*", "_", "~", "`", "[", "]", "(", ")", "\\", "é", "a", " ",
    ];
    const LONGUEUR: u32 = 6;
    for n in 0..SIGNES.len().pow(LONGUEUR) {
        let mut source = String::new();
        let mut reste = n;
        for _ in 0..LONGUEUR {
            source.push_str(SIGNES[reste % SIGNES.len()]);
            reste /= SIGNES.len();
        }
        if let Err(e) = partition_holds(&source) {
            panic!("SPAN-1 rompu sur {source:?} : {e}");
        }
    }
}

/// **FORMULE-1 (fiche 246).** `$…$` au milieu d'une phrase est une formule opaque ; un prix
/// en dollars, un `$` seul ou échappé n'en sont pas.
#[test]
fn test_a_formula_inside_a_sentence_is_opaque_and_prices_are_not() {
    assert_eq!(
        lu("la longueur d'onde $\\lambda$ vaut"),
        [
            ("la longueur d'onde ", Emphasis::NONE),
            ("\\lambda", Emphasis::MATH),
            (" vaut", Emphasis::NONE),
        ]
    );
    // Aucun signe de Markdown n'est lu dans une formule.
    assert_eq!(lu("$a*b*c$"), [("a*b*c", Emphasis::MATH)]);
    // Des prix, un `$` seul, un `$` échappé, une formule affichée : rien.
    for source in [
        "5 $ et 6 $",
        "coûte $5 et $6",
        "un $ seul",
        "un $ a$ ",
        "\\$a\\$",
        "$$x$$ ici",
        // Le second `$` ne ferme pas : on ne va pas chercher plus loin, ce qui ferait de
        // deux prix et d'un `$` lointain une formule fausse, en rouge.
        "un $a $ puis b$",
    ] {
        assert!(
            inline_spans(source).iter().all(|s| !s.emphasis.math()),
            "{source:?} ne doit pas porter de formule"
        );
    }
}

// ── Le double de texte, le double de travail (🐞 435) ───────────────────────

/// Les bornes du lien qui commence au `[` en `at`, cherchées depuis lui seul : la règle, écrite sans pile.
fn lien_cherche(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let fermant = |depuis: usize, ouvre: u8, ferme: u8| {
        let (mut profondeur, mut i) = (1usize, depuis);
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 1,
                o if o == ouvre => profondeur += 1,
                o if o == ferme => profondeur -= 1,
                _ => {}
            }
            if profondeur == 0 {
                return Some(i);
            }
            i += 1;
        }
        None
    };
    let crochet = fermant(at + 1, b'[', b']')?;
    let adresse = bytes.get(crochet + 1) == Some(&b'(');
    let fin = adresse.then(|| fermant(crochet + 2, b'(', b')'))??;
    Some((crochet, fin + 1))
}

/// **Une seule lecture trouve les mêmes liens** que chaque `[` cherchant le sien, sur des textes au hasard.
#[test]
fn liens_435_une_lecture_trouve_ce_que_chaque_crochet_trouvait() {
    let signes = [
        "[", "]", "(", ")", "](", "[a](", "\\", "`", "$", "**", "a", "é", " ",
    ];
    let mut de = crate::hasard::Hasard::de(435);
    let mut trouves = 0;
    for _ in 0..20_000 {
        let long = 1 + de.sous(24);
        let source: String = (0..long).map(|_| signes[de.sous(signes.len())]).collect();
        let octets = source.as_bytes();
        let (mut attendus, mut i) = (Vec::new(), 0);
        while i < octets.len() {
            match octets[i] {
                b'\\' => i += 1,
                b'[' => attendus.extend(lien_cherche(octets, i).map(|(c, f)| (i, c, f))),
                _ => {}
            }
            i += 1;
        }
        let liens = les_liens(octets).into_iter();
        let lus: Vec<_> = liens.map(|l| (l.ouvre, l.crochet, l.fin)).collect();
        assert_eq!(lus, attendus, "{source:?}");
        partition_holds(&source).expect("SPAN-1");
        trouves += lus.len();
    }
    assert!(trouves > 1_000, "des liens s'y trouvent : {trouves}");
}

/// **Le double de texte, le double de pas** : ce qui s'ouvre sans se fermer ne fait rien relire, ni ce qui s'imbrique.
#[test]
fn liens_435_le_double_de_texte_le_double_de_travail() {
    type Forme = (&'static str, fn(usize) -> String);
    let formes: [Forme; 8] = [
        ("des crochets seuls", |n| "[".repeat(n)),
        ("du JSON coupé", |n| "[1,[2,".repeat(n)),
        ("des adresses jamais fermées", |n| "[a](".repeat(n)),
        ("des liens à la suite", |n| "[a](b) ".repeat(n)),
        ("des liens l'un dans l'autre", |n| {
            "[".repeat(n) + &"](b)".repeat(n)
        }),
        ("des étoiles que rien ne ferme", |n| {
            "*a ".repeat(n) + &"b_ ".repeat(n)
        }),
        ("des étoiles ouvertes, puis des mots soulignés", |n| {
            "*a ".repeat(n) + &"_b_ ".repeat(n)
        }),
        ("des emphases l'une dans l'autre", |n| {
            "*_".repeat(n) + "a" + &"_*".repeat(n)
        }),
    ];
    let pas = |source: &str| {
        PAS.with(|p| p.set(0));
        inline_spans(source);
        PAS.with(std::cell::Cell::get)
    };
    for (nom, forme) in formes {
        let (un, deux) = (pas(&forme(500)), pas(&forme(1_000)));
        assert!(un >= 500, "{nom} : les pas se comptent ({un})");
        assert!(deux <= 2 * un, "{nom} : {un} pas, puis {deux}");
    }
}

/// Le `]` d'un lien peut tomber dans du code, qui se lit d'un bloc : le lien qui l'entoure garde son adresse à lui.
#[test]
fn liens_435_un_crochet_dans_du_code_ne_retient_pas_le_lien_autour() {
    let lues = lu("[x [a `](b)` y](u*v*w)");
    assert!(lues.iter().all(|(_, e)| !e.italic()), "{lues:?}");
}
