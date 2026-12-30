//! **Le harnais qui fait tourner une passe graphique hors fenêtre**, pour que les tests
//! puissent comparer les deux voies pixel par pixel.
//!
//! # Pourquoi il existe à part
//!
//! La garantie centrale de la charte est que **deux voies d'une même opération produisent le
//! même résultat** — au bit près quand c'est possible, à un écart borné et mesuré sinon. Une
//! passe graphique ne se relit pas : une erreur de signe sur l'axe vertical, un mélange qui
//! n'est pas prémultiplié, un arrondi qui part dans l'autre sens, rien de cela ne se voit dans
//! le code et tout se voit à l'écran.
//!
//! La seule épreuve qui vaille est donc de **dessiner et de relire les pixels**, et ce module
//! est ce qu'il faut pour le faire : ouvrir une carte, rendre dans une texture, la ramener.
//!
//! Sur une machine sans carte utilisable, les tests se **sautent** au lieu d'échouer :
//! l'absence de matériel n'est pas un défaut du code. **Sauf là où une carte est promise** :
//! la vérification automatique en installe une, logicielle, sur chaque machine, et le dit par [`EXIGER`] — une épreuve graphique qui s'y sauterait mentirait en vert.

use tiny_skia::Pixmap;

/// Le format des cibles de test : celui où les octets partent tels quels, sans conversion.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// La variable d'environnement qui dit qu'une carte est promise sur cette machine.
pub const EXIGER: &str = "GLUCOSE_EXIGER_UNE_CARTE";

/// Une carte est-elle promise ici ?
pub fn carte_exigee() -> bool {
    std::env::var_os(EXIGER).is_some()
}

/// Ce qu'une épreuve fait sans carte : se sauter, et le dire — sauf si une carte était promise.
pub fn sans_carte() {
    crate::sautee::sautee("une carte graphique", carte_exigee());
}

/// Un périphérique hors fenêtre, ou `None` si cette machine n'en offre pas.
///
/// **`WGPU_BACKEND` choisit le moteur** (`vulkan`, `gl`, `dx12`) : c'est par là que les épreuves
/// des deux voies se rejouent comme sur un téléphone, qui dessine par Vulkan ou GL ES : des
/// rayures n'y apparaissaient que là. Sans la variable, les moteurs de Glucose, dans son ordre
/// (FENETRES-1, [`super::moteurs`]).
///
/// **COURSE-1 — une seule carte pour toutes les épreuves, jamais refermée.** Les épreuves tournent en
/// parallèle, et chacune ouvrait puis fermait la sienne. Le chargeur de Vulkan ne le supporte pas :
/// jusqu'à sa version 1.4.341 au moins, il parcourt la liste des cartes ouvertes sous un autre verrou
/// que celui de leur fermeture, et lit celle dont le pilote vient de rendre la mémoire
/// (`loader_get_icd_and_device`) ; il balaie aussi ses pilotes dans plusieurs fils à la fois. Tout le
/// programme d'épreuves mourait alors, sans dire laquelle. Le vrai Glucose n'en ouvre qu'une.
pub fn carte() -> Option<(wgpu::Device, wgpu::Queue)> {
    static LA_CARTE: std::sync::OnceLock<Option<(wgpu::Device, wgpu::Queue)>> =
        std::sync::OnceLock::new();
    let trouvee = LA_CARTE.get_or_init(ouvrir_une_carte).clone();
    if trouvee.is_none() {
        sans_carte();
    }
    trouvee
}

/// Combien de fois une carte s'est cherchée dans ce programme : une seule, quoi qu'il arrive.
static OUVERTURES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Le premier moteur qui offre une carte, dans l'ordre de Glucose ou celui que `WGPU_BACKEND` impose.
fn ouvrir_une_carte() -> Option<(wgpu::Device, wgpu::Queue)> {
    OUVERTURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ordre = wgpu::Backends::from_env().map_or_else(
        || super::moteurs::ici().map(|(moteur, _)| moteur).collect(),
        |m| vec![m],
    );
    ordre.into_iter().find_map(|moteurs| {
        let instance = super::moteurs::instance(moteurs);
        let adaptateur =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
                ..Default::default()
            }))
            .inspect_err(|e| crate::dire_erreur!("{moteurs:?} : {e}"))
            .ok()?;
        // Les limites de la carte, celles que Glucose demande.
        let demande = wgpu::DeviceDescriptor {
            required_limits: adaptateur.limits(),
            ..Default::default()
        };
        pollster::block_on(adaptateur.request_device(&demande))
            .inspect_err(|e| crate::dire_erreur!("{moteurs:?} : {e}"))
            .ok()
    })
}

