//! La présentation : ce qui met l'image rendue devant les yeux (PRESENT-1).
//!
//! # Le poste que rien d'algorithmique ne réduit
//!
//! Mesuré sur l'application, en `release`, sur un écran de 2560 × 1600 :
//!
//! ```text
//! frame #1  clear=4.37  docks=3.40  blit=2.76  present=1.22  ui=1.54
//! frame #4  clear=1.40  docks=1.33  blit=1.78  present=1.22  ui=0.88
//! ```
//!
//! `blit` et `present` sont un coût de **surface pure** : quatre millions de pixels à
//! convertir, puis seize mégaoctets à remettre au système. Aucun cache, aucun culling, aucune
//! structure spatiale ne les diminue — ils ne dépendent que du nombre de pixels de la fenêtre.
//! À eux deux, ils tiennent le budget d'un écran à 240 Hz, qui est de 4,16 ms.
//!
//! # Ce que la mesure a donné, et ce qu'elle a failli faire croire
//!
//! `bench_presentation` présente la même image deux cents fois par chemin, sur une fenêtre de
//! 2560 × 1600, et sépare ce qui est **travail** de ce qui est **attente** :
//!
//! ```text
//! chemin                       travail   attente     total
//! carte graphique                0.79ms     3.92ms     4.71ms
//! processeur                     3.00ms     0.00ms     3.00ms
//! ```
//!
//! Lu trop vite, ce tableau condamne la carte graphique : 4,71 ms contre 3,00. C'est ce que
//! la première version du banc affichait, et c'était faux — elle chronométrait l'appel entier
//! sans distinguer les deux.
//!
//! Ce qui l'a démenti tient en une mesure : **à quatre fois moins de pixels, le chemin
//! processeur tombe de 3,00 à 0,62 ms, et le chemin graphique ne bouge pas.** Un coût qui
//! ignore la surface n'est pas un coût de surface. Les 3,92 ms sont le compositeur qui
//! régule à la fréquence de l'écran — et pendant ce temps le fil dort, il ne consomme rien.
//!
//! Le chiffre qui compte est donc la première colonne : **0,79 ms contre 3,00**, soit deux
//! millisecondes et deux dixièmes rendues au budget de chaque image. Sur un écran à 240 Hz,
//! dont le budget est de 4,16 ms, c'est plus de la moitié.
//!
//! # Ce que le GPU supprime, et ce qu'il ne supprime pas
//!
//! Il ne rend pas la scène : `tiny-skia` continue de le faire, sur le processeur. Il change
//! seulement ce qui arrive **après**, et sur deux points précis :
//!
//! * **la conversion disparaît**. `tiny-skia` rend du RGBA huit bits, et c'est exactement ce
//!   qu'une texture `Rgba8Unorm` attend : les octets partent tels quels. Le chemin CPU, lui,
//!   doit les réécrire un par un dans le `0RGB` que la fenêtre réclame ;
//! * **la remise au système change de nature**. Au lieu d'une copie vers GDI, l'image devient
//!   une texture que le compositeur affiche — et le transfert peut se recouvrir avec la suite.
//!
//! Sur un processeur graphique intégré, où la mémoire est partagée avec le processeur, il n'y
//! a même pas de transfert : l'écriture se fait dans la même mémoire.
//!
//! # Pourquoi le chemin processeur reste, et reste testé
//!
//! Un repli n'est un repli que s'il fonctionne le jour où on en a besoin. Celui-ci n'est pas
//! du code de secours jamais exécuté : c'est lui que les tests et les bancs utilisent, faute
//! de fenêtre, et c'est lui qui sert partout où aucun adaptateur graphique ne répond —
//! machine virtuelle, bureau distant, pilote absent. Le jour où le GPU échoue, l'application
//! ne s'arrête pas : elle le dit et continue.

pub mod arbitre;
pub mod banc_gpu;
pub mod bandes;
#[cfg(test)]
mod boucles;
pub mod couches;
pub mod echelle;
pub mod envoi;
pub mod essais_gpu;
pub mod fleches_gpu;
pub mod fond_gpu;
pub mod formes_gpu;
pub mod gpu;
pub mod lisere_gpu;
pub mod lueurs_gpu;
pub mod lumiere_gpu;
pub mod membranes_gpu;
pub mod monde_gpu;
pub mod moteurs;
pub mod passes;
pub mod puces;
pub mod scene_gpu;
pub mod souvenir;
pub mod zones_gpu;

pub use gpu::GpuPresenter;

use crate::error::{DesktopError, DesktopResult};
use std::num::NonZeroU32;
use std::sync::Arc;
use tiny_skia::Pixmap;
use winit::window::Window;

