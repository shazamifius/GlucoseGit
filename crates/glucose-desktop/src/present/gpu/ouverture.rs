//! **Ouvrir la carte** : choisir un adaptateur, obtenir un périphérique, et refuser
//! proprement ce qu'il ne peut pas.
//!
//! # Pourquoi ce fichier existe à part
//!
//! [`super`] présente des images ; celui-ci n'en présente aucune. Il s'exécute une fois, au
//! démarrage, et ce qu'il décide ne change plus ensuite — l'adaptateur, le périphérique, les
//! limites. Les garder ensemble faisait passer `gpu.rs` les six cents lignes par fichier
//! que Glucose s'accorde, et le cliquet a eu raison de le dire.

use super::super::{DesktopError, DesktopResult};
use super::succession::carte_imposee;
use crate::boite_noire::enregistrement::Carte;
use std::num::NonZeroU32;
use std::sync::Arc;

/// Ce que l'ouverture rend : l'adaptateur, son périphérique et sa file, son nom, ses numéros.
pub(super) type Ouverte = (wgpu::Adapter, wgpu::Device, wgpu::Queue, String, Carte);

/// **Ouvre la carte par le premier moteur qui en offre une vraie** (FENETRES-1, MOTEUR-1,
/// [`crate::present::moteurs`], [`crate::present::echelle`]) : l'instance, la surface de la
/// fenêtre, et l'ouverture.
///
/// **Une carte logicielle (llvmpipe, WARP) ne masque jamais une vraie** : tous les moteurs
/// s'essaient avant elle. S'il n'y a qu'elle, [`vaut_une_imitee`] dit si on la prend ; elle se
/// rouvre alors, plutôt que de tenir deux surfaces sur une même fenêtre pendant l'essai.
pub(super) fn par_le_premier_moteur(
    window: &Arc<winit::window::Window>,
    width: NonZeroU32,
    height: NonZeroU32,
    carte: wgpu::PowerPreference,
) -> DesktopResult<(wgpu::Instance, wgpu::Surface<'static>, Ouverte)> {
    use crate::present::{echelle, moteurs};
    let essayer = |moteur, nom: &str| {
        echelle::j_ouvre(nom);
        let instance = moteurs::instance_pour_la_fenetre(moteur, window);
        instance
            .create_surface(Arc::clone(window))
            .map_err(|e| DesktopError::WindowError(format!("surface : {e}")))
            .and_then(|surface| {
                ouvrir(&instance, &surface, width, height, carte).map(|o| (surface, o))
            })
            .and_then(|(surface, o)| {
                let format = wgpu::TextureFormat::Rgba8Unorm;
                let batir = || super::dessins(&o.1, format);
                sait_dessiner(o.0.get_info().backend, &o.1, batir).map(|()| (surface, o))
            })
            .map(|(surface, o)| (instance, surface, o))
    };
    let mut refus = Vec::new();
    let mut logicielle = None;
    for (moteur, nom) in echelle::barreaux() {
        match essayer(moteur, nom) {
            Ok(trouvee) if trouvee.2 .0.get_info().device_type != wgpu::DeviceType::Cpu => {
                return Ok(trouvee)
            }
            Ok(_) => logicielle = logicielle.or(Some((moteur, nom))),
            Err(e) => {
                crate::dire!("[Glucose] le moteur {nom} ne convient pas : {e}");
                refus.push(format!("{nom} : {e}"));
            }
        }
    }
    if let Some((moteur, nom)) = logicielle {
        if vaut_une_imitee(cfg!(target_os = "android"), carte_imposee().is_some()) {
            return essayer(moteur, nom);
        }
        refus.push(format!("{nom} : une carte imitée par le processeur"));
    }
    Err(DesktopError::WindowError(format!(
        "aucun moteur n'offre de carte — {}",
        refus.join(" ; ")
    )))
}

/// **Ce moteur sait-il bâtir tout ce que Glucose dessine ?** Vulkan, Metal et Direct3D 12 le promettent ; OpenGL ES, non :
/// un téléphone peut y refuser à ses sommets de lire une liste. Glucose s'ouvrirait alors sur un écran vide, sans un mot. On
/// bâtit donc les vrais dessins une fois, pour voir, et le moteur suivant prend la place de celui qui refuse.
fn sait_dessiner<T>(
    moteur: wgpu::Backend,
    device: &wgpu::Device,
    batir: impl FnOnce() -> T,
) -> DesktopResult<()> {
    if moteur != wgpu::Backend::Gl {
        return Ok(());
    }
    refus_de(device, batir).map_or(Ok(()), |e| {
        Err(DesktopError::WindowError(format!(
            "ce moteur ne sait pas tout dessiner : {e}"
        )))
    })
}

