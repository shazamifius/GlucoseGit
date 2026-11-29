//! **La roue sur une couleur de l'interface** (THEME-2, fiche 221) : « Couleur de l'interface… »
//! l'ouvre sur une couleur du thème. Elle la change en direct — le thème est dans la clé de chaque
//! texture et de chaque cache (fiche 221 § 2 bis), rien ne se vide ; Entrée écrit sa ligne dans
//! `theme.txt`, à sa place, le reste et ses commentaires intacts ; Échap rend le thème d'avant ;
//! Retour arrière retire la ligne — la couleur du preset revient.
//!
//! Le fichier est lu une fois, à l'ouverture : glisser ne relit rien du disque. Il n'y a rien à
//! protéger d'une ligne fausse écrite à la main — seule la ligne de cette couleur change, la sienne
//! reste telle qu'il l'a écrite ; un fichier qui ne se lit pas, en revanche, ne s'écrit pas (on
//! l'écraserait) : le changement vaut pour la session, et le message le dit.

use super::RoueOuverte;
use crate::app::GlucoseApp;
use glucose_core::couleur::roue::PlaceDansLaRoue;
use glucose_core::couleur::Oklch;
use tiny_skia::Color;

/// **Ce que la roue colore, quand c'est l'interface** : le nom de la couleur, le texte de sa couche
/// lu à l'ouverture (ou pourquoi il ne se lit pas), et l'opacité de la couleur — la roue ne règle
/// que la teinte et la clarté, `#rrggbbaa` garde son `aa`.
pub struct SurLInterface {
    pub nom: &'static str,
    couche: Result<String, String>,
    alpha: u8,
}

impl GlucoseApp {
    /// **Ouvre la roue sur cette couleur de l'interface**, et dit ce qu'on y fait.
    pub(crate) fn ouvrir_la_roue_sur_l_interface(&mut self, nom: &'static str) {
        let Some(couleur) = self.renderer.theme.couleur_nommee(nom) else {
            return;
        };
        let u8 = couleur.to_color_u8();
        let avant = (u8.red(), u8.green(), u8.blue());
        let place = PlaceDansLaRoue::de(Oklch::des_octets(avant), 0.0);
        let mut roue = RoueOuverte::sur(place, Some(avant), self.ui.scale_factor, None);
        roue.interface = Some(SurLInterface {
            nom,
            couche: self.sa_couche_de_theme(),
            alpha: u8.alpha(),
        });
        self.ui.roue = Some(roue);
        let dit = crate::theme::les_couleurs_dites()
            .into_iter()
            .find(|(n, _)| *n == nom)
            .map_or(nom, |(_, dit)| dit);
        self.ui.show_toast(format!(
            "Couleur de l'interface — {dit} ({nom}) : Entrée la garde, Échap renonce, Retour \
             arrière rend celle du preset."
        ));
        self.mark_dirty();
    }

    /// **Ce que la roue montre, sur l'interface** : le thème que sa couche composerait avec
    /// cette couleur — rien ne s'écrit.
    pub(super) fn reposer_l_interface(&mut self) {
        if let Some((theme, _)) = self.ui.roue.as_ref().and_then(couche_de_la_roue) {
            self.renderer.theme = self.theme_sur(&theme).0;
        }
        self.mark_dirty();
    }

    /// **Entrée, sur l'interface** : sa couche s'écrit, avec la ligne de cette couleur.
    pub(super) fn valider_l_interface(&mut self, roue: &RoueOuverte) {
        let (Some(sur), Some((texte, message))) = (&roue.interface, couche_de_la_roue(roue)) else {
            return;
        };
        let chemin = self.disque.theme.clone();
        let protege = sur.couche.as_ref().err().cloned();
        self.ecrire_sa_couche(&chemin, protege.as_deref(), &texte, message, false);
    }

    /// **Échap, sur l'interface** : le thème d'avant la roue revient.
    pub(super) fn annuler_l_interface(&mut self, roue: &RoueOuverte) {
        if let Some(sur) = &roue.interface {
            let couche = sur.couche.clone().unwrap_or_default();
            self.renderer.theme = self.theme_sur(&couche).0;
        }
    }
}

/// **Sa couche, la couleur de la roue posée**, et ce qu'Entrée en dira — rien si la roue n'a pas
/// touché la couleur.
fn couche_de_la_roue(roue: &RoueOuverte) -> Option<(String, String)> {
    let sur = roue.interface.as_ref().filter(|_| roue.couleur_touchee)?;
    let couleur = roue
        .apres
        .map(|(r, g, b)| Color::from_rgba8(r, g, b, sur.alpha));
    let couche = sur.couche.as_deref().unwrap_or_default();
    let texte = crate::theme::avec_la_couleur(couche, sur.nom, couleur);
    let message = match couleur {
        Some(c) => format!("{} : {}", sur.nom, crate::theme::hexadecimal(c)),
        None => format!("{} : celle du preset", sur.nom),
    };
    Some((texte, message))
}

#[cfg(test)]
#[path = "interface_tests.rs"]
mod tests;
