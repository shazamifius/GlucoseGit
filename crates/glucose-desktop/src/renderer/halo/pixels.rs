//! **La boucle chaude d'une lueur** : composer un niveau sur un pixel, arrondir un niveau,
//! peindre une demi-ligne par segments de niveau constant. Tout ce qui touche un pixel un à
//! un, et rien d'autre — séparé de [`super`] le jour où l'arrondi est sorti de la boucle
//! (fiche 282 : 13 ns par pixel, puis 2,2).

/// Divise par 255 avec arrondi au plus proche, sans division entière.
///
/// Exact pour tout produit de deux octets : c'est l'identité `(x + 128 + (x + 128) / 256) / 256`
/// qu'utilisent les compositeurs 8 bits pour rester au niveau près de `x / 255.0`.
///
/// **Ne sert plus qu'a prouver [`div255_swar`]**, qui fait la meme chose sur deux canaux a la
/// fois. C'est la garantie du projet : deux voies d'une meme operation rendent les memes bits,
/// et celle qu'on garde est celle qui se lit.
#[cfg(test)]
pub(super) fn div255(value: u32) -> u32 {
    let biased = value + 128;
    (biased + (biased >> 8)) >> 8
}

/// Terme source d'un niveau d'opacité : la couleur de la lueur déjà multipliée par lui.
///
/// La lueur ne prend que [`super::HALO_ALPHA`] niveaux distincts une fois écrite sur huit bits,
/// donc tous se précalculent en une fois, et la boucle chaude se réduit à une indexation.
#[derive(Clone, Copy)]
pub(super) struct LevelSource {
    /// Canaux 0 et 2, chacun multiplie par `alpha`, loges dans deux champs de seize bits.
    paires: u32,
    /// Canaux 1 et 3, de meme.
    impaires: u32,
    /// `255 - alpha`, le poids qui reste à la destination.
    inv_alpha: u32,
}

impl LevelSource {
    pub(super) fn new((r, g, b): (u8, u8, u8), alpha: u8) -> Self {
        let poids = u32::from(alpha);
        Self {
            // Les canaux 0 et 2 dans un champ, les canaux 1 et 3 dans l'autre : chacun
            // occupe seize bits, ce qui laisse exactement la place au produit d'un octet par
            // un poids de huit bits.
            paires: (u32::from(r) * poids) | ((u32::from(b) * poids) << 16),
            impaires: (u32::from(g) * poids) | ((255 * poids) << 16),
            inv_alpha: 255 - poids,
        }
    }
}

/// Un canal sur deux, chacun loge dans seize bits.
const UN_CANAL_SUR_DEUX: u32 = 0x00FF_00FF;

/// Divise par 255 avec arrondi au plus proche, **deux canaux a la fois**.
///
/// La meme identite que [`div255`], appliquee aux deux champs d'un mot. Le decalage ferait
/// deborder le canal haut sur le bas, d'ou le masque : sans lui, le vert emprunterait a
/// l'alpha, ce qui ne se verrait qu'aux teintes extremes.
pub(super) fn div255_swar(x: u32) -> u32 {
    let biaise = x + 0x0080_0080;
    ((biaise + ((biaise >> 8) & UN_CANAL_SUR_DEUX)) >> 8) & UN_CANAL_SUR_DEUX
}

/// Compose une couleur d'opacité constante sur un pixel (boucle chaude de la lueur).
///
/// La composition « source-over » prémultipliée s'écrit `(c * a + d * (255 - a)) / 255`
/// pour chaque canal. L'écrire ainsi — plutôt qu'en prémultipliant d'abord la source —
/// n'arrondit **qu'une fois**, comme le fait le pipeline flottant de tiny-skia.
pub(super) fn blend_pixel(pixel: &mut [u8; 4], source: LevelSource) {
    let d = u32::from_ne_bytes(*pixel);
    let inv = source.inv_alpha;
    // `c x a + d x (255 - a)` vaut au plus `255 x 255 = 65 025` : chaque canal reste donc
    // dans ses seize bits, et les deux ne peuvent pas deborder l'un sur l'autre. C'est ce qui
    // permet de traiter quatre canaux en deux multiplications au lieu de huit -- sans une
    // seule instruction qui depende de la machine, donc aussi vite sur un telephone de 2013.
    let paires = div255_swar((d & UN_CANAL_SUR_DEUX) * inv + source.paires);
    let impaires = div255_swar(((d >> 8) & UN_CANAL_SUR_DEUX) * inv + source.impaires);
    // `r`, `g` et `b` restent ≤ `a` : la source est valide (canal ≤ 255) et la destination
    // l'est aussi (canal ≤ alpha). Le premultiplie reste donc valide sans avoir a le verifier.
    *pixel = (paires | (impaires << 8)).to_ne_bytes();
}

