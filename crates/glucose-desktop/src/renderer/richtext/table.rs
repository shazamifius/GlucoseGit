//! La mise en page d'un tableau : des colonnes qui s'alignent, et qui tiennent dans le nœud.
//!
//! # TABLE-1 — les colonnes s'alignent d'une rangée à l'autre
//!
//! C'est la seule partie du texte qui ne se met pas en page paragraphe par paragraphe : la
//! largeur d'une colonne dépend de **toutes** les rangées du tableau. Elles sont donc
//! rassemblées avant d'être posées, et c'est pour cela que ce travail vit à part.
//!
//! Chaque cellule reste du texte ordinaire — elle peut porter du gras, du code, un lien —
//! et c'est [`super::Fragment::tab`] qui la place sur le taquet de sa colonne.
//!
//! # TABLE-3 — un tableau tient dans la largeur de son nœud (fiche 123)
//!
//! TABLE-1 disait qu'« un tableau ne se reflue pas » : une colonne prenait sa plus large
//! cellule, et le tableau débordait du nœud. C'était faux de ce que fait un tableau — un
//! navigateur, donc Glucose Tauri, coupe ses cellules en lignes —, et sa capture du 19/11
//! l'a montré : les tableaux qu'une IA a posés par la porte sortaient de leur bloc et
//! couvraient la membrane voisine.
//!
//! La largeur se répartit comme dans la spécification CSS des tableaux (*CSS Tables 3*,
//! § 3.9.3) : chaque colonne a une largeur **minimale** — son mot le plus large, celui qu'on
//! ne coupe pas — et une largeur **naturelle** — sa plus longue cellule sur une seule ligne.
//! Si la place suffit, les colonnes gardent leur largeur naturelle ; sinon, chacune prend
//! *« la combinaison linéaire, de poids qui somment à 1 »*, de ses deux largeurs qui remplit
//! exactement la place. Aucun nombre à choisir. Et là où la CSS laisse déborder — quand même
//! les mots les plus larges ne tiennent pas —, Glucose réduit les colonnes en proportion et
//! coupe les mots entre deux lettres, comme partout ailleurs ([`wrap_paragraph`]) : un texte
//! ne sort jamais de son nœud.
//!
//! Chaque cellule se coupe alors dans sa colonne ; une rangée a la hauteur de sa plus haute
//! cellule, et ses lignes visuelles portent, chacune, la ligne de même rang de chaque cellule.
//!
//! # TABLE-6 — trop de colonnes : le tableau s'écrit comme on l'a tapé (fiche 737)
//!
//! Les vides entre les colonnes ne rétrécissent pas. Trop nombreuses, elles devenaient **plus étroites qu'une de leurs lettres** : les
//! mots tombaient une lettre par ligne, et le tableau sortait du nœud sans le dire. La grille n'aide alors plus personne : les rangées
//! se coupent comme un paragraphe, barres comprises. Tout se lit encore, et élargir le nœud rend la grille.
//!
//! Une formule ne se coupe jamais : tant qu'il reste une place entre les vides, un tableau qui en porte garde sa grille.
//!
//! Au repos seulement : en édition, une rangée est sa source, barres comprises, coupée comme
//! un paragraphe (MODE-1 — les signes reviennent quand on corrige).

use super::atome::Atomes;
use super::{span_at, Fragment, TextBox, TextLayout, TextMode, VisualLine, NO_TAB};
use crate::renderer::math::MathRenderer;
use crate::renderer::wrap::wrap_avec_atomes;
use crate::typography::{Face, Typography};
use glucose_core::text::{inline_spans, Block, Emphasis, Span, SpanRole};
use std::ops::Range;

/// Une cellule : sa tranche de la source, ses tranches de Markdown, et si elle est d'en-tête.
struct Cellule<'a> {
    atomes: Atomes,
    plage: Range<usize>,
    texte: &'a str,
    spans: Vec<Span>,
    gras: bool,
}

/// **Les lignes d'une cellule**, coupée dans sa colonne : la tranche `[s, e)` de son texte que
/// porte chacune, dans l'ordre ([`wrap_paragraph`]).
type Lignes = Vec<(usize, usize)>;

