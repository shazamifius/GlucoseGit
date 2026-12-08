//! **Peindre les lueurs en bandes horizontales paralleles.**
//!
//! # Pourquoi ce module existe a part
//!
//! Sur une session reelle, `halos` est le premier poste des trois gestes dont l'utilisateur
//! se plaint, et de loin : 23,04 ms pour selectionner, 19,48 pour editer du texte, 18,08 pour
//! glisser un noeud. La raison est dans HALO-1 : une ombre de boite deborde de sa carte de la
//! portee du flou, donc elle touche bien plus de pixels qu'elle n'en designe -- 109 000 pour
//! une carte de 240 x 60. Plusieurs cartes, et la passe couvre l'ecran plusieurs fois.
//!
//! Le decoupage porte sur la DESTINATION, jamais sur les lueurs : chaque bande possede ses
//! lignes, une lueur a cheval est peinte par les deux, et le compilateur verifie lui-meme
//! qu'aucun fil ne voit les pixels d'un autre.
//!
//! # Ce que la mesure donne, et la limite qu'elle revele
//!
//! Sur le banc de la salissure -- vingt cartes, 2560 x 1600 -- la passe tombe de **8,86 a
//! 4,43 ms**. Un facteur deux la ou la composition des tuiles en gagnait huit, et la raison
//! est geometrique : les vingt cartes du banc tiennent sur trois lignes verticales, donc
//! **trois bandes sur seize font tout le travail**. Un decoupage horizontal ne partage que ce
//! qui est reparti verticalement.
//!
//! D'où la découpe fine (fiche 283, [`crate::renderer::fils::par_bandes`]) : les bandes se
//! taillent dans les seules lignes que les lueurs touchent, plus nombreuses que les fils, et
//! le premier fil libre prend la suivante.

use super::pixels::{peindre_la_frange, peindre_la_rangee, Teinte};
use super::{first_pixel_at_or_after, EdgeProfile, HaloBox};
use glucose_core::membrane_forme::{couverture_d_un_plein, Arrondi};
use tiny_skia::PixmapMut;

/// Compose la lueur d'une boîte sur `dst` (HALO-1).
/// **Une lueur dont tout ce qui ne dépend pas de la ligne est déjà calculé.**
///
/// # Pourquoi ce préambule sort de la boucle, et sort même de la bande
///
/// `draw_halo` calculait, avant de peindre : le profil de la gaussienne, sa portée, le profil
/// horizontal colonne par colonne, les `alpha` niveaux de couleur, et le sommet du profil.
/// Aucun de ces cinq ne dépend de la **ligne** — le commentaire le disait déjà pour les
/// colonnes — et, comme le découpage en bandes est horizontal, aucun ne dépend de la
/// **bande** non plus.
///
/// Les laisser dedans faisait refaire vingt préambules par bande, soit trois cent vingt pour
/// vingt cartes sur seize fils, dont deux allocations chacun. Le découpage gagnait encore un
/// facteur deux là où il aurait dû en donner davantage.
pub(super) struct LueurPrete {
    boite: HaloBox,
    profile: EdgeProfile,
    /// Les bornes en pixels d'écran, avant tout découpage.
    ecran: (i32, i32, i32, i32),
    columns: Vec<f32>,
    alpha: u8,
    /// La teinte prête pour la rangée et la frange.
    teinte: Teinte,
}

impl LueurPrete {
    /// `None` si la lueur ne peut rien écrire — invisible, dégénérée, ou hors de l'écran.
    pub(super) fn nouvelle(
        halo: HaloBox,
        rgb: (u8, u8, u8),
        alpha: u8,
        (largeur, hauteur): (i32, i32),
        reserve: &mut Vec<Vec<f32>>,
    ) -> Option<Self> {
        if alpha == 0
            || !halo.left.is_finite()
            || !halo.top.is_finite()
            || !halo.right.is_finite()
            || !halo.bottom.is_finite()
        {
            return None;
        }
        let profile = EdgeProfile::new(halo.sigma);
        let reach = profile.reach(alpha);
        let x0 = first_pixel_at_or_after(halo.left - reach, largeur);
        let x1 = first_pixel_at_or_after(halo.right + reach, largeur);
        let y0 = first_pixel_at_or_after(halo.top - reach, hauteur);
        let y1 = first_pixel_at_or_after(halo.bottom + reach, hauteur);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        // Le profil horizontal ne dépend que de la colonne : il se calcule une fois pour
        // toutes les lignes, et la boucle chaude n'y fait plus qu'une lecture.
        // Dans une mémoire déjà là, quand la réserve en a (voir [`preparer_en`]).
        let mut columns = reserve.pop().unwrap_or_default();
        columns.clear();
        columns.extend((x0..x1).map(|x| profile.band(x as f32 + 0.5, halo.left, halo.right)));
        Some(Self {
            boite: halo,
            profile,
            ecran: (x0, y0, x1, y1),
            columns,
            alpha,
            teinte: Teinte::de(rgb),
        })
    }

