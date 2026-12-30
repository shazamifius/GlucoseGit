//! **Ce qui attend une décision, confié à la carte après les panneaux** (DECISION-1, fiche 59).
//!
//! Sur la voie graphique, les panneaux sont des textures que la carte pose **après** la couche
//! du dessus (PANNEAUX-1). Ce qui attend une décision — la barre d'action, le menu, la question —
//! se peignait dans cette couche : il passait donc **sous** les panneaux, et la question du
//! journal technique se cachait derrière Ordonner et Pomodoro (un téléphone, le 07/10).
//!
//! Depuis que la carte pose la chrome après la couche du dessus (CHROME-1), ce groupe se peint
//! toujours ici, dans un tampon à lui, et la carte le pose en dernier — un menu ouvert près du
//! haut passerait sinon sous la bande. **Rien à décider, rien ne se peint** : pendant qu'on
//! navigue, ce tampon n'est ni effacé ni relevé (`UiState::attend_une_decision`). Seules les
//! lignes qu'il porte partent, relevées comme celles de la couche du dessus (BANDE-1) ; et sa
//! clé ne change que si ses pixels changent : une question immobile ne repart pas sur le bus à
//! chaque image.

use crate::present::bandes::Bandes;
use crate::present::scene_gpu::Pose;
use crate::renderer::voies::APoser;
use crate::ui::decision::ImageDesBarres;
use tiny_skia::{Pixmap, PixmapMut};

/// Ce que la carte reconnaît : toujours la même chose, à des moments différents.
const IDENTITE: &str = "decision";

/// La clé d'une génération : une nouvelle dès que les pixels changent.
fn cle(generation: usize) -> String {
    format!("{IDENTITE}@{generation}")
}

/// Le tampon de ce qui attend une décision, et ce que la carte en détient.
#[derive(Default)]
pub struct Decision {
    tampon: Option<Pixmap>,
    /// Les lignes que l'image précédente y a écrites : seules celles-là s'effacent.
    ecrites: Bandes,
    /// La tranche que la carte pose, et le haut où elle se pose.
    posee: Option<(u32, Pixmap)>,
    generation: usize,
    /// **Ce que cette image montre**, si elle peut resservir (fiche 636) : la même valeur, et rien ne se repeint ni ne se relève.
    montre: Option<ImageDesBarres>,
    /// Combien de fois le tampon a été peint et relevé : ce qui rend sa garde éprouvable — rien
    /// à décider ne doit rien coûter, et aucune image ne le montrerait.
    pub(super) releves: u64,
}

impl Decision {
    /// **Peint ce qui attend une décision** dans le tampon, et dit ce que la carte doit poser
    /// — rien si le dessin n'a rien écrit. `montre` : tout ce dont l'image dépend, quand on sait le dire.
    pub fn peindre(
        &mut self,
        (largeur, hauteur): (u32, u32),
        montre: Option<ImageDesBarres>,
        mut dessiner: impl FnMut(&mut PixmapMut),
    ) -> Option<APoser> {
        let tampon = self
            .tampon
            .take()
            .filter(|t| t.width() == largeur && t.height() == hauteur);
        if tampon.is_some() && montre.is_some() && montre == self.montre {
            #[cfg(test)]
            tampon
                .iter()
                .for_each(|garde| assert_la_meme_image(garde, &mut dessiner));
            self.tampon = tampon;
            return self.a_poser();
        }
        self.montre = montre;
        let mut tampon = match tampon {
            Some(t) => t,
            // Un tampon neuf est transparent partout : il n'a rien à effacer.
            None => {
                self.ecrites = Bandes::default();
                Pixmap::new(largeur, hauteur)?
            }
        };
        self.ecrites.effacer(&mut tampon);
        dessiner(&mut tampon.as_mut());
        self.ecrites = Bandes::relever(&tampon);
        self.releves += 1;
        self.trancher(&tampon);
        self.tampon = Some(tampon);
        self.a_poser()
    }

    /// Plus rien n'est posé d'ici : sans panneau, la couche du dessus porte ce groupe.
    pub fn retirer(&mut self) {
        self.posee = None;
        self.montre = None;
    }

    /// Les pixels de la tranche que cette clé désigne, si c'est la tranche posée.
    pub fn pixels(&self, demandee: &str) -> Option<Pixmap> {
        let (_, pixels) = self.posee.as_ref()?;
        (demandee == cle(self.generation)).then(|| pixels.clone())
    }

    /// **La tranche qui porte de l'encre**, de sa première ligne à sa dernière, et une
    /// génération nouvelle seulement si elle a changé.
    fn trancher(&mut self, tampon: &Pixmap) {
        let intervalles = self.ecrites.intervalles();
        let (Some(premiere), Some(derniere)) = (intervalles.first(), intervalles.last()) else {
            self.posee = None;
            return;
        };
        let (haut, bas) = (premiere.start, derniere.end);
        let rang = tampon.width() as usize * 4;
        let octets = &tampon.data()[haut as usize * rang..bas as usize * rang];
        let inchangee = self
            .posee
            .as_ref()
            .is_some_and(|(h, p)| *h == haut && p.data() == octets);
        if inchangee {
            return;
        }
        self.posee = Pixmap::new(tampon.width(), bas - haut).map(|mut pixels| {
            pixels.data_mut().copy_from_slice(octets);
            (haut, pixels)
        });
        self.generation += 1;
    }

    /// La tranche posée, telle que la carte la reçoit.
    fn a_poser(&self) -> Option<APoser> {
        let (haut, pixels) = self.posee.as_ref()?;
        Some(APoser {
            // Son rectangle change avec ce qu'il porte : périmée, la tranche d'un petit message
            // s'étirerait sur la fenêtre qui s'ouvre, tant que des nœuds attendent leur tour.
            saisie: true,
            gabarit: None,
            identite: IDENTITE.into(),
            cle: cle(self.generation).into(),
            pose: Pose {
                net: false,
                gris: false,
                x: 0.0,
                y: *haut as f32,
                largeur: pixels.width() as f32,
                hauteur: pixels.height() as f32,
                opacite: 1.0,
                angle: 0.0,
                fenetre: Pose::TOUT,
                bornes: Pose::PARTOUT,
            },
            repli: None,
        })
    }
}

/// **Dans chaque épreuve, l'image gardée est celle qu'on aurait repeinte** : ce que [`ImageDesBarres`] oublierait tombe ici.
#[cfg(test)]
fn assert_la_meme_image(garde: &Pixmap, dessiner: impl FnOnce(&mut PixmapMut)) {
    let mut neuve = Pixmap::new(garde.width(), garde.height()).expect("une toile");
    dessiner(&mut neuve.as_mut());
    assert!(
        neuve.data() == garde.data(),
        "l'image gardée des barres n'est plus la leur (fiche 636)"
    );
}

#[cfg(test)]
mod tests;
