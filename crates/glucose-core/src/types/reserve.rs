//! **RESERVE-1 — ce que d'autres versions de Glucose ont écrit dans un nœud** (fiches 671 § 5 et 677).
//!
//! Une version neuve donne un champ de plus à un nœud. Celle-ci ne sait pas ce qu'il veut dire : elle le garde tel quel, le
//! rend à l'enregistrement, et le suit dans `Ctrl+Z`, le partage et les copies — il vit dans le nœud.
//!
//! **Un champ gardé peut devenir faux** : une traduction, quand une version qui ne la connaît pas corrige le texte. Chaque
//! champ dit donc lui-même à quoi il tient ([`Inconnu::garde`]), et le geste qui change cela sans le récrire le retire.
//!
//! **Les champs que cette version connaît** sont dans [`Connu`], et nulle part ailleurs : leur nom ne naît pas sans sa ligne dans
//! `FORMAT.md` (728). Tout le reste vient d'une version d'après, ou d'un autre programme.

use std::sync::Arc;

/// Les noms des champs que Glucose écrit, tels que `FORMAT.md` les dit. **Un nom ne change jamais de sens, et ne ressert jamais.**
const NOMS: [&str; 2] = ["contour", "halo"];

/// **Un champ que Glucose connaît** : son rang dans [`NOMS`], seul endroit où un nom peut naître, et que l'épreuve
/// `reserve_728` compare à la page publique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Connu(usize);

impl Connu {
    pub(super) const CONTOUR: Self = Self(0);
    pub(super) const HALO: Self = Self(1);

    pub(super) fn nom(self) -> &'static str {
        NOMS[self.0]
    }
}

/// Un champ de la réserve, connu ou non.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inconnu {
    pub nom: String,
    /// **À quoi il tient** : [`Self::SEUL`], [`Self::AU_CONTENU`], et toute autre valeur : à tout. Une valeur que personne n'a
    /// encore écrite se lit ainsi comme la plus prudente.
    pub garde: u8,
    pub valeur: Vec<u8>,
}

impl Inconnu {
    /// À rien : il reste, quoi qu'on fasse au nœud.
    pub const SEUL: u8 = 0;
    /// À ce que le nœud dit : le déplacer ou l'agrandir le laisse vrai, changer son texte ou sa couleur non.
    pub const AU_CONTENU: u8 = 1;
    /// À tout : il part au moindre changement, place comprise, et une copie ne l'emporte pas.
    pub const A_TOUT: u8 = 2;

    /// Un geste peut-il le rendre faux ?
    pub fn est_perissable(&self) -> bool {
        self.garde != Self::SEUL
    }

    /// Tient-il aussi à la place du nœud ?
    pub fn tient_a_tout(&self) -> bool {
        self.garde > Self::AU_CONTENU
    }

    /// Reste-t-il vrai, selon que le contenu et la place du nœud sont ceux qu'il a connus ?
    pub fn tient(&self, meme_contenu: bool, meme_place: bool) -> bool {
        match self.garde {
            Self::SEUL => true,
            Self::AU_CONTENU => meme_contenu,
            _ => meme_contenu && meme_place,
        }
    }
}

/// **La réserve d'un nœud** : ses champs inconnus, triés par nom, chaque nom une fois. Huit octets quand elle est vide, ce
/// qu'elle est presque toujours ; et la copier ne recopie rien.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reserve(Option<Arc<Vec<Inconnu>>>);

impl Reserve {
    /// Ces champs, rangés ; de deux du même nom, le premier.
    pub fn de(mut champs: Vec<Inconnu>) -> Self {
        champs.sort_by(|a, b| a.nom.cmp(&b.nom));
        champs.dedup_by(|b, a| a.nom == b.nom);
        Self((!champs.is_empty()).then(|| Arc::new(champs)))
    }

    /// Ces champs tels qu'un fichier les range ; `None` s'ils n'y sont pas dans l'ordre, ou si un nom y est deux fois.
    pub fn lue(champs: Vec<Inconnu>) -> Option<Self> {
        let rangee = champs.windows(2).all(|p| p[0].nom < p[1].nom);
        rangee.then(|| Self::de(champs))
    }

    pub fn champs(&self) -> &[Inconnu] {
        self.0.as_deref().map_or(&[], Vec::as_slice)
    }

