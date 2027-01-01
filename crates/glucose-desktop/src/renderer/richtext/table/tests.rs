//! TABLE-3 — un tableau tient dans la largeur de son nœud (fiche 123).

use super::repartir;
use crate::renderer::card::text_box;
use crate::renderer::math::MathRenderer;
use crate::renderer::richtext::hit::{line_of_offset, offset_to_x};
use crate::renderer::richtext::{font_of, layout_rich_text, TextBox, TextLayout, TextMode, NO_TAB};
use crate::typography::{Face, Typography};
use glucose_core::text::SpanRole;
use std::collections::BTreeMap;

/// **Ses deux tableaux du 19/11**, tels que Claude.ai les a posés par la porte dans « Textes
/// optimisés » — ceux qui sortaient de leur nœud de 900 sur sa capture.
const SES_TABLEAUX: [&str; 2] = [
    "| | Comportement |\n|---|---|\n| \u{1F7E0} **Aujourd'hui** | La Time Machine (bouton à gauche) s'ouvre à droite ; Domaines (bouton à droite) s'ouvre à gauche. **Les deux se croisent.** Ce sont des bulles à coins arrondis avec une ombre (Domaines en haut à gauche, Time Machine en haut à droite). |\n| \u{1F7E2} **Avec la loi** | Chacun s'ouvre **du côté de son bouton**. Prototype : Time Machine collée au bord gauche, Domaines collé au bord droit, plats, sans ombre. |",
    "| # | Choix | Pourquoi / Conséquence |\n|---|---|---|\n| 1\u{FE0F}\u{20E3} | **F11** devient le plein écran ; le **mode zen** passe à **Maj+F11** | Le zen était à F11 depuis Tauri, mais F11 est le plein écran de tous les logiciels de bureau. Les raccourcis se changent dans Glucose si tu veux l'inverse. |\n| 2\u{FE0F}\u{20E3} | **À 100 %, les icônes ont des traits d'un pixel** | Plus nettes qu'avant, mais plus légères. Trop fines sur ton écran ? Je les passe à deux pixels. |\n| 3\u{FE0F}\u{20E3} | **Aucune correction de contraste du texte** | Le texte clair sur fond sombre paraît un peu plus maigre ; Chrome et Edge le renforcent sous Windows. J'ai jugé que ce n'était pas la cause du « pixelisé ». Dis-moi si le texte te paraît trop fin dans la beta.3. |",
];

fn pose(source: &str, bx: TextBox, mode: TextMode) -> TextLayout {
    layout_rich_text(&Typography::new(), &MathRenderer::new(), source, bx, mode)
}

fn boite(usable: f32) -> TextBox {
    TextBox {
        usable,
        ..text_box(900.0)
    }
}

/// Le bord droit de chaque fragment, depuis la marge : là où le dessin le fait finir.
fn bords_droits(typo: &Typography, layout: &TextLayout, source: &str) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    for line in &layout.lines {
        let corps = font_of(line.kind, 14.0);
        for f in layout.fragments_of(line) {
            let x = offset_to_x(typo, layout, line, source, f.end, corps);
            out.push((x, source[f.start..f.end].to_string()));
        }
    }
    out
}

/// Pour chaque octet dessiné, la ligne qui le porte — et combien de fois il l'est.
fn lignes_des_octets(layout: &TextLayout) -> BTreeMap<usize, Vec<usize>> {
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (rang, line) in layout.lines.iter().enumerate() {
        for f in layout.fragments_of(line) {
            for at in f.start..f.end {
                out.entry(at).or_default().push(rang);
            }
        }
    }
    out
}

