//! **Le texte détouré** : un texte lisible sur ce qu'il chevauche — le titre d'une membrane, le nom
//! d'une zone — par un contour de la teinte du fond (R-26), et ce que la fiche 95 en a fait (TITRE-2) :
//! le halo des huit copies composé une fois, et le trait d'une lettre tracée.

use super::glyph::{self, split_position, GlyphEntry, PHASE_ORIGIN, SUBPIXEL_PHASES};
use super::{clamp_font_size, trace, Face, TextStyle, Typography};
use std::rc::Rc;
use tiny_skia::{Color, PixmapMut};

/// **Ce qu'une ligne détourée occupe** ([`Typography::ligne_detouree`]) : son avance — la largeur
/// que [`Typography::measure_text`] dit — et la boîte de son encre, `(gauche, haut, droite, bas)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LigneDetouree {
    pub avance: f32,
    pub encre: (f32, f32, f32, f32),
}

/// **Le détourage d'un texte** ([`Typography::draw_text_with_outline`]) : les huit copies, de la
/// teinte du contour, qui passent sous le texte — le SVG pose les mêmes (P5, fiche 70).
pub const DETOURAGE: [(f32, f32); 8] = [
    (-1.5, 0.0),
    (1.5, 0.0),
    (0.0, -1.5),
    (0.0, 1.5),
    (-1.0, -1.0),
    (1.0, -1.0),
    (-1.0, 1.0),
    (1.0, 1.0),
];

impl Typography {
    /// Dessine une chaîne avec un contour net ou une ombre en une seule consultation de glyphes (R-26).
    pub fn draw_text_with_outline(
        &self,
        pixmap: &mut PixmapMut,
        text: &str,
        mut x: f32,
        y: f32,
        style: TextStyle,
        outline_color: Color,
    ) -> f32 {
        let TextStyle { color, face, .. } = style;
        let size = clamp_font_size(style.size);

        let out_r = outline_color.red() * 255.0;
        let out_g = outline_color.green() * 255.0;
        let out_b = outline_color.blue() * 255.0;
        let out_a = outline_color.alpha();

        for (_, ch) in super::signes::signes(text) {
            if ch == '\n' {
                continue;
            }
            if trace::se_trace(size) {
                let glyphe = (&mut *pixmap, ch, size, face);
                x += self.detourer(glyphe, (x, y + size), (color, outline_color));
                continue;
            }
            let advance = {
                // 1. Le halo : les huit copies du contour, composées une fois (TITRE-2).
                let (cell_x, phase_x) = split_position(x);
                let (cell_y, phase_y) = split_position(y + size);
                let halo = self.halo_variant(ch, size, face, phase_y * SUBPIXEL_PHASES + phase_x);
                let m = &halo.metrics;
                // Saturé, jamais replié, comme `poser` (fiche 406).
                let coin = (
                    cell_x.saturating_add(m.xmin),
                    cell_y
                        .saturating_sub(m.ymin)
                        .saturating_sub(m.height as i32),
                );
                let bornes = (pixmap.width() as i32, pixmap.height() as i32);
                let couleur = (out_r, out_g, out_b, out_a);
                glyph::blend_glyph(pixmap.data_mut(), bornes, &halo, coin, couleur);
                // 2. La lettre, couche par couche (EMOJI-2).
                self.poser(pixmap, (ch, size, face), (x, y + size), (0, 0), color)
            };
            x += advance;
        }
        x
    }

    /// **Où une ligne détourée peut poser de l'encre** (TITRE-3, fiche 108) : la boîte
    /// `(gauche, haut, droite, bas)` des pixels que [`Self::draw_text_with_outline`] peut
    /// toucher, relative au point où on l'appelle — le haut du corps en `0`, sa ligne de base
    /// en `size`.
    ///
    /// Lue sur les mesures de chaque lettre, plus ce que le dessin y ajoute : le détourage
    /// ([`DETOURAGE`], ou la demi-largeur du trait d'une lettre tracée, qui ne la dépasse pas),
    /// la cellule où une lettre tombe selon sa position (un pixel au plus), et le pixel dont une
    /// lettre décalée de sa phase s'élargit. C'est ce que la texture d'un titre doit contenir
    /// pour ne couper aucune encre.
    pub fn encre_detouree(&self, text: &str, size: f32, face: Face) -> (f32, f32, f32, f32) {
        self.ligne_detouree(text, size, face).encre
    }

