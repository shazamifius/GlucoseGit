//! **La flèche telle que Glucose Tauri la dessine** (FLECHE-1) — ce qu'il trouve *« trop
//! beau »* : un fil en dégradé de la teinte de sa source à celle de sa cible, un halo doux, et
//! une pointe là où elle arrive (🐞 607 : Tauri y mettait un rond) — et **comment elle se peint** (FLECHE-2).
//!
//! Les nombres viennent de [`glucose_core::arrow::aspect`], la forme de
//! [`glucose_core::arrow::trace`] — le tracé même que le clic vise, droit ou courbe —, et la
//! peinture de [`glucose_core::arrow::champ`] : une loi évaluée en chaque pixel, que le
//! processeur peint ici et que la carte graphique peint à l'identique
//! ([`crate::present::fleches_gpu`]).
//!
//! # Ce qu'une flèche montre
//!
//! 1. le **halo** : le tracé, plus large de quatre pixels (dix sélectionnée), en dégradé, à
//!    18 % (45 %) ;
//! 2. le **trait** : deux pixels, en dégradé à 92 % — blanc quand la flèche est
//!    sélectionnée ;
//! 3. la **pointe** : deux traits courts là où elle arrive, et là d'où elle part si elle va dans les deux sens — des segments comme
//!    les autres, que le processeur et la carte graphique peignent sans rien savoir d'eux ;
//! 4. sélectionnée, deux **disques** pleins cerclés de blanc marquent ses bouts, devant sa pointe.
//!
//! # Ce que le traceur générique coûtait
//!
//! Peinte par `tiny-skia` — deux tracés anticrénelés en dégradé et des disques —, une flèche
//! coûtait 0,43 ms : quatre-vingts flèches, 34 ms par image (`bench_fleches`). La loi du champ
//! ne visite que les pixels que la flèche peut toucher.

use super::math::MathRenderer;
use super::pass::Pass;
use super::scale::WorldScale;
use crate::params::ViewPass;
use crate::typography::Typography;
use glucose_core::arrow::aspect::{self, Rgb, Teintes};
use glucose_core::arrow::champ::{self, Champ, Disque};
use glucose_core::arrow::trace::{self, Morceau};
use glucose_core::arrow::{self as noyau};
use glucose_core::quadtree::{noeud_au_rang, Noeud};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, Viewport};
use tiny_skia::PixmapMut;

/// Ce qu'il faut savoir d'une flèche pour la dessiner, une fois son tracé et ses teintes
/// connus.
pub(crate) struct Fleche {
    /// Son tracé, en coordonnées du monde.
    pub morceaux: Vec<Morceau>,
    pub teintes: Teintes,
    /// Son épaisseur, en pixels d'écran (`strokeWidth`).
    pub epaisseur: f64,
    pub selectionnee: bool,
    /// Pleine à toute distance (LIEN-1) : on la regarde, elle ou l'un de ses bouts.
    pub en_lumiere: bool,
    /// Ce que leur nombre à l'écran et la souris lui laissent (LIEN-4), de 0 à 1.
    pub presence: f32,
    /// **Ce que la frise chronologique lui laisse** (ESTOMPE-1), de 0 à 1 : multiplié à la flèche
    /// entière, après le plancher des liens — l'un dit leur densité, l'autre une lentille.
    pub estompe: f32,
    pub double_sens: bool,
}