impl Cellule<'_> {
    /// Le visage de l'octet `at` de la cellule — ou rien pour un signe effacé au repos
    /// (MODE-1), qui n'occupe aucune place.
    fn face(&self, at: usize, mode: TextMode) -> Option<Face> {
        let span = span_at(&self.spans, at)?;
        if mode == TextMode::Rendered && span.role == SpanRole::Marker {
            return None;
        }
        Some(Face::from(self.emphase(span)))
    }

    /// L'emphase qu'un fragment de cette cellule porte : l'en-tête est en gras, ses signes non.
    fn emphase(&self, span: &Span) -> Emphasis {
        if self.gras && span.role == SpanRole::Text {
            span.emphasis.union(Emphasis::BOLD)
        } else {
            span.emphasis
        }
    }

    /// L'avance de l'octet `at`, qui porte `ch`, au corps `corps`.
    fn avance(
        &self,
        (typo, corps, mode): (&Typography, f32, TextMode),
        at: usize,
        ch: char,
    ) -> f32 {
        self.atomes
            .avance((typo, corps), at, (ch, self.face(at, mode)))
    }

    /// **Ses deux largeurs, et sa lettre la plus large** (TABLE-3, TABLE-6) : son mot le plus large — là où [`wrap_paragraph`] ne
    /// coupe pas, entre deux espaces — et sa largeur sur une seule ligne. Les avances
    /// s'additionnent dans l'ordre où la coupe les additionne : une colonne large de son
    /// minimum ne coupe aucun mot.
    fn largeurs(&self, outils: (&Typography, f32, TextMode)) -> [f32; 3] {
        let (mut mot, mut minimale, mut naturelle, mut lettre) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (at, ch) in crate::typography::signes::signes(self.texte) {
            let a = self.avance(outils, at, ch);
            naturelle += a;
            lettre = lettre.max(a);
            mot = if ch == ' ' && !self.atomes.colle(at) {
                0.0
            } else {
                mot + a
            };
            minimale = minimale.max(mot);
        }
        [minimale, naturelle, lettre]
    }
}

/// TABLE-1 et TABLE-3 — les colonnes s'alignent, et le tableau tient dans `bx.usable`.
pub(super) fn layout_table(
    out: &mut TextLayout,
    (typography, math): (&Typography, &MathRenderer),
    source: &str,
    rows: &[Block],
    bx: TextBox,
    mode: TextMode,
) {
    // La gouttière entre deux colonnes : deux espaces de la police courante. Une longueur
    // dite dans l'unité du texte, donc qui suit sa taille sans avoir à la connaître.
    let gouttiere = typography.advance(' ', bx.body, Face::Regular) * 2.0;
    let mut rangees = cellules((math, mode), source, rows);
    let outils = (typography, bx.body, mode);

    let colonnes = rangees.iter().map(Vec::len).max().unwrap_or(0);
    let mut mesures = [0, 1, 2].map(|_| vec![0.0f32; colonnes]);
    for (row, cellules) in rows.iter().zip(&rangees) {
        if row.kind.silent() {
            continue;
        }
        for (c, cellule) in cellules.iter().enumerate() {
            for (mesure, large) in mesures.iter_mut().zip(cellule.largeurs(outils)) {
                mesure[c] = mesure[c].max(large);
            }
        }
    }
    let [minimales, naturelles, lettres] = mesures;
    let gouttieres = gouttiere * colonnes.saturating_sub(1) as f32;
    let largeurs = repartir(&minimales, &naturelles, (bx.usable - gouttieres).max(0.0));
    let etroite = largeurs.iter().zip(&lettres).any(|(l, lettre)| l < lettre);
    let des_formules = (rangees.iter().flatten()).any(|c| c.atomes.y_en_a());
    if etroite && (!des_formules || gouttieres >= bx.usable) {
        let outils = (typography, math);
        return super::poser_les_blocs(out, outils, source, rows, bx, TextMode::Source);
    }
    // En corps de la ligne (TABLE-2) : le taquet suit le zoom sans le connaître.
    let taquets: Vec<f32> = (0..colonnes)
        .map(|c| (largeurs[..c].iter().sum::<f32>() + gouttiere * c as f32) / bx.body)
        .collect();

    for (row, cellules) in rows.iter().zip(&mut rangees) {
        if row.kind.silent() {
            let ici = out.fragments.len();
            out.lines
                .push(ligne_de_la_rangee(row, 0, ici..ici, (0.0, 0.0)));
            continue;
        }
        for (cellule, &largeur) in cellules.iter_mut().zip(&largeurs) {
            cellule.atomes.borner(largeur / bx.body);
        }
        let coupes: Vec<Lignes> = cellules
            .iter()
            .zip(&largeurs)
            .map(|(cellule, &largeur)| {
                wrap_avec_atomes(
                    cellule.texte,
                    largeur,
                    |at, ch| cellule.avance(outils, at, ch),
                    |at| cellule.atomes.colle(at),
                )
            })
            .collect();
        let hauteur = coupes.iter().map(Vec::len).max().unwrap_or(0).max(1);
        for rang in 0..hauteur {
            poser_une_ligne(out, (row, cellules, &coupes), (&taquets, rang), outils);
        }
    }
}

