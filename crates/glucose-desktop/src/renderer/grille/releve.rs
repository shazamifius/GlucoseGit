//! **Ce que l'écran porte en tuiles, relevé une fois par image.**
//!
//! Deux questions ont besoin des mêmes empreintes : « le fond va-t-il se voir ? », posée avant
//! d'effacer, et « que faut-il poser ? », posée après. Le relevé les sert toutes deux, dans un
//! tampon que le moteur réutilise.
//!
//! **Une tuile ne dépend que du document** (🐞 401). Son empreinte se lisait dans les nœuds que
//! l'image avait cadrés : pour une région, ceux de la région. Une tuile qui en dépassait oubliait
//! ses autres photos, se repeignait à chaque pas d'un glissement, et se gardait sous le nom d'une
//! tuile sans elles — retirées ensuite, ces photos restaient à l'écran. Les photos se cherchent
//! donc dans toute l'étendue des tuiles, et chaque tuile peint celles de son empreinte.

use super::super::tuiles::{a_l_ecran, ce_que_porte, Tuiles, COTE_TUILE};
use super::super::{Cadrage, Renderer};
use super::Regime;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::Vu;
use glucose_core::store::Store;
use glucose_core::tuile::{Adresse, Empreinte};
use glucose_core::types::{Board, Viewport};

/// Les tuiles de l'image, et ce que chacune porte.
#[derive(Default)]
pub(in crate::renderer) struct Couverture {
    /// Les photos se posent-elles par la grille ? Sinon, en direct, et rien n'est relevé.
    pub(super) par_la_grille: bool,
    /// Celles que cette image peint, dans l'ordre où elles se poseront.
    pub(super) tuiles: Vec<(Adresse, Empreinte)>,
    /// Celles de l'écran que la région peinte ne touche pas : elles se gardent.
    pub(super) ailleurs: Vec<Adresse>,
    /// Les photos que ces tuiles peuvent porter.
    pub(super) rangs: Vec<u32>,
    /// Le niveau dyadique de ce relevé, et le facteur d'agrandissement qui en découle.
    pub(super) niveau: i32,
    /// Les tuiles relevées recouvrent-elles tout ce qui se peint, sans laisser voir le fond ?
    recouvre_tout: bool,
}

impl Couverture {
    /// Un releve fabrique de toutes pieces, pour les tests.
    #[cfg(test)]
    pub(super) fn pour_test(tuiles: Vec<(Adresse, Empreinte)>, niveau: i32) -> Self {
        Self {
            par_la_grille: true,
            tuiles,
            niveau,
            ..Self::default()
        }
    }

    /// Les tuiles recouvrent-elles tout ce que le fond aurait rempli ?
    pub(super) fn recouvre_tout(&self) -> bool {
        self.recouvre_tout
    }

    /// Les tuiles de cette vue : celles que la zone touche, les autres à part. Rend l'étendue des
    /// premières.
    fn paver(
        &mut self,
        vp: Viewport,
        ecran: (f32, f32),
        zone: Option<(f32, f32, f32, f32)>,
    ) -> Option<Rect> {
        let (niveau, adresses) = a_l_ecran(vp, ecran);
        self.niveau = niveau;
        let mut etendue: Option<Rect> = None;
        for adresse in adresses {
            let couverte = adresse.couvre();
            if !zone.is_none_or(|z| touche(vp, couverte, z)) {
                self.ailleurs.push(adresse);
                continue;
            }
            self.tuiles.push((adresse, Empreinte::vide()));
            etendue = Some(etendue.map_or(couverte, |e| e.union(couverte)));
        }
        etendue
    }

