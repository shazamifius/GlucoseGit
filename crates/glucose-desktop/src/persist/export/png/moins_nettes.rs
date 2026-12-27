//! **Ce qu'un export n'écrira pas à sa pleine taille** (LIGNES-1) : une photo que la mémoire de cet
//! appareil ne tient qu'en plus petit, et que l'export montre plus grande. Cela se dit dès le
//! départ, pas une fois le fichier ouvert ailleurs.

use crate::app::GlucoseApp;
use crate::renderer::atelier::admission::de_la_machine;
use glucose_core::store::Store;

impl GlucoseApp {
    /// La phrase, ou rien si toutes sortent nettes. Une photo jamais montrée n'est pas connue : elle
    /// ne se compte pas.
    pub(in crate::persist) fn photos_moins_nettes(
        &self,
        copie: &Store,
        echelle: f64,
    ) -> Option<String> {
        let tableau = copie.active_board()?;
        let moins_nette = |img: &&glucose_core::types::BoardImage| {
            let Some(src) = img.src.as_deref() else {
                return false;
            };
            let Some(entree) = self.renderer.magasin.cache.get(src) else {
                return false;
            };
            let boite = (0.0, 0.0, img.width * echelle, img.height * echelle);
            let rang = entree
                .pyramide
                .rang_pour(img.crop.source_pour(boite).2 as f32);
            let demande = entree.pyramide.demande_pour(rang);
            demande.is_some_and(|octets| !de_la_machine().laisse(octets))
        };
        phrase(tableau.les_images().filter(moins_nette).count())
    }
}

fn phrase(n: usize) -> Option<String> {
    let dit = match n {
        0 => return None,
        1 => "Une photo sort moins nette : elle est trop grande pour la mémoire de cet appareil".into(),
        n => format!("{n} photos sortent moins nettes : elles sont trop grandes pour la mémoire de cet appareil"),
    };
    Some(dit)
}

#[cfg(test)]
mod tests {
    use super::phrase;

    #[test]
    fn lignes_1_un_export_dit_ce_qui_sort_moins_net() {
        assert_eq!(phrase(0), None);
        assert!(phrase(1).expect("dite").starts_with("Une photo sort"));
        assert!(phrase(3).expect("dite").starts_with("3 photos sortent"));
    }
}
