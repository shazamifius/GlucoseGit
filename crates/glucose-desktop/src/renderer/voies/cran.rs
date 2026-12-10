//! **Le cran commun des photos sur la carte** (ETAGES-3, fiche 32).
//!
//! # Ce que le budget ne bornait pas
//!
//! VRAM-1 borne ce que la carte garde **hors** de l'écran. Ce qu'elle montre, rien ne le
//! bornait : sur une carte qu'un Blender remplit, les textures de l'écran dépassaient le
//! budget sans rien dire — et Windows, alors, *« gèle le processus par intermittence pour
//! laisser tourner les autres »* (Microsoft, *Residency*).
//!
//! # La règle, et elle ne choisit aucun nombre
//!
//! Toutes les photos à l'écran perdent **le même nombre de crans** — un cran divise chaque
//! côté par deux, donc la place par quatre — et ce nombre est le plus petit qui fasse tenir ce
//! qu'elles demandent dans ce que le budget leur laisse. C'est la pixelisation assumée de la
//! charte, pilotée par le budget ; répartie sur toutes, elle est la plus petite possible pour
//! chacune. Les cartes de texte n'y entrent pas : un texte flou se lit mal, une photo réduite
//! d'un cran ne se voit presque pas.
//!
//! Et si aucun cran ne suffit — même réduites à un pixel, les photos ne tiennent pas, parce
//! que la carte est prise —, l'image se compose sur le processeur : *« se mettre là où il y a
//! de la place, pour surtout jamais gêner l'utilisateur »*.

use super::super::magasin::Magasin;
use super::super::{Cadrage, Renderer};
use glucose_core::quadtree::Visibles;
use glucose_core::store::Store;
use glucose_core::types::{BoardImage, Viewport};

/// **Ce que la carte laisse aux photos, et ce qu'on en a décidé.**
#[derive(Debug, Default)]
pub struct EtatDeLaCarte {
    /// Ce que les photos à l'écran peuvent occuper, dit par la présentation ; `None` quand
    /// la plateforme ne dit pas de budget.
    pub part_des_photos: Option<u64>,
    /// Le cran de cette image : zéro tant que tout tient.
    pub cran: u32,
    /// Le plus grand cran de la session.
    pub cran_pire: u32,
    /// Aucun cran ne suffit : l'image se compose sur le processeur.
    pub debordee: bool,
    /// Combien d'images l'ont été.
    pub images_debordees: u64,
    /// **Le plus grand côté d'une texture que la carte accepte** (PLAFOND-1), dit par la
    /// présentation ; `None` sans carte. Souvent 4 096 ou 8 192 sur un téléphone ou une vieille
    /// tablette, bien moins qu'une grande photo : une photo n'y demande jamais plus.
    pub plafond_des_textures: Option<u32>,
    /// **Le lot que la carte tient** (LOT-1), dit par la présentation avant chaque image, comme la
    /// part et le plafond ; `None` sans carte, et dans tout banc qui ne le demande pas.
    pub lot_de_la_carte: Option<u64>,
    /// **Les noms que la carte a posés à l'image d'avant** (🐞 84), dits par la présentation ;
    /// `None` sans carte : rien ne tient alors la place d'une texture, il n'en manque jamais.
    pub noms_poses: Option<std::collections::HashSet<u64>>,
    /// **La part où ce cran reste le bon** : il tient dans le premier nombre, et le cran d'avant
    /// ne tiendrait pas dans moins que le second (LOT-1).
    pub part_valable: (u64, u64),
}

/// Au-delà, toute pyramide est à son dernier niveau : une image large de 2³² pixels — la plus
/// grande qu'un `u32` décrive — en a trente-trois.
const CRAN_MAX: u32 = 32;

/// **Le plus petit cran qui fait tenir la demande dans la part**, ou `None` si aucun.
///
/// `demande` décroît avec le cran (chaque cran divise la place par quatre, jusqu'au pixel) :
/// le premier qui tient est donc le bon, et on s'arrête dès qu'on l'a.
pub(crate) fn cran_qui_tient(part: u64, mut demande: impl FnMut(u32) -> u64) -> Option<u32> {
    (0..=CRAN_MAX).find(|&c| demande(c) <= part)
}