impl Fleche {
    /// **Ce qu'une flèche du tableau montre** : son tracé ancré à ses nœuds, retrouvés par
    /// l'index en temps constant, et les couleurs de ses deux bouts.
    pub(super) fn de(
        sens: &super::sens::SensDesTextes,
        ann: &Annotation,
        (pass, noeuds): (ViewPass<'_>, NoeudsDuRendu<'_>),
        (selectionnee, en_lumiere, presence, estompe): (bool, bool, f32, f32),
    ) -> Option<Self> {
        let board = noeuds.board;
        let Annotation::Arrow {
            source_id,
            target_id,
            stroke_width,
            arrow_bidirectional,
            ..
        } = ann
        else {
            return None;
        };
        let morceaux = noyau::morceaux_with(ann, noeuds)?;
        let teintes = sens.degrade(
            couleur_d_un_bout(sens, (board, pass.index), source_id.as_deref()),
            couleur_d_un_bout(sens, (board, pass.index), target_id.as_deref()),
        );
        Some(Self {
            morceaux,
            teintes,
            epaisseur: stroke_width.unwrap_or(aspect::EPAISSEUR),
            selectionnee,
            en_lumiere,
            presence,
            estompe,
            double_sens: *arrow_bidirectional,
        })
    }

    /// **Son champ à l'écran** — tout en pixels, découpé au cadre de `ecran`.
    pub(crate) fn champ(
        &self,
        vp: &Viewport,
        scale: WorldScale,
        ecran: (f32, f32),
    ) -> Option<Champ> {
        let (premier, dernier) = (self.morceaux.first()?, self.morceaux.last()?);
        let a_l_ecran = |p: (f64, f64)| vp.vers_l_ecran((p.0, p.1));
        let sw = self.epaisseur;
        let (halo, opacite_du_halo) = aspect::halo(sw, self.selectionnee);
        let (debut, fin) = (a_l_ecran(premier.depart()), a_l_ecran(dernier.arrivee()));
        let t = self.teintes;
        let (lecture, opacite) = (self.lecture(scale), self.opacite(scale));
        let mut champ = Champ {
            segments: Vec::new(),
            axe: [debut.0 as f32, debut.1 as f32, fin.0 as f32, fin.1 as f32],
            teintes: [unite(t.depart), unite(t.milieu), unite(t.arrivee)],
            halo: [
                scale.screen(halo as f32) / 2.0 * lecture,
                opacite_du_halo * opacite,
            ],
            ame: [
                scale.screen(sw as f32) / 2.0 * lecture,
                aspect::OPACITE_DU_TRAIT * opacite,
            ],
            ame_blanche: self.selectionnee,
            disques: self.disques((debut, fin), scale),
            opacite: self.estompe,
        };
        // Le cadre élargi de la portée : un pixel de l'écran touché par un segment qui en sort
        // l'est par ce qui en reste.
        let p = f64::from(champ.portee());
        let cadre = [-p, -p, f64::from(ecran.0) + p, f64::from(ecran.1) + p];
        let points: Vec<(f64, f64)> = self
            .brisee(vp, cadre, ecran, champ.plein())
            .into_iter()
            .map(a_l_ecran)
            .collect();
        let segments: Vec<[f64; 4]> = points
            .windows(2)
            .map(|w| [w[0].0, w[0].1, w[1].0, w[1].1])
            .collect();
        let segments: Vec<[f64; 4]> = (segments.into_iter())
            .chain(self.pointes(vp, scale).into_iter().flatten())
            .collect();
        champ.segments = champ::decouper(&segments, cadre);
        Some(champ)
    }