    /// Les pixels de son rectangle d'écran : ce que sa peinture parcourt, au plus.
    #[cfg(test)]
    pub(super) fn aire(&self) -> usize {
        let (x0, y0, x1, y1) = self.ecran;
        ((x1 - x0) * (y1 - y0)) as usize
    }

    /// Les ordonnées d'écran que cette lueur touche, bornes comprises.
    pub(super) fn lignes(&self) -> (i32, i32) {
        (self.ecran.1, self.ecran.3)
    }

    /// Peint la part de cette lueur qui tombe dans `dst`, une vue qui commence à `decalage`.
    pub(super) fn peindre(&self, dst: &mut PixmapMut, decalage: i32) {
        let (x0, y0, x1, y1) = self.ecran;
        let largeur = dst.width() as usize;
        let hauteur = dst.height() as i32;
        // Ce que cette vue voit de la lueur, en SES ordonnées.
        let (haut, bas) = ((y0 - decalage).max(0), (y1 - decalage).min(hauteur));
        if bas <= haut {
            return;
        }
        let (pixels, _) = dst.data_mut().as_chunks_mut::<4>();
        let peak = f32::from(self.alpha);
        for y in haut..bas {
            // Le poids de la ligne se lit en ordonnées d'ÉCRAN : c'est la seule grandeur du
            // calcul qui dépende de la bande, et l'y ramener est tout ce qu'il faut faire.
            let ecran_y = (y + decalage) as f32 + 0.5;
            let row_weight = self
                .profile
                .band(ecran_y, self.boite.top, self.boite.bottom)
                * peak;
            if row_weight < 0.5 {
                continue;
            }
            let debut = y as usize * largeur + x0 as usize;
            let ligne = &mut pixels[debut..debut + (x1 - x0) as usize];
            let Some(carte) = self.boite.carte else {
                self.rangee(ligne, row_weight, (0, ligne.len()));
                continue;
            };
            let (touche, plein) = self.decoupe(&carte, ecran_y, ligne.len());
            self.rangee(ligne, row_weight, (0, touche.0));
            self.frange(ligne, row_weight, (&carte, ecran_y), (touche.0, plein.0));
            self.frange(ligne, row_weight, (&carte, ecran_y), (plein.1, touche.1));
            self.rangee(ligne, row_weight, (touche.1, ligne.len()));
        }
    }

    /// **Où la carte découpe la ligne** (LUEUR-1), en indices de la ligne : les pixels qu'elle
    /// couvre en partie ou en entier, et, dedans, ceux qu'elle couvre en entier — où la lueur
    /// n'écrit rien.
    ///
    /// Couvert en entier veut dire à distance au plus `−½` du bord : c'est la carte **rentrée
    /// d'un demi-pixel**, ce que [`Arrondi::dilate`] rend exactement. Touché veut dire à moins
    /// de `½` : la carte sortie d'autant, et un pixel de marge de chaque côté, que la frange
    /// calcule pixel par pixel — une frange trop large ne coûte qu'un calcul, jamais un faux.
    fn decoupe(&self, carte: &Arrondi, y: f32, n: usize) -> ((usize, usize), (usize, usize)) {
        let x0 = self.ecran.0;
        let a_l_indice = |x: f32| {
            let n = n as i32;
            (first_pixel_at_or_after(x, x0 + n) - x0).clamp(0, n) as usize
        };
        let Some((o0, o1)) = carte.dilate(0.5).etendue(y) else {
            return ((n, n), (n, n));
        };
        let touche = (
            a_l_indice(o0).saturating_sub(1),
            (a_l_indice(o1) + 1).min(n),
        );
        let plein = carte
            .dilate(-0.5)
            .etendue(y)
            .map_or((touche.0, touche.0), |(i0, i1)| {
                let p0 = a_l_indice(i0).clamp(touche.0, touche.1);
                (p0, a_l_indice(i1).clamp(p0, touche.1))
            });
        (touche, plein)
    }

