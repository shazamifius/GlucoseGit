//! WRAP-1 — le découpage d'un paragraphe en lignes qui tiennent dans une largeur.
//!
//! Une carte ou un pense-bête redimensionné en largeur **reflue** son texte : la largeur
//! change, le découpage en lignes change. Avant ce module, un texte n'était coupé qu'à ses
//! retours à la ligne et débordait de sa boîte dès qu'une ligne était trop longue.
//!
//! Le découpage se fait en **unités monde, avant la mise à l'échelle** (CARD-1) : la largeur
//! de chaque caractère est celle de la police à l'échelle 1, et le résultat est le même à
//! tous les zooms. `Typography::measure_text` additionne les avances des glyphes sans
//! crénage, donc mesurer caractère par caractère est exact, et le coût est linéaire.

use crate::typography::signes::signes;

/// Découpe `body` en lignes d'au plus `max_width`, coupées de préférence aux espaces.
///
/// `advance` reçoit **la position de l'octet** en plus du caractère : depuis le Markdown en
/// ligne, la largeur d'un caractère dépend du visage de la tranche où il tombe, et un signe
/// effacé au repos y répond zéro (MODE-1). Rend des tranches `[start, end)` d'octets de `body`. L'espace où l'on coupe n'appartient
/// à aucune ligne. Un mot plus large que la ligne est coupé entre deux caractères plutôt que
/// de déborder. Un corps vide donne une ligne vide : une carte sans texte a quand même une
/// hauteur.
pub(crate) fn wrap_paragraph(
    body: &str,
    max_width: f32,
    advance: impl Fn(usize, char) -> f32,
) -> Vec<(usize, usize)> {
    wrap_avec_atomes(body, max_width, advance, |_| false)
}

/// [`wrap_paragraph`] autour d'atomes : là où `colle` répond vrai, on ne coupe pas — ni à une
/// espace, ni parce que la ligne déborde (FORMULE-2).
pub(crate) fn wrap_avec_atomes(
    body: &str,
    max_width: f32,
    advance: impl Fn(usize, char) -> f32,
    colle: impl Fn(usize) -> bool,
) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut line_start = 0usize;
    let mut width = 0.0f32;
    // Dernier espace de la ligne courante : l'endroit où l'on préfère couper.
    let mut last_space: Option<usize> = None;

    for (i, ch) in signes(body) {
        let w = advance(i, ch);
        if colle(i) {
            width += w;
            continue;
        }
        // Une ligne qui n'a encore rien de visible garde ce qui vient : la couper là poserait
        // une ligne vide au-dessus d'un mot trop large. **Une espace ne déborde jamais** : elle
        // pend au bord, comme en typographie (🐞 58) — c'est la lettre qui la suit qui passe à la
        // ligne, à cette espace-là ; tapée en fin de texte, elle ne fait pas de ligne neuve.
        let overflows = ch != ' ' && width + w > max_width && i > line_start && width > 0.0;
        if !overflows {
            if ch == ' ' {
                last_space = Some(i);
            }
            width += w;
            continue;
        }

        match last_space {
            Some(sp) => {
                lines.push((line_start, sp));
                line_start = sp + 1;
                last_space = None;
                width = signes(&body[line_start..i])
                    .map(|(at, c)| advance(line_start + at, c))
                    .sum::<f32>();
                // Ce qui reste après la coupe peut ne pas laisser place à ce qui vient — une
                // formule entière : elle passe alors à la ligne d'après.
                if width > 0.0 && width + w > max_width {
                    lines.push((line_start, i));
                    line_start = i;
                    width = 0.0;
                }
                width += w;
            }
            None => {
                // Un mot plus large que la ligne : on coupe entre deux caractères.
                lines.push((line_start, i));
                line_start = i;
                width = w;
            }
        }
    }
    lines.push((line_start, body.len()));
    lines
}

/// **TRONQUER-1 — une ligne coupée à `largeur`, avec « … » si elle ne tient pas.** Une ligne
/// qui déborde de sa case — un long résultat de Ctrl+F (centré, il sortait des deux côtés), la
/// description d'un plan du Storyboard — s'arrête au dernier caractère qui laisse place aux points
/// de suspension. Linéaire, comme le découpage : chaque caractère se mesure une fois.
pub(crate) fn tronquer(texte: &str, largeur: f32, avance: impl Fn(char) -> f32) -> String {
    if signes(texte).map(|(_, c)| avance(c)).sum::<f32>() <= largeur {
        return texte.to_string();
    }
    let place = largeur - avance('…');
    let mut cumul = 0.0;
    let fin = signes(texte)
        .find(|&(_, c)| {
            cumul += avance(c);
            cumul > place
        })
        .map_or(texte.len(), |(i, _)| i);
    format!("{}…", texte[..fin].trim_end())
}