    /// **Ses pointes, à l'écran** : chacune de deux traits qui partent du bout et s'ouvrent vers l'arrière, le long du dernier morceau.
    /// Assez longues pour se lire tant que le trait se voit, jamais plus que la moitié de ce morceau.
    fn pointes(&self, vp: &Viewport, scale: WorldScale) -> Vec<[[f64; 4]; 2]> {
        let ecran = |p: (f64, f64)| vp.vers_l_ecran((p.0, p.1));
        let trait_ = f64::from(scale.screen(self.epaisseur as f32) * self.lecture(scale));
        let voulue = f64::from(scale.world((self.epaisseur * aspect::POINTE) as f32))
            .max(f64::from(scale.screen(aspect::POINTE_AU_MOINS as f32)))
            .max(aspect::POINTE_EN_TRAITS * trait_);
        // Le rayon du disque d'un bout choisi la couvrirait.
        let voulue = match self.selectionnee {
            true => {
                voulue + f64::from(scale.world((self.epaisseur * aspect::BOUT_SELECTIONNE) as f32))
            }
            false => voulue,
        };
        let pointe = |m: &Morceau, au_depart: bool| -> Option<[[f64; 4]; 2]> {
            const PAS: usize = 16;
            let t = |i: usize| match au_depart {
                true => i as f64 / PAS as f64,
                false => 1.0 - i as f64 / PAS as f64,
            };
            let points: Vec<(f64, f64)> = (0..=PAS).map(|i| ecran(m.point(t(i)))).collect();
            let pas = |w: &[(f64, f64)]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            let long: f64 = points.windows(2).map(pas).sum();
            let longueur = voulue.min(long * aspect::POINTE_AU_PLUS);
            // D'où elle vient, à une longueur de pointe du bout : une courbe y a déjà tourné.
            let mut parcouru = 0.0;
            let derriere = points.windows(2).find_map(|w| {
                parcouru += pas(w);
                (parcouru >= longueur).then_some(w[1])
            })?;
            let (x, y) = points[0];
            let (dx, dy) = (derriere.0 - x, derriere.1 - y);
            let d = dx.hypot(dy);
            if d <= f64::EPSILON || !longueur.is_finite() {
                return None;
            }
            let (ux, uy) = (dx / d * longueur, dy / d * longueur);
            // Trente degrés de chaque côté.
            let (c, s) = (0.75_f64.sqrt(), 0.5);
            Some([s, -s].map(|s| [x, y, x + c * ux - s * uy, y + s * ux + c * uy]))
        };
        let arrivee = self.morceaux.last().and_then(|m| pointe(m, false));
        let depart = (self.morceaux.first())
            .filter(|_| self.double_sens)
            .and_then(|m| pointe(m, true));
        arrivee.into_iter().chain(depart).collect()
    }

    /// **La ligne brisée que le clic vise**, en unités du monde, au même quart de pixel : aplatie
    /// dans `cadre` (des pixels de l'écran) seulement, coupée à la taille de l'écran (🐞 177) ;
    /// une part qui couvre l'écran sous `plein` pixels réduite à sa corde (🐞 183).
    pub(crate) fn brisee(
        &self,
        vp: &Viewport,
        cadre: [f64; 4],
        ecran: (f32, f32),
        plein: f32,
    ) -> Vec<(f64, f64)> {
        let (g, h) = vp.vers_le_monde((cadre[0], cadre[1]));
        let (d, b) = vp.vers_le_monde((cadre[2], cadre[3]));
        let tolerance = trace::quart_de_pixel(vp.scale);
        let cote = trace::ecran_du_monde(f64::from(ecran.0.max(ecran.1)), vp.scale);
        // Ce qu'on voit, et le rayon où le trait le couvre, en unités du monde (🐞 183).
        let (vg, vh) = vp.vers_le_monde((0.0, 0.0));
        let (vd, vb) = vp.vers_le_monde((f64::from(ecran.0), f64::from(ecran.1)));
        let rayon = vp.vers_le_monde((f64::from(plein), 0.0)).0 - vg;
        let plein = Some(([vg, vh, vd, vb], rayon));
        trace::aplatir_sous_le_trait(&self.morceaux, tolerance, [g, h, d, b], cote, plein)
    }

