//! **Dessiner par un autre moteur** : sa ligne dans « Réglages », et ses boutons (🐞 366).
//!
//! Un pilote peut dessiner faux sans tomber : des blocs de couleur, des traits perdus. Glucose ne peut pas le voir ; l'utilisateur,
//! si. OpenGL passe par un autre chemin du même pilote : l'essayer dit si c'est lui, et suffit parfois. Il n'est d'abord qu'à
//! l'essai ([`choix`]) : qui ne voit plus rien ferme Glucose, le rouvre, et retrouve l'image d'avant.
//!
//! Sur une puce où Vulkan peut figer l'appareil ([`puces`], 🐞 483), OpenGL dessine déjà : c'est Vulkan qui s'essaie, et la
//! fenêtre dit d'abord ce qu'on risque.

use crate::app::GlucoseApp;
use crate::present::echelle::choix::{self, Choix};
use crate::present::{moteurs, puces};
use crate::ui::question::Reponse;

const OPENGL: &str = "gl";
const VULKAN: &str = "vulkan";

/// **L'autre moteur, celui qu'on propose** : OpenGL, ou Vulkan là où Glucose l'évite.
fn autre(evite: bool) -> &'static str {
    match evite {
        true => VULKAN,
        false => OPENGL,
    }
}

pub(super) const ESSAYER: Reponse = Reponse::Choix(6);
pub(super) const GARDER: Reponse = Reponse::Choix(7);
pub(super) const REVENIR: Reponse = Reponse::Choix(8);

/// **Cette fenêtre peut-elle changer de moteur sans se fermer ?** Sinon le choix attend l'ouverture suivante. Sous Windows, une fenêtre
/// où Vulkan ou Direct3D a dessiné ne se donne plus à OpenGL. Et là où le processeur dessine, la fenêtre reste la sienne : Android
/// refuse d'y ouvrir Vulkan (`ERROR_NATIVE_WINDOW_IN_USE_KHR`), et `wgpu` en meurt (🐞 483).
fn tout_de_suite(actuel: &str) -> bool {
    !cfg!(windows) && actuel != moteurs::PROCESSEUR
}

/// **Les boutons qui font quelque chose ici.** Aucun où OpenGL est seul, absent, ou déjà pris faute de mieux. Sans Vulkan, il reste
/// toujours le processeur.
fn boutons(
    (actuel, autre): (&str, &str),
    choix: &Choix,
    offerts: &[&str],
    tout_de_suite: bool,
) -> &'static [Reponse] {
    if !offerts.contains(&autre) || offerts.len() < 2 && autre == OPENGL {
        return &[];
    }
    match choix {
        Choix::Essai(_) if actuel == autre && tout_de_suite => &[GARDER, REVENIR],
        // Ne pas le garder, c'est déjà revenir, à l'ouverture suivante.
        Choix::Essai(_) if actuel == autre => &[GARDER],
        Choix::Aucun if actuel != autre => &[ESSAYER],
        Choix::Aucun => &[],
        _ => &[REVENIR],
    }
}

/// « Dessiner comme avant » : où cette fenêtre ne peut pas changer de moteur, le choisi y redevient un essai, que l'ouverture
/// suivante aura oublié ; et la fenêtre le dit.
fn au_retour(autre: &str, dessine: bool, tout_de_suite: bool) -> Choix {
    match dessine && !tout_de_suite {
        true => Choix::Essai(autre.to_string()),
        false => Choix::Aucun,
    }
}

/// Le bouton, et sa phrase.
fn mots(bouton: Reponse, autre: &str) -> String {
    let nom = moteurs::en_clair(autre);
    match bouton {
        ESSAYER if autre == VULKAN => format!("Essayer {nom} quand même"),
        ESSAYER => format!("Dessiner par {nom}"),
        GARDER => format!("Garder {nom}"),
        _ => "Dessiner comme avant".to_string(),
    }
}

