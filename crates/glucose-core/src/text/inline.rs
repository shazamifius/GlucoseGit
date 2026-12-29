//! L'analyse du Markdown **en ligne** : gras, italique, barré, code, et l'échappement.
//!
//! # Deux passes, parce qu'un délimiteur ne sait pas encore s'il en est un
//!
//! `*` au milieu d'une phrase peut ouvrir une italique, la fermer, ou n'être qu'une
//! multiplication. La réponse n'arrive qu'après — un `*` qui n'est jamais fermé reste une
//! étoile. Émettre le style au fil de la lecture obligerait donc à revenir en arrière et à
//! corriger ce qui a déjà été écrit.
//!
//! D'où deux passes :
//!
//! 1. **l'appariement** ([`pair_up`]) ne produit que des **paires** de délimiteurs, par une
//!    pile ; ce qui n'a pas trouvé son pendant n'existe pas ;
//! 2. **le découpage** ([`inline_spans`]) parcourt les frontières de ces paires et émet la
//!    partition, chaque tranche portant l'union des emphases qui la couvrent.
//!
//! Le résultat est une partition exacte de la source (SPAN-1, voir [`super`]).
//!
//! # Le double de texte, le double de travail (🐞 435)
//!
//! Aucun signe ne relit le paragraphe pour savoir s'il se ferme : un journal coupé, un JSON collé en ouvrent des
//! milliers qui ne se ferment jamais. Ce qui se ferme se sait par des piles, en une lecture ([`les_liens`]), et
//! l'emphase courante par un compte, pas par la liste des paires ouvertes. Les épreuves comptent les pas ([`un_pas`]).
//!
//! # Ce qui décide qu'un délimiteur ouvre ou ferme
//!
//! La règle est celle de CommonMark, restreinte à ce qu'un lecteur attend :
//!
//! * un délimiteur **ouvre** si ce qui le suit n'est pas une espace : `*mot` peut ouvrir,
//!   `* ` non ;
//! * il **ferme** si ce qui le précède n'est pas une espace : `mot*` peut fermer ;
//! * `_` ne fait ni l'un ni l'autre **à l'intérieur d'un mot**, sans quoi `snake_case_name`
//!   deviendrait du texte en italique.
//!
//! C'est ce qui laisse `2 * 3 * 4` intact : chacune de ses étoiles est entourée d'espaces,
//! donc aucune n'ouvre ni ne ferme.
//!
//! # Ce que cette analyse ne fait pas, et l'assume
//!
//! Une ouverture et sa fermeture doivent avoir **la même longueur** : `***a***` donne bien
//! gras + italique, mais `***a** b*` — que CommonMark accepte — ne donne rien. Le cas est
//! rare, l'exiger rend le résultat prévisible à la lecture, et la règle tient en une ligne.

use super::{Emphasis, Span, SpanRole};

/// Les caractères qu'un `\` peut désamorcer. Hors de cette liste, le `\` est un `\`.
const ESCAPABLE: &[u8] = b"\\*_~`#->[]$";

/// Une paire de délimiteurs appariés, et l'emphase qu'elle commande entre les deux.
#[derive(Clone, Copy, Debug)]
struct Pair {
    /// La tranche du délimiteur ouvrant.
    open: (usize, usize),
    /// La tranche du délimiteur fermant.
    close: (usize, usize),
    emphasis: Emphasis,
}

/// **Les délimiteurs ouverts, en attente de leur pendant** : une pile par sorte — un signe, une longueur. Le dernier
/// ouvert d'une sorte se trouve ainsi sans parcourir les autres.
#[derive(Default)]
struct Ouverts([Vec<usize>; 9]);

impl Ouverts {
    /// La pile de cette sorte ; `len` est de 1 à 3 ([`emphasis_of`]).
    fn de(&mut self, ch: u8, len: usize) -> &mut Vec<usize> {
        let signe = match ch {
            b'*' => 0,
            b'_' => 1,
            _ => 2,
        };
        &mut self.0[signe * 3 + len - 1]
    }

    /// Ferme le dernier ouvert de cette sorte. Ce qui s'est ouvert à l'intérieur et n'a pas fermé est abandonné :
    /// dans `**a *b**`, l'étoile solitaire redevient une étoile.
    fn fermer(&mut self, ch: u8, len: usize) -> Option<usize> {
        let debut = self.de(ch, len).pop()?;
        for pile in &mut self.0 {
            while pile.last().is_some_and(|&d| d > debut) {
                un_pas();
                pile.pop();
            }
        }
        Some(debut)
    }
}