    /// **Ce que la flèche multiplie à ses longueurs d'écran et à l'opacité de son trait** (LIEN-1) :
    /// la part de la taille réelle ([`WorldScale::lecture`]) — sauf en lumière, où elle reste
    /// pleine.
    ///
    /// Deux faits, un seul facteur. **Sa géométrie** : le trait, son halo et le contour de ses
    /// disques sont les seules longueurs d'écran d'une flèche (FLECHE-1, le `non-scaling-stroke` de
    /// Tauri) ; plus loin que la taille réelle, ils rétrécissent avec le monde (ses disques en sont
    /// déjà), et, plus fins qu'un pixel, se peignent à leur couverture exacte (le filtre-boîte du
    /// champ). **Sa présence** : le trait et son halo pâlissent d'autant. Rétrécir seulement gardait
    /// à l'écran la densité d'encre de la lecture — on voit cinq fois plus de liens, chacun cinq fois
    /// plus fin et plus court — : sur la carte de Wikipédia, une pelote à un tiers de la taille
    /// réelle (fiche 102). Pâlir aussi fait baisser cette densité avec la distance : un neuvième de
    /// l'encre de lecture au tiers, un centième au dixième — une trace, que le survol rallume.
    pub(crate) fn lecture(&self, scale: WorldScale) -> f32 {
        if self.en_lumiere {
            1.0
        } else {
            scale.lecture()
        }
    }

    /// **La part de l'opacité de son trait** (LIEN-1, LIEN-4) : pleine en lumière ; sinon sa
    /// présence (leur nombre à l'écran, la souris), pâlie avec la taille réelle — jamais sous le
    /// plancher de 8 % (demandé : un lien ne disparaît jamais).
    pub(crate) fn opacite(&self, scale: WorldScale) -> f32 {
        presence::opacite(self.en_lumiere, self.presence, scale.lecture())
    }

    /// Les disques de ses bouts, quand elle est choisie, en pixels d'écran.
    fn disques(
        &self,
        (debut, fin): ((f64, f64), (f64, f64)),
        scale: WorldScale,
    ) -> [Option<Disque>; champ::DISQUES] {
        let t = self.teintes;
        let sw = self.epaisseur;
        let disque = |centre: (f64, f64), k: f64, (fond, contour): (Rgb, Rgb)| Disque {
            centre: [centre.0 as f32, centre.1 as f32],
            rayon: scale.world((sw * k) as f32),
            demi_contour: scale.screen(aspect::CONTOUR as f32) / 2.0 * self.lecture(scale),
            fond: unite(fond),
            contour: unite(contour),
        };
        let blanc = (255, 255, 255);
        [(debut, t.depart), (fin, t.arrivee)].map(|(bout, teinte)| {
            (self.selectionnee).then(|| disque(bout, aspect::BOUT_SELECTIONNE, (teinte, blanc)))
        })
    }
}

/// Une couleur du modèle, de 0 à 1.
fn unite((r, g, b): Rgb) -> [f32; 3] {
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    ]
}

/// **La couleur d'un bout de flèche** : la lueur du texte qu'il touche — sa famille de sens, ou la
/// couleur qu'on lui a choisie (PARENTE-2) —, le gris neutre de ce dont on ne sait pas le sens :
/// une photo, un post-it, un bout dans le vide. Chez Tauri, une teinte de bruit, *« temporaire »*.
/// Le nœud se trouve par l'index, jamais en parcourant le tableau (fiche 280) ; la sonde de la
/// scène lit la même (fiche 281).
pub(crate) fn couleur_d_un_bout(
    sens: &super::sens::SensDesTextes,
    (board, index): (&Board, &glucose_core::quadtree::SpatialHash),
    noeud: Option<&str>,
) -> Rgb {
    let touche = noeud.and_then(|id| match noeud_au_rang(board, index.rang_de(id)?)? {
        Noeud::Annotation(a) if a.id() == id => Some(a),
        _ => None,
    });
    match touche {
        Some(a @ Annotation::Text { .. }) => sens.teinte(a),
        _ => sens.gris(),
    }
}