/// **TABLE-3 — ses tableaux tiennent dans leur nœud**, à sa largeur (900, donc 852 offerts au
/// texte) et en dessous, jusqu'à 60 unités où même les mots se coupent : aucun fragment ne
/// finit au-delà de la place, et chaque lettre d'une cellule est dessinée une fois et une
/// seule. Preuve à l'envers : à largeur naturelle (l'ancienne loi), ils dépassaient 852.
#[test]
fn test_table_3_ses_tableaux_tiennent_dans_leur_noeud() {
    let typo = Typography::new();
    for source in SES_TABLEAUX {
        let naturel = pose(source, boite(1.0e6), TextMode::Rendered);
        let large = naturel.lines.iter().map(|l| l.largeur).fold(0.0, f32::max);
        assert!(large > 852.0, "l'ancienne loi tenait déjà : {large}");

        for usable in [852.0, 600.0, 400.0, 200.0, 60.0] {
            let layout = pose(source, boite(usable), TextMode::Rendered);
            let mut fautes = Vec::new();
            for (x, morceau) in bords_droits(&typo, &layout, source) {
                if x > usable + 1e-3 {
                    fautes.push(format!("{morceau:?} finit à {x}"));
                }
            }
            for line in &layout.lines {
                if line.largeur > usable + 1e-3 {
                    fautes.push(format!("une ligne grise de {} de large", line.largeur));
                }
            }
            let octets = lignes_des_octets(&layout);
            for (rang, rangee) in source.lines().enumerate() {
                let debut = source
                    .lines()
                    .take(rang)
                    .map(|l| l.len() + 1)
                    .sum::<usize>();
                for cellule in glucose_core::text::block::cells(rangee) {
                    if rangee.contains("---") {
                        break;
                    }
                    let texte = &rangee[cellule.clone()];
                    for (i, ch) in texte.char_indices() {
                        let n = octets.get(&(debut + cellule.start + i)).map_or(0, Vec::len);
                        let signe = ch == '*' || ch == ' ';
                        if n > 1 || (n == 0 && !signe) {
                            fautes.push(format!("{ch:?} de {texte:?} dessiné {n} fois"));
                        }
                    }
                }
            }
            assert!(fautes.is_empty(), "à {usable} : {fautes:#?}");
        }
    }
}

/// **TABLE-3 — tant que les mots tiennent, aucun ne se coupe** : chaque mot d'une cellule
/// est sur une seule ligne. À 852 et à 400, ses tableaux sont entre leurs largeurs minimales
/// et naturelles (la combinaison linéaire) — on le vérifie avant de juger.
#[test]
fn test_table_3_aucun_mot_coupe_tant_que_les_mots_tiennent() {
    for source in SES_TABLEAUX {
        for usable in [852.0, 400.0] {
            let layout = pose(source, boite(usable), TextMode::Rendered);
            let hauteur_naturelle = pose(source, boite(1.0e6), TextMode::Rendered).line_count();
            assert!(
                layout.line_count() > hauteur_naturelle,
                "à {usable}, rien ne s'est coupé : le cas n'est pas exercé"
            );
            let octets = lignes_des_octets(&layout);
            let mut debut = 0;
            for rangee in source.lines() {
                for mot in rangee.split(' ') {
                    let at = debut + (mot.as_ptr() as usize - rangee.as_ptr() as usize);
                    let lignes: std::collections::BTreeSet<usize> = (at..at + mot.len())
                        .filter_map(|o| octets.get(&o))
                        .flatten()
                        .copied()
                        .collect();
                    assert!(
                        lignes.len() <= 1,
                        "à {usable}, {mot:?} est coupé : {lignes:?}"
                    );
                }
                debut += rangee.len() + 1;
            }
        }
    }
}

/// **TABLE-1 tient toujours** : coupées en lignes, les colonnes restent en face — un tableau
/// de trois colonnes n'a que trois taquets, d'une rangée à l'autre et d'une ligne à l'autre.
#[test]
fn test_table_3_les_colonnes_restent_en_face() {
    let layout = pose(SES_TABLEAUX[1], boite(400.0), TextMode::Rendered);
    let mut taquets: Vec<f32> = layout
        .fragments
        .iter()
        .filter(|f| f.tab != NO_TAB)
        .map(|f| f.tab)
        .collect();
    taquets.sort_by(f32::total_cmp);
    taquets.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    assert_eq!(
        taquets.len(),
        3,
        "des colonnes qui ne sont plus en face : {taquets:?}"
    );
}

