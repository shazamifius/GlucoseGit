//! **Le dessin vectoriel d'un nœud** (P8, fiche 73) : une seule description, que l'export SVG
//! écrit et que la carte graphique dessine.
//!
//! # Pourquoi
//!
//! L'export SVG (P5, fiches 69 à 71) décrit déjà un nœud de texte comme le canevas le montre —
//! sa brume, ses lignes, chaque glyphe par sa police et son indice, ses formules —, et cette
//! description a été éprouvée par superposition au PNG. De près, la carte graphique a besoin
//! **exactement** de cela : dessiner chaque lettre depuis son contour (Slug), au lieu de poser
//! une image du nœud que le processeur aurait peinte et qu'un zoom refait. Une seconde
//! description, pour la carte, divergerait de la première à la première retouche : il n'y en a
//! qu'une, et deux destinataires.
//!
//! # Le vocabulaire
//!
//! Celui du SVG, réduit à ce qu'un nœud emploie : un rectangle aux coins arrondis, un anneau
//! (le liseré d'un passage), un disque (la puce), un **groupe** qui porte l'encre de ses
//! glyphes — comme `<g fill>` la donne à ses `<use>` —, un glyphe, une forme de KaTeX. Un texte
//! est un groupe de glyphes, posés à la plume et à l'avance du canevas ([`Vectoriel::texte`]).

mod releve;
pub(crate) use releve::Releve;

use super::svg::{couleur, echapper, hex, n, rayon_tenu, Svg};
use crate::typography::{clamp_font_size, Police, TextStyle, Typography, DETOURAGE};
use glucose_core::membrane_forme::Arrondi;
use glucose_math::Forme;
use std::fmt::Write as _;
use tiny_skia::Color;

/// **Ce qui reçoit le dessin vectoriel d'un nœud** : le SVG d'un export, ou la carte graphique.
pub(crate) trait Vectoriel {
    /// **La bande horizontale `[haut, bas]` peut-elle recevoir une trace ?** Le SVG écrit tout ;
    /// le relevé ne garde que ce qui touche l'écran — et ce qui ne le peut pas ne se parcourt
    /// même pas (LIGNE-1, fiche 73 § 7).
    fn voit_la_bande(&self, _haut: f32, _bas: f32) -> bool {
        true
    }

    /// **Ce dessin finit-il en pixels ?** La carte graphique, oui : une lettre trop petite pour s'y
    /// lire ([`crate::typography::LETTRE_LISIBLE`]) y montre le gris de son encre (GRIS-1, GRIS-2).
    /// Le SVG, non : il s'agrandit sans perte, et garde ses lettres à leur taille, quelle qu'elle
    /// soit (fiche 96).
    fn a_des_pixels(&self) -> bool {
        true
    }

    /// Le rectangle `(x, y, largeur, hauteur)` aux coins de `rayon`, plein de `couleur`.
    fn rectangle(&mut self, boite: (f32, f32, f32, f32), rayon: f32, couleur: Color);

    /// **Un rectangle net** : aux pixels entiers, sans anticrénelage — la règle de
    /// [`super::scale::fill_crisp`] (SCALE-3), celle des filets, des barres et des plaques.
    fn rectangle_net(&mut self, boite: (f32, f32, f32, f32), couleur: Color);

    /// **Un anneau** : le trait de demi-largeur `demi` centré sur le bord de `milieu` — le bord
    /// d'une membrane ([`glucose_core::membrane_forme::Bord`]), le liseré d'un passage qui brille.
    fn anneau(&mut self, milieu: Arrondi, demi: f32, couleur: Color);

    /// Le disque de ce centre et de ce rayon.
    fn disque(&mut self, centre: (f32, f32), rayon: f32, couleur: Color);

    /// **Le même anneau, en tirets** de `tiret`, autant de vide, depuis le coin haut gauche (CONTOUR-1).
    fn anneau_en_tirets(&mut self, milieu: Arrondi, demi: f32, tiret: f32, couleur: Color);

