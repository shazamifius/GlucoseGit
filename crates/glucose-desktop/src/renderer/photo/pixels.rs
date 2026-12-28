//! **Les pixels d'une pyramide** : la prémultiplication, et la réduction par deux.
//!
//! # MOYENNE-1 — chaque pixel d'un niveau est la moyenne de ce qu'il couvre
//!
//! Un pixel du rang `k` couvre un bloc de `2^k × 2^k` pixels natifs — moins, au bord droit et
//! au bord bas, quand un côté n'est pas une puissance de deux. La réduction moyennait ses
//! quatre pixels sources **à poids égaux**, et tronquait :
//!
//! * un bloc du bord, plus petit, pesait autant qu'un bloc entier. Au premier étage, cela ne
//!   change rien ; aux derniers, c'est grave — une image de trois pixels de large réduite à
//!   deux puis à un donnait au tiers droit la moitié du poids ;
//! * chaque étage arrondissait vers le bas : l'image s'assombrissait d'environ 0,4 unité par
//!   étage, cinq au sommet d'une photo.
//!
//! Chaque source pèse désormais **la surface native qu'elle couvre**, et la moyenne s'arrondit
//! au plus proche. Un pixel d'un niveau est alors la moyenne exacte de son bloc natif, à un
//! arrondi par étage près — et le sommet, le niveau d'un seul pixel, **est la couleur moyenne
//! de l'image**, que le tri par couleur lit (ORDONNER-2).

use tiny_skia::PixmapRef;

/// Prémultiplie des pixels RGBA droits dans `dest`, en entiers et arrondis au plus proche.
///
/// Sur le fil de fond, parce que la prémultiplication coûte autant que le décodage sur une
/// grande photo — la laisser au fil de rendu aurait déplacé le problème d'un mètre.
pub(super) fn premultiplier(rgba: &[u8], dest: &mut [u8]) {
    let (source, _) = rgba.as_chunks::<4>();
    let (destination, _) = dest.as_chunks_mut::<4>();
    for (px, out) in source.iter().zip(destination.iter_mut()) {
        let a = u32::from(px[3]);
        // `t = c·a + 128`, puis `(t + (t >> 8)) >> 8` : le décalage remplace la division par
        // 255 exactement sur toute la plage — c'est vérifié canal par canal, et `a = 255`
        // redonne `c` sans écart.
        //
        // La version flottante qui était ici tronquait : un canal à 255 sur un pixel opaque
        // ressortait à 254. Invisible sur une photo, visible sur un aplat près d'une bordure.
        // Ma première réécriture se trompait dans l'autre sens — 128 devenait 129 — et c'est
        // le test qui l'a dit, pas la relecture.
        let premultiplie = |c: u8| {
            let t = u32::from(c) * a + 128;
            ((t + (t >> 8)) >> 8) as u8
        };
        *out = [
            premultiplie(px[0]),
            premultiplie(px[1]),
            premultiplie(px[2]),
            px[3],
        ];
    }
}

/// **Ce que couvre une colonne (ou une rangée) d'un niveau**, en pixels natifs : `2^rang`, sauf la
/// dernière, qui garde ce qui reste ; rien au-delà.
pub(super) fn couverture(natif: u32, rang: usize, i: u32) -> u64 {
    let pas = 1u64 << rang;
    pas.min(u64::from(natif).saturating_sub(u64::from(i) * pas))
}

/// Celle de chaque colonne (ou rangée) d'un niveau.
pub(super) fn couvertures(natif: u32, cote: u32, rang: usize) -> Vec<u64> {
    (0..cote).map(|i| couverture(natif, rang, i)).collect()
}

