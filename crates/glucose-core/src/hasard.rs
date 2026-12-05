//! **Le hasard de Glucose** : SplitMix64 (Steele, Lea et Flood, 2014) — quelques lignes, sans
//! dépendance, et **rejouable** : une graine donne toujours la même suite. Le tri « Hasard » du
//! tiroir Ordonner (fiche 225 § 4) le tire ; le singe aussi (fiche 230), pour qu'une partie qui
//! a trouvé un défaut se rejoue à l'identique.

/// Une suite de nombres tirée d'une graine.
#[derive(Debug, Clone)]
pub struct Hasard(u64);

impl Hasard {
    pub fn de(graine: u64) -> Self {
        Self(graine)
    }

    /// Le nombre suivant, sur 64 bits.
    pub fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Un entier de `0` à `n - 1` ; `0` si `n` est nul.
    pub fn sous(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.suivant() % n as u64) as usize
    }

    /// Un réel de `0` (compris) à `1` (exclu) : les 53 bits d'une mantisse.
    pub fn reel(&mut self) -> f64 {
        (self.suivant() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Un élément de `liste`, chacun aussi probable ; rien si elle est vide.
    pub fn choisir<'a, T>(&mut self, liste: &'a [T]) -> Option<&'a T> {
        liste.get(self.sous(liste.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::Hasard;

    /// La suite de référence de SplitMix64 pour la graine 0 (l'implémentation de Vigna) :
    /// rejouer une partie suppose que ces nombres ne changent jamais.
    #[test]
    fn hasard_la_graine_zero_donne_la_suite_de_reference() {
        let mut h = Hasard::de(0);
        assert_eq!(h.suivant(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(h.suivant(), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn hasard_reste_dans_ses_bornes() {
        let mut h = Hasard::de(7);
        for _ in 0..1000 {
            assert!(h.sous(5) < 5);
            let r = h.reel();
            assert!((0.0..1.0).contains(&r));
        }
        assert_eq!(h.sous(0), 0);
        assert!(h.choisir::<u8>(&[]).is_none());
    }

    /// Dans les bornes ne suffit pas : un tirage qui rendrait toujours zéro, ou rien, y reste
    /// (trouvé par cargo-mutants).
    #[test]
    fn hasard_chaque_tirage_atteint_toutes_ses_valeurs() {
        let mut h = Hasard::de(7);
        let (mut entiers, mut elements, mut moities) = ([false; 5], [false; 3], [false; 2]);
        for _ in 0..1000 {
            entiers[h.sous(5)] = true;
            elements[*h
                .choisir(&[0_usize, 1, 2])
                .expect("la liste n'est pas vide")] = true;
            moities[usize::from(h.reel() >= 0.5)] = true;
        }
        assert_eq!(
            (entiers, elements, moities),
            ([true; 5], [true; 3], [true; 2])
        );
    }
}