/// Sur quelle largeur la **source entière** d'une photo se pose à cette vue — ce qu'un
/// recadrage rend plus grand que la boîte (RECADRAGE-1). C'est elle qui choisit le niveau.
pub(super) fn largeur_source(img: &BoardImage, vp: &Viewport) -> f64 {
    let boite = (0.0, 0.0, img.width * vp.scale, img.height * vp.scale);
    img.crop.source_pour(boite).2
}

/// **Ce que les photos visibles demandent à la carte** au cran `cran`, en octets : pour
/// chacune que le magasin tient, le niveau qui couvre sa largeur divisée par `2^cran`.
pub(super) fn demande_des_photos(
    magasin: &Magasin,
    board: Option<&glucose_core::types::Board>,
    (vp, rangs, plafond): (&Viewport, &[u32], Option<u32>),
    cran: u32,
) -> u64 {
    let Some(board) = board else {
        return 0;
    };
    let diviseur = 2f64.powi(cran as i32);
    Visibles::nouvelles(rangs, board)
        .images()
        .filter_map(|img| {
            let pyramide = &magasin.cache.get(img.src.as_deref()?)?.pyramide;
            let facteur = pyramide.facteur_pour((largeur_source(img, vp) / diviseur) as f32);
            // Ce que la carte recevra vraiment : jamais plus que son plafond (PLAFOND-1).
            let (l, h) = pyramide.dimensions(pyramide.tenir_dans(facteur, plafond));
            // Sa cellule comprise (ATLAS-1) : réduite, une photo ne devient pas gratuite.
            Some(crate::present::scene_gpu::octets_d_une_texture(l, h))
        })
        .sum()
}

impl EtatDeLaCarte {
    /// **Décide le cran de cette image**, sur la vue qu'elle montre.
    ///
    /// Sur l'état et le magasin seulement, et non sur tout le renderer : la passe qui
    /// l'appelle tient déjà l'index en lecture.
    pub(super) fn juger(
        &mut self,
        magasin: &Magasin,
        board: Option<&glucose_core::types::Board>,
        (vp, rangs): (&Viewport, &[u32]),
    ) {
        let plafond = self.plafond_des_textures;
        let (mut tenue, mut d_avant) = (0, u64::MAX);
        let verdict = match self.part_des_photos {
            None => Some(0),
            Some(part) => cran_qui_tient(part, |c| {
                d_avant = if c == 0 { u64::MAX } else { tenue };
                tenue = demande_des_photos(magasin, board, (vp, rangs, plafond), c);
                tenue
            }),
        };
        self.part_valable = (tenue, d_avant);
        self.cran = verdict.unwrap_or(CRAN_MAX);
        self.cran_pire = self.cran_pire.max(self.cran);
        self.debordee = verdict.is_none();
        self.images_debordees += u64::from(self.debordee);
    }
}