/// Ce qui met une image à l'écran.
///
/// La frontière est volontairement étroite — deux gestes, redimensionner et présenter. Tout
/// ce qui distingue les deux chemins vit derrière ; rien n'en sort.
/// **Ce qu'une présentation a fait de l'image qu'on lui a donnée.**
///
/// # Le trou que ce type ferme
///
/// La présentation rendait `Ok(())` dans deux cas qui n'ont rien à voir : l'image est partie à
/// l'écran, ou **la surface a refusé de la prendre** et l'image a été jetée. L'application ne
/// pouvait pas les distinguer : elle effaçait la salissure, considérait l'image comme faite,
/// et s'endormait — sur un canevas figé, pendant que l'interface continuait de répondre.
///
/// C'est exactement ce que l'utilisateur décrit : *« le canva ça a freeze, mais Ctrl+O, Ctrl+S
/// et tout ça fonctionnent parfaitement »*. Et c'est ce que sa chronique montre sans pouvoir le
/// nommer : **treize secondes « à ne pas dessiner »**, c'est-à-dire hors de tout code de rendu,
/// parce qu'aucune image n'était présentée et que le rythme n'avait donc rien à mesurer entre
/// les deux.
///
/// Les trois cas ne se traitent pas pareil, et c'est pourquoi ce n'est pas un booléen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    /// L'image est partie à l'écran.
    Presentee,
    /// La fenêtre n'est pas visible — réduite, ou entièrement recouverte. Ne rien redemander :
    /// dessiner pour personne est du travail perdu, et c'est le seul cas où dormir est juste.
    Cachee,
    /// La surface a refusé l'image, et rien ne dit que la suivante échouera aussi. **Il faut en
    /// redemander une** : sans cela, la dernière image reste à l'écran jusqu'au prochain geste,
    /// et si tous les gestes échouent de la même façon, jusqu'à la fin de la session.
    Perdue,
}

pub trait Presenter {
    /// Accorde la surface à la taille de la fenêtre.
    fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> DesktopResult<()>;

    /// Met cette image à l'écran.
    fn present(&mut self, pixmap: &Pixmap) -> DesktopResult<Issue>;

    /// **Le système reprend la surface** (VIE-1) : sous Android, quand Glucose passe derrière
    /// une autre application. Ce qui a été posé sur la carte — les photos — reste ; seule la
    /// surface part. Sans effet pour une présentation qui ne tient aucune surface du système.
    fn lacher_la_surface(&mut self) {}

    /// **Peut-elle recevoir une image de plus ?** Non quand la carte n'a pas rendu les précédentes : en préparer une autre ne ferait
    /// qu'allonger sa file.
    fn suit(&mut self) -> bool {
        true
    }

    /// **Sa carte est-elle perdue ?** Le pilote l'a arrêtée : rien de ce qu'on lui confie ne se montrera plus.
    fn perdue(&self) -> bool {
        false
    }

    /// **La carte lui a-t-elle refusé de la place ?** Ce qui devait y entrer manque à l'écran, et elle le croit posé (🐞 532).
    fn manque_de_place(&self) -> bool {
        false
    }

    /// **Tient-elle une surface ?** Non entre [`Presenter::lacher_la_surface`] et
    /// [`Presenter::retrouver_la_surface`] : c'est la seule vérité de « Glucose est en
    /// arrière-plan », et l'application la lit ici au lieu de la tenir à côté.
    fn a_sa_surface(&self) -> bool {
        true
    }

    /// **Le système rend une surface** à cette fenêtre (VIE-1). Une erreur dit que cette
    /// présentation ne sait pas s'y accorder : l'application en ouvre alors une neuve.
    fn retrouver_la_surface(&mut self, _fenetre: &Arc<Window>) -> DesktopResult<()> {
        Ok(())
    }

    /// **Cette présentation sait-elle poser les photos elle-même ?**
    ///
    /// Quand elle le sait, l'application lui donne la scène en trois temps plutôt qu'en une
    /// image finie : ce qui passe sous les photos, les photos, ce qui passe dessus. Le
    /// filtrage est alors câblé dans le silicium, et il ne coûte rien à aucune échelle.
    fn pose_les_photos(&self) -> bool {
        false
    }

    /// **Donne de quoi réveiller la boucle** quand le système change ce qu'il accorde à la
    /// carte (ETAGES-2). Sans effet pour une présentation qui ne tient rien sur une carte.
    fn brancher_le_reveil(&mut self, _reveil: crate::plateforme::graphique::Reveil) {}

    /// **Branche les fils qui rendent les textes** (fiche 621). Sans effet pour une présentation qui
    /// reçoit une image finie.
    fn brancher_les_textes(
        &mut self,
        _textes: crate::renderer::composants::fil_des_textes::outils::Textes,
    ) {
    }

