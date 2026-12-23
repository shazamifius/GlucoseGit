//! **Le geste retour referme ce qui est ouvert** (🐞 249), le plus récent d'abord, un à la fois ; puis il
//! remonte d'un dossier ; rien d'ouvert, il quitte Glucose — c'est Android qui le fait, et il le montre
//! d'avance ([`crate::plateforme::retour`]).
//!
//! **Le plus récent** : à chaque tour de boucle, ce qui vient de s'ouvrir se pose sur ce qui l'était
//! déjà. Aucune commande n'a donc à dire qu'elle ouvre quelque chose.

use super::GlucoseApp;
use crate::dock::TabId;
use crate::plateforme::retour;
use crate::ui::ActiveTool;
use winit::keyboard::{Key, NamedKey};

/// **Ce qui peut être ouvert**, de ce qui passe dessous à ce qui passe dessus : l'ordre de ceux qu'on
/// découvre au même instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ouvert {
    /// Où l'on est : un tableau dans un dossier, par sa profondeur, ou une membrane. On ne le quitte
    /// qu'une fois tout le reste refermé.
    Niveau(usize),
    Membrane,
    Passe,
    Zen,
    Frise,
    Tiroir(TabId),
    /// Ce qui est choisi : sa barre est à l'écran.
    Choix,
    Rail,
    Liens,
    /// L'outil en main, ou ce qui attend qu'on le pose.
    Outil,
    /// Ce qui tient le clavier : une saisie, une question, la palette, la roue, une lecture.
    Clavier,
    Menu,
}

impl Ouvert {
    fn est_un_lieu(self) -> bool {
        matches!(self, Self::Niveau(_) | Self::Membrane)
    }
}

/// Ce qui est ouvert, le plus récent en dernier, et ce qu'on a dit au système.
#[derive(Debug, Default)]
pub struct Retour {
    ouverts: Vec<Ouvert>,
    dit: Option<bool>,
}

impl GlucoseApp {
    /// **À chaque tour de boucle** : ce qui s'est ouvert ou refermé, les retours venus d'Android, et ce
    /// qu'il doit savoir pour le prochain.
    pub(crate) fn suivre_le_retour(&mut self) {
        self.voir_ce_qui_est_ouvert();
        for _ in 0..retour::demandes() {
            self.revenir_d_un_cran();
        }
        let oui = !self.toucher.retour.ouverts.is_empty();
        if self.toucher.retour.dit != Some(oui) {
            self.toucher.retour.dit = Some(oui);
            retour::dire_s_il_se_prend(oui);
        }
    }

    /// **Un retour** : referme le plus récent. Rend ce qu'il a refermé ; rien, il n'y avait rien.
    pub(crate) fn revenir_d_un_cran(&mut self) -> Option<Ouvert> {
        self.voir_ce_qui_est_ouvert();
        let dessus = *self.toucher.retour.ouverts.last()?;
        self.refermer(dessus);
        self.voir_ce_qui_est_ouvert();
        self.sonder();
        Some(dessus)
    }

    fn voir_ce_qui_est_ouvert(&mut self) {
        let ici = self.ce_qui_est_ouvert();
        let pile = &mut self.toucher.retour.ouverts;
        pile.retain(|o| ici.contains(o));
        pile.extend(
            (ici.iter())
                .filter(|o| !pile.contains(o))
                .copied()
                .collect::<Vec<_>>(),
        );
        // Un dossier où l'on entre, un tiroir ouvert, se quitte après lui.
        pile.sort_by_key(|o| !o.est_un_lieu());
    }

    fn ce_qui_est_ouvert(&self) -> Vec<Ouvert> {
        let mut ici: Vec<Ouvert> = (1..=self.store.folder_stack.len())
            .map(Ouvert::Niveau)
            .collect();
        let (ui, dock) = (&self.ui, &self.dock_manager);
        let seuls = [
            (Ouvert::Membrane, self.focus.membrane().is_some()),
            (Ouvert::Passe, dock.temps.regarde.is_some()),
            (Ouvert::Zen, ui.zen),
            (Ouvert::Frise, ui.frise.is_some()),
        ];
        let dessus = [
            (Ouvert::Choix, self.store.compte_de_la_selection() > 0),
            (Ouvert::Rail, ui.rail.ouvert),
            (Ouvert::Liens, self.store.fenetre_des_liens().is_some()),
            (
                Ouvert::Outil,
                ui.active_tool != ActiveTool::Select || ui.placement.attend(),
            ),
            (Ouvert::Clavier, self.le_clavier_est_tenu()),
            (Ouvert::Menu, ui.context_menu_at.is_some()),
        ];
        let vrais = |t: &[(Ouvert, bool)]| -> Vec<Ouvert> {
            t.iter().filter(|(_, oui)| *oui).map(|(o, _)| *o).collect()
        };
        ici.extend(vrais(&seuls));
        ici.extend(
            dock.gauche
                .iter()
                .chain(&dock.droite)
                .map(|t| Ouvert::Tiroir(*t)),
        );
        ici.extend(vrais(&dessus));
        ici
    }

    /// Une frappe irait-elle d'abord ailleurs qu'au canevas ? Les mêmes que
    /// [`Self::prendre_la_touche`], puis le nom d'un domaine et le texte qu'on écrit.
    fn le_clavier_est_tenu(&self) -> bool {
        let (ui, dock) = (&self.ui, &self.dock_manager);
        ui.lecture.is_some()
            || ui.question.is_some()
            || ui.roue.is_some()
            || ui.ancrage.is_some()
            || ui.onglets.renomme.is_some()
            || dock.temps.nom.is_some()
            || dock.discussion.tape
            || dock.champ.is_some()
            || dock.domains.rename.is_some()
            || self.editing_session.is_some()
    }

    fn refermer(&mut self, quoi: Ouvert) {
        match quoi {
            Ouvert::Niveau(n) => {
                let (largeur, hauteur) = self.taille_de_la_fenetre();
                let ecran = self.screen_frame(largeur, hauteur);
                self.remonter_au_niveau(n - 1, ecran);
            }
            Ouvert::Membrane => _ = self.sortir_de_la_membrane(),
            Ouvert::Passe => self.revenir_au_present(),
            Ouvert::Zen => self.basculer_le_mode_zen(),
            Ouvert::Frise => self.basculer_la_frise(),
            Ouvert::Tiroir(TabId::Temps) => self.basculer_la_machine(),
            Ouvert::Tiroir(t) => self.dock_manager.dismiss_tab(t),
            Ouvert::Choix => self.store.clear_selection(),
            Ouvert::Rail => self.ui.rail.ouvert = false,
            Ouvert::Liens => _ = self.fermer_la_fenetre_des_liens(),
            Ouvert::Outil => _ = self.renoncer_a_poser() || self.lacher_l_outil(),
            // La réponse d'Échap : « Annuler », ou aucune (POPUP-1). Un texte, lui, se garde.
            Ouvert::Clavier => {
                let echap = Key::Named(NamedKey::Escape);
                let _ = self.prendre_la_touche(&echap, true, None)
                    || self.handle_domain_rename_input(&echap)
                    || self.saisie_prend(&echap, true, None);
            }
            Ouvert::Menu => self.ui.context_menu_at = None,
        }
    }
}

#[cfg(test)]
mod tests;