#[cfg(test)]
mod tests {

    /// TRONQUER-1 : ce qui tient reste entier ; ce qui déborde s'arrête avant, avec « … », sans
    /// jamais dépasser la largeur ni couper un caractère de plusieurs octets.
    #[test]
    fn test_tronquer_1_une_ligne_trop_longue_finit_par_des_points() {
        let avance = |c: char| if c == '…' { 3.0 } else { 10.0 };
        assert_eq!(super::tronquer("abc", 30.0, avance), "abc");
        let court = super::tronquer("éléphant rose", 53.0, avance);
        assert_eq!(court, "éléph…");
        let largeur: f32 = court.chars().map(avance).sum();
        assert!(largeur <= 53.0, "{court} : {largeur}");
        assert_eq!(
            super::tronquer("ab cd", 33.0, avance),
            "ab…",
            "l'espace d'avant ne reste pas"
        );
    }
    use super::*;

    /// Une police de test : chaque caractère avance de 10, quel qu'il soit et où qu'il tombe.
    fn mono(_: usize, _: char) -> f32 {
        10.0
    }

    fn pieces(body: &str, max_width: f32) -> Vec<&str> {
        wrap_paragraph(body, max_width, mono)
            .into_iter()
            .map(|(s, e)| &body[s..e])
            .collect()
    }

    #[test]
    fn test_wrap_1_a_short_line_is_left_alone() {
        assert_eq!(pieces("hello world", 200.0), vec!["hello world"]);
        assert_eq!(pieces("", 200.0), vec![""], "un corps vide a une ligne");
    }

    #[test]
    fn test_wrap_1_lines_break_at_spaces_and_the_space_vanishes() {
        // 12 caractères par ligne : « hello world » (11) tient, « hello world again » non.
        assert_eq!(
            pieces("hello world again", 120.0),
            vec!["hello world", "again"]
        );
        assert_eq!(pieces("aaa bbb ccc ddd", 70.0), vec!["aaa bbb", "ccc ddd"]);
    }

    #[test]
    fn test_wrap_1_narrowing_the_width_adds_lines() {
        let body = "une carte reflue son texte quand sa largeur change";
        let wide = pieces(body, 600.0).len();
        let narrow = pieces(body, 150.0).len();
        assert_eq!(wide, 1);
        assert!(narrow > wide, "{narrow} lignes à 150 contre {wide} à 600");
        // Rien ne dépasse : chaque ligne tient dans 15 caractères.
        for piece in pieces(body, 150.0) {
            assert!(piece.chars().count() <= 15, "« {piece} » déborde");
        }
    }

    #[test]
    fn test_wrap_1_a_word_wider_than_the_line_is_cut_instead_of_overflowing() {
        assert_eq!(pieces("abcdefghij", 40.0), vec!["abcd", "efgh", "ij"]);
        assert_eq!(pieces("ab cdefghij", 40.0), vec!["ab", "cdef", "ghij"]);
    }

    #[test]
    fn test_wrap_1_ranges_index_the_source_bytes_even_with_accents() {
        let body = "été chaud";
        let ranges = wrap_paragraph(body, 50.0, mono);
        assert_eq!(ranges, vec![(0, 5), (6, 11)]);
        assert_eq!(&body[ranges[0].0..ranges[0].1], "été");
    }

    #[test]
    fn test_wrap_1_the_overflowing_space_becomes_the_cut() {
        // « abcd » remplit la ligne ; l'espace qui suit déborde et sert de coupe.
        assert_eq!(pieces("abcd efgh", 40.0), vec!["abcd", "efgh"]);
    }

    /// **🐞 58 : une espace de fin pend au bord, elle ne fait pas de ligne neuve.** « un mot »
    /// tient juste dans sa largeur : taper l'espace d'après ne coupe rien ; la lettre qui la suit
    /// passe, elle, à la ligne.
    #[test]
    fn test_58_une_espace_de_fin_ne_fait_pas_de_ligne() {
        let texte = "un mot ";
        assert_eq!(wrap_paragraph(texte, 60.0, mono), vec![(0, texte.len())]);
        let suite = "un mot x";
        assert_eq!(wrap_paragraph(suite, 60.0, mono), vec![(0, 6), (7, 8)]);
    }
}