    /// **Suit le budget de la carte, même sans dessiner** : si le système l'a changé depuis la
    /// dernière fois, rend ce que le cache des textures garde au-delà (ETAGES-2).
    fn suivre_le_budget(&mut self) {}

    /// **Ce que les photos à l'écran peuvent occuper sur la carte** (ETAGES-3), ou rien si
    /// la plateforme ne dit pas de budget — la règle d'avant, qui n'en demandait pas.
    fn part_pour_les_photos(&self) -> Option<u64> {
        None
    }

    /// **Le plus grand côté d'une texture que la carte accepte** (PLAFOND-1), ou rien si la
    /// présentation ne pose pas de textures.
    /// **Le lot de poses que la carte tient** (LOT-1) ; rien pour ce qui ne pose pas les photos.
    fn lot_en_place(&self) -> Option<u64> {
        None
    }

    /// **Les noms que la carte a posés à la dernière image**, par leur empreinte (🐞 84) : un texte
    /// qui n'y est pas n'a pas sa texture, et ses barres tiennent sa place. Rien sans carte.
    fn noms_poses(&self) -> Option<std::collections::HashSet<u64>> {
        None
    }

    fn plafond_des_textures(&self) -> Option<u32> {
        None
    }

    /// **Ce que Glucose a confié à la carte graphique**, en octets (MEMOIRE-1), ou rien pour
    /// une présentation qui n'y tient rien.
    fn octets_sur_la_carte(&self) -> Option<u64> {
        None
    }

    /// **Rend à la carte ce qui se reconstruit** quand le système le demande (MEMOIRE-2) :
    /// tout derrière une autre application, et au premier plan tout sauf ce que l'écran pose.
    fn rendre_la_memoire(&mut self, _arriere_plan: bool) {}

    /// **Donne à la carte ce que l'image a de neuf**, sans toucher à l'écran : ce qui peut se faire
    /// avant l'heure de la soumettre. N'est appelée que si [`Presenter::pose_les_photos`].
    ///
    /// `source` donne les pixels d'une photo que la carte ne connaît pas encore : elle ne les
    /// demande qu'une fois, au premier affichage, et jamais plus.
    ///
    /// Le **budget** est ce qu'on s'autorise à rendre de textures manquantes avant de reporter le
    /// reste (CASCADE-2).
    fn preparer_les_couches(
        &mut self,
        (_dessous, _dessus): (&Pixmap, &Pixmap),
        (_confie, _budget): (&crate::renderer::Confie, std::time::Duration),
        _source: &crate::present::scene_gpu::Source<'_>,
    ) {
    }

    /// Présente la scène en cinq temps, une fois ses couches préparées
    /// ([`Presenter::preparer_les_couches`]).
    ///
    /// L'ordre est tout, et il est celui du modèle : **le fond**, **les lueurs**, la couche du
    /// dessous (membranes et dossiers), **les photos**, la couche du dessus. Les intervertir
    /// mettrait une membrane par-dessus la photo qu'elle contient.
    fn presenter_en_couches(&mut self, _confie: &crate::renderer::Confie) -> DesktopResult<Issue> {
        Err(DesktopError::WindowError(
            "cette presentation ne pose pas les photos".into(),
        ))
    }

    /// **La dernière scène posée attend-elle des textures que le budget a reportées ?**
    /// (NETTETE-1) Alors l'image suivante est due, même quand plus rien ne bouge. Toujours
    /// non pour une présentation qui ne pose pas la scène elle-même.
    fn scene_inachevee(&self) -> bool {
        false
    }

    /// Comment cette présentation s'appelle, pour le dire à qui veut le savoir.
    fn nom(&self) -> &'static str;

    /// Comment les images se succèdent devant l'écran.
    ///
    /// # Pourquoi cela remonte jusqu'à la chronique
    ///
    /// Les mêmes durées ne veulent pas dire la même chose selon que la présentation attend le
    /// balayage ou non. Une chronique qui ne le dit pas ne se relit pas — et c'est exactement
    /// ce qui est arrivé : l'application a tourné sans synchronisation verticale pendant toute
    /// son histoire, la bannière de démarrage le disait, et aucune trace ne le portait.
    fn rythme(&self) -> &'static str {
        "presentation par le systeme"
    }

    /// La carte graphique qui dessine — son nom, et ce que le journal technique en dit
    /// (ECRAN-1, fiche 60) —, s'il y en a une.
    fn carte(&self) -> Option<(String, crate::boite_noire::enregistrement::Carte)> {
        None
    }

    /// **Y a-t-il une autre carte à essayer ?** (ARBITRE-6, fiche 139) Seulement quand l'autre
    /// préférence en ouvrirait une autre ; une présentation sans carte graphique n'en a aucune.
    /// Sans elle, l'arbitre n'a rien à arbitrer, et ne s'installe pas.
    fn deux_cartes(&self) -> bool {
        false
    }

    /// Combien d'images la chaîne garde en vol, quand elle en a une.
    ///
    /// Zéro veut dire « pas de chaîne » : la voie système remet son tampon au gestionnaire
    /// de fenêtres, qui n'en garde aucune.
    fn images_en_vol(&self) -> u32 {
        0
    }
}