/// **TABLE-3 — la répartition**, sur des nombres : la naturelle quand la place suffit ; entre
/// les deux, la combinaison linéaire qui remplit la place, chaque colonne entre sa minimale et
/// sa naturelle ; en deçà, le partage équitable (TABLE-5). Continue aux deux frontières.
#[test]
fn test_table_3_la_repartition_remplit_la_place() {
    let (minimales, naturelles) = ([10.0f32, 50.0, 20.0], [100.0f32, 60.0, 400.0]);
    let somme = |v: &[f32]| v.iter().sum::<f32>();
    assert_eq!(
        repartir(&minimales, &naturelles, 1000.0),
        naturelles.to_vec()
    );
    for place in [80.0f32, 81.0, 200.0, 559.0] {
        let l = repartir(&minimales, &naturelles, place);
        assert!((somme(&l) - place).abs() < 1e-3, "{place} : {l:?}");
        for ((largeur, minimale), naturelle) in l.iter().zip(&minimales).zip(&naturelles) {
            assert!(
                *largeur >= minimale - 1e-4 && *largeur <= naturelle + 1e-4,
                "{l:?}"
            );
        }
    }
    // TABLE-5 : en deçà, la plus étroite (10) garde sa minimale, les deux autres ont la part.
    let sous = repartir(&minimales, &naturelles, 40.0);
    assert!((somme(&sous) - 40.0).abs() < 1e-4, "{sous:?}");
    assert!(
        (sous[0] - 10.0).abs() < 1e-4 && (sous[1] - 15.0).abs() < 1e-4,
        "pas le partage équitable : {sous:?}"
    );
    // Dans n'importe quel ordre : la plus large en tête ne prend pas la part de la plus étroite.
    let desordre = repartir(&[50.0, 10.0, 20.0], &[60.0, 100.0, 400.0], 40.0);
    assert!(
        (desordre[0] - 15.0).abs() < 1e-4 && (desordre[1] - 10.0).abs() < 1e-4,
        "{desordre:?}"
    );
    let pres = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-2);
    assert!(pres(&repartir(&minimales, &naturelles, 80.0), &minimales));
    assert!(pres(&repartir(&minimales, &naturelles, 79.999), &minimales));
    assert!(pres(
        &repartir(&minimales, &naturelles, 559.999),
        &naturelles
    ));
}

/// **L'en-tête se mesure comme il se dessine : en gras.** Mesuré en romain, une colonne dont
/// l'en-tête est la plus large cellule était plus étroite que lui, et son gras mordait sur la
/// gouttière de la suivante.
#[test]
fn test_table_3_l_en_tete_se_mesure_en_gras() {
    let typo = Typography::new();
    let source = "| WWWWWWWW | b |\n|---|---|\n| a | c |";
    let layout = pose(source, boite(852.0), TextMode::Rendered);
    let entete = layout.fragments_of(&layout.lines[0]);
    let seconde = entete
        .iter()
        .find(|f| f.tab > 0.0)
        .expect("la seconde colonne");
    let (gras, _) = typo.measure_text("WWWWWWWW", 14.0, Face::Bold);
    let gouttiere = typo.advance(' ', 14.0, Face::Regular) * 2.0;
    assert!(
        seconde.tab * 14.0 >= gras + gouttiere - 1e-3,
        "la seconde colonne à {}, l'en-tête gras finit à {gras}",
        seconde.tab * 14.0
    );
}