/// Une cible hors fenêtre de `taille` pixels, et sa vue.
pub fn cible(peripherique: &wgpu::Device, taille: (u32, u32)) -> wgpu::Texture {
    peripherique.create_texture(&wgpu::TextureDescriptor {
        label: Some("banc: cible"),
        size: wgpu::Extent3d {
            width: taille.0,
            height: taille.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Ouvre une passe qui **efface** la cible à cette couleur, puis laisse `dessiner` la remplir.
///
/// L'effacement joue le rôle du `fill` de la voie processeur : les deux partent du même fond,
/// sans quoi la comparaison ne dirait rien.
pub fn passe(
    encodeur: &mut wgpu::CommandEncoder,
    vue: &wgpu::TextureView,
    fond: wgpu::Color,
    dessiner: impl FnOnce(&mut wgpu::RenderPass<'_>),
) {
    let mut passe = encodeur.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("banc"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: vue,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(fond),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    dessiner(&mut passe);
}

/// Ramène les pixels d'une cible dans un `Pixmap`, lignes dépadées.
///
/// La copie d'une texture impose des lignes alignées sur 256 octets ; le pixmap, lui, les
/// veut jointives. Le rembourrage se retire ici, et nulle part ailleurs : c'est une contrainte
/// de transfert, pas une propriété de l'image.
pub fn relire(
    peripherique: &wgpu::Device,
    file: &wgpu::Queue,
    texture: &wgpu::Texture,
    taille: (u32, u32),
) -> Option<Pixmap> {
    let par_ligne = (taille.0 * 4).div_ceil(256) * 256;
    let tampon = peripherique.create_buffer(&wgpu::BufferDescriptor {
        label: Some("banc: relecture"),
        size: u64::from(par_ligne) * u64::from(taille.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    encodeur.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &tampon,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(par_ligne),
                rows_per_image: Some(taille.1),
            },
        },
        wgpu::Extent3d {
            width: taille.0,
            height: taille.1,
            depth_or_array_layers: 1,
        },
    );
    file.submit(Some(encodeur.finish()));
    tampon.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    peripherique
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .ok()?;

    let mut pixmap = Pixmap::new(taille.0, taille.1)?;
    {
        let lu = tampon.slice(..).get_mapped_range().ok()?;
        let destination = pixmap.data_mut();
        for y in 0..taille.1 as usize {
            let depuis = y * par_ligne as usize;
            let vers = y * taille.0 as usize * 4;
            let large = taille.0 as usize * 4;
            destination[vers..vers + large].copy_from_slice(&lu[depuis..depuis + large]);
        }
    }
    tampon.unmap();
    Some(pixmap)
}

/// **Ce que le cadre d'un nœud choisi ajoute à l'écart des deux voies** (🐞 443) : le pire, et combien de canaux passent un
/// cran du processeur. `nu` et `sans` : l'image sans rien de choisi, au processeur puis à la carte.
///
/// `tiny-skia` compte la couverture d'un bord par quarts de point ; la carte graphique la calcule. Un bord posé entre deux
/// points diffère donc d'un quart du contraste au plus, et le contraste est ce que le cadre change sur l'image nue. L'écart
/// que les deux voies avaient déjà sans rien de choisi (le texte lui-même) n'est pas le sien.
pub fn au_dela_d_un_cran(
    (nu, sans): (&Pixmap, &Pixmap),
    (attendue, image): (&Pixmap, &Pixmap),
) -> (u8, usize) {
    let canaux = |p: &Pixmap| p.data().to_vec();
    let (nu, sans, attendue, image) = (canaux(nu), canaux(sans), canaux(attendue), canaux(image));
    let contraste = (0..nu.len()).map(|i| nu[i].abs_diff(attendue[i])).max();
    let cran = contraste.unwrap_or(0).div_ceil(4);
    let ajoute = |i: usize| {
        let deja = nu[i].abs_diff(sans[i]);
        attendue[i].abs_diff(image[i]).saturating_sub(deja)
    };
    let pire = (0..nu.len()).map(ajoute).max().unwrap_or(0);
    let de_trop = (0..nu.len()).filter(|&i| ajoute(i) > cran).count();
    (pire, de_trop)
}

/// Le pire écart, canal par canal, entre deux images de même taille.
///
/// C'est la seule grandeur qui vaille pour cette garantie : une moyenne cacherait un pixel
/// faux parmi un million de justes, et c'est exactement la leçon que la chronique a coûté
/// cher à apprendre.
pub fn pire_ecart(a: &Pixmap, b: &Pixmap) -> u8 {
    a.data()
        .iter()
        .zip(b.data())
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

/// Combien de canaux diffèrent de plus de `tolerance`.
pub fn canaux_hors_tolerance(a: &Pixmap, b: &Pixmap, tolerance: u8) -> usize {
    a.data()
        .iter()
        .zip(b.data())
        .filter(|(x, y)| x.abs_diff(**y) > tolerance)
        .count()
}

/// **Compose les cinq temps hors fenêtre**, exactement comme la présentation le fait, et
/// rend l'image.
///
/// Écrite une fois ici plutôt que dans chaque banc et chaque épreuve : deux copies de la
/// même composition finiraient par ne plus composer la même chose, et c'est précisément ce
/// que ces épreuves existent pour attraper.
///
/// `source` donne les pixels d'une texture que la carte ne connaît pas : une photo décodée,
/// ou un composant rendu à la demande (COMPOSANT-1).
pub fn composer_les_cinq_temps(
    (peripherique, file): (&wgpu::Device, &wgpu::Queue),
    taille: (u32, u32),
    confie: &crate::renderer::Confie,
    (dessous, dessus): (&Pixmap, &Pixmap),
    source: &crate::present::scene_gpu::Source<'_>,
) -> Option<Pixmap> {
    use crate::present::{couches, passes, scene_gpu};
    let ecran = (taille.0 as f32, taille.1 as f32);
    let mut passes = passes::Passes::nouvelles(peripherique, FORMAT);
    let mut scene = scene_gpu::SceneGpu::nouvelle(peripherique, FORMAT);
    let mut deux = couches::Couches::nouvelles(peripherique, FORMAT);
    let mut envoi = crate::present::envoi::Envoi::nouveau(peripherique, file);

    passes.preparer((peripherique, file), ecran, confie);
    let textures = confie.textures();
    scene.ouvrir();
    // Le banc et l'epreuve des deux voies comparent des IMAGES : elles doivent etre
    // completes, donc aucun report. Un budget illimite est la seule valeur juste ici --
    // une cascade rendrait la comparaison dependante du temps qu'il fait.
    scene.assurer(
        peripherique,
        &mut envoi,
        (&textures, &confie.a_preparer, std::time::Duration::MAX),
        source,
    );
    let retenues = scene.preparer(peripherique, file, ecran, &textures);
    let utile = confie.fond.is_none() || confie.dessous_porte_quelque_chose;
    // Le banc et l'epreuve des deux voies composent des images COMPLETES : tout part.
    deux.televerser(
        peripherique,
        &mut envoi,
        (
            dessous,
            utile,
            &crate::present::bandes::Bandes::tout(dessous.height()),
        ),
        (
            dessus,
            &crate::present::bandes::Bandes::tout(dessus.height()),
        ),
    );

    let cible = cible(peripherique, taille);
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    let temps = passes.temps((&deux, &scene, &retenues), confie);
    couches::composer(&mut encodeur, &vue, temps);
    envoi.soumettre(Some(encodeur.finish()));
    relire(peripherique, file, &cible, taille)
}

#[cfg(test)]
mod course {
    /// **COURSE-1 : vingt fils demandent la carte, elle ne s'ouvre qu'une fois** pour tout le programme d'épreuves. Une
    /// deuxième, ouverte ou fermée pendant qu'une autre épreuve dessine, rouvrirait la course du chargeur de Vulkan.
    ///
    /// Les ouvertures se comptent : comparer les cartes ne dirait rien, `wgpu` numérote depuis le début à chaque
    /// ouverture, et deux cartes différentes se disent égales.
    #[test]
    fn test_course_1_toutes_les_epreuves_partagent_une_seule_carte() {
        let fils: Vec<_> = (0..20).map(|_| std::thread::spawn(super::carte)).collect();
        for fil in fils {
            let _ = fil.join().expect("le fil");
        }
        let ouvertures = super::OUVERTURES.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(ouvertures, 1, "une deuxième carte s'est ouverte");
    }
}
