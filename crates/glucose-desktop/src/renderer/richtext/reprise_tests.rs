//! **Une lettre ne refait que son paragraphe** (REPRISE-1), et le résultat est celui d'une mise en page entière.

use super::super::layout_rich_text;
use super::*;
use crate::renderer::card::{text_box, MisesEnPage};
use glucose_core::hasard::Hasard;

/// Ce que `faire` met vraiment en page, en paragraphes.
fn refaits(faire: impl FnOnce()) -> usize {
    let avant = PARAGRAPHES.get();
    faire();
    PARAGRAPHES.get() - avant
}

#[test]
fn reprise_1_une_lettre_ne_refait_que_son_paragraphe() {
    let (typo, math) = (Typography::new(), MathRenderer::new());
    for lignes in [200, 2000] {
        let moitie = "Une ligne de mots.\n".repeat(lignes / 2);
        let texte = |milieu: &str| format!("{moitie}{milieu}\n{moitie}");
        let memoire = MisesEnPage::default();
        let demander = |texte: &str| {
            refaits(|| drop(memoire.de((&typo, &math), texte, 400.0, TextMode::Source)))
        };
        assert_eq!(
            demander(&texte("ici")),
            lignes + 2,
            "la première fois, tout"
        );
        assert_eq!(demander(&texte("icis")), 1, "une lettre");
        assert_eq!(demander(&texte("ic\nis")), 2, "Entrée");
        assert_eq!(
            demander(&texte("icis")),
            0,
            "Entrée annulée : sa page est encore là"
        );
        // Une clôture de code change le genre de tout ce qui la suit, et de rien d'autre.
        assert_eq!(demander(&texte("```")), lignes / 2 + 2, "une clôture");
    }
}

/// Des frappes au hasard dans des textes où tout se croise : chaque mise en page reprise égale, champ par champ, l'entière.
#[test]
fn reprise_2_reprise_ou_entiere_la_meme() {
    const MORCEAUX: [&str; 18] = [
        "un mot",
        "é",
        " ",
        "\n",
        "\n\n",
        "# Titre\n",
        "- puce\n",
        "  - sous-puce\n",
        "1. rang\n",
        "```\n",
        "```python\n",
        "def f(x): return 'a' # b\n",
        "---\n",
        "| a | b |\n",
        "|---|---|\n",
        "**gras",
        "$a^2$",
        "> citation assez longue pour se couper\n",
    ];
    // Des lignes vides et des doublons : le haut et le bas s'y disputent les mêmes paragraphes.
    const PAREILS: [&str; 4] = ["\n", "\n", "a\n", "- a\n"];
    let (typo, math) = (Typography::new(), MathRenderer::new());
    let mut hasard = Hasard::de(431);
    for partie in 0..120 {
        let morceaux: &[&str] = if partie % 2 == 0 { &MORCEAUX } else { &PAREILS };
        let (memoire, largeur) = (MisesEnPage::default(), [120.0, 240.0, 400.0][partie % 3]);
        let mut texte: String = (0..30)
            .filter_map(|_| hasard.choisir(morceaux).copied())
            .collect();
        // Une partie sur quatre est un script : numéroté tant que ses clôtures tiennent, plus du tout quand une frappe les casse.
        if partie % 4 < 2 {
            texte = format!(
                "### essai.py\n```python\n{}\n```",
                texte.replace("```", "x = 'b' # c")
            );
        }
        for frappe in 0..40 {
            let bords: Vec<usize> = (0..=texte.len())
                .filter(|&i| texte.is_char_boundary(i))
                .collect();
            let de = hasard.sous(bords.len());
            // Une fois sur deux, on n'efface rien ; sinon, quelques lettres, ou plusieurs lignes.
            let ote = [0, 0, 1, 40][hasard.sous(4)];
            let a = (de + hasard.sous(ote + 1)).min(bords.len() - 1);
            let mis = if hasard.sous(4) == 0 {
                ""
            } else {
                hasard.choisir(morceaux).copied().unwrap_or("")
            };
            texte.replace_range(bords[de]..bords[a], mis);
            let reprise = memoire.de((&typo, &math), &texte, largeur, TextMode::Source);
            let entiere =
                layout_rich_text(&typo, &math, &texte, text_box(largeur), TextMode::Source);
            assert_eq!(
                *reprise, entiere,
                "partie {partie}, frappe {frappe} : {texte:?}"
            );
            if hasard.sous(3) == 0 {
                memoire.nouvelle_image();
            }
        }
    }
}

/// Une autre largeur, ou l'autre mode, ne se reprend pas.
#[test]
fn reprise_3_une_autre_largeur_repart_de_rien() {
    let (typo, math) = (Typography::new(), MathRenderer::new());
    let (memoire, texte) = (
        MisesEnPage::default(),
        "Une ligne assez longue pour se couper.\n".repeat(9),
    );
    for (largeur, mode) in [
        (400.0, TextMode::Source),
        (120.0, TextMode::Source),
        (120.0, TextMode::Rendered),
    ] {
        let page = memoire.de((&typo, &math), &texte, largeur, mode);
        assert_eq!(
            *page,
            layout_rich_text(&typo, &math, &texte, text_box(largeur), mode)
        );
    }
}
