//! **L'aiguillage du clic** : le clic va au panneau qui le contient, et ce panneau dit ce
//! qu'il demande à l'application.

use super::{
    domains, organize, panneau_sous, plugins, pomodoro, preset, storyboard, temps, DockManager,
    OrganizeState, TabId,
};
use crate::params::{Pointer, ScaledRect, ScreenFrame};
use crate::typography::Typography;
use glucose_core::store::Store;

/// Ce qu'un clic dans un panneau demande à l'application. Les gestes qu'un panneau règle
/// lui-même — choisir un tri, cocher une densité, lancer le minuteur — rendent [`Handled`].
///
/// [`Handled`]: PanelClickResult::Handled
#[derive(Debug, Clone, PartialEq)]
pub enum PanelClickResult {
    Handled,
    /// `Appliquer` du panneau ORDONNER : réarranger les images du tableau.
    ApplyLayout(OrganizeState),
    /// Un geste du panneau STORYBOARD, à faire par `interactions::storyboard` (STORYBOARD-1).
    Storyboard(storyboard::StoryboardIntent),
    /// « Installer un plugin… » du panneau Plugins.
    InstallPlugin,
    ManagePlugins,
    /// Un geste du panneau DOMAINES, à traduire en commande par `interactions::domains`.
    Domain(domains::DomainIntent),
    /// Un geste de la Time Machine, à traduire par `interactions::temps`.
    Temps(temps::TempsIntent),
    /// Armer un gabarit, ou retirer celui du tableau (PRESET-1).
    Gabarit(preset::GabaritIntent),
    /// Un clic sur une ligne de l'ARBRE : voir ce nœud (fiche 235).
    Arbre(super::arbre::ArbreIntent),
    /// Un geste du tiroir DISCUSSION, à faire par la boucle (fiche 129).
    Discussion(super::discussion::DiscussionIntent),
}

impl PanelClickResult {
    /// **Se fait-il pendant qu'on regarde le passé ?** (🐞 31, fiche 399) Regarder, se déplacer,
    /// parler aux IA (elles travaillent au présent) : oui ; ce qui changerait le document : non.
    /// Sans joker : un panneau ajouté choisit son camp pour compiler.
    pub fn se_fait_dans_le_passe(&self) -> bool {
        match self {
            Self::Handled | Self::Temps(_) | Self::Arbre(_) | Self::Discussion(_) => true,
            Self::InstallPlugin | Self::ManagePlugins => true,
            Self::ApplyLayout(_) | Self::Storyboard(_) | Self::Domain(_) | Self::Gabarit(_) => {
                false
            }
        }
    }
}

pub fn handle_dock_click(
    dock: &mut DockManager,
    store: &Store,
    typo: &Typography,
    screen: ScreenFrame,
    pointer: Pointer,
) -> Option<PanelClickResult> {
    let (tab, frame) = panneau_sous(dock, store, screen, pointer)?;
    Some(click_panel(dock, store, typo, tab, frame, pointer))
}

