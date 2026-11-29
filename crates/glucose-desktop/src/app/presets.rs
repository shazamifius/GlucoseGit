//! **Son preset** (PRESET-2, fiche 219) : `preset.txt` nomme celui qu'il a choisi, « Preset… »
//! (la palette) en choisit un autre. Ses raccourcis et ses tiroirs changent aussitôt ; **ses
//! couleurs, au lancement suivant** — les tuiles du canevas, la bande et les tiroirs gardent leurs
//! pixels par contenu, pas par thème, et un thème changé en cours de session laisserait des
//! morceaux de l'ancien : le message le dit plutôt que de le montrer à moitié.

use super::GlucoseApp;
use crate::presets::{self, Preset};
use crate::theme::Faute;
use crate::ui::question::{Question, Reponse, Suite};

impl GlucoseApp {
    /// **Lit le preset choisi**, avant ses couches. Aucun fichier : celui de Glucose. Un nom
    /// qu'aucun preset ne porte plus se dit, et Glucose reprend le sien.
    pub(crate) fn charger_le_preset(&mut self) {
        let nom = std::fs::read_to_string(&self.disque.preset).unwrap_or_default();
        let nom = nom.lines().next().unwrap_or_default().trim().to_string();
        let trouve = presets::connus(&self.disque.presets)
            .into_iter()
            .find(|p| p.nom == nom);
        if trouve.is_none() && !nom.is_empty() {
            self.ui.ajouter_au_toast(format!(
                "Ton preset « {nom} » ({}) n'existe plus : celui de Glucose",
                presets::FICHIER
            ));
        }
        self.disque.preset_choisi = trouve.unwrap_or_else(Preset::de_glucose);
        self.dire_les_fautes_du_preset();
    }

    /// Ce qui ne va pas dans les couches du preset choisi — le sien, écrit à la main.
    fn dire_les_fautes_du_preset(&mut self) {
        let preset = &self.disque.preset_choisi;
        let raccourcis = glucose_core::raccourcis::Couche::lire("preset", &preset.raccourcis).1;
        let raccourcis = raccourcis.into_iter().map(|e| Faute {
            ligne: e.ligne,
            raison: e.raison,
        });
        let fautes = [
            ("raccourcis", raccourcis.collect::<Vec<_>>()),
            ("theme", crate::theme::Theme::dark().poser(&preset.theme)),
            (
                "disposition",
                crate::dock::Disposition::de_glucose().poser(&preset.disposition),
            ),
        ];
        let dits: Vec<String> = fautes
            .iter()
            .filter_map(|(couche, f)| Faute::dire(f).map(|d| format!("{couche}.txt, {d}")))
            .collect();
        if !dits.is_empty() {
            let message = format!("Le preset « {} » : {}", preset.nom, dits.join(" ; "));
            self.ui.ajouter_au_toast(message);
        }
    }

    /// **« Preset… »** : chacun est un bouton, le choisi en évidence.
    pub(crate) fn demander_le_preset(&mut self) {
        let connus = presets::connus(&self.disque.presets);
        let noms: Vec<String> = connus.into_iter().map(|p| p.nom).collect();
        let focus = noms
            .iter()
            .position(|n| *n == self.disque.preset_choisi.nom)
            .unwrap_or_default();
        let mut choix: Vec<(String, Reponse)> = noms
            .iter()
            .enumerate()
            .map(|(i, nom)| (nom.clone(), Reponse::Choix(i)))
            .collect();
        choix.push(("Annuler".into(), Reponse::Annuler));
        let question = Question {
            titre: "Preset".into(),
            texte: format!(
                "L'interface entière : raccourcis, tiroirs, couleurs. Les tiens restent \
                 au-dessus. Aujourd'hui : {}. Les tiens vivent dans « {} », un dossier par preset \
                 (raccourcis.txt, theme.txt, disposition.txt).",
                self.disque.preset_choisi.nom,
                self.disque.presets.display()
            ),
            choix,
            focus,
            ..Default::default()
        };
        self.demander(question, Suite::Preset(noms));
    }

    /// **Le preset choisi** : retenu dans `preset.txt`, ses raccourcis et ses tiroirs posés
    /// aussitôt sous les siens.
    pub(crate) fn choisir_le_preset(&mut self, noms: &[String], reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        let Some(preset) = noms.get(i).and_then(|nom| {
            presets::connus(&self.disque.presets)
                .into_iter()
                .find(|p| p.nom == *nom)
        }) else {
            return;
        };
        let mut message = format!("Preset « {} »", preset.nom);
        self.disque.preset_choisi = preset;
        let vues = format!("{:?}", self.renderer.theme);
        if format!("{:?}", self.theme_compose().0) != vues {
            message.push_str(" — ses couleurs au prochain lancement");
        }
        self.charger_les_raccourcis();
        self.charger_la_disposition();
        self.dire_les_fautes_du_preset();
        let chemin = self.disque.preset.clone();
        let texte = format!("{}\n", self.disque.preset_choisi.nom);
        self.ecrire_sa_couche(&chemin, None, &texte, message, false);
        self.mark_dirty();
    }
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
