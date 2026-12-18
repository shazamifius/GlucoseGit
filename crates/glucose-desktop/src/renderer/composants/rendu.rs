//! **Un composant se rend** dans son propre tampon : en entier, ou, pour une carte, seulement les
//! rangées qu'une frappe change, peintes en place (🐞 185, fiche 422). Extrait de [`super`], qui
//! passait six cents lignes.

use super::*;
use tiny_skia::PixmapMut;

impl Composant {
    /// **Rend le composant dans son propre tampon**, exactement comme le processeur le
    /// dessine en place — même passe, même mise en page, même anti-crénelage — la vue étant
    /// celle qui pose son coin sur la marge, à sa phase.
    pub fn rendre(&self, kit: PaintKit<'_>) -> Option<Pixmap> {
        let mut pixmap = Pixmap::new(self.pixels.0, self.pixels.1)?;
        match self.contenu.as_ref() {
            Contenu::Carte { .. } => self.peindre_la_carte(kit, &mut pixmap.as_mut(), 0),
            Contenu::Titre { .. } => titre::rendre(kit, self, &mut pixmap),
            Contenu::PhotoEnChemin {
                cadre,
                taille,
                rotation,
                ..
            } => {
                let coin = self.gabarit().debut;
                let (taille, englobante) = cadre_en_chemin(*taille, *rotation, self.echelle);
                // Le cadre non tourne se place au centre de la boite englobante ; c'est la
                // rotation autour de ce centre qui le fait tenir dedans.
                let at = (
                    coin.0 + (englobante.0 - taille.0) / 2.0,
                    coin.1 + (englobante.1 - taille.1) / 2.0,
                );
                draw_missing_image(
                    kit.typography,
                    kit.theme,
                    &mut pixmap.as_mut(),
                    at,
                    taille,
                    cadre,
                    *rotation,
                );
            }
        }
        Some(pixmap)
    }

    /// **La carte peinte dans `cible`**, qui couvre les rangées de sa texture à partir de
    /// `debut` (🐞 185) : la même vue, montée de `debut` — ce qui tombe hors de `cible` ne se
    /// peint pas. `cible` doit être transparente : la carte se peint par-dessus.
    pub(super) fn peindre_la_carte(&self, kit: PaintKit<'_>, cible: &mut PixmapMut, debut: u32) {
        let (Contenu::Carte { origine, .. }, Some(carte)) =
            (self.contenu.as_ref(), self.contenu.carte())
        else {
            return;
        };
        let coin = self.gabarit().debut;
        let coin = (coin.0, coin.1 - debut as f32);
        // `vers_l_ecran` vaut `monde x echelle + vue` : la vue qui place le coin de la carte en
        // `(marge + phase)` s'en deduit en une ligne.
        let vp = Viewport {
            scale: self.echelle,
            x: f64::from(coin.0) - origine.0 * self.echelle,
            y: f64::from(coin.1) - origine.1 * self.echelle,
        };
        let echelle = WorldScale::new(self.echelle, self.densite);
        let ctx = Pass {
            typography: kit.typography,
            math: kit.math,
            mises_en_page: kit.mises_en_page,
            tints: kit.tints,
            theme: kit.theme,
            vp,
            scale: echelle,
            clip: Clip::nouveau((self.pixels.0 as f32, cible.height() as f32), 0.0, echelle),
            poignees: true,
        };
        draw_card_contenu(&ctx, cible, carte);
    }
}
