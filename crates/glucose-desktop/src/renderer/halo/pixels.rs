//! **La boucle chaude d'une lueur** : arrondir un niveau, composer une rangée. Tout ce qui
//! touche un pixel un à un, et rien d'autre — séparé de [`super`] le jour où l'arrondi est sorti
//! de la boucle (fiche 282 : 13 ns par pixel, puis 2,2 ; fiche 283 : la rangée sans segments,
//! sur plusieurs pixels à la fois).

/// Divise par 255 avec arrondi au plus proche, sans division entière.
///
/// Exact pour tout produit de deux octets : c'est l'identité `(x + 128 + (x + 128) / 256) / 256`
/// qu'utilisent les compositeurs 8 bits pour rester au niveau près de `x / 255.0`.
///
/// **Ne sert plus qu'à prouver [`blend_pixel`]**, qui l'écrit en seize bits : la loi à la lettre,
/// en trente-deux, contre la voie qu'on garde.
#[cfg(test)]
pub(super) fn div255(value: u32) -> u32 {
    let biased = value + 128;
    (biased + (biased >> 8)) >> 8
}

/// Terme source d'un niveau d'opacité : la couleur de la lueur déjà multipliée par lui.
///
/// **La loi à la lettre, pour les épreuves** : la peinture n'en sert plus depuis que la frange se
/// peint comme la rangée (fiche 283) ; les épreuves opposent [`blend_pixel`] à ce qu'elle fait.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(super) struct LevelSource {
    /// Chaque canal de la teinte multiplié par `alpha` (l'alpha par 255) : au plus `255 × 255`.
    canaux: [u16; 4],
    /// `255 - alpha`, le poids qui reste à la destination.
    reste: u16,
}

#[cfg(test)]
impl LevelSource {
    pub(super) fn new((r, g, b): (u8, u8, u8), alpha: u8) -> Self {
        let poids = u16::from(alpha);
        Self {
            canaux: [r, g, b, 255].map(|c| u16::from(c) * poids),
            reste: 255 - poids,
        }
    }
}

/// Compose une couleur d'opacité constante sur un pixel : la loi à la lettre, un pixel à la fois.
///
/// La composition « source-over » prémultipliée s'écrit `(c * a + d * (255 - a)) / 255`
/// pour chaque canal. L'écrire ainsi — plutôt qu'en prémultipliant d'abord la source —
/// n'arrondit **qu'une fois**, comme le fait le pipeline flottant de tiny-skia.
#[cfg(test)]
pub(super) fn blend_pixel(pixel: &mut [u8; 4], source: LevelSource) {
    for (octet, c) in pixel.iter_mut().zip(source.canaux) {
        // `c x a + d x (255 - a)` vaut au plus `255 x 255 = 65 025`, et la division par 255 qui
        // suit (`x + 128`, puis `+ (x + 128) / 256`) au plus 65 407 : tout tient en seize bits.
        let biaise = u16::from(*octet) * source.reste + c + 128;
        // `r`, `g` et `b` restent ≤ `a` : la source est valide (canal ≤ 255) et la destination
        // l'est aussi (canal ≤ alpha). Le prémultiplié reste donc valide sans avoir à le vérifier.
        *octet = ((biaise + (biaise >> 8)) >> 8) as u8;
    }
}

/// **`x.round()` pour un niveau de lueur**, sans appel de bibliothèque : `round` n'a pas
/// d'instruction sur un x86-64 sans SSE4.1 (la cible de base, qui n'exclut aucune machine),
/// et la boucle chaude l'appelait à chaque pixel. La troncature en a une ; le reste
/// `x − tronqué` est exact pour `0 ≤ x < 2²³`, donc la comparaison à `½` aussi. Un `x`
/// négatif rend 0, comme `round` converti en `usize`. **La loi à la lettre** : la peinture prend
/// [`niveau`], qui la rend au bit près sans conversion ; les épreuves l'y opposent.
#[cfg(test)]
pub(super) fn arrondi_positif(x: f32) -> usize {
    let tronque = x as usize;
    tronque + usize::from(x - tronque as f32 >= 0.5)
}

/// Les pixels d'une rangée qu'on traite ensemble : de quoi remplir les registres, assez peu pour
/// rester dans la pile.
const MORCEAU: usize = 64;

/// Les pixels que [`composer_a_plat`] compose ensemble : quatre registres de huit canaux. Son
/// tampon se remet à zéro à chaque appel — pour les quelques pixels qu'SSE2 lui laisse, 512 octets
/// à effacer coûtaient un quart du banc des lueurs.
const PAQUET: usize = 16;

