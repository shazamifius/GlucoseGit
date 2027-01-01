//! **Une grande photo monte par morceaux** (🐞 395), et ce qu'on voyait reste dessous jusqu'au bout.
//!
//! Une photo de douze millions de points, vue de près, montait d'un seul coup : 18 à 73 ms sur le
//! fil qui dessine, une image gelée par photo. La cascade n'y pouvait rien — elle prend toujours au
//! moins une texture par image, et celle-là était plus lourde que toute l'image.
//!
//! **Un morceau est ce que l'écran montre** : autant de points qu'il en a. C'est la plus grande
//! texture qu'une carte de texte puisse demander, donc ce que « au moins une » admettait déjà. Les
//! morceaux suivants se prennent un par un, par la même règle que toute texture : ce qu'un morceau
//! a coûté ici dit ce que coûtera le suivant, et il attend l'image d'après s'il ne tient pas.
//!
//! La texture ne se pose qu'entière. D'ici là, celle d'avant reste ; et si la carte n'avait rien de
//! cette photo, un niveau réduit se pose d'abord, sous le même nom.

use super::super::{Cle, SceneGpu, Source};
use super::{prendre_la_suivante, Tranche};
use crate::present::envoi::Envoi;
use crate::renderer::voies::APoser;
use std::time::Instant;
use tiny_skia::PixmapRef;

/// Une texture à moitié montée : ce qu'elle montrera, et ses premières rangées déjà là.
pub(in crate::present::scene_gpu) struct Montee {
    cle: Cle,
    texture: wgpu::Texture,
    rangees: u32,
    pub(in crate::present::scene_gpu) octets: u64,
}

impl SceneGpu {
    /// **La taille de l'écran, dite avant que rien ne monte.** Apprise à la fin de l'image, elle manquait à la première d'une
    /// présentation : une carte rouverte trouve les photos déjà décodées, et la plus grande y montait d'un bloc (🐞 531).
    pub fn voir_l_ecran(&mut self, ecran: (f32, f32)) {
        self.ecran_vu = ecran;
    }

    /// Combien de rangées de cette largeur font un écran, ou toutes si personne n'a dit l'écran.
    fn rangees_d_un_morceau(&self, largeur: u32) -> u32 {
        let points = f64::from(self.ecran_vu.0) * f64::from(self.ecran_vu.1);
        if points < 1.0 {
            return u32::MAX;
        }
        (points / f64::from(largeur)).ceil() as u32
    }

    /// **Cette photo est-elle plus lourde qu'un écran ?** Elle monte alors par morceaux.
    pub(super) fn monte_par_morceaux(&self, pixels: PixmapRef<'_>) -> bool {
        pixels.height() > self.rangees_d_un_morceau(pixels.width())
    }

    /// **Monte ce que cette image peut porter de cette photo.** Rend faux s'il en reste.
    pub(super) fn monter(
        &mut self,
        (peripherique, envoi): (&wgpu::Device, &mut Envoi),
        (t, source): (&APoser, &Source<'_>),
        pixels: PixmapRef<'_>,
        tranche: &mut Tranche,
    ) -> bool {
        if !self.detient(&t.identite) {
            self.poser_un_niveau_reduit((peripherique, envoi), (t, source), tranche);
        }
        let (largeur, hauteur) = (pixels.width(), pixels.height());
        let rang = largeur as usize * 4;
        let mut debut = Instant::now();
        let mut montee = (self.montees.remove(&t.identite))
            .filter(|m| m.cle == t.cle)
            .unwrap_or_else(|| Montee {
                cle: t.cle.clone(),
                texture: Self::texture_de(peripherique, (largeur, hauteur)),
                rangees: 0,
                octets: rang as u64 * u64::from(hauteur),
            });
        let morceau = self.rangees_d_un_morceau(largeur);
        while montee.rangees < hauteur {
            let rangees = morceau.min(hauteur - montee.rangees);
            let points = u64::from(largeur) * u64::from(rangees);
            let appris = (Some(&self.montage), &self.queue);
            if !prendre_la_suivante(appris, tranche.moment(points)) {
                tranche.reportees += 1.0;
                self.montees.insert(t.identite.clone(), montee);
                return false;
            }
            envoi.texture(
                &montee.texture,
                (0, montee.rangees),
                (largeur, rangees),
                (&pixels.data()[montee.rangees as usize * rang..], rang),
            );
            montee.rangees += rangees;
            self.montage.noter(points, debut.elapsed());
            debut = Instant::now();
            tranche.faites += 1.0;
            tranche.surface += points as f64 / 1000.0;
        }
        self.garder_la_texture(
            peripherique,
            (&t.identite, &t.cle),
            (&montee.texture, (largeur, hauteur)),
        );
        self.marquer_photo(&t.identite);
        true
    }

    /// **Rien de cette photo sur la carte : un niveau réduit d'abord**, le plus fin qui tienne en
    /// un morceau et que le magasin tienne. Il se pose sous le nom de la photo, un peu flou, à sa
    /// place exacte ; sans lui, sa place resterait vide le temps de la montée.
    fn poser_un_niveau_reduit(
        &mut self,
        (peripherique, envoi): (&wgpu::Device, &mut Envoi),
        (t, source): (&APoser, &Source<'_>),
        tranche: &mut Tranche,
    ) {
        let Cle::Niveau(numero, facteur, generation) = t.cle else {
            return;
        };
        for cran in 1..u32::BITS {
            let Some(facteur) = facteur.checked_shl(cran).filter(|f| *f != 0) else {
                return;
            };
            let cle = Cle::Niveau(numero, facteur, generation);
            let Some(reduite) = source(&cle) else {
                continue;
            };
            if self.monte_par_morceaux(reduite.vue()) {
                continue;
            }
            self.televerser(peripherique, envoi, (&t.identite, &cle), reduite.vue());
            self.marquer_photo(&t.identite);
            tranche.faites += 1.0;
            return;
        }
    }

    /// **Une montée que plus rien ne demande s'arrête** : la photo a quitté l'écran, ou c'est un
    /// autre niveau qu'il lui faut.
    pub(super) fn lacher_les_montees(&mut self, a_poser: &[APoser]) {
        if self.montees.is_empty() {
            return;
        }
        self.montees.retain(|identite, m| {
            (a_poser.iter().flat_map(|t| [Some(t), t.repli.as_deref()]))
                .flatten()
                .any(|t| t.identite == *identite && t.cle == m.cle)
        });
    }
}