/// Ce que la carte refuse pendant ce travail, dont le fruit est jeté.
fn refus_de<T>(device: &wgpu::Device, travail: impl FnOnce() -> T) -> Option<wgpu::Error> {
    let regles = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let pilote = device.push_error_scope(wgpu::ErrorFilter::Internal);
    drop(travail());
    let (pilote, regles) = (pilote.pop(), regles.pop());
    pollster::block_on(pilote).or_else(|| pollster::block_on(regles))
}

/// **Prend-on une carte imitée par le processeur ?** Non : Glucose dessine lui-même au processeur,
/// et ne calcule que ce qui a changé, quand l'imitation recalcule l'écran entier à chaque image.
///
/// Sauf si quelqu'un a choisi sa carte (`GLUCOSE_CARTE`) : il la garde. Et sauf sous Android, où
/// seul le téléphone virtuel en a une : il doit essayer la voie des vrais téléphones. C'est la carte
/// qui se déclare processeur ; une vraie carte lente reste prise.
fn vaut_une_imitee(android: bool, imposee: bool) -> bool {
    android || imposee
}

/// **ARBITRE-6 — l'autre préférence ouvrirait-elle une autre carte ?** Sinon, il n'y a rien à
/// arbitrer.
///
/// Son poste n'a qu'une carte visible sous Vulkan, la RTX : « économe » et « rapide » ouvrent
/// la même, et l'arbitre y écrivait pourtant « cette carte gèle — l'autre s'ouvrira au prochain
/// lancement ». Les téléphones, les Mac et la plupart des PC de bureau sont dans ce cas.
///
/// La question se pose **à `wgpu`**, qui choisit la carte, sur la même instance et pour la même
/// surface : on appelle sa loi au lieu de la récrire. Deux cartes identiques se distinguent par
/// leur place sur le bus, que `AdapterInfo` porte. Aucune carte pour l'autre préférence : il
/// n'y en a qu'une.
pub(super) fn deux_cartes(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'static>,
    ouverte: &wgpu::Adapter,
    carte: wgpu::PowerPreference,
) -> bool {
    let autre = match carte {
        wgpu::PowerPreference::HighPerformance => wgpu::PowerPreference::LowPower,
        _ => wgpu::PowerPreference::HighPerformance,
    };
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: autre,
        compatible_surface: Some(surface),
        ..Default::default()
    }))
    .is_ok_and(|a| a.get_info() != ouverte.get_info())
}

/// Choisit un adaptateur, ouvre un périphérique, et refuse proprement ce qu'il ne peut pas.
///
/// Le garde-fou de taille n'est pas décoratif : demander une surface plus grande que la
/// texture maximale de l'adaptateur **fait paniquer** la couche graphique au fond de la pile,
/// et la première version du module le faisait dès qu'un écran dépassait le 1080p.
pub(super) fn ouvrir(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'static>,
    width: NonZeroU32,
    height: NonZeroU32,
    carte: wgpu::PowerPreference,
) -> DesktopResult<Ouverte> {
    let echec = |quoi: &str, e: &dyn std::fmt::Display| {
        DesktopError::WindowError(format!("présentation graphique — {quoi} : {e}"))
    };
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: carte,
        compatible_surface: Some(surface),
        ..Default::default()
    }))
    .map_err(|e| echec("adaptateur", &e))?;
    let adaptateur = adapter.get_info().name;

    // Les limites de l'adaptateur, et non les limites « de base » : celles-ci plafonnent
    // les textures à 2048 pixels, ce qui refuse d'emblée tout écran au-delà du 1080p.
    // C'est la faute qui a fait paniquer la première version sur une fenêtre de 2160 de
    // large — une garantie de portabilité transformée en refus de fonctionner.
    let limites = adapter.limits();
    let plafond = limites.max_texture_dimension_2d;
    // **Ce que le journal du téléphone doit dire** : ses rayures ne se reproduisent
    // sur aucun moteur de ce PC ; le moteur et le plafond de sa carte sont la première question.
    let info = adapter.get_info();
    crate::dire!(
        "[Glucose] carte : {} — {:?}, pilote {} {}, textures jusqu'à {plafond}",
        info.name,
        info.backend,
        info.driver,
        info.driver_info
    );
    if let Some(pourquoi) = crate::present::puces::refus(&info) {
        return Err(DesktopError::WindowError(pourquoi));
    }
    // Ce que le journal technique en dira : ses numéros, jamais son nom.
    let numeros = Carte::de(&info, plafond);
    if width.get() > plafond || height.get() > plafond {
        return Err(DesktopError::WindowError(format!(
            "présentation graphique : une fenêtre de {}×{} dépasse la texture maximale de \
             cet adaptateur ({plafond})",
            width.get(),
            height.get()
        )));
    }

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("glucose"),
        required_features: wgpu::Features::empty(),
        required_limits: limites,
        // **L'allocateur au plus juste** (ETAGES-1). Réglé sur `Performance`, il réservait
        // 198 Mo de mémoire graphique dès l'ouverture, pour rien, et en gardait ~60 de plus
        // sur les 243 photos de l'utilisateur. `bench_memoire`, deux passages chacun : créer
        // et remplir 243 textures coûte 176 à 219 ms contre 179 à 188, dix changements de
        // palier 3,1 s contre 2,7 à 3,1 — l'écart est dans le bruit. La place, elle, revient
        // aux applications d'à côté.
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))
    .map_err(|e| echec("périphérique", &e))?;

    // Sans cela, la moindre erreur de validation tue l'application par un `panic!` au
    // fond de la pile graphique. Une erreur de pilote n'est pas un bogue de Glucose : elle
    // se dit, et l'image suivante réessaie.
    device.on_uncaptured_error(Arc::new(|e| {
        crate::dire_erreur!("[Glucose] la couche graphique a refusé une commande : {e}");
    }));

    Ok((adapter, device, queue, adaptateur, numeros))
}