/// De quel cote de la lueur on se trouve, donc dans quel sens son niveau varie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sens {
    Montant,
    Descendant,
}

/// L'indice du maximum du profil : la frontiere entre sa montee et sa descente.
///
/// Sur le plateau, toutes les valeurs se valent et n'importe laquelle convient -- les deux
/// moities restent monotones au sens large, ce qui suffit a la recherche par dichotomie.
pub(super) fn index_du_sommet(colonnes: &[f32]) -> usize {
    colonnes
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map_or(0, |(i, _)| i)
}

/// **`x.round()` pour un niveau de lueur**, sans appel de bibliothèque : `round` n'a pas
/// d'instruction sur un x86-64 sans SSE4.1 (la cible de base, qui n'exclut aucune machine),
/// et la boucle chaude l'appelait à chaque pixel. La troncature en a une ; le reste
/// `x − tronqué` est exact pour `0 ≤ x < 2²³`, donc la comparaison à `½` aussi. Un `x`
/// négatif rend 0, comme `round` converti en `usize`.
pub(super) fn arrondi_positif(x: f32) -> usize {
    let tronque = x as usize;
    tronque + usize::from(x - tronque as f32 >= 0.5)
}

/// Peint une moitie de ligne **par segments de niveau constant**.
///
/// # Pourquoi des segments, et non un calcul par pixel
///
/// `niveau(x) = arrondi(poids x profil(x))` ne prend que `alpha + 1` valeurs distinctes, et le
/// profil est monotone de chaque cote du sommet. Les pixels de meme niveau sont donc
/// **contigus**, et chercher leurs frontieres par dichotomie coute quelques centaines
/// d'evaluations par ligne la ou le calcul direct en demandait plusieurs milliers.
///
/// La mesure le reclamait sans ambiguite : sur un ecran de 2560 x 1440, le melange coutait
/// 3,5 ms quand le seul calcul du niveau en coutait 12,7. Le remede n'etait pas d'ecrire moins
/// de pixels, mais d'en calculer moins -- et j'avais commence par l'autre.
///
/// Le resultat est le meme, pixel pour pixel : chacun recoit le niveau de sa colonne, obtenu
/// une fois pour tout son segment au lieu d'etre recalcule.
///
/// # Pourquoi la frontiere se cherche pas a pas, et plus par dichotomie (fiche 282)
///
/// Ce qui coutait, c'etait l'**arrondi**, pas la multiplication : sans SSE4.1, `round` est un
/// appel de bibliotheque. La dichotomie en faisait une dizaine par segment, et une petite lueur
/// (zoom arriere : 2 000 cartes de 60 pixels) a des segments d'un ou deux pixels — elle payait
/// plusieurs arrondis par pixel : 13 ns par pixel peint, 25 ms par image au pilote. Un niveau
/// se lit une fois par segment ; sa fin, en comparant le produit au seuil `k ± ½`, qui dit la
/// meme chose que l'arrondi sans le calculer. Pas a pas plutot que par dichotomie : une
/// comparaison coute moins que le melange du pixel qu'elle precede. 2,2 ns par pixel sur la
/// meme scene, 0,8 sur de grandes lueurs (le melange seul).
pub(super) fn peindre_par_segments(
    ligne: &mut [[u8; 4]],
    poids: f32,
    colonnes: &[f32],
    levels: &[LevelSource],
    sens: Sens,
) {
    let dernier = levels.len() - 1;
    let niveau = |c: f32| arrondi_positif(poids * c).min(dernier);
    let n = ligne.len();
    let mut i = 0;
    while i < n {
        let k = niveau(colonnes[i]);
        // La frontière du segment : le premier pixel dont le niveau sort de `k`, du côté où le
        // profil va. `round(x) ≤ k` vaut exactement `x < k + ½` (et `≥ k`, `x ≥ k − ½`) : le
        // même produit comparé à un seuil exact, sans un arrondi par pixel.
        let mut j = i + 1;
        match sens {
            Sens::Montant if k < dernier => {
                let seuil = k as f32 + 0.5;
                while j < n && poids * colonnes[j] < seuil {
                    j += 1;
                }
            }
            Sens::Descendant if k > 0 => {
                let seuil = k as f32 - 0.5;
                while j < n && poids * colonnes[j] >= seuil {
                    j += 1;
                }
            }
            _ => j = n,
        }
        if k > 0 {
            for pixel in &mut ligne[i..j] {
                blend_pixel(pixel, levels[k]);
            }
        }
        i = j;
    }
}