    /// **Ouvre un groupe** : ses glyphes prennent cette encre ; `mots` dit ce qu'il écrit, aux
    /// machines qui le liront.
    fn groupe(&mut self, mots: &str, encre: Color);

    /// Ferme le groupe ouvert.
    fn fin_du_groupe(&mut self);

    /// **Un glyphe**, à l'encre du groupe ouvert : sa police et son indice, la plume et la ligne
    /// de base, le corps.
    fn glyphe(&mut self, glyphe: (Police, u16), plume: (f32, f32), corps: f32);

    /// **Une forme de KaTeX** dans sa boîte `(x, y, largeur, hauteur)`, rognée par elle ; pleine,
    /// ou tracée à l'épaisseur `trait_px` (en pixels : elle ne s'étire pas avec la boîte).
    fn forme(
        &mut self,
        forme: &Forme,
        boite: (f32, f32, f32, f32),
        trait_px: Option<f32>,
        couleur: Color,
    );

    /// **Un texte sur une ligne**, son coin haut gauche en `at` : chaque caractère dans la police
    /// que la typographie lui choisit (EMOJI-1), la ligne de base à `y + corps`, la plume avancée
    /// de l'avance même du canevas — le texte du canevas, au trait près.
    fn texte(
        &mut self,
        typographie: &Typography,
        (x, y): (f32, f32),
        texte: &str,
        style: TextStyle,
    ) {
        self.ecrire(typographie, (x, y), texte, (style, false));
    }

    /// **Un texte détouré** : ses huit copies de la teinte du contour ([`DETOURAGE`]), puis lui — le
    /// titre d'une membrane, lisible sur ce qu'il chevauche, comme au canevas. Un émoji y met sa
    /// silhouette, comme son halo sur le canevas : ses couleurs répétées bavaient autour de lui.
    fn texte_detoure(
        &mut self,
        typographie: &Typography,
        (x, y): (f32, f32),
        texte: &str,
        (style, contour): (TextStyle, Color),
    ) {
        let dessous = TextStyle {
            color: contour,
            ..style
        };
        for (dx, dy) in DETOURAGE {
            self.ecrire(typographie, (x + dx, y + dy), texte, (dessous, true));
        }
        self.texte(typographie, (x, y), texte, style);
    }

    /// Le texte, lettre par lettre ; en `silhouette`, chaque couche d'un émoji prend l'encre de la ligne.
    fn ecrire(
        &mut self,
        typographie: &Typography,
        (x, y): (f32, f32),
        texte: &str,
        (style, silhouette): (TextStyle, bool),
    ) {
        if self.a_des_pixels() && style.size < crate::typography::LETTRE_LISIBLE {
            if let (Some((f, c)), _) = typographie.gris_d_un_texte(texte, (x, y), style) {
                let boite = (f.gauche, f.haut, f.droite - f.gauche, f.bas - f.haut);
                self.rectangle(boite, 0.0, c);
            }
            return;
        }
        // Sur des pixels, une lettre a ici au moins le corps lisible ; le SVG garde le sien.
        let corps = if self.a_des_pixels() {
            clamp_font_size(style.size)
        } else if style.size.is_finite() && style.size > 0.0 {
            style.size
        } else {
            return;
        };
        self.groupe(texte, style.color);
        let mut plume = x;
        let polices = crate::typography::toutes_les_polices();
        for (_, ch) in crate::typography::signes::signes(texte).filter(|s| s.1 != '\n') {
            // Un émoji pose ses couches, chacune dans un groupe de sa couleur (EMOJI-2) ; une
            // lettre, son glyphe, à l'encre de la ligne.
            for couche in typographie.couches(ch, style.face).iter() {
                let (rang, indice) = couche.glyphe;
                let glyphe = ((polices[rang], indice), (plume, y + corps), corps);
                if couche.couleur.is_some() && !silhouette {
                    self.groupe("", couche.sur(style.color));
                    self.glyphe(glyphe.0, glyphe.1, glyphe.2);
                    self.fin_du_groupe();
                } else {
                    self.glyphe(glyphe.0, glyphe.1, glyphe.2);
                }
            }
            plume += typographie.advance(ch, corps, style.face);
        }
        self.fin_du_groupe();
    }
}

