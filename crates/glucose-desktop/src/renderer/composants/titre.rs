//! **TITRE-3 — le titre d'une membrane est un composant** (fiche 108) : rendu une fois, posé à
//! chaque image par la carte graphique, comme une carte de texte (COMPOSANT-1).
//!
//! # Ce que la mesure a dit
//!
//! Sur sa carte de Wikipédia, de loin, par la voie graphique, le profil de la fiche 107 trouvait
//! **26 %** du temps d'une image dans les titres des membranes, redessinés lettre à lettre au
//! processeur dans la couche du dessous à chaque image (`draw_text_with_outline`, dont 20 % à
//! poser des pixels de lettres) — puis cette couche renvoyée à la carte (9 %). Un titre ne
//! change pourtant que si son texte, sa couleur ou son corps changent.
//!
//! # La loi
//!
//! Le titre se rend dans sa texture par **le même dessin** que la voie processeur pose en place
//! ([`crate::typography::Typography::draw_text_with_outline`]) : à l'arrêt, à la même phase,
//! posé sur un pixel entier — les mêmes pixels. En mouvement, au palier dyadique, posé à sa
//! place fractionnaire. Sa texture contient toute son encre
//! ([`crate::typography::Typography::encre_detouree`]).
//!
//! Son corps est celui **du monde**, ramené à la largeur de sa membrane en unités du monde :
//! il ne change pas pendant un zoom, et la texture ne se refait qu'à chaque palier.
//!
//! # Ce qui reste au processeur
//!
//! Le titre **qu'on écrit** (sa sélection et son curseur bougent à chaque frappe, et il passe
//! au-dessus des autres). La règle ([`tient_dans_la_fenetre`]) ne dépend que de la vue et de la
//! fenêtre : la couche du dessous et la récolte la lisent pareil, et un titre se dessine donc
//! une fois, jamais zéro ni deux.
//!
//! # Plus grand que la fenêtre, il se dessine en formes
//!
//! Sa texture entière coûterait des pixels que personne ne voit. Il restait au processeur, qui
//! refaisait ses lettres et leurs huit copies à chaque image d'un zoom : jusqu'à 10 ms de l'image
//! à lui seul, de près d'une grande membrane. La carte le dessine maintenant depuis ses contours,
//! comme une carte de texte plus grande que l'écran ([`super::formes`]).

use super::contenu::Contenu;
use super::{palier_dyadique, Composant, Pieces, Regime};
use crate::renderer::scale::WorldScale;
use crate::renderer::vectoriel::{Releve, Vectoriel};
use crate::renderer::PaintKit;
use crate::typography::{Face, TextStyle};
use std::sync::Arc;
use tiny_skia::{Color, Pixmap};

/// **Un titre tel que le monde le dit** : de quelle membrane, quel texte, où et à quelle taille
/// — ses mesures en unités du monde, déjà ramenées à la largeur de sa membrane (TITRE-1).
pub(in crate::renderer) struct TitreDuMonde<'a> {
    /// L'identifiant de sa membrane : l'identité de la texture.
    pub membrane: &'a str,
    pub texte: &'a str,
    /// Le coin haut-gauche de sa membrane, dans le monde.
    pub coin: (f64, f64),
    /// Son corps, son retrait depuis le bord gauche, son élévation au-dessus du bord haut.
    pub mesures: [f32; 3],
    /// La teinte de ses lettres, et celle de son détourage.
    pub teintes: ((u8, u8, u8), Color),
}

/// **Les mesures de la loi** (TITRE-1) pour une membrane de cette taille, dans le monde : son
/// corps, son retrait et son élévation, avant tout ajustement à sa largeur.
pub(crate) fn mesures_de_la_loi(largeur: f32, hauteur: f32) -> [f32; 3] {
    use glucose_core::membrane_titre as loi;
    let s = loi::echelle(f64::from(largeur), f64::from(hauteur));
    [loi::CORPS, loi::RETRAIT, loi::ELEVATION].map(|v| (v * s) as f32)
}

/// **Les mesures de ce titre dans le monde**, ramenées au plus grand corps qui tient dans la
/// largeur de sa membrane, un retrait de chaque côté (TITRE-3) : celles que le dessin pose, et
/// celles où la souris vise une lettre du titre qu'on écrit (fiche 188 § 4). Une seule fonction
/// pour les deux : un clic tombe sur la lettre qu'on voit.
pub(crate) fn mesures_du_monde(
    typography: &crate::typography::Typography,
    texte: &str,
    (largeur, hauteur): (f32, f32),
) -> [f32; 3] {
    let loi = mesures_de_la_loi(largeur, hauteur);
    let [corps, retrait, _] = loi;
    let large = typography.ligne_detouree(texte, corps, Face::Bold).avance;
    let ajuste = (largeur / (large + 2.0 * retrait)).min(1.0);
    loi.map(|v| v * ajuste)
}