/// **TABLE-3 — la largeur de chaque colonne**, pour que le tableau remplisse au plus `place`.
///
/// La spécification CSS des tableaux (§ 3.9.3) : entre la répartition où chaque colonne a sa
/// largeur minimale et celle où elle a sa largeur naturelle, la combinaison linéaire qui
/// remplit la place ; au-delà de la naturelle, la naturelle. En deçà de la minimale (la CSS
/// déborde), **TABLE-5** : le partage équitable de Typst (`shrink_auto_columns`) — une colonne
/// plus étroite que sa part garde sa minimale, les autres reçoivent la part. Seul le mot qui ne
/// tient pas se coupe : réduites en proportion, un seul long mot (une adresse de fichier)
/// coupait toutes les colonnes, « [~] » sur trois lignes (sa capture du 22/11, fiche 143). La
/// fonction reste continue, et un nœud qu'on rétrécit resserre ses colonnes sans saut.
fn repartir(minimales: &[f32], naturelles: &[f32], place: f32) -> Vec<f32> {
    let somme_min: f32 = minimales.iter().sum();
    let somme_nat: f32 = naturelles.iter().sum();
    if place >= somme_nat {
        return naturelles.to_vec();
    }
    if place >= somme_min {
        // Ici `somme_nat > place >= somme_min` : le dénominateur n'est jamais nul.
        let t = (place - somme_min) / (somme_nat - somme_min);
        return minimales
            .iter()
            .zip(naturelles)
            .map(|(m, n)| m + (n - m) * t)
            .collect();
    }
    // `place < somme_min` : une colonne au moins dépasse sa part, la plus large — elle n'entre
    // donc pas dans la boucle, qui ne divise jamais par zéro.
    let mut triees = minimales.to_vec();
    triees.sort_by(f32::total_cmp);
    let (mut reste, mut restantes) = (place, triees.len() as f32);
    for minimale in &triees[..triees.len() - 1] {
        if *minimale > reste / restantes {
            break;
        }
        reste -= minimale;
        restantes -= 1.0;
    }
    let part = reste / restantes;
    minimales.iter().map(|m| m.min(part)).collect()
}

/// Les cellules de chaque rangée, analysées une fois — l'en-tête en gras.
///
/// L'en-tête est la rangée qui **précède** la séparation — c'est elle qui fait d'un tableau
/// un tableau plutôt qu'une grille. Le noyau ne peut pas le dire : un bloc ne regarde pas ses
/// voisins, et c'est ici qu'on les a tous.
fn cellules<'a>(
    (math, mode): (&MathRenderer, TextMode),
    source: &'a str,
    rows: &[Block],
) -> Vec<Vec<Cellule<'a>>> {
    let entete = rows
        .iter()
        .position(|b| b.kind.silent())
        .filter(|&i| i > 0)
        .map(|i| i - 1);
    rows.iter()
        .enumerate()
        .map(|(rang, b)| {
            glucose_core::text::block::cells(b.slice(source))
                .into_iter()
                .map(|r| {
                    let plage = b.start + r.start..b.start + r.end;
                    let texte = &source[plage.clone()];
                    let mut spans = inline_spans(texte);
                    let atomes = match mode {
                        TextMode::Rendered => Atomes::mesurer(math, texte, &mut spans),
                        TextMode::Source => Atomes::default(),
                    };
                    Cellule {
                        spans,
                        atomes,
                        plage,
                        texte,
                        gras: entete == Some(rang),
                    }
                })
                .collect()
        })
        .collect()
}