/// **LIEN-1 — les liens qu'on regarde se montrent pleins, à toute distance** : la flèche choisie
/// ou survolée, et celles d'un nœud choisi ou survolé.
///
/// Dans la fenêtre des liens, tous le sont : ils sont ce qu'elle montre.
///
/// C'est le *highlighting* de Bring & Go (Moscovich et al., *Topology-Aware Navigation in Large
/// Networks*, CHI 2009) : choisir un nœud allume ses liens, pour qu'on sache d'un regard combien
/// il en a et où ils vont, même quand la distance les a rendus presque transparents. Le détail à
/// la demande ; rien ne se cache, puisque les autres restent là, à leur encre.
pub(crate) fn en_lumiere(store: &Store, survole: Option<&str>, ann: &Annotation) -> bool {
    let Annotation::Arrow {
        id,
        source_id,
        target_id,
        ..
    } = ann
    else {
        return false;
    };
    // Dans la fenêtre des liens, chaque lien est celui de ce qu'on y montre (LIEN-3).
    if store.fenetre_des_liens().is_some() {
        return true;
    }
    let regarde = |n: &str| {
        survole == Some(n)
            || store.selected_annotation_ids.contains(n)
            || store.selected_image_ids.contains(n)
            || store.selected_folder_ids.contains(n)
    };
    regarde(id)
        || [source_id, target_id]
            .into_iter()
            .flatten()
            .any(|b| regarde(b))
}

/// **Peint une flèche au processeur**, et rend vrai si elle a posé de l'encre.
pub(super) fn draw_arrow(ctx: &Pass, pixmap: &mut PixmapMut, fleche: &Fleche) -> bool {
    let (l, h) = (pixmap.width(), pixmap.height());
    let Some(champ) = fleche.champ(&ctx.vp, ctx.scale, (l as f32, h as f32)) else {
        return false;
    };
    let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
    champ.peindre(pixels, l, h)
}

/// **Les flèches que la carte doit peindre**, dans l'ordre du tableau (FLECHE-2).
///
/// Sur la voie graphique, la couche du dessus ne porte plus leur trait : une flèche en
/// diagonale y touchait beaucoup de lignes pour peu de pixels, et chacune partait sur le bus.
/// Leurs étiquettes, badges et poignées y restent.
pub(super) fn fleches_a_poser(
    sens: &super::sens::SensDesTextes,
    (store, pass, main): (&Store, ViewPass<'_>, Main<'_>),
    (typographie, math): (&Typography, &MathRenderer),
    ecran: (f32, f32),
) -> Vec<Champ> {
    let Some(board) = pass.board else {
        return Vec::new();
    };
    let noeuds = NoeudsDuRendu {
        board,
        index: Some(pass.index),
        typographie,
        math,
        contournement: pass.contournement,

        vues: pass.vues,
    };
    let echelle = pass.echelle();
    let n = presence::liens_a_l_ecran(pass.visibles, board);
    pass.visibles_de(board)
        .annotations()
        .filter(|a| matches!(a, Annotation::Arrow { .. }))
        .filter_map(|ann| {
            let selectionnee = store.selected_annotation_ids.contains(ann.id());
            let lumiere = en_lumiere(store, main.survole, ann);
            let lecture = echelle.lecture();
            let surete = sens.surete_d_un_lien(ann);
            let presence =
                presence::presence_qui_compte(ann, noeuds, main.souris, (n, lecture, surete));
            let estompe = super::estompe::de_la_fleche(store, (noeuds.board, noeuds.index), ann);
            Fleche::de(
                sens,
                ann,
                (pass, noeuds),
                (selectionnee, lumiere, presence, estompe),
            )?
            .champ(&pass.vp, echelle, ecran)
        })
        .collect()
}

