//! **Son preset** (PRESET-2, fiche 219) : `preset.txt` nomme celui qu'il a choisi, « Preset… »
//! (la palette) en choisit un autre. Ses raccourcis, ses tiroirs et ses couleurs changent aussitôt
//! ([`GlucoseApp::appliquer_le_theme`]).

use super::GlucoseApp;
use crate::presets::{self, Preset};
use crate::theme::{Faute, Theme};
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::raccourcis::Couche;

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
        let enregistrer = Reponse::Choix(noms.len());
        choix.push(("Enregistrer celui d'aujourd'hui…".into(), enregistrer));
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

    /// **Le preset choisi** : retenu dans `preset.txt`, ses couleurs, ses raccourcis et ses
    /// tiroirs posés aussitôt sous les siens.
    pub(crate) fn choisir_le_preset(&mut self, noms: &[String], reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        if i == noms.len() {
            return self.demander_le_nom_du_preset("Mon preset".into(), None);
        }
        let Some(preset) = noms.get(i).and_then(|nom| {
            presets::connus(&self.disque.presets)
                .into_iter()
                .find(|p| p.nom == *nom)
        }) else {
            return;
        };
        let message = format!("Preset « {} »", preset.nom);
        self.prendre_le_preset(preset, message);
    }

    /// **Prend ce preset** : tout ce qu'il porte se pose aussitôt, et il est retenu.
    pub(crate) fn prendre_le_preset(&mut self, preset: Preset, message: String) {
        self.disque.preset_choisi = preset;
        self.appliquer_le_theme();
        self.charger_les_raccourcis();
        self.charger_la_disposition();
        self.dire_les_fautes_du_preset();
        self.retenir_le_preset(message);
        self.mark_dirty();
    }

    /// **Retient le preset choisi** dans `preset.txt`, et le dit.
    fn retenir_le_preset(&mut self, message: String) {
        let chemin = self.disque.preset.clone();
        let texte = format!("{}\n", self.disque.preset_choisi.nom);
        self.ecrire_sa_couche(&chemin, None, &texte, message, false);
    }

    /// **« Enregistrer comme preset… »** (PRESET-3, fiche 220) : son nom, dans le champ — et, si
    /// le précédent a été refusé, pourquoi : on le corrige sur place.
    pub(crate) fn demander_le_nom_du_preset(&mut self, nom: String, refus: Option<String>) {
        let refus = refus
            .map(|r| format!("\n\nPas ce nom : {r}."))
            .unwrap_or_default();
        let question = Question {
            titre: "Enregistrer comme preset".into(),
            texte: format!(
                "Ton interface d'aujourd'hui — {} et tes couches par-dessus : raccourcis, \
                 couleurs, tiroirs — sous un nom, dans « {} ».{refus}",
                self.disque.preset_choisi.nom,
                self.disque.presets.display()
            ),
            champ: Some(Champ {
                selection: glucose_core::text::Selection::all(&nom),
                texte: nom,
            }),
            choix: vec![
                ("Enregistrer".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::EnregistrerLePreset);
    }

    /// **Le preset d'aujourd'hui, enregistré** sous ce nom, et choisi : l'image ne change pas —
    /// il porte déjà tout ce qu'elle montre —, et ses couches à lui restent au-dessus.
    pub(crate) fn enregistrer_le_preset(&mut self, reponse: Reponse, nom: Option<String>) {
        let (Reponse::Oui, Some(nom)) = (reponse, nom) else {
            return;
        };
        let preset = self.preset_d_aujourd_hui(nom.trim());
        match preset.enregistrer(&self.disque.presets) {
            Ok(ici) => {
                let message = format!("Preset « {} » enregistré : {}", preset.nom, ici.display());
                self.disque.preset_choisi = preset;
                self.retenir_le_preset(message);
            }
            Err(raison) => self.demander_le_nom_du_preset(nom, Some(raison)),
        }
        self.mark_dirty();
    }

    /// **L'interface d'aujourd'hui comme preset** : chaque couche dit ce qui diffère de Glucose —
    /// le preset choisi et les siennes, fondus en un.
    fn preset_d_aujourd_hui(&self, nom: &str) -> Preset {
        let sien = self.ui.clavier.couches().last().cloned();
        let sous = Couche::lire("preset", &self.disque.preset_choisi.raccourcis).0;
        let glucose = crate::dock::Disposition::de_glucose();
        Preset {
            nom: nom.into(),
            raccourcis: sien.unwrap_or_default().par_dessus(&sous).ecrire(),
            theme: self.theme_compose().0.ecrire_sur(&Theme::dark()),
            disposition: self.dock_manager.disposition().ecrire(&glucose),
        }
    }
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