    /// Les pixels `[a, b)` de la ligne, hors de la carte (fiche 283).
    fn rangee(&self, ligne: &mut [[u8; 4]], poids: f32, (a, b): (usize, usize)) {
        if a < b {
            let pinceau = (&self.teinte, self.alpha);
            peindre_la_rangee(&mut ligne[a..b], poids, &self.columns[a..b], pinceau);
        }
    }

    /// Les pixels `[a, b)` au bord de la carte : la lueur y vaut ce qu'elle vaut partout,
    /// multipliée par ce que la carte laisse du pixel. Ce reste se calcule pour un morceau de
    /// frange, puis le morceau se peint comme une rangée — les niveaux quatre par quatre, la
    /// composition par registres —, et non plus pixel par pixel (fiche 283).
    fn frange(
        &self,
        ligne: &mut [[u8; 4]],
        poids: f32,
        (carte, y): (&Arrondi, f32),
        (a, b): (usize, usize),
    ) {
        const MORCEAU: usize = 64;
        let mut restes = [0.0f32; MORCEAU];
        let pinceau = (&self.teinte, self.alpha);
        let mut debut = a;
        while debut < b.min(ligne.len()) {
            let fin = (debut + MORCEAU).min(b).min(ligne.len());
            let restes = &mut restes[..fin - debut];
            for (j, reste) in (debut..fin).zip(restes.iter_mut()) {
                let x = (self.ecran.0 + j as i32) as f32 + 0.5;
                *reste = 1.0 - couverture_d_un_plein(carte.distance(x, y));
            }
            let facteurs = (&self.columns[debut..fin], &*restes);
            peindre_la_frange(&mut ligne[debut..fin], poids, facteurs, pinceau);
            debut = fin;
        }
    }
}

/// **Peint toutes les lueurs, en bandes horizontales parallèles.**
///
/// # Pourquoi les lueurs avant tout le reste
///
/// Sur une session réelle, `halos` est le premier poste des trois gestes dont l'utilisateur
/// se plaint, et de loin :
///
/// ```text
///     selectionner        23,04 ms
///     editer du texte     19,48 ms
///     glisser un noeud    18,08 ms
/// ```
///
/// La raison est dans HALO-1 : une ombre de boîte déborde de sa carte de la portée du flou,
/// donc elle touche bien plus de pixels qu'elle n'en désigne — 109 000 pour une carte de
/// 240 × 60. Plusieurs cartes sélectionnées, et la passe couvre l'écran plusieurs fois.
///
/// # Pourquoi des bandes, et pourquoi c'est sûr
///
/// Une bande possède ses lignes et personne d'autre n'y écrit : le découpage porte sur la
/// **destination**, jamais sur les lueurs. Une lueur à cheval est peinte par les deux bandes,
/// chacune sur sa part — et comme la peinture borne deja son parcours a la hauteur qu'on lui
/// donne, il suffit de lui présenter la bande et de descendre la boîte d'autant.
///
/// Rien ne se partage, donc rien ne se synchronise, et le compilateur le vérifie lui-même.
pub(super) fn peindre_en_bandes(pixmap: &mut PixmapMut, halos: &[(HaloBox, (u8, u8, u8), u8)]) {
    let (largeur, hauteur) = (pixmap.width(), pixmap.height());
    // Le préambule une fois, pas une fois par bande (voir [`LueurPrete`]) — mais partagé entre
    // les fils, lui aussi.
    let fils = crate::renderer::fils::bandes_utiles(u32::try_from(halos.len()).unwrap_or(u32::MAX));
    let pretes = preparer_en(fils, halos, (largeur as i32, hauteur as i32));
    if pretes.is_empty() {
        return;
    }
    peindre_les_pretes(pixmap, &pretes, hauteur);
    rendre_les_pretes(pretes);
}

/// Rend à la réserve la mémoire de lueurs peintes (voir [`RESERVE`]).
pub(super) fn rendre_les_pretes(pretes: Vec<LueurPrete>) {
    rendre(pretes.into_iter().map(|p| p.columns));
}

/// Peint des lueurs prêtes en bandes taillées dans les lignes qu'elles touchent
/// ([`crate::renderer::fils::decoupe`]).
fn peindre_les_pretes(pixmap: &mut PixmapMut, pretes: &[LueurPrete], hauteur: u32) {
    let (haut, bas) = lignes_touchees(pretes, hauteur);
    let touchees = u32::try_from(bas - haut).unwrap_or(0);
    peindre_en(crate::renderer::fils::decoupe(touchees), pixmap, pretes);
}