/// Le caractère qui précède l'octet `at`, qui doit être une frontière de caractère.
fn char_before(source: &str, at: usize) -> Option<char> {
    source[..at].chars().next_back()
}

/// Le caractère qui commence à l'octet `at`, qui doit être une frontière de caractère.
fn char_at(source: &str, at: usize) -> Option<char> {
    source[at..].chars().next()
}

/// La longueur de la suite de `ch` qui commence à `at`.
fn run_len(bytes: &[u8], at: usize, ch: u8) -> usize {
    bytes[at..].iter().take_while(|&&b| b == ch).count()
}

/// L'emphase qu'une suite de `len` fois `ch` commande, si elle en commande une.
fn emphasis_of(ch: u8, len: usize) -> Option<Emphasis> {
    match (ch, len) {
        (b'~', 2) => Some(Emphasis::STRIKE),
        (b'*' | b'_', 1) => Some(Emphasis::ITALIC),
        (b'*' | b'_', 2) => Some(Emphasis::BOLD),
        (b'*' | b'_', 3) => Some(Emphasis::BOLD.union(Emphasis::ITALIC)),
        _ => None,
    }
}

/// Ce qu'une suite de délimiteurs peut faire, d'après ce qui l'entoure.
fn flanking(source: &str, start: usize, len: usize, ch: u8) -> (bool, bool) {
    let before = char_before(source, start);
    let after = char_at(source, start + len);
    let mut opens = after.is_some_and(|c| !c.is_whitespace());
    let mut closes = before.is_some_and(|c| !c.is_whitespace());
    if ch == b'_' {
        // `snake_case` n'est pas de l'italique : un tiret bas collé à des lettres des deux
        // côtés n'est un délimiteur ni d'un côté ni de l'autre.
        opens &= before.is_none_or(|c| !c.is_alphanumeric());
        closes &= after.is_none_or(|c| !c.is_alphanumeric());
    }
    (opens, closes)
}

/// La fin de la suite de `n` accents graves qui ferme celle ouverte à `from`, s'il y en a une.
///
/// Une suite de trois accents graves ne se ferme que par trois : c'est ce qui permet
/// d'écrire `` ``a`b`` `` pour montrer un accent grave dans du code.
fn closing_backticks(bytes: &[u8], from: usize, n: usize) -> Option<usize> {
    let mut i = from;
    while i < bytes.len() {
        un_pas();
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let run = run_len(bytes, i, b'`');
        if run == n {
            return Some(i);
        }
        i += run;
    }
    None
}

/// Le `$` qui ferme la formule ouverte par celui de `at`, s'il y en a une (fiche 246).
///
/// La règle de Pandoc, qui laisse « 5 $ et 6 $ » en prix : l'ouvrant n'est ni suivi d'une
/// espace ni d'un autre `$` (`$$` est la formule affichée, d'un paragraphe entier) ; le
/// fermant n'est pas précédé d'une espace et n'est pas suivi d'un chiffre. Un `\$` ne ferme
/// rien.
fn closing_dollar(source: &str, at: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if run_len(bytes, at, b'$') != 1 || char_at(source, at + 1).is_none_or(char::is_whitespace) {
        return None;
    }
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'$' => {
                let avant = char_before(source, i);
                let apres = char_at(source, i + 1);
                // Le premier `$` libre ferme, ou rien ne ferme : une formule n'en contient pas.
                let ferme = avant.is_some_and(|c| !c.is_whitespace())
                    && !apres.is_some_and(|c| c.is_ascii_digit());
                return ferme.then_some(i);
            }
            _ => i += 1,
        }
    }
    None
}

/// **Un `[texte](url)`** : son `[`, son `]`, et l'octet après sa parenthèse fermante.
///
/// Un lien est une **paire** comme une autre : son ouverture est le `[`, sa fermeture est tout le reste — crochet,
/// parenthèses et adresse. L'adresse est donc un signe, et disparaît au repos exactement comme les `**` d'un gras,
/// sans une seule ligne de traitement particulier.
#[derive(Clone, Copy)]
struct Lien {
    ouvre: usize,
    crochet: usize,
    fin: usize,
}