/// **En édition, une rangée est sa source** (MODE-1) : ses barres reviennent, en signes gris,
/// elle se coupe comme un paragraphe sans taquet, ses lignes se suivent sans trou — le curseur
/// trouve chaque octet sur la ligne qui le porte — et rien ne déborde.
#[test]
fn test_table_3_en_edition_une_rangee_est_sa_source() {
    let typo = Typography::new();
    let source = SES_TABLEAUX[0];
    let layout = pose(source, boite(400.0), TextMode::Source);
    assert!(
        layout.fragments.iter().all(|f| f.tab == NO_TAB),
        "un taquet en édition"
    );
    let barres: Vec<_> = layout
        .fragments
        .iter()
        .filter(|f| source[f.start..f.end].contains('|'))
        .collect();
    assert!(!barres.is_empty(), "les barres ne reviennent pas");
    assert!(
        barres.iter().all(|f| f.role == SpanRole::Marker),
        "une barre n'est pas un signe"
    );
    for at in 0..=source.len() {
        let l = &layout.lines[line_of_offset(&layout, at)];
        let separation = l.kind == glucose_core::text::BlockKind::TableRule;
        assert!(
            separation || (l.start <= at && at <= l.end),
            "l'octet {at} tombe sur la ligne {}..{}",
            l.start,
            l.end
        );
    }
    for (x, morceau) in bords_droits(&typo, &layout, source) {
        assert!(x <= 400.0 + 1e-3, "{morceau:?} finit à {x}");
    }
}

/// **TABLE-5 — seul le mot trop long se coupe** (sa capture du 22/11) : un
/// tableau de SUITE dans un nœud étroit, où une adresse de fichier de 59 signes ne tient pas.
/// Réduites en proportion, toutes les colonnes passaient sous leur mot le plus long : « [~] »
/// sur trois lignes, « télémétri-e ». Ici, l'adresse se coupe (le cas est exercé), aucun autre
/// mot.
#[test]
fn test_table_5_seul_le_mot_trop_long_se_coupe() {
    let adresse = "~/.cache/glucose-bancs/session-123/outils/ancienne-adresse/";
    let source = format!(
        "| | chantier | fini quand |\n|---|---|---|\n| [~] | la boîte noire et {adresse} recopiée | les deux serveurs prouvés en ligne |"
    );
    let layout = pose(&source, boite(257.0), TextMode::Rendered);
    let octets = lignes_des_octets(&layout);
    let rangee = source.lines().last().expect("trois rangées");
    let debut = source.len() - rangee.len();
    for mot in rangee.split([' ', '|']).filter(|m| !m.is_empty()) {
        let at = debut + (mot.as_ptr() as usize - rangee.as_ptr() as usize);
        let lignes: std::collections::BTreeSet<usize> = (at..at + mot.len())
            .filter_map(|o| octets.get(&o))
            .flatten()
            .copied()
            .collect();
        if mot == adresse {
            assert!(
                lignes.len() > 1,
                "l'adresse tient : le cas n'est pas exercé"
            );
        } else {
            assert!(lignes.len() <= 1, "{mot:?} est coupé : {lignes:?}");
        }
    }
}

/// **TABLE-3 — la minimale d'une cellule est son mot le plus large**, pas sa phrase : la
/// sauter laissait la répartition presque juste, et aucune épreuve ne tombait (03/12).
#[test]
fn test_table_3_la_minimale_est_le_mot_le_plus_large() {
    let (typo, math) = (Typography::new(), MathRenderer::new());
    let source = "| un interminable mot |";
    let rangees: Vec<_> = glucose_core::text::blocks(source).collect();
    let cellules = super::cellules((&math, TextMode::Rendered), source, &rangees);
    let [minimale, naturelle, _] = cellules[0][0].largeurs((&typo, 14.0, TextMode::Rendered));
    let large = |mot: &str| {
        mot.chars()
            .map(|c| typo.advance(c, 14.0, Face::Regular))
            .sum::<f32>()
    };
    assert!((minimale - large("interminable")).abs() < 0.5, "{minimale}");
    assert!(
        (naturelle - large("un interminable mot")).abs() < 0.5,
        "{naturelle}"
    );
}