/// L'étendue verticale que les lueurs touchent, toutes ensemble, dans l'écran : c'est CELA qui
/// se partage, et non leur nombre.
fn lignes_touchees(pretes: &[LueurPrete], hauteur: u32) -> (usize, usize) {
    let (haut, bas) = pretes
        .iter()
        .map(LueurPrete::lignes)
        .fold((i32::MAX, i32::MIN), |(h, b), (ph, pb)| {
            (h.min(ph), b.max(pb))
        });
    let borne = |y: i32| (y.max(0) as usize).min(hauteur as usize);
    (borne(haut), borne(bas))
}

/// **La mémoire où les lueurs calculent leurs colonnes**, gardée d'une image à l'autre.
///
/// Chaque lueur allouait son profil de colonnes à chaque image — 3 000 allocations au zoom
/// arrière. HALO-3 interdit de garder un *résultat* d'une image à l'autre, pas la *mémoire* où
/// on le calcule (le chef, 08/12 09 h 13) : chaque profil se recalcule entier, dans un tampon
/// rendu à la réserve une fois l'image peinte. Un verrou par fil de préparation et un par image,
/// jamais un par lueur. La réserve garde au plus autant de tampons que d'une image ayant eu le
/// plus de lueurs, chacun au plus de la largeur de l'écran.
static RESERVE: std::sync::Mutex<Vec<Vec<f32>>> = std::sync::Mutex::new(Vec::new());

/// Prend jusqu'à `n` tampons à la réserve.
fn prendre(n: usize) -> Vec<Vec<f32>> {
    let mut reserve = RESERVE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let garde = reserve.len().saturating_sub(n);
    reserve.split_off(garde)
}

/// Rend des tampons à la réserve.
fn rendre(tampons: impl Iterator<Item = Vec<f32>>) {
    let mut reserve = RESERVE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    reserve.extend(tampons);
}

/// **Prépare les lueurs, partagées entre `fils` fils**, dans leur ordre — celui où elles se
/// composent.
///
/// # Pourquoi en parallèle
///
/// Le profil de chaque colonne d'une lueur (deux fonctions d'erreur) et son allocation se
/// faisaient en série sur le fil principal, avant que la peinture ne se partage : au zoom
/// arrière à deux cœurs, 3 000 petits nœuds, c'était ~38 % du temps des lueurs (fiche 283), que le
/// banc des lueurs ne chronomètre pas. Chaque lueur se prépare seule, sans rien partager : des
/// tranches contiguës de la liste, rassemblées dans l'ordre.
pub(super) fn preparer_en(
    fils: usize,
    halos: &[(HaloBox, (u8, u8, u8), u8)],
    (largeur, hauteur): (i32, i32),
) -> Vec<LueurPrete> {
    let preparer = move |part: &[(HaloBox, (u8, u8, u8), u8)]| {
        let mut lot = prendre(part.len());
        let pretes: Vec<LueurPrete> = part
            .iter()
            .filter_map(|(halo, rgb, alpha)| {
                LueurPrete::nouvelle(*halo, *rgb, *alpha, (largeur, hauteur), &mut lot)
            })
            .collect();
        rendre(lot.into_iter());
        pretes
    };
    if fils <= 1 || halos.len() < 2 {
        return preparer(halos);
    }
    let par_fil = halos.len().div_ceil(fils);
    std::thread::scope(|portee| {
        let parts: Vec<_> = halos
            .chunks(par_fil)
            .map(|part| portee.spawn(move || preparer(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// La même peinture, en un nombre de bandes et de fils **imposé**.
///
/// # Pourquoi ce paramètre existe, alors que personne ne le choisit en production
///
/// La charte demande que deux voies d'une même opération produisent les mêmes pixels, au bit
/// près. Ici les voies sont « un fil » et « seize », et rien ne le prouverait si le nombre de
/// bandes venait toujours de la machine — un test dirait seize sur l'une, deux sur l'autre,
/// un sur l'intégration continue.
pub(super) fn peindre_en(
    (bandes, fils): (usize, usize),
    pixmap: &mut PixmapMut,
    pretes: &[LueurPrete],
) {
    let (largeur, hauteur) = (pixmap.width(), pixmap.height());
    let lignes = lignes_touchees(pretes, hauteur);
    let par_ligne = largeur as usize * 4;
    let decoupe = (bandes, fils);
    crate::renderer::fils::par_bandes(
        pixmap.data_mut(),
        par_ligne,
        lignes,
        decoupe,
        |bande, premiere| {
            let h = (bande.len() / par_ligne) as u32;
            let Some(mut vue) = PixmapMut::from_bytes(bande, largeur, h) else {
                return;
            };
            for prete in pretes {
                prete.peindre(&mut vue, premiere as i32);
            }
        },
    );
}