/// **Tous les liens, en une seule lecture**, dans l'ordre de leur `[` (🐞 435).
///
/// Les crochets s'imbriquent (`[a [b] c](url)`), les parenthèses aussi (`[a](b(c)d)` — une adresse en porte
/// parfois) : chacun a sa pile. Un fermant ferme le dernier ouvert ; ce qui reste dans une pile ne se ferme jamais.
fn les_liens(bytes: &[u8]) -> Vec<Lien> {
    let mut liens = Vec::new();
    if !bytes.contains(&b'[') {
        return liens;
    }
    let mut crochets: Vec<usize> = Vec::new();
    // Chaque parenthèse ouverte, avec le `[` et le `]` dont elle porte l'adresse.
    let mut parens: Vec<Option<(usize, usize)>> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        un_pas();
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => crochets.push(i),
            b']' => {
                let ouvre = crochets.pop();
                if bytes.get(i + 1) == Some(&b'(') {
                    parens.push(ouvre.map(|ouvre| (ouvre, i)));
                    i += 1;
                }
            }
            b'(' => parens.push(None),
            b')' => {
                if let Some(Some((ouvre, crochet))) = parens.pop() {
                    liens.push(Lien {
                        ouvre,
                        crochet,
                        fin: i + 1,
                    });
                }
            }
            _ => {}
        }
        i += 1;
    }
    liens.sort_unstable_by_key(|l| l.ouvre);
    liens
}

/// Un octet lu, ou un signe retrouvé : ce que les épreuves comptent. Rien, hors d'elles.
#[inline(always)]
fn un_pas() {
    #[cfg(test)]
    PAS.with(|pas| pas.set(pas.get() + 1));
}

#[cfg(test)]
thread_local! {
    static PAS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Passe 1 — les paires de délimiteurs, et les `\` qui en désamorcent un.
fn pair_up(source: &str) -> (Vec<Pair>, Vec<usize>) {
    let bytes = source.as_bytes();
    let mut pairs = Vec::new();
    let mut escapes = Vec::new();
    let mut open = Ouverts::default();
    let mut liens = les_liens(bytes).into_iter().peekable();
    // Les liens où l'on est, le plus proche en dernier : ils s'imbriquent, le dernier entré se ferme le premier.
    let mut dedans: Vec<Lien> = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        un_pas();
        // Un `]` que du code ou une formule a enjambé ne se rencontre plus.
        while dedans.last().is_some_and(|l| l.crochet < i) {
            dedans.pop();
        }
        // L'adresse d'un lien ne se lit pas : un `*` n'y ouvre rien.
        if let Some(l) = dedans.pop_if(|l| l.crochet == i) {
            i = l.fin;
            continue;
        }
        match bytes[i] {
            b'\\' if bytes.get(i + 1).is_some_and(|c| ESCAPABLE.contains(c)) => {
                escapes.push(i);
                // Le caractère désamorcé est sauté : il ne peut plus rien ouvrir.
                i += 2;
            }
            b'`' => {
                let n = run_len(bytes, i, b'`');
                match closing_backticks(bytes, i + n, n) {
                    Some(j) => {
                        // Tout ce qui est entre les deux est du code : aucun autre signe n'y
                        // est lu, c'est le sens même de `` ` ``.
                        pairs.push(Pair {
                            open: (i, i + n),
                            close: (j, j + n),
                            emphasis: Emphasis::CODE,
                        });
                        i = j + n;
                    }
                    None => i += n,
                }
            }
            b'$' => match closing_dollar(source, i) {
                Some(j) => {
                    // Une formule : comme du code, son intérieur n'est pas du Markdown.
                    pairs.push(Pair {
                        open: (i, i + 1),
                        close: (j, j + 1),
                        emphasis: Emphasis::MATH,
                    });
                    i = j + 1;
                }
                None => i += run_len(bytes, i, b'$'),
            },
            b'[' => {
                while liens.next_if(|l| l.ouvre < i).is_some() {}
                if let Some(l) = liens.next_if(|l| l.ouvre == i) {
                    pairs.push(Pair {
                        open: (i, i + 1),
                        close: (l.crochet, l.fin),
                        emphasis: Emphasis::LINK,
                    });
                    // L'intérieur reste analysé — un lien peut porter du gras — mais son
                    // adresse, non : `[a](b*c*d)` n'a pas d'italique dans son URL.
                    dedans.push(l);
                }
                i += 1;
            }
            ch @ (b'*' | b'_' | b'~') => {
                i += emphasis_run(source, i, ch, &mut open, &mut pairs);
            }
            _ => i += 1,
        }
    }
    (pairs, escapes)
}