/// La teinte d'une lueur, ses quatre canaux `[r, g, b, 255]` répétés sur un paquet de pixels : le
/// canal de chaque octet, que [`composer_a_plat`] lit en même temps que l'octet.
pub(super) struct Teinte([u16; 4 * PAQUET]);

impl Teinte {
    pub(super) fn de((r, g, b): (u8, u8, u8)) -> Self {
        let canaux = [r, g, b, 255].map(u16::from);
        Self(std::array::from_fn(|j| canaux[j % 4]))
    }

    /// Les quatre canaux, chacun dans seize bits d'un mot : la forme que lisent SSE2 et les mots.
    fn en_mot(&self) -> u64 {
        self.0[..4]
            .iter()
            .rev()
            .fold(0, |mot, &c| mot << 16 | u64::from(c))
    }
}

/// `2²³` : ajouté à un flottant positif plus petit que lui, il en efface la partie fractionnaire —
/// arrondie au plus proche —, et l'entier se lit dans les bits de poids faible de la somme.
const DEUX_23: f32 = 8_388_608.0;

/// **`arrondi_positif(x).min(plafond)`, au bit près, sans conversion ni appel** (fiche 283).
///
/// Borné d'abord : l'arrondi d'un entier est lui-même, donc borner avant ou après rend le même
/// nombre ; et des comparaisons qui rendent 0 pour un `NaN`, comme `arrondi_positif`. Puis
/// `x + 2²³` (exact pour `0 ≤ x ≤ 255`, arrondi au plus proche, une égalité au pair) : ses bits de
/// poids faible sont l'entier. La loi, elle, va au-dessus sur une égalité : `x − arrondi = ½` le
/// rattrape, et cette différence est exacte. Vérifié une fois sur chaque flottant de `[0, 256)`
/// (fiche 283), et par `test_le_niveau_sans_conversion_est_celui_de_la_loi`.
///
/// Rien ici ne saute ni ne convertit : le compilateur en fait quatre à la fois en SSE2, ce que
/// `x as usize` (une conversion saturante) lui interdisait.
#[inline]
pub(super) fn niveau(x: f32, plafond: f32) -> u16 {
    let x = if x > plafond { plafond } else { x };
    let x = if x >= 0.0 { x } else { 0.0 };
    let y = x + DEUX_23;
    let au_pair = y.to_bits() - DEUX_23.to_bits();
    (au_pair + u32::from(x - (y - DEUX_23) == 0.5)) as u16
}

/// **Peint une rangée de lueur** : à chaque pixel, le niveau `arrondi(poids × colonne)` borné à
/// `plafond`, composé de la teinte — `(c × n + d × (255 − n)) / 255` par canal, arrondi au plus
/// proche (fiche 283).
///
/// # Pourquoi plus de segments
///
/// La fiche 282 cherchait les suites de pixels de même niveau, pour n'arrondir qu'une fois par
/// suite. Vue de loin, une lueur change de niveau à chaque pixel : chaque suite n'en faisait qu'un,
/// et la chercher coûtait plus que de peindre (2 ns par pixel). Ici rien ne dépend du pixel voisin
/// ni ne saute : les niveaux d'un morceau de rangée se calculent quatre par quatre, puis se
/// composent quatre pixels par registre SSE2 — la cible de base d'un x86-64, donc sur toute
/// machine de ce genre —, ou à plat ailleurs, que le compilateur vectorise. Un niveau nul compose à
/// l'identique (`(255·d + 128 + …) / 256` rend `d`) : aucun test.
pub(super) fn peindre_la_rangee(
    ligne: &mut [[u8; 4]],
    poids: f32,
    colonnes: &[f32],
    pinceau: (&Teinte, u8),
) {
    peindre(ligne, poids, [colonnes], pinceau);
}

/// **Peint la frange d'une lueur** (LUEUR-1) : comme [`peindre_la_rangee`], le niveau de chaque
/// pixel multiplié encore par `reste`, ce que la carte laisse de lui — `(poids × colonne) × reste`,
/// dans cet ordre, la loi de la frange au bit près.
pub(super) fn peindre_la_frange(
    ligne: &mut [[u8; 4]],
    poids: f32,
    (colonnes, restes): (&[f32], &[f32]),
    pinceau: (&Teinte, u8),
) {
    peindre(ligne, poids, [colonnes, restes], pinceau);
}

