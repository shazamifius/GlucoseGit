//! **Dessiner par un autre moteur** : sa ligne dans « Réglages », et ses boutons (🐞 366).
//!
//! Un pilote peut dessiner faux sans tomber : des blocs de couleur, des traits perdus. Glucose ne peut pas le voir ; l'utilisateur,
//! si. OpenGL passe par un autre chemin du même pilote : l'essayer dit si c'est lui, et suffit parfois. Il n'est d'abord qu'à
//! l'essai ([`choix`]) : qui ne voit plus rien ferme Glucose, le rouvre, et retrouve l'image d'avant.

use crate::app::GlucoseApp;
use crate::present::echelle::choix::{self, Choix};
use crate::present::moteurs;
use crate::ui::question::Reponse;

const OPENGL: &str = "gl";

pub(super) const ESSAYER: Reponse = Reponse::Choix(6);
pub(super) const GARDER: Reponse = Reponse::Choix(7);
pub(super) const REVENIR: Reponse = Reponse::Choix(8);

/// Sous Windows, une fenêtre où Vulkan ou Direct3D a dessiné ne se donne plus à OpenGL : le choix attend l'ouverture suivante.
const TOUT_DE_SUITE: bool = !cfg!(windows);

/// **Les boutons qui font quelque chose ici.** Aucun où OpenGL est seul, absent, ou déjà pris faute de mieux.
fn boutons(
    actuel: &str,
    choix: &Choix,
    offerts: &[&str],
    tout_de_suite: bool,
) -> &'static [Reponse] {
    if !offerts.contains(&OPENGL) || offerts.len() < 2 {
        return &[];
    }
    match choix {
        Choix::Essai(_) if actuel == OPENGL && tout_de_suite => &[GARDER, REVENIR],
        // Ne pas le garder, c'est déjà revenir, à l'ouverture suivante.
        Choix::Essai(_) if actuel == OPENGL => &[GARDER],
        Choix::Aucun if actuel != OPENGL => &[ESSAYER],
        Choix::Aucun => &[],
        _ => &[REVENIR],
    }
}

/// « Dessiner comme avant » : où cette fenêtre ne peut pas changer de moteur, OpenGL y redevient un essai, que l'ouverture suivante
/// aura oublié ; et la fenêtre le dit.
fn au_retour(dessine: bool, tout_de_suite: bool) -> Choix {
    match dessine && !tout_de_suite {
        true => Choix::Essai(OPENGL.to_string()),
        false => Choix::Aucun,
    }
}

/// Le bouton, et sa phrase.
fn mots(bouton: Reponse) -> &'static str {
    match bouton {
        ESSAYER => "Dessiner par OpenGL",
        GARDER => "Garder OpenGL",
        _ => "Dessiner comme avant",
    }
}

fn phrase(actuel: &str, choix: &Choix) -> String {
    let par = moteurs::en_clair(actuel);
    match choix {
        Choix::Aucun => format!(
            "\nDessin : par {par}. Des taches ou des blocs de couleur à l'écran ? Essaie OpenGL."
        ),
        Choix::Promis(_) => {
            format!("\nDessin : par {par} ; par OpenGL, à l'essai, à la prochaine ouverture.")
        }
        Choix::Essai(_) => format!(
            "\nDessin : par {par}, à l'essai. Si tu ne le gardes pas, Glucose dessinera comme avant à sa prochaine ouverture."
        ),
        Choix::Garde(_) => format!("\nDessin : par {par}, c'est ton choix."),
    }
}

impl GlucoseApp {
    /// Le moteur qui dessine, s'il y a une carte.
    fn moteur(&self) -> Option<&'static str> {
        Some(self.presenter.as_ref()?.carte()?.1.moteur)
    }

    /// Sa ligne, et ses boutons ; rien quand il n'y a pas d'autre moteur à essayer.
    pub(super) fn moteur_dans_les_reglages(&self, choix: &mut Vec<(String, Reponse)>) -> String {
        let Some(actuel) = self.moteur() else {
            return String::new();
        };
        let offerts: Vec<&str> = (moteurs::ici().map(|(_, nom)| nom))
            .filter(|nom| choix::permet(nom))
            .collect();
        let choisi = choix::actuel();
        let boutons = boutons(actuel, &choisi, &offerts, TOUT_DE_SUITE);
        if boutons.is_empty() {
            return String::new();
        }
        choix.extend(boutons.iter().map(|b| (mots(*b).to_string(), *b)));
        phrase(actuel, &choisi)
    }

    /// **Un de ses boutons.** La fenêtre des réglages revient, et sa ligne dit ce qui est.
    pub(super) fn changer_de_moteur(&mut self, bouton: Reponse) {
        match bouton {
            GARDER => choix::garder(),
            ESSAYER if TOUT_DE_SUITE => {
                choix::choisir(Choix::Essai(OPENGL.to_string()));
                self.changer_la_presentation();
                if self.moteur() != Some(OPENGL) {
                    return self.dire_qu_opengl_ne_convient_pas();
                }
            }
            ESSAYER => choix::choisir(Choix::Promis(OPENGL.to_string())),
            _ => {
                let dessine = self.moteur() == Some(OPENGL);
                choix::choisir(au_retour(dessine, TOUT_DE_SUITE));
                if dessine && TOUT_DE_SUITE {
                    self.changer_la_presentation();
                }
            }
        }
        self.montrer_les_reglages();
    }

    fn dire_qu_opengl_ne_convient_pas(&mut self) {
        choix::ecarter(OPENGL);
        self.ui.show_alerte(
            "Cet appareil ne sait pas dessiner Glucose par OpenGL. Rien n'a changé.".to_string(),
        );
    }

    /// L'autre moteur prend la fenêtre, tout de suite.
    fn changer_la_presentation(&mut self) {
        self.mettre_le_travail_a_l_abri();
        let Some(window) = self.window.clone() else {
            return;
        };
        self.rouvrir_la_presentation(&window);
        if let Some(presenter) = self.presenter.take() {
            self.nommer_la_carte(presenter.as_ref(), &window);
            self.presenter = Some(presenter);
        }
        self.sonder();
    }

    /// **Un pilote peut fermer Glucose à l'instant où on l'ouvre** : ce qui est fait et ce qui se tape encore sont sur le disque
    /// avant. Un disque qui refuse l'a déjà dit, et le redira.
    fn mettre_le_travail_a_l_abri(&mut self) {
        self.garder_la_vue();
        if let Some(Err(e)) = self.disque.ecriture.as_ref().map(|e| e.synchroniser()) {
            crate::dire_erreur!("[Glucose] avant de changer de moteur : {e}");
        }
    }
}

#[cfg(test)]
mod tests;