    /// **Ce qu'une ligne détourée occupe** — son avance et son encre ([`Self::encre_detouree`]) —,
    /// **retenu** : une fonction de son texte, de sa taille et de sa graisse seuls, que chaque
    /// image redemandait à l'identique pour chaque titre de membrane, quatre fois (TITRE-3, fiche
    /// 108). Ce que l'image d'avant n'a pas demandé s'oublie ([`Self::nouvelle_image`]), la loi
    /// des lettres et des mises en page.
    pub fn ligne_detouree(&self, text: &str, size: f32, face: Face) -> LigneDetouree {
        let size = clamp_font_size(size);
        let image = self.image.get();
        let mut lignes = self.lignes.borrow_mut();
        let par_texte = lignes.entry((face, size.to_bits())).or_default();
        if let Some((ligne, vue)) = par_texte.get_mut(text) {
            *vue = image;
            return *ligne;
        }
        let ligne = self.mesurer_la_ligne(text, size, face);
        par_texte.insert(text.into(), (ligne, image));
        ligne
    }

    /// La mesure elle-même, lettre par lettre : l'avance est celle de [`Self::measure_text`],
    /// sommée dans le même ordre.
    fn mesurer_la_ligne(&self, text: &str, size: f32, face: Face) -> LigneDetouree {
        let (mut g, mut h, mut d, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut plume = 0.0;
        for (_, ch) in super::signes::signes(text).filter(|s| s.1 != '\n') {
            let m = self.metriques(self.choix(ch, face), size);
            g = g.min(plume + m.xmin as f32);
            d = d.max(plume + m.xmin as f32 + m.width as f32);
            // En `f32` : à une taille démesurée, la somme déborde un `i32` (fiche 406).
            h = h.min(size - (m.ymin as f32 + m.height as f32));
            b = b.max(size - m.ymin as f32);
            plume += m.advance_width;
        }
        if g > d {
            return LigneDetouree {
                avance: plume,
                encre: (0.0, 0.0, 0.0, 0.0),
            };
        }
        let halo = DETOURAGE
            .iter()
            .fold(0.0_f32, |m, &(x, y)| m.max(x.abs()).max(y.abs()));
        let deborde = halo + 2.0;
        LigneDetouree {
            avance: plume,
            encre: (g - deborde, h - deborde, d + deborde, b + deborde),
        }
    }

    /// **Une lettre tracée, détourée** (TITRE-2) : le trait du contour, puis la lettre — de la
    /// demi-largeur des huit copies d'une petite lettre ([`DETOURAGE`]). Rend son avance.
    fn detourer(
        &self,
        (pixmap, ch, size, face): (&mut PixmapMut<'_>, char, f32, Face),
        plume: (f32, f32),
        couleurs: (Color, Color),
    ) -> f32 {
        let couches = self.contours.couches(self.choix(ch, face));
        let demi = DETOURAGE
            .iter()
            .map(|(a, b)| a.hypot(*b))
            .fold(0.0, f32::max);
        self.contours
            .detourer(pixmap, &couches, plume, (size, demi), couleurs);
        self.advance(ch, size, face)
    }

    /// **Le halo de `ch` pour une lettre de cette phase** (TITRE-2) : ses huit copies du
    /// détourage ([`DETOURAGE`]), chacune à sa phase comme n'importe quelle position, composées
    /// une fois et gardées dans le même cache que les lettres — la même éviction les borne.
    pub(super) fn halo_variant(
        &self,
        ch: char,
        size: f32,
        face: Face,
        phase: u8,
    ) -> Rc<GlyphEntry> {
        let size_key = (size * 10.0).round().clamp(1.0, 65535.0) as u16;
        // Le halo d'un émoji est celui de sa silhouette (EMOJI-2) : la variante de son glyphe.
        let glyphe = self.choix(ch, face);
        let cle = (glyphe.0 as u8, glyphe.1, size_key, glyph::HALO | phase);
        let image = self.image.get();
        if let Some((entry, vue)) = self.glyph_cache.borrow_mut().get_mut(&cle) {
            *vue = image;
            return entry.clone();
        }
        let n = i32::from(SUBPIXEL_PHASES);
        let (px, py) = (i32::from(phase) % n, i32::from(phase) / n);
        let copies: Vec<_> = DETOURAGE
            .iter()
            .map(|&(ox, oy)| {
                // Un décalage d'un demi-pixel est un nombre entier de phases : la copie tombe
                // à une cellule et une phase que celles de la lettre déterminent.
                let (qx, qy) = (px + (ox * n as f32) as i32, py + (oy * n as f32) as i32);
                let fine = (qy.rem_euclid(n) * n + qx.rem_euclid(n)) as u8;
                let e = self.variante(glyphe, size, fine);
                let m = e.metrics;
                let coin = (
                    qx.div_euclid(n).saturating_add(m.xmin),
                    (qy.div_euclid(n))
                        .saturating_sub(m.ymin)
                        .saturating_sub(m.height as i32),
                );
                (e, coin)
            })
            .collect();
        let modele = self.variante(glyphe, size, PHASE_ORIGIN).metrics;
        let entry = Rc::new(glyph::halo(&copies, &modele));
        self.glyph_cache
            .borrow_mut()
            .insert(cle, (entry.clone(), image));
        entry
    }
}

#[cfg(test)]
mod tests {
    use crate::typography::{Face, Typography};

    /// **La ligne retenue est celle qu'on mesure, et s'oublie** (TITRE-3, fiche 108) : son avance
    /// est celle de `measure_text` au bit près — le titre s'ajuste sur elle —, son encre celle de
    /// la mesure ; la mémoire garde ce que l'image d'avant a demandé, et oublie le reste.
    #[test]
    fn titre_3_la_ligne_retenue_est_celle_qu_on_mesure_et_s_oublie() {
        let typo = Typography::new();
        for (texte, taille) in [
            ("Hydrologie", 16.0_f32),
            ("Économie d'Ågård", 23.7),
            ("", 9.0),
        ] {
            let ligne = typo.ligne_detouree(texte, taille, Face::Bold);
            assert_eq!(
                ligne.avance.to_bits(),
                typo.measure_text(texte, taille, Face::Bold).0.to_bits(),
                "« {texte} » : l'avance est celle de measure_text"
            );
            assert_eq!(ligne, typo.mesurer_la_ligne(texte, taille, Face::Bold));
            assert_eq!(typo.ligne_detouree(texte, taille, Face::Bold), ligne);
        }
        let retenues = || {
            typo.lignes
                .borrow()
                .values()
                .map(|par_texte| par_texte.len())
                .sum::<usize>()
        };
        assert_eq!(retenues(), 3);
        // Le même texte à une autre taille est une autre ligne : la taille est dans la clé.
        let grand = typo.ligne_detouree("Hydrologie", 32.0, Face::Bold);
        assert_eq!(grand, typo.mesurer_la_ligne("Hydrologie", 32.0, Face::Bold));
        assert!(grand.avance > typo.ligne_detouree("Hydrologie", 16.0, Face::Bold).avance);
        assert_eq!(retenues(), 4);
        typo.nouvelle_image();
        typo.ligne_detouree("Hydrologie", 16.0, Face::Bold);
        typo.nouvelle_image();
        assert_eq!(
            retenues(),
            1,
            "ce que l'image d'avant n'a pas demandé s'oublie"
        );
        typo.nouvelle_image();
        assert_eq!(retenues(), 0);
    }

    /// **À une taille démesurée, l'encre d'une ligne garde sa forme** (fiche 406) : sommée en entiers, sa hauteur se repliait. À
    /// 3,5 milliards de pixels, le bas et la hauteur d'un guillemet tiennent chacun dans un entier, pas leur somme.
    #[test]
    fn detoure_406_une_taille_demesuree_garde_sa_hauteur() {
        let typo = Typography::new();
        let haut = |taille: f32| typo.ligne_detouree("\"", taille, Face::Bold).encre.1 / taille;
        let (juste, immense) = (haut(10_000.0), haut(3.5e9));
        assert!((juste - immense).abs() < 0.01, "{juste} puis {immense}");
    }
}