    /// Lit l'empreinte de chaque tuile, et si elles suffisent à cacher le fond.
    ///
    /// # Pourquoi la réponse est exacte, et non prudente
    ///
    /// Une tuile n'est comptée que si **son rendu est déjà là** — donc sa portée est connue, et
    /// non supposée — et si cette portée est opaque **sur la tuile entière**. Sa pose est alors un
    /// `Remplacer` sur toute sa surface, et les poses pavent l'écran sans trou ni recouvrement,
    /// puisque le bord droit d'une tuile **est** le bord gauche de la suivante. Une seule tuile
    /// manquante, transparente ou partielle, et la réponse est non : on efface.
    ///
    /// Ce que l'épreuve prouve : quand la réponse est oui, **peindre sur un fond rouge ou sur un
    /// fond noir donne les mêmes pixels**. Sur un mur de photos, c'est un cinquième de l'image
    /// épargné (`bench_salissure` : 1,1 ms sur 2560 × 1600).
    fn lire(&mut self, rendues: &Tuiles, (store, board): (&Store, Option<&Board>)) {
        let mut tout = !self.tuiles.is_empty();
        for (adresse, empreinte) in &mut self.tuiles {
            *empreinte = ce_que_porte((store, board), *adresse, &self.rangs);
            // Une photo qui ne remplit pas sa tuile laisse voir le fond autour d'elle.
            tout &= rendues
                .portee_de(*empreinte)
                .is_some_and(|p| p.opaque && p.boite == Some((0, 0, COTE_TUILE, COTE_TUILE)));
        }
        self.recouvre_tout = tout;
    }
}

/// Cette tuile touche-t-elle cette zone de l'écran ? À un pixel près : ses bords s'arrondissent.
fn touche(vp: Viewport, tuile: Rect, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> bool {
    let (gauche, haut) = vp.vers_l_ecran((tuile.left, tuile.top));
    let (droite, bas) = vp.vers_l_ecran((tuile.right(), tuile.bottom()));
    droite >= f64::from(x0) - 1.0
        && gauche <= f64::from(x1) + 1.0
        && bas >= f64::from(y0) - 1.0
        && haut <= f64::from(y1) + 1.0
}

impl Renderer {
    /// **Relève les tuiles de l'image**, avant toute passe : les photos se posent-elles par la
    /// grille, lesquelles, et sur quelles tuiles.
    pub(in crate::renderer) fn relever_les_tuiles(
        &mut self,
        store: &Store,
        cadrage: Cadrage,
        (vp, ecran): (Viewport, (f32, f32)),
        vues: &[(u32, Vu)],
    ) {
        let mut releve = std::mem::take(&mut self.couverture);
        releve.tuiles.clear();
        releve.ailleurs.clear();
        releve.rangs.clear();
        releve.recouvre_tout = false;
        // Une tuile ne connaît que le document : une photo qui glisse se pose en direct (🐞 80).
        let glisse = vues.iter().any(|(_, v)| matches!(v, Vu::Image(_)));
        releve.par_la_grille = cadrage.couche.porte_les_photos()
            && !glisse
            && Regime::pour(cadrage, vp) != Regime::Direct;
        if releve.par_la_grille {
            if let Some(etendue) = releve.paver(vp, ecran, cadrage.zone) {
                releve.rangs = self.photos_des_tuiles(store, etendue);
            }
            releve.lire(&self.tuiles, (store, self.cible(store)));
        }
        self.couverture = releve;
        crate::perf::stage("releve");
    }

    /// Les photos qui se montrent dans cette étendue du monde — les mêmes règles que ce qui se
    /// cadre : ni ce que le focus cache, ni ce qu'une minimisée porte.
    fn photos_des_tuiles(&mut self, store: &Store, etendue: Rect) -> Vec<u32> {
        let zone = (etendue.left, etendue.top, etendue.right(), etendue.bottom());
        let mut rangs = self.visibles_du_present(store, zone, 0.0);
        self.focus.filtrer(&mut rangs);
        self.reduites.retirer_le_reduit(&mut rangs);
        self.reduites.retirer_l_entree(&mut rangs);
        rangs
    }
}