/// La ligne de rang `rang` d'une rangée : celle de même rang de chaque cellule, sur son taquet.
fn poser_une_ligne(
    out: &mut TextLayout,
    (row, cellules, coupes): (&Block, &[Cellule<'_>], &[Lignes]),
    (taquets, rang): (&[f32], usize),
    outils: (&Typography, f32, TextMode),
) {
    let (typography, corps, mode) = outils;
    let from = out.fragments.len();
    let (mut largeur, mut encre) = (0.0f32, 0.0f32);
    for ((cellule, coupe), &taquet) in cellules.iter().zip(coupes).zip(taquets) {
        let Some(&(s, e)) = coupe.get(rang) else {
            continue;
        };
        poser_un_morceau(out, cellule, s..e, taquet, mode);
        // GRIS-1 : la ligne s'étend jusqu'au bout de son morceau le plus à droite.
        let (l, en) = (cellule.atomes).gris((typography, corps), cellule.texte, (s, e), |at| {
            cellule.face(at, mode)
        });
        if l > 0.0 {
            largeur = largeur.max(taquet * corps + l);
        }
        encre += en;
    }
    let fragments = from..out.fragments.len();
    // FORMULE-5 : les rangs que réservent les formules hautes de ce rang, toutes cellules
    // confondues. Le premier posé ouvre la rangée : c'est au-dessus de lui que passe le filet.
    let (dessus, dessous) = (cellules.iter().zip(coupes))
        .filter_map(|(c, coupe)| coupe.get(rang).map(|&m| c.atomes.rangs(m, 1.0)))
        .fold((0, 0), |(a, b), (c, d)| (a.max(c), b.max(d)));
    let vide = |ouvre: bool, ici: usize| {
        ligne_de_la_rangee(row, usize::from(!ouvre), ici..ici, (0.0, 0.0))
    };
    out.lines
        .extend((0..dessus).map(|i| vide(rang == 0 && i == 0, from)));
    let suite = usize::from(rang > 0 || dessus > 0);
    out.lines
        .push(ligne_de_la_rangee(row, suite, fragments, (largeur, encre)));
    let ici = out.fragments.len();
    out.lines.extend((0..dessous).map(|_| vide(false, ici)));
}

/// Une ligne visuelle d'une rangée. Toutes portent la tranche de la rangée entière : leurs
/// morceaux s'entrelacent (la première ligne de chaque cellule, puis la deuxième…), et c'est
/// la rangée qu'un clic à droite de tout désigne.
fn ligne_de_la_rangee(
    row: &Block,
    rang: usize,
    fragments: Range<usize>,
    (largeur, encre): (f32, f32),
) -> VisualLine {
    VisualLine {
        start: row.start,
        end: row.end,
        kind: row.kind,
        first: rang == 0,
        paragraph_start: row.start,
        fragments,
        largeur,
        encre,
        numero: 0,
    }
}

/// Les fragments du morceau `[s, e)` d'une cellule, le premier posé sur le taquet de sa
/// colonne.
///
/// Les barres d'un tableau ne sont pas dans les cellules : elles ne sont donc ni dessinées ni
/// mesurées, et l'alignement des colonnes les remplace.
fn poser_un_morceau(
    out: &mut TextLayout,
    cellule: &Cellule<'_>,
    morceau: Range<usize>,
    taquet: f32,
    mode: TextMode,
) {
    let mut premier = true;
    for span in cellule
        .spans
        .iter()
        .filter(|sp| sp.start < morceau.end && sp.end > morceau.start)
    {
        if mode == TextMode::Rendered && span.role == SpanRole::Marker {
            continue;
        }
        out.fragments.push(Fragment {
            tab: if premier { taquet } else { NO_TAB },
            eclaire: false,
            formule: cellule.atomes.largeur_a(span.start),
            fausse: cellule.atomes.fausse(span.start),
            ton: None,
            start: cellule.plage.start + span.start.max(morceau.start),
            end: cellule.plage.start + span.end.min(morceau.end),
            emphasis: cellule.emphase(span),
            role: span.role,
        });
        premier = false;
    }
    // Une cellule vide n'a aucun fragment : le taquet de la suivante suffit à la laisser
    // vide, puisqu'il est absolu.
}

/// **Les tranches d'une rangée de tableau en édition** (TABLE-3) : ses cellules analysées
/// comme du texte, et ce qui les sépare — les barres et leurs espaces — en signes, gris comme
/// un `**` (MODE-1). Elles partitionnent la rangée (SPAN-1).
pub(super) fn spans_d_une_rangee(rangee: &str) -> Vec<Span> {
    let signe = |start, end| Span {
        start,
        end,
        emphasis: Emphasis::NONE,
        role: SpanRole::Marker,
    };
    let mut spans = Vec::new();
    let mut fin = 0;
    for cellule in glucose_core::text::block::cells(rangee) {
        if cellule.start > fin {
            spans.push(signe(fin, cellule.start));
        }
        spans.extend(
            inline_spans(&rangee[cellule.clone()])
                .into_iter()
                .map(|s| Span {
                    start: s.start + cellule.start,
                    end: s.end + cellule.start,
                    ..s
                }),
        );
        fin = fin.max(cellule.end);
    }
    if fin < rangee.len() {
        spans.push(signe(fin, rangee.len()));
    }
    spans
}

#[cfg(test)]
mod tests;
