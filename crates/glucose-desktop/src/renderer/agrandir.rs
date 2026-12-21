//! **La scène réduite, étalée sur toute la fenêtre** (sorti de `renderer.rs`, qui touchait ses
//! 600 lignes, le 21/12).

use tiny_skia::PixmapMut;

/// Etale la scene reduite sur toute la fenetre, au plus proche voisin.
///
/// Le facteur est un entier, donc chaque texel devient un carre exact de `f x f` pixels :
/// aucun reechantillonnage, aucun texel invente, et le resultat est reproductible au bit
/// pres. C'est ce qui permet de dire que la seule chose perdue est la finesse, et rien d'autre.
pub(super) fn agrandir(plein: &mut PixmapMut, scene: &tiny_skia::Pixmap, f: u32) {
    let (largeur, hauteur) = (plein.width(), plein.height());
    let (texels, _) = scene.data().as_chunks::<4>();
    let Some(vue) = glucose_core::report::Vue::nouvelle(texels, scene.width(), scene.height())
    else {
        return;
    };
    let (pixels, _) = plein.data_mut().as_chunks_mut::<4>();
    let Some(mut cible) = glucose_core::report::VueMut::nouvelle(pixels, largeur, hauteur) else {
        return;
    };
    let pose = glucose_core::report::Pose {
        x: 0.0,
        y: 0.0,
        largeur: (scene.width() * f) as f32,
        hauteur: (scene.height() * f) as f32,
    };
    let clip = glucose_core::occlusion::Boite::nouvelle(0.0, 0.0, largeur as f32, hauteur as f32);
    glucose_core::report::reporter(
        &mut cible,
        &vue,
        pose,
        clip,
        // `Remplacer` : la scene reduite EST l'image, elle ne se compose sur rien.
        glucose_core::report::Melange::Remplacer,
        glucose_core::report::Filtre::PlusProche,
    );
}