/// **SPAN-1 sur une rangée de tableau, sans corpus choisi à la main.** Toutes les chaînes de
/// six signes tirés de la barre, de l'échappement, des délimiteurs, d'une lettre, d'une espace
/// et d'une lettre accentuée (octet multiple : une coupe hors frontière paniquerait) : 9⁶
/// entrées, exhaustives. Les tranches couvrent la rangée bout à bout, sans trou ni
/// chevauchement, et tombent sur des frontières de caractères.
#[test]
fn test_span_1_une_rangee_est_partitionnee_sur_toutes_les_chaines_courtes() {
    const SIGNES: [&str; 9] = ["|", "\\", "*", "$", "`", "_", "é", "a", " "];
    const LONGUEUR: u32 = 6;
    for n in 0..SIGNES.len().pow(LONGUEUR) {
        let mut rangee = String::new();
        let mut reste = n;
        for _ in 0..LONGUEUR {
            rangee.push_str(SIGNES[reste % SIGNES.len()]);
            reste /= SIGNES.len();
        }
        let mut a = 0;
        for s in super::spans_d_une_rangee(&rangee) {
            assert_eq!(s.start, a, "trou ou recouvrement dans {rangee:?} à {a}");
            assert!(s.end >= s.start, "tranche inversée dans {rangee:?}");
            assert!(
                rangee.is_char_boundary(s.start) && rangee.is_char_boundary(s.end),
                "coupe hors frontière dans {rangee:?}"
            );
            a = s.end;
        }
        assert_eq!(a, rangee.len(), "rangée non couverte : {rangee:?}");
    }
}

/// **TABLE-6 — combien de colonnes qu'il y ait, rien ne sort du nœud, et chaque lettre se lit.** Peu : une grille. Beaucoup : les rangées
/// comme on les a tapées. Entre les deux, une seule frontière, et aucune colonne plus étroite qu'une de ses lettres.
#[test]
fn test_table_6_trop_de_colonnes_ne_sortent_pas_du_noeud() {
    let typo = Typography::new();
    let usable = 600.0;
    let mut grilles = Vec::new();
    for colonnes in (1..=100).chain([200, 1_000]) {
        let rangee = |mot: &str| format!("|{}\n", format!(" {mot} |").repeat(colonnes));
        let source = [rangee("colonne"), rangee("---"), rangee("valeur")].concat();
        let layout = pose(&source, boite(usable), TextMode::Rendered);
        for (droite, mot) in bords_droits(&typo, &layout, &source) {
            assert!(
                droite <= usable + 0.01,
                "{colonnes} : « {mot} » finit à {droite}"
            );
        }
        let dessinees = lignes_des_octets(&layout);
        let mots = ["colonne", "valeur"].map(|m| source.match_indices(m).collect::<Vec<_>>());
        for (at, mot) in mots.into_iter().flatten() {
            for octet in at..at + mot.len() {
                assert_eq!(dessinees.get(&octet).map(Vec::len), Some(1), "{colonnes}");
            }
        }
        grilles.push(layout.fragments.iter().any(|f| f.tab != NO_TAB));
    }
    let combien = grilles.iter().filter(|g| **g).count();
    assert!((20..50).contains(&combien), "{combien}");
    assert!(grilles[..combien].iter().all(|g| *g), "une seule frontière");
}

/// Une formule ne se coupe pas : son tableau garde sa grille, même serrée, tant que les vides laissent une place.
#[test]
fn test_table_6_une_formule_garde_sa_grille() {
    let source = "| a $x + y$ | bb |\n|---|---|\n| c | d |";
    let layout = pose(source, boite(15.0), TextMode::Rendered);
    assert!(layout.fragments.iter().any(|f| f.formule.is_some()));
    assert!(layout.fragments.iter().any(|f| f.tab != NO_TAB));
}