fn click_panel(
    dock: &mut DockManager,
    store: &Store,
    typo: &Typography,
    tab: TabId,
    frame: ScaledRect,
    pointer: Pointer,
) -> PanelClickResult {
    match tab {
        TabId::Organize => {
            let layout = organize::layout_organize_panel(frame, typo);
            match organize::click_organize_panel(&mut dock.organize, &layout, pointer) {
                organize::OrganizeClick::Apply(state) => PanelClickResult::ApplyLayout(state),
                organize::OrganizeClick::Handled => PanelClickResult::Handled,
            }
        }
        TabId::Pomodoro => {
            let layout = pomodoro::layout_pomodoro_panel(frame, typo);
            pomodoro::click_pomodoro_panel(&mut dock.pomodoro, &layout, pointer);
            PanelClickResult::Handled
        }
        TabId::Storyboard => {
            // Le panneau lit son miroir, tel que l'image d'avant l'a montré (fiche 67).
            let contenu = dock.storyboard.contenu.clone();
            let layout = storyboard::layout_storyboard_panel(frame, &dock.storyboard, &contenu);
            let ce_qui = (&layout, &contenu);
            storyboard::click_storyboard_panel(&mut dock.storyboard, ce_qui, pointer)
                .map_or(PanelClickResult::Handled, PanelClickResult::Storyboard)
        }
        TabId::Plugins => {
            let layout = plugins::layout_plugins_panel(frame);
            match plugins::click_plugins_panel(&layout, pointer) {
                plugins::PluginsClick::InstallRequested => PanelClickResult::InstallPlugin,
                plugins::PluginsClick::ManageRequested => PanelClickResult::ManagePlugins,
                plugins::PluginsClick::Handled => PanelClickResult::Handled,
            }
        }
        // Un clic arme un gabarit, ou retire celui que le tableau suit ; ailleurs, il est
        // consommé, pour ne pas traverser le panneau jusqu'au canevas.
        TabId::Preset => {
            let contenu = preset::Contenu::du(store);
            let layout = preset::layout_presets_panel(frame, &contenu);
            preset::click_presets_panel(&layout, &contenu, (pointer.x, pointer.y))
                .map_or(PanelClickResult::Handled, PanelClickResult::Gabarit)
        }
        TabId::Domains => {
            let layout = domains::layout_domains_panel(frame, store, &dock.domains);
            let has_selection =
                !store.selected_annotation_ids.is_empty() || !store.selected_image_ids.is_empty();
            match domains::hit_domains_panel(&layout, store, pointer, has_selection) {
                Some(intent) => PanelClickResult::Domain(intent),
                None => PanelClickResult::Handled,
            }
        }
        TabId::Arbre => {
            let layout = super::arbre::layout_arbre_panel(frame, &dock.arbre);
            super::arbre::click_arbre_panel(&dock.arbre, &layout, pointer)
                .map_or(PanelClickResult::Handled, PanelClickResult::Arbre)
        }
        TabId::Discussion => {
            use super::discussion as d;
            let layout = d::layout_discussion_panel(frame, &dock.discussion);
            d::click_discussion_panel(&dock.discussion, &layout, pointer)
                .map_or(PanelClickResult::Handled, PanelClickResult::Discussion)
        }
        TabId::Temps => {
            let layout = temps::layout_temps_panel(frame, &dock.temps);
            match temps::click_temps_panel(&dock.temps, &layout, pointer) {
                Some(intent) => PanelClickResult::Temps(intent),
                None => PanelClickResult::Handled,
            }
        }
    }
}

/// **Un texte s'écrit-il sous ce point ?** Le champ de la discussion, qu'un toucher ouvre ; le nom d'un domaine qu'on renomme, celui
/// d'un jalon qu'on note, tant qu'on les écrit. Les nombres ont leur loi ([`super::champ::champ_sous`]).
pub fn un_texte_s_ecrit_sous(
    (dock, store): (&DockManager, &Store),
    screen: ScreenFrame,
    pointer: Pointer,
) -> bool {
    let Some((tab, frame)) = panneau_sous(dock, store, screen, pointer) else {
        return false;
    };
    let (x, y) = (pointer.x, pointer.y);
    match tab {
        TabId::Discussion => {
            let l = super::discussion::layout_discussion_panel(frame, &dock.discussion);
            l.champ.contains(x, y) && !l.coller.is_some_and(|c| c.contains(x, y))
        }
        TabId::Temps => {
            let pied = temps::layout_temps_panel(frame, &dock.temps).pied;
            dock.temps.nom.is_some() && pied.contains(x, y)
        }
        TabId::Domains => {
            let renomme = dock.domains.rename.as_ref().map(|r| r.domain_id.as_str());
            let lignes = domains::layout_domains_panel(frame, store, &dock.domains).rows;
            let ecrite = |c: &domains::Cible| matches!(c, domains::Cible::Ici(id) if Some(id.as_str()) == renomme);
            (lignes.iter()).any(|l| l.name.contains(x, y) && ecrite(&l.cible))
        }
        _ => false,
    }
}