fn phrase((actuel, autre): (&str, &str), choix: &Choix) -> String {
    let par = moteurs::en_clair(actuel);
    match choix {
        Choix::Aucun if autre == VULKAN => format!(
            "\nDessin : par {par}. Sur cette puce graphique, Vulkan peut figer l'appareil entier : écran noir, et il faut le \
             rallumer de force. Ne l'essaie que si Glucose se dessine mal ou trop lentement."
        ),
        Choix::Aucun => format!(
            "\nDessin : par {par}. Des taches ou des blocs de couleur à l'écran ? Essaie OpenGL."
        ),
        Choix::Promis(_) => {
            let nom = moteurs::en_clair(autre);
            format!("\nDessin : par {par} ; par {nom}, à l'essai, à la prochaine ouverture.")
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
        let autre = autre(puces::ici());
        let sans_carte = (autre == VULKAN).then_some(moteurs::PROCESSEUR);
        let Some(actuel) = self.moteur().or(sans_carte) else {
            return String::new();
        };
        let offerts: Vec<&str> = (moteurs::ici().map(|(_, nom)| nom))
            .filter(|nom| choix::permet(nom))
            .collect();
        let choisi = choix::actuel().pour(autre);
        let boutons = boutons((actuel, autre), &choisi, &offerts, tout_de_suite(actuel));
        if boutons.is_empty() {
            return String::new();
        }
        choix.extend(boutons.iter().map(|b| (mots(*b, autre), *b)));
        phrase((actuel, autre), &choisi)
    }

    /// **Un de ses boutons.** La fenêtre des réglages revient, et sa ligne dit ce qui est.
    pub(super) fn changer_de_moteur(&mut self, bouton: Reponse) {
        let autre = autre(puces::ici());
        let tout_de_suite = tout_de_suite(self.moteur().unwrap_or(moteurs::PROCESSEUR));
        match bouton {
            GARDER => choix::garder(),
            ESSAYER if tout_de_suite => {
                choix::choisir(Choix::Essai(autre.to_string()));
                self.changer_la_presentation();
                if self.moteur() != Some(autre) {
                    return self.dire_qu_il_ne_convient_pas(autre);
                }
            }
            ESSAYER => choix::choisir(Choix::Promis(autre.to_string())),
            _ => {
                let dessine = self.moteur() == Some(autre);
                choix::choisir(au_retour(autre, dessine, tout_de_suite));
                if dessine && tout_de_suite {
                    self.changer_la_presentation();
                }
            }
        }
        self.montrer_les_reglages();
    }

    fn dire_qu_il_ne_convient_pas(&mut self, autre: &str) {
        choix::ecarter(autre);
        let nom = moteurs::en_clair(autre);
        self.ui.show_alerte(format!(
            "Cet appareil ne sait pas dessiner Glucose par {nom}. Rien n'a changé."
        ));
    }

    /// **La carte graphique est perdue** : le processeur prend la fenêtre jusqu'à la fermeture, et Glucose le dit. La rouvrir la
    /// perdrait sans doute encore, et sur un téléphone, une carte qui se perd peut arrêter l'appareil.
    pub(super) fn se_passer_de_la_carte(&mut self) {
        self.passer_au_processeur(
            "La carte graphique s'est arrêtée. Glucose dessine sans elle, plus lentement, jusqu'à ce que tu le fermes.",
        );
    }

    fn passer_au_processeur(&mut self, pourquoi: &str) {
        self.lancement.sans_carte = true;
        self.presenter = None;
        self.changer_la_presentation();
        self.ui.show_alerte(pourquoi);
    }

    /// **La carte a refusé de la place** (🐞 532) : ce qui devait y entrer manque à l'écran. Une présentation neuve lâche tout ce que
    /// Glucose y tenait, et recommence. Refusée encore avant d'avoir montré une vue entière, elle laisse la fenêtre au processeur :
    /// lent vaut mieux que troué.
    pub(super) fn refaire_la_place(&mut self) {
        if std::mem::replace(&mut self.lancement.place_refaite, true) {
            self.passer_au_processeur(
                "La carte graphique n'a plus de place. Glucose dessine sans elle, plus lentement, jusqu'à ce que tu le fermes.",
            );
            return;
        }
        self.presenter = None;
        self.changer_la_presentation();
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