/// Un pixel de `tiny-skia` dans le format que la fenêtre attend.
///
/// # Une opération par pixel plutôt que six
///
/// La version précédente lisait trois octets et les recomposait à coups de décalages et de
/// `ou`. Celle-ci dit la même chose en une fois : un pixel vaut `r,g,b,a` en mémoire, donc
/// `a<<24 | b<<16 | g<<8 | r` lu comme un mot ; l'échanger bout à bout donne
/// `r<<24 | g<<16 | b<<8 | a`, et un décalage de huit bits laisse exactement `r<<16 | g<<8 | b`.
/// Le processeur a une instruction pour l'échange d'octets, et le compilateur peut la
/// vectoriser — ce qu'une recomposition octet par octet lui interdit.
///
/// Mesuré : **7,83 → 5,47 ms en 4K**, 1,58 → 1,06 ms en 1080p.
pub fn pixel_fenetre(px: [u8; 4]) -> u32 {
    u32::from_le_bytes(px).swap_bytes() >> 8
}

/// La présentation par le processeur : convertir chaque pixel, puis remettre le tampon.
pub struct CpuPresenter {
    // La surface en dépend : le lâcher la briserait ; et chaque retour s'y refait (VIE-1).
    context: softbuffer::Context<Arc<Window>>,
    /// La surface, tant que le système la prête (VIE-1).
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
}

impl CpuPresenter {
    pub fn new(window: Arc<Window>) -> DesktopResult<Self> {
        let context = softbuffer::Context::new(window.clone())
            .map_err(|e| DesktopError::WindowError(format!("softbuffer::Context : {e}")))?;
        let surface = surface_sur(&context, window)?;
        Ok(Self {
            context,
            surface: Some(surface),
        })
    }
}

/// Une surface de `softbuffer` sur cette fenêtre — à la naissance, et à chaque retour (VIE-1).
fn surface_sur(
    context: &softbuffer::Context<Arc<Window>>,
    window: Arc<Window>,
) -> DesktopResult<softbuffer::Surface<Arc<Window>, Arc<Window>>> {
    softbuffer::Surface::new(context, window)
        .map_err(|e| DesktopError::WindowError(format!("softbuffer::Surface : {e}")))
}

impl Presenter for CpuPresenter {
    fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> DesktopResult<()> {
        let Some(surface) = &mut self.surface else {
            return Ok(());
        };
        surface
            .resize(width, height)
            .map_err(|e| DesktopError::WindowError(format!("surface.resize : {e}")))
    }

    fn lacher_la_surface(&mut self) {
        self.surface = None;
    }

    fn a_sa_surface(&self) -> bool {
        self.surface.is_some()
    }

    fn retrouver_la_surface(&mut self, fenetre: &Arc<Window>) -> DesktopResult<()> {
        self.surface = Some(surface_sur(&self.context, fenetre.clone())?);
        Ok(())
    }

    fn present(&mut self, pixmap: &Pixmap) -> DesktopResult<Issue> {
        let Some(surface) = &mut self.surface else {
            return Ok(Issue::Cachee);
        };
        let mut buffer = surface
            .buffer_mut()
            .map_err(|e| DesktopError::WindowError(format!("buffer_mut : {e}")))?;
        let (src, _) = pixmap.data().as_chunks::<4>();
        for (dst, chunk) in buffer.iter_mut().zip(src) {
            *dst = pixel_fenetre(*chunk);
        }
        crate::perf::stage("blit");
        buffer
            .present()
            .map_err(|e| DesktopError::WindowError(format!("present : {e}")))?;
        crate::perf::stage("present");
        // Cette voie n'a pas de chaîne d'images à refuser : ce qui part, part.
        Ok(Issue::Presentee)
    }

    fn nom(&self) -> &'static str {
        "processeur"
    }

    /// `softbuffer` remet le tampon au système, qui l'affiche quand il l'entend : rien ici ne
    /// décide du balayage, et prétendre le contraire serait une mesure inventée.
    fn rythme(&self) -> &'static str {
        "remise au systeme de fenetrage"
    }
}

#[cfg(test)]
mod tests;