/// Réduit deux rangées voisines d'un niveau de rang `rang` en une rangée du suivant : chaque pixel
/// produit est la moyenne de ses (au plus) quatre sources, **pondérées par la surface native
/// qu'elles couvrent** (MOYENNE-1), arrondie au plus proche. La dernière rangée d'une hauteur
/// impaire est seule : `bas` est absente.
///
/// `cx` dit ce que couvre chaque colonne, `cy` ce que couvrent les deux rangées. Les côtés impairs
/// sont arrondis vers le haut : le dernier pixel d'une ligne impaire n'a pas de voisin de droite,
/// et la moyenne porte sur ce qui existe.
///
/// La moyenne se fait sur les octets tels quels, donc sur des valeurs prémultipliées en sRGB.
/// C'est ce que fait déjà le filtre bilinéaire du rasteriseur : le niveau réduit et la
/// réduction à la volée sont ainsi cohérents entre eux, ce qui est ce qui compte ici.
///
/// **La seule réduction de Glucose** (LIGNES-1) : une photo lue au fil de ses lignes et une image
/// tenue entière passent ici, et donnent donc les mêmes points.
pub(super) fn reduire_deux_rangees(
    (haut, bas): (&[u8], Option<&[u8]>),
    dst: &mut [u8],
    cx: &[u64],
    cy: (u64, u64),
    rang: usize,
) {
    let pas = 1u64 << rang;
    let (haut, _) = haut.as_chunks::<4>();
    let bas = bas.map(|b| b.as_chunks::<4>().0);
    let (sorties, _) = dst.as_chunks_mut::<4>();
    // Un bloc **entier** — quatre sources qui couvrent chacune `2^rang` de côté — se moyenne sans
    // poids : ils sont tous égaux. Seuls la dernière colonne et la dernière rangée en demandent.
    let entiers = match bas {
        Some(bas) if cy == (pas, pas) => {
            let n = cx.iter().take_while(|&&c| c == pas).count() / 2;
            let blocs = haut.as_chunks::<2>().0.iter().zip(bas.as_chunks::<2>().0);
            for (([a, b], [c, d]), px) in blocs.zip(sorties.iter_mut()).take(n) {
                *px = std::array::from_fn(|i| {
                    let s = u32::from(a[i]) + u32::from(b[i]) + u32::from(c[i]) + u32::from(d[i]);
                    ((s + 2) >> 2) as u8
                });
            }
            n
        }
        _ => 0,
    };
    for (x, px) in sorties.iter_mut().enumerate().skip(entiers) {
        let mut somme = [0u64; 4];
        let mut poids = 0u64;
        for (rangee, poids_y) in [(Some(haut), cy.0), (bas, cy.1)] {
            let Some(rangee) = rangee else { continue };
            for (source, &poids_x) in rangee.iter().zip(cx).skip(2 * x).take(2) {
                let p = poids_x * poids_y;
                for (s, &c) in somme.iter_mut().zip(source) {
                    *s += p * u64::from(c);
                }
                poids += p;
            }
        }
        *px = somme.map(|s| ((s + poids / 2) / poids.max(1)) as u8);
    }
}

/// Réduit le niveau `source`, de rang `rang` d'une image aux dimensions `natives`, de moitié sur
/// chaque côté, rangée par rangée ([`reduire_deux_rangees`]).
pub(super) fn reduire_par_deux(
    source: PixmapRef<'_>,
    dst: &mut [u8],
    dw: u32,
    natives: (u32, u32),
    rang: usize,
) {
    let (sw, sh) = (source.width(), source.height());
    let cx = couvertures(natives.0, sw, rang);
    let cy = couvertures(natives.1, sh, rang);
    let paires = source.data().chunks(sw as usize * 8).zip(cy.chunks(2));
    for ((paire, cy), sortie) in paires.zip(dst.chunks_exact_mut(dw as usize * 4)) {
        let (haut, bas) = paire.split_at(sw as usize * 4);
        let bas = (!bas.is_empty()).then_some(bas);
        let cy = (cy[0], cy.get(1).copied().unwrap_or(0));
        reduire_deux_rangees((haut, bas), sortie, &cx, cy, rang);
    }
}