impl Renderer {
    /// **Rejuge depuis la voie du processeur** : cadrer la vue, puis juger — ce qui dira
    /// quand la carte peut reprendre les photos.
    pub fn rejuger_la_carte(&mut self, store: &Store, taille: (u32, u32), header_h: f32) {
        let (vp, rangs, _) = self.cadrer(store, taille, header_h, Cadrage::plein());
        self.carte
            .juger(&self.magasin, store.active_board(), (&vp, &rangs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::magasin::Entree;
    use crate::renderer::photo::Pyramide;

    /// **Le plus petit cran qui tient**, et rien de plus : chaque cran divise la demande par
    /// quatre, et la part décide où l'on s'arrête.
    #[test]
    fn test_le_cran_est_le_plus_petit_qui_tient() {
        let demande = |c: u32| 1_000_000u64.checked_shr(2 * c).unwrap_or(0);
        assert_eq!(
            cran_qui_tient(u64::MAX, demande),
            Some(0),
            "tout tient : aucun cran"
        );
        assert_eq!(
            cran_qui_tient(1_000_000, demande),
            Some(0),
            "juste ce qu'il faut"
        );
        assert_eq!(cran_qui_tient(999_999, demande), Some(1));
        assert_eq!(cran_qui_tient(62_500, demande), Some(2));
        assert_eq!(cran_qui_tient(62_499, demande), Some(3));
    }

    /// **Ce qui ne tient à aucun cran le dit** — les photos réduites au pixel pèsent encore.
    #[test]
    fn test_ce_qui_ne_tient_a_aucun_cran_deborde() {
        // Au trente-deuxième cran, décaler un entier de 64 bits de 64 déborde : l'épreuve
        // paniquait là, en profil de test, depuis qu'elle existe. Au-delà du pixel, la
        // réduction ne pèse plus rien.
        let demande = |c: u32| 4 + 1_000_000u64.checked_shr(2 * c).unwrap_or(0);
        assert_eq!(cran_qui_tient(3, demande), None);
        assert_eq!(cran_qui_tient(4, demande), Some(10));
    }

    /// **La demande d'une photo vue à 60 pixels, cran après cran** : le niveau qui la couvre,
    /// puis sa moitié, puis son quart — lus sur la vraie pyramide, par la vraie vue.
    #[test]
    fn test_la_demande_suit_le_niveau_de_chaque_photo() {
        let mut store = Store::new("cran");
        let board = store.project.active_board_id.clone();
        let mut img = BoardImage::new("p", 0.0, 0.0, 60.0, 60.0);
        img.src = Some("p.png".into());
        store.add_image(&board, img);
        let mut magasin = Magasin::nouveau();
        let pixmap = tiny_skia::Pixmap::new(512, 512).expect("une image");
        magasin.cache.insert(
            "p.png".into(),
            Entree::pour_test(Pyramide::nouvelle(pixmap)),
        );
        let vp = Viewport::default();
        let demande = |c| demande_des_photos(&magasin, store.active_board(), (&vp, &[0], None), c);
        assert_eq!(demande(0), 64 * 64 * 4, "soixante pixels : le niveau de 64");
        assert_eq!(demande(1), 32 * 32 * 4, "un cran : le niveau de 32");
        assert_eq!(demande(2), 16 * 16 * 4);
    }

    /// **La demande compte la cellule de chaque photo** (ATLAS-1) : une photo deux fois plus large
    /// que haute occupe un carré dans sa page, et le cran doit le savoir pour ne pas croire qu'elle
    /// tient quand la carte, elle, est pleine.
    #[test]
    fn test_atlas_1_la_demande_compte_la_cellule() {
        let mut store = Store::new("cellule");
        let board = store.project.active_board_id.clone();
        let mut img = BoardImage::new("p", 0.0, 0.0, 60.0, 30.0);
        img.src = Some("p.png".into());
        store.add_image(&board, img);
        let mut magasin = Magasin::nouveau();
        let pixmap = tiny_skia::Pixmap::new(512, 256).expect("une image");
        magasin.cache.insert(
            "p.png".into(),
            Entree::pour_test(Pyramide::nouvelle(pixmap)),
        );
        let vp = Viewport::default();
        let demande = demande_des_photos(&magasin, store.active_board(), (&vp, &[0], None), 0);
        assert_eq!(
            demande,
            64 * 64 * 4,
            "le niveau fait 64 sur 32 : sa cellule, 64 sur 64"
        );
    }

    /// **La demande compte ce que la carte recevra vraiment** (PLAFOND-1) : un plafond de 32
    /// ramène le niveau de 64 à celui de 32 — sans quoi le cran se jugerait sur des octets que
    /// la carte ne recevra jamais, et pixeliserait pour rien.
    #[test]
    fn test_plafond_1_la_demande_compte_ce_que_la_carte_recevra() {
        let mut store = Store::new("plafond");
        let board = store.project.active_board_id.clone();
        let mut img = BoardImage::new("p", 30.0, 30.0, 60.0, 60.0);
        img.src = Some("p.png".into());
        store.add_image(&board, img);
        let mut magasin = Magasin::nouveau();
        let pixmap = tiny_skia::Pixmap::new(512, 512).expect("une image");
        magasin.cache.insert(
            "p.png".into(),
            Entree::pour_test(Pyramide::nouvelle(pixmap)),
        );
        let vp = Viewport::default();
        let demande =
            |plafond| demande_des_photos(&magasin, store.active_board(), (&vp, &[0], plafond), 0);
        assert_eq!(demande(None), 64 * 64 * 4);
        assert_eq!(demande(Some(32)), 32 * 32 * 4);
    }
}