/// **La texture de ce titre tient-elle dans la fenêtre ?** (TITRE-3) — à la plus grande échelle où
/// elle peut se rendre dans cette vue : l'exacte, ou son palier en mouvement. Sinon, il se dessine
/// en formes. Le titre qu'on écrit n'est ni l'un ni l'autre : l'appelant l'écarte.
///
/// Une fonction de la vue et de la fenêtre seules : la couche du dessous, qui dessine ce que la
/// carte ne pose pas, et la récolte, qui confie le reste, ne peuvent pas répondre autrement.
pub(in crate::renderer) fn tient_dans_la_fenetre(
    kit: PaintKit<'_>,
    (texte, corps): (&str, f32),
    vue: f64,
    fenetre: (u32, u32),
) -> bool {
    let echelle = vue.max(palier_dyadique(vue));
    let (g, h, d, b) = kit
        .typography
        .encre_detouree(texte, corps_a(corps, echelle), Face::Bold);
    // La même taille que la texture : le pixel de plus porte sa phase (`Regime::assembler`).
    (d - g + 1.0).ceil() <= fenetre.0 as f32 && (b - h + 1.0).ceil() <= fenetre.1 as f32
}

/// **Le corps d'un titre à cette échelle** : la seule mise à l'échelle (SCALE-1), celle que la
/// voie processeur emploie — à l'arrêt, les mêmes bits. La densité de l'écran n'y entre pas.
fn corps_a(corps: f32, echelle: f64) -> f32 {
    WorldScale::new(echelle, 1.0).world(corps)
}

impl Regime {
    /// **La texture d'un titre de membrane**, à son rang sous les photos (TITRE-3).
    ///
    /// Sa plume tombe là où la voie processeur l'écrit — le coin de la membrane, plus son
    /// retrait, moins son élévation, par la même mise à l'échelle (SCALE-1) — dans la vue des
    /// textures, posée comme une carte par le passage à l'écran (REPOS-4, fiche 109). Le coin
    /// de la texture est celui de son encre mesurée **à l'échelle de rendu**, ramenée à la vue :
    /// en mouvement, la plume reste exactement à sa place.
    pub(in crate::renderer) fn titre(&self, kit: PaintKit<'_>, t: &TitreDuMonde<'_>) -> Composant {
        let vue_des_textures = self.textures.0;
        let s = WorldScale::new(vue_des_textures.scale, self.densite);
        let (sx, sy) = vue_des_textures.vers_l_ecran((t.coin.0, t.coin.1));
        let [corps, retrait, elevation] = t.mesures;
        let plume = (sx as f32 + s.world(retrait), sy as f32 - s.world(elevation));
        let (g, h, d, b) =
            kit.typography
                .encre_detouree(t.texte, corps_a(corps, self.echelle), Face::Bold);
        let rapport = self.rapport_des_textures();
        let (phase, pose) = self.phase_et_coin(plume.0 + g * rapport, plume.1 + h * rapport);
        let contenu = Arc::new(Contenu::Titre {
            texte: t.texte.to_string(),
            corps,
            teinte: t.teintes.0,
            contour: t.teintes.1,
        });
        self.assembler(
            (format!("titre:{}", t.membrane), &contenu),
            self.echelle,
            (phase, self.sur_l_ecran(pose)),
            (d - g, b - h, 0.0),
        )
    }
}

impl Regime {
    /// **Un titre plus grand que la fenêtre** : ses lettres et leur contour en formes, à l'échelle
    /// exacte de la vue, là où la voie processeur les écrit ; et sa texture au plus haut palier qui
    /// tient dans la fenêtre, à préparer pour quand on s'éloignera.
    pub(in crate::renderer) fn titre_en_formes(
        &self,
        kit: PaintKit<'_>,
        t: &TitreDuMonde<'_>,
    ) -> Pieces {
        let s = WorldScale::new(self.vue.scale, self.densite);
        let (sx, sy) = self.vue.vers_l_ecran((t.coin.0, t.coin.1));
        let [corps, retrait, elevation] = t.mesures;
        let plume = (sx as f32 + s.world(retrait), sy as f32 - s.world(elevation));
        let (r, g, b) = t.teintes.0;
        let style = TextStyle {
            size: s.world(corps),
            color: Color::from_rgba8(r, g, b, 255),
            face: Face::Bold,
        };
        let mut releve = Releve::nouveau((self.ecran.0 as f32, self.ecran.1 as f32));
        releve.texte_detoure(kit.typography, plume, t.texte, (style, t.teintes.1));
        let mesure = |echelle: f64| {
            let (g, h, d, b) =
                (kit.typography).encre_detouree(t.texte, corps_a(corps, echelle), Face::Bold);
            (d - g, b - h, 0.0)
        };
        Pieces {
            posee: None,
            formes: releve.primitives,
            a_preparer: self.repli(&self.titre(kit, t), (0.0, 0.0), &mesure),
        }
    }
}

/// **Rend un titre dans sa texture** : le dessin même de la voie processeur, la plume placée
/// pour que son encre commence au coin, à sa phase.
pub(super) fn rendre(kit: PaintKit<'_>, composant: &Composant, pixmap: &mut Pixmap) {
    let Contenu::Titre {
        texte,
        corps,
        teinte: (r, g, b),
        contour,
    } = composant.contenu.as_ref()
    else {
        return;
    };
    let corps = corps_a(*corps, composant.echelle);
    let (gauche, haut, _, _) = kit.typography.encre_detouree(texte, corps, Face::Bold);
    let style = TextStyle {
        size: corps,
        color: Color::from_rgba8(*r, *g, *b, 255),
        face: Face::Bold,
    };
    let (x, y) = (composant.phase.0 - gauche, composant.phase.1 - haut);
    kit.typography
        .draw_text_with_outline(&mut pixmap.as_mut(), texte, x, y, style, *contour);
}

#[cfg(test)]
mod tests;
