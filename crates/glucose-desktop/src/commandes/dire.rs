//! **Un geste se dit par la main qui est là** (🐞 124, fiche 572) : au clavier, son accord ; sous un doigt, le geste du
//! doigt. « S'annule par Ctrl+Z » ne veut rien dire sur un téléphone.

use super::Commande;
use crate::app::GlucoseApp;
use glucose_core::raccourcis::Clavier;

/// **La touche des raccourcis dans une phrase écrite d'avance**, à mettre dans un `concat!` : `Cmd` sur un Mac (🐞 374).
/// Un accord, lui, se dit par `Accord::dire`.
#[cfg(target_os = "macos")]
macro_rules! ctrl {
    () => {
        "Cmd"
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! ctrl {
    () => {
        "Ctrl"
    };
}
pub(crate) use ctrl;

/// Le menu qui porte « Enregistrer », et comment un doigt l'ouvre ; une macro, pour les phrases `const` aussi.
macro_rules! par_le_menu_du_vide {
    () => {
        " (menu : deux touchers dans le vide)"
    };
}
pub(crate) use par_le_menu_du_vide;

/// Cet appareil se tient dans la main : ni clavier, ni souris.
pub const AU_DOIGT: bool = cfg!(target_os = "android");

/// **Une phrase qui nomme une touche fixe** (`Entrée`, `Échap`, un clic), et la même pour un doigt.
pub const fn selon_la_main(au_clavier: &'static str, au_doigt: &'static str) -> &'static str {
    choisie(AU_DOIGT, au_clavier, au_doigt)
}

const fn choisie(doigt: bool, clavier: &'static str, main: &'static str) -> &'static str {
    if doigt {
        main
    } else {
        clavier
    }
}

/// Les commandes qui ont leur geste sous les doigts (GESTES-1).
fn geste_du_doigt(commande: Commande) -> Option<&'static str> {
    match commande {
        Commande::Annuler => Some("un toucher à deux doigts"),
        Commande::Retablir => Some("un toucher à trois doigts"),
        _ => None,
    }
}

/// **Comment demander cette commande, dit à qui lit un message** : au clavier, son premier accord — celui de ses
/// raccourcis, pas celui d'usine ; sous un doigt, son geste ; sans l'un ni l'autre, son nom et le menu qui l'offre. Un doigt n'a pas de
/// clic droit, et l'interface neuve n'a pas de bouton pour lui : la phrase dit le geste qui ouvre ce menu (fiche 744).
pub fn dire_la_commande(clavier: &Clavier, commande: Commande) -> String {
    dire(clavier, commande, AU_DOIGT)
}

fn dire(clavier: &Clavier, commande: Commande, doigt: bool) -> String {
    let du_doigt = geste_du_doigt(commande).filter(|_| doigt);
    du_doigt
        .map(str::to_string)
        .or_else(|| accord_a_montrer(clavier, commande, doigt))
        .unwrap_or_else(|| {
            let menu = choisie(doigt, " (menu)", par_le_menu_du_vide!());
            format!("« {} »{menu}", commande.nom())
        })
}

/// **Le raccourci d'une chose que la phrase nomme déjà** : « la Time Machine (Ctrl+H) » ; sans accord, rien de plus.
pub fn entre_parentheses(clavier: &Clavier, commande: Commande) -> String {
    raccourci_a_montrer(clavier, commande).map_or_else(String::new, |a| format!(" ({a})"))
}

/// **Le raccourci à écrire à côté d'une commande** (🐞 418) : sous un doigt, aucun. Tout ce qui en montre un passe par ici.
pub fn raccourci_a_montrer(clavier: &Clavier, commande: Commande) -> Option<String> {
    accord_a_montrer(clavier, commande, AU_DOIGT)
}

/// Le même, pour un menu qu'un doigt vient d'ouvrir sur un ordinateur.
pub fn accord_a_montrer(clavier: &Clavier, commande: Commande, doigt: bool) -> Option<String> {
    let accords = clavier.accords_de(&commande.id());
    accords.first().filter(|_| !doigt).map(|a| a.dire())
}

impl GlucoseApp {
    /// Comment annuler, dit à qui lit : « Ctrl+Z », ou « un toucher à deux doigts ».
    pub(crate) fn dire_annuler(&self) -> String {
        dire_la_commande(&self.ui.clavier, Commande::Annuler)
    }
}

/// La phrase commence par ce mot.
pub(crate) fn majuscule(texte: &str) -> String {
    let mut lettres = texte.chars();
    lettres.next().map_or_else(String::new, |p| {
        p.to_uppercase().chain(lettres).collect::<String>()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Au téléphone, aucune touche** : annuler et rétablir disent leurs doigts, le reste son nom ; au clavier, l'accord.
    #[test]
    fn main_1_une_commande_se_dit_par_la_main_qui_est_la() {
        let (clavier, _) = crate::commandes::clavier_de_glucose();
        let dit = |c, doigt| dire(&clavier, c, doigt);
        assert_eq!(dit(Commande::Annuler, false), concat!(ctrl!(), "+Z"));
        assert_eq!(ctrl!(), glucose_core::raccourcis::COMMANDE);
        assert_eq!(dit(Commande::Annuler, true), "un toucher à deux doigts");
        assert_eq!(dit(Commande::Retablir, true), "un toucher à trois doigts");
        assert_eq!(
            dit(Commande::Enregistrer, true),
            "« Enregistrer » (menu : deux touchers dans le vide)"
        );
        let montre = |doigt| accord_a_montrer(&clavier, Commande::TimeMachine, doigt);
        // Sur Mac aussi : `Cmd+H` y masque la fenêtre, le système le garde pour lui.
        assert_eq!(montre(false).as_deref(), Some("Ctrl+H"));
        assert_eq!(montre(true), None);
        assert_eq!(choisie(true, "Entrée", "touche"), "touche");
        assert_eq!(choisie(false, "Entrée", "touche"), "Entrée");
    }
}
