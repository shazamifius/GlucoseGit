//! **Un champ dans une ligne de fichier** : les petits fichiers de l'appareil séparent leurs champs par des tabulations. Un texte
//! partagé en porte, et des retours à la ligne ; ici ils s'écrivent, et se relisent, sans se confondre avec elles.

/// Ce champ, sur une seule ligne et sans tabulation.
pub(crate) fn echapper(champ: &str) -> String {
    champ
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// L'inverse d'[`echapper`].
pub(crate) fn relire(champ: &str) -> String {
    let mut lu = String::with_capacity(champ.len());
    let mut suite = champ.chars();
    while let Some(c) = suite.next() {
        match (c, c == '\\') {
            (_, true) => match suite.next() {
                Some('n') => lu.push('\n'),
                Some('r') => lu.push('\r'),
                Some('t') => lu.push('\t'),
                Some(autre) => lu.push(autre),
                None => {}
            },
            (c, false) => lu.push(c),
        }
    }
    lu
}
