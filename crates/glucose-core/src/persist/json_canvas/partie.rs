//! **La partie d'une note qu'un canevas nomme** (fiche 507) : `#Un titre`, `#Un titre#Un sous-titre`
//! ou `#^un-bloc`, comme Obsidian les écrit dans `subpath`. De vrais coffres en font des tableaux de
//! bord : quatorze nœuds sur dix-huit y montraient des morceaux d'une même note.

/// Ce qu'un titre a de comparable : Obsidian ôte sa ponctuation en écrivant le renvoi. Un titre qui n'a
/// que des signes se compare tel quel.
fn cle(titre: &str) -> String {
    let signes = titre.chars().filter(|c| c.is_alphanumeric());
    let cle: String = signes.flat_map(char::to_lowercase).collect();
    if cle.is_empty() {
        return titre.trim().into();
    }
    cle
}

/// Le niveau et le texte d'un titre `# …`.
fn titre(ligne: &str) -> Option<(usize, &str)> {
    let niveau = ligne.bytes().take_while(|b| *b == b'#').count();
    let reste = &ligne[niveau..];
    ((1..=6).contains(&niveau) && reste.starts_with([' ', '\t'])).then(|| (niveau, reste.trim()))
}

/// Les titres de ces lignes, avec leur rang — jamais dans un bloc de code.
fn titres<'a>(lignes: &[&'a str]) -> Vec<(usize, usize, &'a str)> {
    let mut code: Option<&str> = None;
    let mut trouves = Vec::new();
    for (rang, ligne) in lignes.iter().enumerate() {
        let nu = ligne.trim_start();
        let barriere = ["```", "~~~"].into_iter().find(|b| nu.starts_with(b));
        match (code, barriere) {
            (None, Some(_)) => code = barriere,
            (Some(ouverte), Some(b)) if ouverte == b => code = None,
            (None, None) => trouves.extend(titre(ligne).map(|(n, t)| (rang, n, t))),
            _ => {}
        }
    }
    trouves
}

/// La section de ce titre, lui compris, jusqu'au prochain titre de son rang ou au-dessus.
fn section<'a, 'b>(lignes: &'b [&'a str], voulu: &str) -> Option<&'b [&'a str]> {
    let voulu = cle(voulu);
    let titres = titres(lignes);
    let i = titres.iter().position(|(_, _, t)| cle(t) == voulu)?;
    let (debut, niveau, _) = titres[i];
    let suivant = titres[i + 1..].iter().find(|(_, n, _)| *n <= niveau);
    let fin = suivant.map_or(lignes.len(), |(rang, _, _)| *rang);
    Some(&lignes[debut..fin])
}

/// De combien cette ligne est en retrait.
fn retrait(ligne: &str) -> usize {
    ligne.len() - ligne.trim_start().len()
}

/// Un point de liste : `- `, `* `, `+ `, `1. ` ou `1) `.
fn est_un_point(ligne: &str) -> bool {
    let nu = ligne.trim_start();
    let apres_le_nombre = nu.trim_start_matches(|c: char| c.is_ascii_digit());
    let numero = apres_le_nombre.len() < nu.len() && apres_le_nombre.starts_with(['.', ')']);
    let reste = if numero { apres_le_nombre } else { nu };
    let puce = numero || nu.starts_with(['-', '*', '+']);
    puce && reste[1..].starts_with([' ', '\t'])
}

/// Le bloc que `^nom` marque : au bout de son paragraphe, au bout d'un point de liste — ses sous-points
/// viennent avec lui —, ou seul sur la ligne qui suit le bloc.
fn bloc(lignes: &[&str], nom: &str) -> Option<String> {
    let marque = format!("^{nom}");
    let sans = |l: &str| -> Option<String> {
        let reste = l.trim_end().strip_suffix(&marque)?;
        (reste.is_empty() || reste.ends_with(char::is_whitespace)).then(|| reste.trim_end().into())
    };
    let (rang, reste) = lignes
        .iter()
        .enumerate()
        .find_map(|(i, l)| Some((i, sans(l)?)))?;
    let vide = |i: usize| lignes[i].trim().is_empty();
    if est_un_point(&reste) {
        let dessous = lignes[rang + 1..].iter();
        let siens = dessous.take_while(|l| !l.trim().is_empty() && retrait(l) > retrait(&reste));
        let tout = std::iter::once(reste.as_str()).chain(siens.copied());
        return Some(tout.collect::<Vec<_>>().join("\n"));
    }
    let mut fin = rang;
    if reste.is_empty() {
        while fin > 0 && vide(fin - 1) {
            fin -= 1;
        }
    }
    let bord = |i: &usize| vide(*i) || titre(lignes[*i]).is_some();
    let debut = (0..fin).rev().find(bord).map_or(0, |i| i + 1);
    let mut pris: Vec<String> = lignes[debut..fin].iter().map(|l| l.to_string()).collect();
    if !reste.is_empty() {
        pris.push(reste);
    }
    (!pris.is_empty()).then(|| pris.join("\n"))
}

/// **Cette partie de la note**, ou rien si elle ne s'y trouve pas — la note a changé depuis.
pub fn partie(note: &str, sous: &str) -> Option<String> {
    let lignes: Vec<&str> = note.lines().collect();
    if let Some(nom) = sous.trim().strip_prefix("#^") {
        return bloc(&lignes, nom);
    }
    let mut voulus = sous.split('#').filter(|t| !t.trim().is_empty()).peekable();
    voulus.peek()?;
    let mut ici = &lignes[..];
    for voulu in voulus {
        ici = section(ici, voulu)?;
    }
    Some(ici.join("\n").trim_end().into())
}

#[cfg(test)]
mod tests;
