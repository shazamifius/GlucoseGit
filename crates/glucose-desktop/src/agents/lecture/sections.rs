//! **Les parties d'un long texte** : ses titres et ce que pèse chacun, ou une seule partie, par son titre. Un
//! nœud de 9 000 caractères se relisait en entier pour une ligne neuve.
//!
//! Un titre est une ligne `#` du Markdown, ou un paragraphe qui commence en gras : c'est ainsi que s'écrivent les notes de son
//! Glucose, et l'œil les lit comme des titres. Une partie va jusqu'au prochain titre du même rang ou d'un rang plus haut. Ce qui
//! est entre deux clôtures de code n'est pas un titre.

use glucose_core::recherche::pli;

/// Le rang d'un paragraphe qui commence en gras : sous les six du Markdown.
const EN_GRAS: usize = 7;

/// Une partie d'un texte, son titre compris.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// De 1 à 6 pour `#` à `######`, 7 pour un paragraphe qui commence en gras.
    pub rang: usize,
    pub titre: String,
    pub texte: String,
}

/// Le titre que porte cette ligne, et son rang.
fn titre(ligne: &str, debute_un_paragraphe: bool) -> Option<(usize, &str)> {
    let l = ligne.trim();
    let dieses = l.bytes().take_while(|b| *b == b'#').count();
    if (1..EN_GRAS).contains(&dieses) {
        let t = l[dieses..].strip_prefix(' ')?.trim();
        return (!t.is_empty()).then_some((dieses, t));
    }
    let gras = l.strip_prefix("**").filter(|_| debute_un_paragraphe)?;
    let t = gras.split_once("**")?.0.trim();
    (!t.is_empty()).then_some((EN_GRAS, t))
}

/// **Les parties de ce texte**, dans son ordre, chacune avec celles qu'elle contient.
pub fn sections(texte: &str) -> Vec<Section> {
    let (mut titres, mut debut) = (Vec::<(usize, usize, &str)>::new(), 0);
    let (mut en_code, mut vide_avant) = (false, true);
    for ligne in texte.split_inclusive('\n') {
        let cloture = ligne.trim_start().starts_with("```");
        if !en_code && !cloture {
            titres.extend(titre(ligne, vide_avant).map(|(rang, t)| (debut, rang, t)));
        }
        en_code ^= cloture;
        vide_avant = ligne.trim().is_empty();
        debut += ligne.len();
    }
    let fin = |i: usize| {
        let (_, rang, _) = titres[i];
        let suivant = titres[i + 1..].iter().find(|(_, r, _)| *r <= rang);
        suivant.map_or(texte.len(), |(debut, ..)| *debut)
    };
    (titres.iter().enumerate())
        .map(|(i, (debut, rang, t))| Section {
            rang: *rang,
            titre: (*t).to_string(),
            texte: texte[*debut..fin(i)].trim_end().to_string(),
        })
        .collect()
}

/// **Les parties dont le titre contient ces mots**, sans majuscules ni accents (PLI-1) ; celles qu'une autre contient déjà
/// n'y reviennent pas.
pub fn parties(texte: &str, voulu: &str) -> Vec<String> {
    let voulu = pli(voulu.trim());
    let mut prises: Vec<String> = Vec::new();
    for s in sections(texte) {
        let deja = prises.last().is_some_and(|p| p.contains(&s.texte));
        if !voulu.is_empty() && !deja && pli(&s.titre).contains(&voulu) {
            prises.push(s.texte);
        }
    }
    prises
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "Avant tout.\n\n# Le plan\nUn.\n\n**1. La 52.** Dès que c'est vert.\n- un point\n\n\
                        **2. Le serveur** : prêt.\n\n```\n# pas un titre\n```\n\n## Détail\nPetit.\n\n# Après\nFin **en gras**.\n";

    #[test]
    fn mcp_section_les_titres_et_leurs_parties() {
        let lus: Vec<(usize, String)> = (sections(NOTE).into_iter())
            .map(|s| (s.rang, s.titre))
            .collect();
        let voulus = [
            (1, "Le plan"),
            (7, "1. La 52."),
            (7, "2. Le serveur"),
            (2, "Détail"),
            (1, "Après"),
        ];
        assert_eq!(lus, voulus.map(|(r, t)| (r, t.to_string())));
        assert_eq!(
            parties(NOTE, "la 52"),
            ["**1. La 52.** Dès que c'est vert.\n- un point"]
        );
        // Sans accent ni majuscule ; et une partie porte celles de dessous, qui ne se redisent pas.
        assert_eq!(parties(NOTE, "DETAIL"), ["## Détail\nPetit."]);
        let plan = parties(NOTE, "l");
        assert_eq!(plan.len(), 1, "{plan:?}");
        assert!(plan[0].starts_with("# Le plan") && plan[0].ends_with("Petit."));
        assert!(parties(NOTE, "absent").is_empty() && parties(NOTE, " ").is_empty());
        assert!(sections("Une phrase, puis **du gras**.").is_empty());
    }
}