/// Une suite de `*`, `_` ou `~` : elle ferme une paire ouverte, en ouvre une, ou n'est que
/// ce qu'elle paraît. Rend le nombre d'octets consommés.
fn emphasis_run(
    source: &str,
    at: usize,
    ch: u8,
    open: &mut Ouverts,
    pairs: &mut Vec<Pair>,
) -> usize {
    let n = run_len(source.as_bytes(), at, ch);
    let Some(emphasis) = emphasis_of(ch, n) else {
        return n;
    };
    let (opens, closes) = flanking(source, at, n, ch);
    // Une fermeture d'abord : `*a*` referme avant d'ouvrir quoi que ce soit.
    if let Some(debut) = closes.then(|| open.fermer(ch, n)).flatten() {
        pairs.push(Pair {
            open: (debut, debut + n),
            close: (at, at + n),
            emphasis,
        });
    } else if opens {
        open.de(ch, n).push(at);
    }
    n
}

/// **Combien de paires couvrent l'endroit où l'on est**, par emphase simple.
#[derive(Default)]
struct Actives([i32; Emphasis::SIMPLES.len()]);

impl Actives {
    fn compter(&mut self, emphase: Emphasis, un: i32) {
        un_pas();
        for (compte, simple) in self.0.iter_mut().zip(Emphasis::SIMPLES) {
            if emphase.contains(simple) {
                *compte += un;
            }
        }
    }

    fn emphase(&self) -> Emphasis {
        let couvrent = self
            .0
            .iter()
            .zip(Emphasis::SIMPLES)
            .filter(|(n, _)| **n > 0);
        couvrent.fold(Emphasis::NONE, |acc, (_, simple)| acc | simple)
    }
}

/// Le découpage inline de `source` : une partition exacte, chaque tranche avec son emphase
/// et son rôle (SPAN-1).
///
/// Les tranches vides ne sont pas émises ; celles qui restent s'enchaînent bout à bout et
/// couvrent toute la source.
pub fn inline_spans(source: &str) -> Vec<Span> {
    let (pairs, escapes) = pair_up(source);
    if pairs.is_empty() && escapes.is_empty() {
        return if source.is_empty() {
            Vec::new()
        } else {
            vec![Span {
                start: 0,
                end: source.len(),
                emphasis: Emphasis::NONE,
                role: SpanRole::Text,
            }]
        };
    }

    // Les coupes : les quatre frontières de chaque paire, les deux de chaque échappement.
    let mut cuts = Vec::with_capacity(pairs.len() * 4 + escapes.len() * 2 + 2);
    cuts.push(0);
    cuts.push(source.len());
    for p in &pairs {
        cuts.extend([p.open.0, p.open.1, p.close.0, p.close.1]);
    }
    for &e in &escapes {
        cuts.extend([e, e + 1]);
    }
    cuts.sort_unstable();
    cuts.dedup();

    // Les tranches qui sont des signes, dans l'ordre : les deux délimiteurs de chaque paire
    // et chaque `\` désamorçant. Elles sont disjointes, donc un index qui avance suffit à
    // les reconnaître pendant le parcours des coupes.
    let mut markers: Vec<usize> = escapes;
    markers.extend(pairs.iter().flat_map(|p| [p.open.0, p.close.0]));
    markers.sort_unstable();
    let mut next_marker = 0;

    // Chaque paire commence à couvrir après son ouvrant, et cesse à son fermant.
    let mut debuts: Vec<(usize, Emphasis)> = pairs.iter().map(|p| (p.open.1, p.emphasis)).collect();
    let mut fins: Vec<(usize, Emphasis)> = pairs.iter().map(|p| (p.close.0, p.emphasis)).collect();
    debuts.sort_unstable_by_key(|d| d.0);
    fins.sort_unstable_by_key(|f| f.0);
    let (mut debuts, mut fins) = (debuts.into_iter().peekable(), fins.into_iter().peekable());
    let mut actives = Actives::default();

    let mut spans = Vec::with_capacity(cuts.len());
    for window in cuts.windows(2) {
        let (start, end) = (window[0], window[1]);
        while let Some((_, e)) = debuts.next_if(|d| d.0 <= start) {
            actives.compter(e, 1);
        }
        while let Some((_, e)) = fins.next_if(|f| f.0 <= start) {
            actives.compter(e, -1);
        }

        // Un délimiteur porte l'emphase de ce qui l'entoure, jamais la sienne : il est hors
        // du contenu de sa propre paire, qui ne le couvre donc pas. C'est ce qui fait
        // qu'un `**` grisé pendant l'édition n'est pas lui-même en gras.
        let emphasis = actives.emphase();
        while next_marker < markers.len() && markers[next_marker] < start {
            next_marker += 1;
        }
        let is_marker = markers.get(next_marker) == Some(&start);
        spans.push(Span {
            start,
            end,
            emphasis,
            role: if is_marker {
                SpanRole::Marker
            } else {
                SpanRole::Text
            },
        });
    }
    spans
}

#[cfg(test)]
mod tests;