/// ── Ce que la surface accepte, et sous quel format ────────────────────────────────────
///
/// Ces deux-là s'exécutent **une fois**, au démarrage, comme le reste de ce fichier : elles
/// accordent la surface à ce que la fenêtre et l'adaptateur offrent, et ce qu'elles décident
/// ne change plus. Elles vivaient dans `gpu.rs`, qui présente des images et n'avait aucune
/// raison de porter aussi cela — le cliquet des six cents lignes l'a dit.
/// **Ce que cette surface accepte**, une fois choisis son format, sa cadence et sa profondeur.
///
/// Extraite d'`avec_cadence`, qui ouvrait le périphérique, accordait la surface ET bâtissait
/// les quatre passes : trois raisons de changer, et quatre-vingt-six lignes là où la règle
/// en admet quatre-vingts. La coupure tombe là où la nature du travail change — ici on
/// s'accorde à ce que la fenêtre offre, là-bas on construit ce qui dessinera dessus.
pub(super) fn accorder_la_surface(
    surface: &wgpu::Surface<'static>,
    adapter: &wgpu::Adapter,
    (width, height): (NonZeroU32, NonZeroU32),
    cadence: Option<wgpu::PresentMode>,
) -> DesktopResult<wgpu::SurfaceConfiguration> {
    let mut config = surface
        .get_default_config(adapter, width.get(), height.get())
        .ok_or_else(|| {
            DesktopError::WindowError(
                "présentation graphique : la surface n'accepte aucun format".into(),
            )
        })?;
    config.format =
        format_sans_conversion(&surface.get_capabilities(adapter).formats).unwrap_or(config.format);
    let mut config = super::succession::cadencer(surface, adapter, config, cadence);
    // **Ce que la chaîne garde en vol.** `get_default_config` met deux ; la chronique dit que
    // `get_current_texture` attend alors vingt millisecondes au repos, ce qui veut dire
    // qu'aucune image n'est libre quand on la demande.
    if let Some(n) = super::succession::images_demandees() {
        config.desired_maximum_frame_latency = n;
    }
    Ok(config)
}

/// Un format de surface qui n'impose **aucune** conversion, s'il en existe un.
///
/// # Le défaut que cette fonction répare
///
/// `get_default_config` retient volontiers `Bgra8UnormSrgb`. Écrire dedans les octets de
/// `tiny-skia` — qui sont déjà du sRGB — en les ayant déclarés linéaires fait appliquer une
/// conversion linéaire → sRGB de trop, et **toute l'interface pâlit**. C'est exactement ce
/// qu'on a vu : un fond censé être presque noir rendu en gris moyen, et les lueurs délavées.
///
/// Les deux réponses possibles étaient de déclarer la texture en sRGB — le sampler
/// reconvertit alors dans l'autre sens, et les deux conversions s'annulent — ou de refuser
/// l'espace sRGB des deux côtés. La seconde est meilleure : elle ne compense pas une
/// conversion par une autre, elle n'en fait aucune. C'est aussi ce que ce module promet.
fn format_sans_conversion(proposes: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    proposes.iter().copied().find(|f| !f.is_srgb())
}

#[cfg(test)]
mod tests;