    pub fn est_vide(&self) -> bool {
        self.0.is_none()
    }

    /// Un geste peut-il y rendre un champ faux ?
    pub fn est_perissable(&self) -> bool {
        self.champs().iter().any(Inconnu::est_perissable)
    }

    /// La même, sans les champs que `garde` refuse.
    #[must_use]
    pub fn sans(&self, garde: impl Fn(&Inconnu) -> bool) -> Self {
        if self.champs().iter().all(&garde) {
            return self.clone();
        }
        Self::de(self.champs().iter().filter(|c| garde(c)).cloned().collect())
    }

    /// **Celle d'une copie du nœud**, qui prend un autre nom, ailleurs : sans ce qui tient à tout.
    #[must_use]
    pub fn d_une_copie(&self) -> Self {
        self.sans(|c| !c.tient_a_tout())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn champ(nom: &str, garde: u8, valeur: &[u8]) -> Inconnu {
        Inconnu {
            nom: nom.into(),
            garde,
            valeur: valeur.to_vec(),
        }
    }

    #[test]
    fn reserve_1_elle_se_range_et_ne_pese_rien_vide() {
        assert_eq!(std::mem::size_of::<Reserve>(), 8);
        assert!(Reserve::de(Vec::new()).est_vide());
        let r = Reserve::de(vec![
            champ("b", 0, b"1"),
            champ("a", 1, b"2"),
            champ("b", 0, b"3"),
        ]);
        let noms: Vec<&str> = r.champs().iter().map(|c| c.nom.as_str()).collect();
        assert_eq!(noms, ["a", "b"]);
        assert_eq!(
            r.champs()[1].valeur,
            b"1",
            "de deux du même nom, le premier"
        );
        assert!(Reserve::lue(vec![champ("b", 0, b""), champ("a", 0, b"")]).is_none());
        assert!(Reserve::lue(vec![champ("a", 0, b""), champ("a", 0, b"")]).is_none());
        assert_eq!(Reserve::lue(r.champs().to_vec()), Some(r));
    }

    /// **À quoi tient un champ** : une valeur que personne n'a encore écrite est la plus prudente.
    #[test]
    fn reserve_1_chaque_garde_dit_a_quoi_elle_tient() {
        for (garde, contenu_change, place_change) in [
            (Inconnu::SEUL, true, true),
            (Inconnu::AU_CONTENU, false, true),
            (Inconnu::A_TOUT, false, false),
            (7, false, false),
            (255, false, false),
        ] {
            let c = champ("x", garde, b"");
            assert!(c.tient(true, true), "{garde}");
            assert_eq!(c.tient(false, true), contenu_change, "{garde}");
            assert_eq!(c.tient(true, false), place_change, "{garde}");
            assert_eq!(c.est_perissable(), garde != Inconnu::SEUL, "{garde}");
        }
    }

    /// **La page publique du format dit chaque champ que Glucose écrit** : une fois une version sortie, un nom ne se reprend plus.
    #[test]
    fn reserve_728_aucun_nom_ne_nait_sans_sa_ligne_dans_la_page() {
        let page = include_str!("../../../../FORMAT.md");
        let (_, champs) =
            (page.split_once("**Les champs que Glucose écrit**")).expect("la page les dit");
        let (champs, _) = champs.split_once("\n**").expect("la suite de la page");
        for nom in NOMS {
            assert!(
                champs.contains(&format!("\n* `{nom}` : ")),
                "FORMAT.md ne dit pas « {nom} »"
            );
            let permis = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.".contains(c);
            assert!(
                !nom.is_empty() && nom.len() <= 128 && nom.chars().all(permis),
                "{nom}"
            );
        }
        assert_eq!(page.matches("\n* `contour` : ").count(), 1);
    }

    #[test]
    fn reserve_1_une_copie_n_emporte_pas_ce_qui_tient_a_tout() {
        let r = Reserve::de(vec![
            champ("a", 0, b""),
            champ("b", 1, b""),
            champ("c", 9, b""),
        ]);
        let noms: Vec<String> = (r.d_une_copie().champs().iter())
            .map(|c| c.nom.clone())
            .collect();
        assert_eq!(noms, ["a", "b"]);
    }
}
