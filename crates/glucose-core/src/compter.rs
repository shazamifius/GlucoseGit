//! **Compter en français** : « 1 bloc », « 3 blocs », jamais « 3 bloc(s) » (fiche 725).

/// `n` et ses mots, chacun accordé : « 2 photos introuvables ». Zéro et un sont au singulier.
pub fn compte(n: usize, mots: &str) -> String {
    format!("{n} {}", accorde(n, mots))
}

/// Ces mots, au pluriel s'il y en a plusieurs.
pub fn accorde(n: usize, mots: &str) -> String {
    if n < 2 {
        return mots.to_string();
    }
    let pluriel = |mot: &str| match mot {
        _ if mot.ends_with(['s', 'x', 'z']) => mot.to_string(),
        _ if mot.ends_with("eau") => format!("{mot}x"),
        _ => format!("{mot}s"),
    };
    let mots: Vec<String> = mots.split(' ').map(pluriel).collect();
    mots.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compter_725_chaque_mot_s_accorde() {
        for (n, mots, dit) in [
            (0, "bloc", "0 bloc"),
            (1, "photo introuvable", "1 photo introuvable"),
            (2, "photo introuvable", "2 photos introuvables"),
            (3, "tableau", "3 tableaux"),
            (4, "refus", "4 refus"),
        ] {
            assert_eq!(compte(n, mots), dit);
        }
    }
}