/// Le niveau de chaque pixel est `poids`, multiplié tour à tour par chacun de ses `facteurs` :
/// la rangée en a un (la colonne), la frange deux (la colonne, puis ce que la carte laisse).
fn peindre<const K: usize>(
    ligne: &mut [[u8; 4]],
    poids: f32,
    facteurs: [&[f32]; K],
    (teinte, plafond): (&Teinte, u8),
) {
    let plafond = f32::from(plafond);
    let mut niveaux = [0u16; MORCEAU];
    for (i, pixels) in ligne.chunks_mut(MORCEAU).enumerate() {
        let facteurs = facteurs.map(|f| &f[i * MORCEAU..][..pixels.len()]);
        let niveaux = &mut niveaux[..pixels.len()];
        for (j, n) in niveaux.iter_mut().enumerate() {
            *n = niveau(facteurs.iter().fold(poids, |p, f| p * f[j]), plafond);
        }
        composer(pixels, niveaux, teinte);
    }
}

/// Compose chaque pixel à son niveau : par registres SSE2 sur un x86-64, à plat ailleurs.
///
/// Toujours incorporée à son appelant : appelée pour chaque morceau de rangée et de frange, elle
/// coûtait 13 % des lueurs au pilote en restant une fonction à part (fiche 283).
#[inline(always)]
fn composer(pixels: &mut [[u8; 4]], niveaux: &[u16], teinte: &Teinte) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY : SSE2 fait partie de l'architecture x86-64 elle-même — toute machine qui exécute ce
    // code l'a. La fonction ne touche la mémoire que par des tranches.
    unsafe {
        composer_en_sse2(pixels, niveaux, teinte);
    }
    #[cfg(not(target_arch = "x86_64"))]
    composer_en_mots(pixels, niveaux, teinte);
}

/// **Un pixel par mot de 64 bits** : ses quatre canaux étalés sur seize bits chacun, composés
/// ensemble — la voie de toute machine hors x86-64 (Mac à puce Apple, téléphone), et une référence
/// de [`composer_en_sse2`].
///
/// **Pourquoi pas la boucle plate** (🐞 62, fiche 291) : f5fe9a93 l'avait remplacée par
/// [`composer_a_plat`], « que le compilateur vectorise » ; mesurée sur le Mac à puce, le Linux ARM,
/// le Mac Intel et le Linux x64 de GitHub, elle ne l'est pas — 8,4 à 9,1 ns par pixel contre 1,9
/// pour les mots (Mac à puce), 4 à 5 fois plus lent partout — et la lueur plein écran y passait de
/// 18 à 49 ms. Deux autres écritures sans branche (un tableau de quatre canaux par pixel) font
/// 4,3 à 4,6 ns : aucune ne bat les mots. Le banc : `variantes_tests`.
///
/// `c × n + d × (255 − n)` vaut au plus `255 × 255 = 65 025` par canal, et la division par 255 qui
/// suit (`+ 128`, puis `+ x / 256`) au plus 65 407 : aucun canal ne déborde sur son voisin.
#[cfg(any(test, not(target_arch = "x86_64")))]
pub(super) fn composer_en_mots(pixels: &mut [[u8; 4]], niveaux: &[u16], teinte: &Teinte) {
    const PAR_CANAL: u64 = 0x00FF_00FF_00FF_00FF;
    let teinte = teinte.en_mot();
    for (pixel, &n) in pixels.iter_mut().zip(niveaux) {
        let d = u64::from(u32::from_le_bytes(*pixel));
        let d = (d | d << 16) & 0x0000_FFFF_0000_FFFF;
        let d = (d | d << 8) & PAR_CANAL;
        let n = u64::from(n);
        let biaise = d * (255 - n) + teinte * n + 0x0080_0080_0080_0080;
        let c = ((biaise + ((biaise >> 8) & PAR_CANAL)) >> 8) & PAR_CANAL;
        let c = (c | c >> 8) & 0x0000_FFFF_0000_FFFF;
        *pixel = ((c | c >> 16) as u32).to_le_bytes();
    }
}

/// **La loi d'un canal**, en seize bits : `(d × reste + cn + 128) / 255` arrondi au plus proche,
/// où `cn` est le canal de la teinte déjà multiplié par le niveau et `reste` vaut `255 − niveau`.
/// `c × n + d × (255 − n)` vaut au plus `255 × 255 = 65 025`, et la division par 255 qui suit
/// (`+ 128`, puis `+ x / 256`) au plus 65 407 : tout tient en seize bits.
#[cfg(any(test, target_arch = "x86_64"))]
#[inline(always)]
fn melanger(d: u8, cn: u16, reste: u16) -> u8 {
    let biaise = u16::from(d) * reste + cn + 128;
    ((biaise + (biaise >> 8)) >> 8) as u8
}