/// **Les pixels qu'un rectangle net couvre**, par la règle même du canevas
/// ([`super::scale::on_pixel_grid`]) : une seconde règle a déjà décalé d'un pixel chaque zone du
/// SVG (fiche 71).
pub(crate) fn sur_la_grille_des_pixels(
    (x, y, l, h): (f32, f32, f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let r = super::scale::on_pixel_grid(tiny_skia::Rect::from_xywh(x, y, l, h)?)?;
    Some((r.x(), r.y(), r.width(), r.height()))
}

/// Un anneau, plein ou en tirets : le trait de SVG s'étend de part et d'autre du contour qu'il suit.
fn anneau_en_svg(svg: &mut Svg, (milieu, demi): (Arrondi, f32), c: Color, motif: &str) {
    let (l, h) = (milieu.droite - milieu.gauche, milieu.bas - milieu.haut);
    let (teinte, a) = couleur(c);
    svg.poser(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{teinte}" stroke-opacity="{}" stroke-width="{}"{motif}/>"#,
            n(milieu.gauche),
            n(milieu.haut),
            n(l),
            n(h),
            n(rayon_tenu(milieu.rayon, (l, h))),
            n(a),
            n(2.0 * demi)
        ));
}

impl Vectoriel for Svg {
    fn a_des_pixels(&self) -> bool {
        false
    }

    fn rectangle(&mut self, boite: (f32, f32, f32, f32), rayon: f32, c: Color) {
        let (teinte, a) = couleur(c);
        Svg::rectangle(self, boite, rayon, (&teinte, a));
    }

    fn rectangle_net(&mut self, boite: (f32, f32, f32, f32), c: Color) {
        if let Some(r) = sur_la_grille_des_pixels(boite) {
            Vectoriel::rectangle(self, r, 0.0, c);
        }
    }

    fn anneau(&mut self, milieu: Arrondi, demi: f32, c: Color) {
        anneau_en_svg(self, (milieu, demi), c, "");
    }

    fn anneau_en_tirets(&mut self, milieu: Arrondi, demi: f32, tiret: f32, c: Color) {
        // Le tracé d'un `<rect>` part du même point que le nôtre, dans le même sens ; ses tirets ont des bouts ronds aussi.
        let t = n(tiret);
        let tirets = format!(r#" stroke-dasharray="{t} {t}" stroke-linecap="round""#);
        anneau_en_svg(self, (milieu, demi), c, &tirets);
    }

    fn disque(&mut self, (cx, cy): (f32, f32), rayon: f32, c: Color) {
        let u = c.to_color_u8();
        self.poser(&format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}" fill-opacity="{}"/>"#,
            n(cx),
            n(cy),
            n(rayon),
            hex((u.red(), u.green(), u.blue())),
            n(c.alpha())
        ));
    }

    fn groupe(&mut self, mots: &str, encre: Color) {
        let (c, a) = couleur(encre);
        let mut groupe = format!(r#"<g fill="{c}""#);
        if a < 1.0 {
            let _ = write!(groupe, r#" fill-opacity="{}""#, n(a));
        }
        // Les mots se lisent sur la ligne ; le groupe d'une couche d'émoji n'en porte pas (EMOJI-2).
        if !mots.is_empty() {
            let _ = write!(groupe, r#" aria-label="{}""#, echapper(mots));
        }
        groupe.push('>');
        self.poser(&groupe);
    }

    fn fin_du_groupe(&mut self) {
        self.poser("</g>");
    }

    fn glyphe(&mut self, glyphe: (Police, u16), plume: (f32, f32), corps: f32) {
        Svg::glyphe(self, glyphe, plume, corps);
    }

    fn forme(
        &mut self,
        forme: &Forme,
        boite: (f32, f32, f32, f32),
        trait_px: Option<f32>,
        c: Color,
    ) {
        let (teinte, a) = couleur(c);
        super::math::svg::forme_en_svg(self, forme, boite, ((&teinte, a), trait_px));
    }
}
