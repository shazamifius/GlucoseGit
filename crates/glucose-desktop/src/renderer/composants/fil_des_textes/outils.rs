//! **De quoi rendre un texte loin du fil qui dessine** (fiche 621). Un composant porte tout ce qu'il montre ; il lui manque ses polices,
//! ses teintes et son thème. Les polices sont lues une fois pour tous ; ce que le rendu retient — les lettres, les mises en page, les
//! formules — est à chaque fil.

use super::{Demande, FilDesTextes};
use crate::plateforme::Reveil;
use crate::present::scene_gpu::Gabarit;
use crate::renderer::card::MisesEnPage;
use crate::renderer::composants::Composant;
use crate::renderer::math::MathRenderer;
use crate::renderer::{DomainTints, PaintKit, Renderer};
use crate::theme::Theme;
use crate::typography::Typography;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

/// **Ce que tous les textes d'une image partagent**, copié avec elle : le document peut changer pendant qu'ils se rendent.
#[derive(Debug)]
pub struct Habits {
    teintes: DomainTints,
    theme: Theme,
}

/// Un texte à rendre, et ce qu'il partage avec ceux de son image.
#[derive(Debug, Clone)]
pub struct Texte {
    composant: Composant,
    habits: Arc<Habits>,
    /// L'image qui demande : ce que les précédentes avaient fait retenir s'oublie.
    image: u64,
}

/// Un texte rendu : ses pixels, ce qu'ils montrent, et ce qu'ils ont coûté.
pub struct TexteRendu {
    pub pixels: Pixmap,
    pub gabarit: Gabarit,
    pub duree: Duration,
}

impl Texte {
    pub fn demander(composant: &Composant, habits: &Arc<Habits>, image: u64) -> Demande<Self> {
        Demande {
            identite: composant.identite.clone(),
            cle: composant.cle.clone(),
            travail: Self {
                composant: composant.clone(),
                habits: Arc::clone(habits),
                image,
            },
        }
    }
}

/// Les textes d'un rendu.
pub type Textes = FilDesTextes<Texte, TexteRendu>;

/// Ce qu'un texte rendu pèse, en octets.
fn poids(rendu: &TexteRendu) -> usize {
    rendu.pixels.data().len()
}

/// Ce qu'un fil garde d'un texte à l'autre.
struct Etabli {
    typographie: Typography,
    formules: MathRenderer,
    mises_en_page: MisesEnPage,
    image: u64,
}

impl Etabli {
    fn rendre(&mut self, t: &Texte) -> Option<TexteRendu> {
        let debut = Instant::now();
        if std::mem::replace(&mut self.image, t.image) != t.image {
            self.typographie.nouvelle_image();
            self.mises_en_page.nouvelle_image();
        }
        let pixels = t.composant.rendre(PaintKit {
            typography: &self.typographie,
            math: &self.formules,
            mises_en_page: &self.mises_en_page,
            tints: &t.habits.teintes,
            theme: &t.habits.theme,
            sens: &Default::default(),
            defilement: &Default::default(),
            prises: None,
        })?;
        Some(TexteRendu {
            pixels,
            gabarit: t.composant.gabarit(),
            duree: debut.elapsed(),
        })
    }
}

impl Renderer {
    /// **Ouvre les fils des textes de ce rendu**, sur ses polices. `borne` : les octets rendus que l'image n'a pas encore pris.
    pub fn ouvrir_les_textes(&self, fils: usize, borne: usize, reveil: Option<Reveil>) -> Textes {
        let borne = (borne, poids as fn(&TexteRendu) -> usize);
        FilDesTextes::nouveau(fils, self.outils_des_textes(), borne, reveil)
    }

    /// De quoi rendre un texte, bâti une fois sur chaque fil.
    fn outils_des_textes(
        &self,
    ) -> impl Fn() -> super::Outils<Texte, TexteRendu> + Send + Sync + 'static {
        let polices = self.polices_a_partager();
        move || {
            let polices = polices.clone();
            let mut etabli = Etabli {
                typographie: Typography::avec_les_polices(polices.typographie),
                formules: MathRenderer::avec_les_fontes(polices.formules),
                mises_en_page: MisesEnPage::default(),
                image: 0,
            };
            Box::new(move |t: &Texte| etabli.rendre(t))
        }
    }

    /// **Les habits des textes de cette image** : ceux de la précédente, tant que ni le document ni le thème n'ont changé.
    pub fn habits(&self, anciens: Option<Arc<Habits>>) -> Arc<Habits> {
        let memes =
            |h: &Arc<Habits>| h.teintes.sont_les_memes(&self.domain_tints) && h.theme == self.theme;
        anciens.filter(memes).unwrap_or_else(|| {
            Arc::new(Habits {
                teintes: self.domain_tints.clone(),
                theme: self.theme.clone(),
            })
        })
    }
}

#[cfg(test)]
pub(crate) mod tests;