/// **À plat, octet par octet — la référence lente, plus la voie d'aucune machine** (🐞 62) : le niveau de chaque pixel répété sur ses quatre octets, puis une
/// seule boucle sur trois suites de même longueur — les octets, leurs niveaux, le canal de la
/// teinte qui est le leur. Rien qui dépende du voisin ni ne saute : le compilateur en fait des
/// registres entiers sur toute machine (NEON sur un Mac ou un téléphone, `mul`/`mla` sur huit
/// canaux de seize bits) — ce que le compilateur ne fait pas : voir [`composer_en_mots`]. Reste la
/// référence de [`composer_en_sse2`] (fiche 283).
#[cfg(test)]
pub(super) fn composer_a_plat(pixels: &mut [[u8; 4]], niveaux: &[u16], Teinte(motif): &Teinte) {
    let mut par_octet = [[0u16; 4]; PAQUET];
    for (pixels, niveaux) in pixels.chunks_mut(PAQUET).zip(niveaux.chunks(PAQUET)) {
        for (e, &n) in par_octet.iter_mut().zip(niveaux) {
            *e = [n; 4];
        }
        let octets = pixels.as_flattened_mut();
        for ((octet, &n), &c) in octets.iter_mut().zip(par_octet.as_flattened()).zip(motif) {
            *octet = melanger(*octet, c * n, 255 - n);
        }
    }
}

/// **Quatre pixels par registre SSE2** : la même loi que [`composer_a_plat`], canal pour canal.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
#[inline]
pub(super) fn composer_en_sse2(pixels: &mut [[u8; 4]], niveaux: &[u16], teinte: &Teinte) {
    use std::arch::x86_64::{
        __m128i, _mm_add_epi16, _mm_cvtsi128_si64, _mm_cvtsi64_si128, _mm_mullo_epi16,
        _mm_packus_epi16, _mm_set1_epi16, _mm_set1_epi64x, _mm_set_epi64x, _mm_setzero_si128,
        _mm_srli_epi16, _mm_sub_epi16, _mm_unpackhi_epi32, _mm_unpackhi_epi64, _mm_unpackhi_epi8,
        _mm_unpacklo_epi16, _mm_unpacklo_epi32, _mm_unpacklo_epi8,
    };
    let source = _mm_set1_epi64x(teinte.en_mot() as i64);
    let (blanc, biais, zero) = (
        _mm_set1_epi16(255),
        _mm_set1_epi16(128),
        _mm_setzero_si128(),
    );
    let composer = |d: __m128i, n: __m128i| {
        let reste = _mm_mullo_epi16(d, _mm_sub_epi16(blanc, n));
        let x = _mm_add_epi16(_mm_add_epi16(reste, _mm_mullo_epi16(source, n)), biais);
        _mm_srli_epi16(_mm_add_epi16(x, _mm_srli_epi16(x, 8)), 8)
    };
    let quatre = |q: &mut [[u8; 4]; 4], n: &[u16; 4]| {
        let mut octets = [0u8; 16];
        octets.copy_from_slice(q.as_flattened());
        let octets = u128::from_le_bytes(octets);
        let d = _mm_set_epi64x((octets >> 64) as i64, octets as i64);
        // `[n0, n1, n2, n3]`, puis chaque niveau sur les quatre canaux de son pixel.
        let n = n
            .iter()
            .rev()
            .fold(0u64, |mot, &k| mot << 16 | u64::from(k));
        let n = _mm_cvtsi64_si128(n as i64);
        let n = _mm_unpacklo_epi16(n, n);
        let bas = composer(_mm_unpacklo_epi8(d, zero), _mm_unpacklo_epi32(n, n));
        let haut = composer(_mm_unpackhi_epi8(d, zero), _mm_unpackhi_epi32(n, n));
        let r = _mm_packus_epi16(bas, haut);
        let lo = _mm_cvtsi128_si64(r) as u64;
        let hi = _mm_cvtsi128_si64(_mm_unpackhi_epi64(r, r)) as u64;
        let r = u128::from(hi) << 64 | u128::from(lo);
        q.as_flattened_mut().copy_from_slice(&r.to_le_bytes());
    };
    let (quatres, reste) = pixels.as_chunks_mut::<4>();
    let (niveaux4, niveaux_du_reste) = niveaux.split_at(4 * quatres.len());
    for (q, n) in quatres.iter_mut().zip(niveaux4.as_chunks::<4>().0) {
        quatre(q, n);
    }
    // Ce qui ne remplit pas un registre : la loi canal par canal.
    for (pixel, &n) in reste.iter_mut().zip(niveaux_du_reste) {
        for (octet, &c) in pixel.iter_mut().zip(&teinte.0[..4]) {
            *octet = melanger(*octet, c * n, 255 - n);
        }
    }
}