/// **Une flèche en SVG** (P5, fiche 69) : la sœur de [`draw_arrow`] — le tracé même que le
/// clic vise, morceau par morceau (`L`, `C`) ; le dégradé de ses trois teintes le long de son
/// axe ; le halo et l'âme aux épaisseurs et opacités de [`aspect`] ; sa pointe, du même trait.
pub(crate) fn fleche_en_svg(
    fleche: &Fleche,
    (vp, scale): (&Viewport, WorldScale),
    svg: &mut super::svg::Svg,
) {
    use super::svg::{hex, n};
    let (Some(premier), Some(dernier)) = (fleche.morceaux.first(), fleche.morceaux.last()) else {
        return;
    };
    let ecran = |p: (f64, f64)| {
        let (x, y) = vp.vers_l_ecran((p.0, p.1));
        (x as f32, y as f32)
    };
    let mut d = String::new();
    let (x0, y0) = ecran(premier.depart());
    d.push_str(&format!("M {} {}", n(x0), n(y0)));
    for m in &fleche.morceaux {
        match *m {
            Morceau::Droit { a, .. } => {
                let (x, y) = ecran(a);
                d.push_str(&format!(" L {} {}", n(x), n(y)));
            }
            Morceau::Courbe { c1, c2, a, .. } => {
                let [p1, p2, p3] = [ecran(c1), ecran(c2), ecran(a)];
                d.push_str(&format!(
                    " C {} {} {} {} {} {}",
                    n(p1.0),
                    n(p1.1),
                    n(p2.0),
                    n(p2.1),
                    n(p3.0),
                    n(p3.1)
                ));
            }
        }
    }
    for [x, y, bx, by] in fleche.pointes(vp, scale).into_iter().flatten() {
        let [x, y, bx, by] = [x, y, bx, by].map(|v| n(v as f32));
        d.push_str(&format!(" M {x} {y} L {bx} {by}"));
    }
    let (debut, fin) = (ecran(premier.depart()), ecran(dernier.arrivee()));
    let t = fleche.teintes;
    let degrade = svg.nom("degrade");
    svg.definir(&format!(
        r#"<linearGradient id="{degrade}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}"><stop offset="0" stop-color="{}"/><stop offset="0.5" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
        n(debut.0), n(debut.1), n(fin.0), n(fin.1), hex(t.depart), hex(t.milieu), hex(t.arrivee)
    ));
    let sw = fleche.epaisseur;
    let (halo, opacite_du_halo) = aspect::halo(sw, false);
    let (lecture, part) = (fleche.lecture(scale), fleche.opacite(scale));
    for (largeur, opacite) in [
        (scale.screen(halo as f32) * lecture, opacite_du_halo * part),
        (
            scale.screen(sw as f32) * lecture,
            aspect::OPACITE_DU_TRAIT * part,
        ),
    ] {
        svg.poser(&format!(
            r#"<path d="{d}" fill="none" stroke="url(#{degrade})" stroke-width="{}" stroke-opacity="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            n(largeur), n(opacite)
        ));
    }
}

mod itineraires;
mod noeuds;
pub(crate) mod presence;
pub(crate) use glucose_core::arrow::obstacle;
pub use itineraires::{Epoque, Itineraires};
pub(crate) use noeuds::NoeudsDuRendu;
pub use noeuds::{Contournement, MesureDesTextes, VueDesBouts};
pub(crate) use presence::Main;

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "arrow/ancres_tests.rs"]
mod ancres_tests;

#[cfg(test)]
#[path = "arrow/pointe_607_tests.rs"]
mod pointe_607_tests;

#[cfg(test)]
#[path = "arrow/edition_tests.rs"]
mod edition_tests;

#[cfg(test)]
#[path = "arrow/lecture_tests.rs"]
mod lecture_tests;

#[cfg(test)]
#[path = "arrow/cascade_tests.rs"]
mod cascade_tests;

#[cfg(test)]
#[path = "arrow/voies_tests.rs"]
mod voies_tests;

#[cfg(test)]
#[path = "arrow/mesure_149_tests.rs"]
mod mesure_149_tests;

#[cfg(test)]
#[path = "arrow/banc_149_tests.rs"]
mod banc_149_tests;

#[cfg(test)]
#[path = "arrow/presence_tests.rs"]
mod presence_tests;

#[cfg(test)]
#[path = "arrow/parente_4_tests.rs"]
mod parente_4_tests;

#[cfg(test)]
#[path = "arrow/demesure_177_tests.rs"]
mod demesure_177_tests;
#[cfg(test)]
#[path = "arrow/epaisse_183_tests.rs"]
mod epaisse_183_tests;
