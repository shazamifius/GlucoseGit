//! **« Minicarte… »** : sa taille, et quand elle se montre, retenues d'un lancement à l'autre
//! (demandes du 11/12 et du 25/12). La fenêtre reste ouverte tant qu'il essaie : la minicarte change
//! derrière elle, à chaque appui.

use crate::app::GlucoseApp;
use crate::ui::minimap::presence::{Attente, Presence, Quand};
use crate::ui::minimap::taille::{cotes, voisine, Sens, Taille};
use crate::ui::question::{Question, Reponse, Suite};
use crate::ui::visible::Visible;
use std::path::Path;

const PLUS_GRANDE: Reponse = Reponse::Choix(0);
const PLUS_PETITE: Reponse = Reponse::Choix(1);
const ORIGINE: Reponse = Reponse::Choix(2);
const QUAND: Reponse = Reponse::Choix(3);

/// Le fichier du réglage : le nombre de crans. Absent, la taille d'origine.
const FICHIER: &str = "taille-minicarte";
/// Celui de sa présence, en un mot. Absent, ce que fait cet appareil d'origine.
const FICHIER_QUAND: &str = "quand-minicarte";

/// Le mot du fichier, et ce que la fenêtre en dit.
fn mots(quand: Quand) -> (&'static str, &'static str) {
    match quand {
        Quand::Toujours => ("toujours", "toujours"),
        Quand::ToutNeSeVoitPas => ("deborde", "quand tout ne se voit pas"),
        Quand::QuandCaBouge => ("mouvement", "quand la vue bouge"),
        Quand::Jamais => ("jamais", "jamais"),
    }
}

/// La présence retenue ; ce qui ne se lit pas vaut celle d'origine.
pub(crate) fn presence_retenue(reglages: &Path) -> Presence {
    let lu = match reglages.as_os_str().is_empty() {
        true => None,
        false => std::fs::read_to_string(reglages.join(FICHIER_QUAND)).ok(),
    };
    lu.and_then(|t| (Quand::TOUS.into_iter()).find(|q| mots(*q).0 == t.trim()))
        .map_or_else(Presence::default, Presence::de)
}

/// La taille retenue ; ce qui ne se lit pas vaut la taille d'origine.
pub(crate) fn retenue(reglages: &Path) -> Taille {
    if reglages.as_os_str().is_empty() {
        return Taille::default();
    }
    std::fs::read_to_string(reglages.join(FICHIER))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .map(Taille)
        .unwrap_or_default()
}

/// Retient un choix. Un dossier de réglages vide n'écrit nulle part (🐞 281).
pub(super) fn retenir(reglages: &Path, fichier: &str, mot: &str) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    std::fs::create_dir_all(reglages)?;
    std::fs::write(reglages.join(fichier), mot)
}

impl GlucoseApp {
    /// **Une minicarte de passage** : le doigt qui la tient la garde ; elle s'efface, une image
    /// après l'autre, une fois son instant fini.
    pub(super) fn attente_de_la_minicarte(&mut self) -> Option<u64> {
        let maintenant = std::time::Instant::now();
        if self.minimap_tenue {
            self.ui.minicarte.presence.eveiller(maintenant);
        }
        match self.ui.minicarte.presence.attente(maintenant) {
            Attente::Rien => None,
            Attente::Dort(ms) => Some(ms),
            Attente::SEfface => {
                self.sonder();
                Some(self.animation_interval_ms())
            }
        }
    }

    /// Quand elle se montre, en mots.
    pub(crate) fn presence_de_la_minicarte(&self) -> &'static str {
        mots(self.ui.minicarte.presence.quand()).1
    }

    /// L'écran où la minicarte se pose, et l'échelle de l'interface.
    fn lieu_de_la_minicarte(&self) -> (Visible, f32) {
        let ecran = self.ui.ecran_visible(self.taille_de_la_fenetre());
        (ecran, self.ui.scale())
    }

    /// Sa taille d'aujourd'hui, en pour cent de celle d'origine : ce qui se voit, pas ce qui est
    /// choisi — un petit écran peut la retenir.
    pub(crate) fn pour_cent_de_la_minicarte(&self) -> u32 {
        let (visible, s) = self.lieu_de_la_minicarte();
        let origine = Visible {
            minicarte: Taille::default(),
            ..visible
        };
        (cotes(visible, s).0 / cotes(origine, s).0 * 100.0).round() as u32
    }

    /// Sa fenêtre ; `evidence`, la réponse qu'on vient de donner : Entrée la redonne.
    pub(crate) fn montrer_la_minicarte(&mut self, evidence: Option<Reponse>) {
        let (visible, s) = self.lieu_de_la_minicarte();
        // On la règle : elle se montre, même de passage.
        self.ui
            .minicarte
            .presence
            .eveiller(std::time::Instant::now());
        // **Cinq réponses, toujours, à leur place** : une réponse qui s'en va fait remonter les
        // autres sous le doigt, et le clic — ou Entrée — suivant ferait l'inverse (vu au pilote).
        // Au bout, elle dit qu'on y est, au lieu de promettre ce qu'elle ne ferait pas.
        let dire = |marche: bool, geste: &str, au_bout: &str| match marche {
            true => geste.to_string(),
            false => au_bout.to_string(),
        };
        let grandit = voisine(visible, s, Sens::PlusGrande).is_some();
        let rapetisse = voisine(visible, s, Sens::PlusPetite).is_some();
        let d_origine = self.ui.minicarte.taille == Taille::default();
        let choix = vec![
            (
                dire(grandit, "Plus grande", "C'est la plus grande ici"),
                PLUS_GRANDE,
            ),
            (
                dire(rapetisse, "Plus petite", "C'est la plus petite ici"),
                PLUS_PETITE,
            ),
            (
                dire(!d_origine, "Taille d'origine", "C'est sa taille d'origine"),
                ORIGINE,
            ),
            (
                format!("Se montre : {}", self.presence_de_la_minicarte()),
                QUAND,
            ),
            ("Fermer".to_string(), Reponse::Annuler),
        ];
        let focus = choix.iter().position(|(_, r)| Some(*r) == evidence);
        let question = Question {
            titre: "Minicarte".into(),
            texte: format!(
                "Sa taille : {} % de celle d'origine. Elle change en bas à droite à chaque appui.",
                self.pour_cent_de_la_minicarte()
            ),
            focus: focus.unwrap_or(0),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Minicarte);
    }

    /// Sa réponse : la taille change, se retient, et la fenêtre revient.
    pub(crate) fn repondre_a_la_minicarte(&mut self, reponse: Reponse) {
        let (visible, s) = self.lieu_de_la_minicarte();
        if reponse == QUAND {
            return self.changer_la_presence();
        }
        let choisie = match reponse {
            PLUS_GRANDE => voisine(visible, s, Sens::PlusGrande),
            PLUS_PETITE => voisine(visible, s, Sens::PlusPetite),
            ORIGINE => Some(Taille::default()),
            _ => return,
        };
        if let Some(taille) = choisie {
            self.ui.minicarte.taille = taille;
            if let Err(e) = retenir(&self.lancement.reglages, FICHIER, &taille.0.to_string()) {
                self.ui
                    .show_alerte(format!("Cette taille ne sera pas retenue : {e}"));
            }
        }
        self.montrer_la_minicarte(Some(reponse));
    }

    /// Le choix suivant, et l'on recommence après le dernier ([`Quand::TOUS`]).
    fn changer_la_presence(&mut self) {
        let ici = self.ui.minicarte.presence.quand();
        let rang = Quand::TOUS.iter().position(|q| *q == ici).unwrap_or(0);
        let quand = Quand::TOUS[(rang + 1) % Quand::TOUS.len()];
        self.ui.minicarte.presence = Presence::de(quand);
        if let Err(e) = retenir(&self.lancement.reglages, FICHIER_QUAND, mots(quand).0) {
            self.ui
                .show_alerte(format!("Ce choix ne sera pas retenu : {e}"));
        }
        self.montrer_la_minicarte(Some(QUAND));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les réponses proposées, leurs mots, et la largeur de la minicarte.
    fn vu(app: &GlucoseApp) -> (Vec<Reponse>, Vec<String>, f32) {
        let (w, h) = app.taille_de_la_fenetre();
        let (visible, s) = app.lieu_de_la_minicarte();
        let mb = crate::ui::layout_minimap(&app.store, w, h, s, visible).expect("la carte");
        let Some((q, Suite::Minicarte)) = &app.ui.question else {
            panic!("la fenêtre de la minicarte");
        };
        let (mots, reponses) = q.choix.iter().cloned().unzip();
        (reponses, mots, mb.mm_w)
    }

    /// Des réglages à la minicarte, un appui à la fois ; puis un autre lancement.
    #[test]
    fn minicarte_455_sa_taille_se_choisit_et_revient_au_lancement() {
        let d = crate::epreuve::Dossier::nouveau("minicarte-455");
        let mut app = GlucoseApp::new();
        app.retrouver_les_reglages(d.to_path_buf());
        app.montrer_les_reglages();
        app.repondre_aux_reglages(crate::app::reglages::MINICARTE);
        let (_, mots, origine) = vu(&app);
        assert_eq!(mots[2], "C'est sa taille d'origine");
        app.repondre_a_la_minicarte(PLUS_GRANDE);
        let (_, mots, grande) = vu(&app);
        assert!(
            (grande / origine - 1.25).abs() < 1e-3,
            "{origine} → {grande}"
        );
        assert_eq!(mots[2], "Taille d'origine");
        let (q, _) = app.ui.question.as_ref().expect("la fenêtre");
        assert!(q.texte.contains("125 %"), "{}", q.texte);

        // Un autre lancement : la même taille, et la fenêtre des réglages la dit.
        let mut autre = GlucoseApp::new();
        autre.retrouver_les_reglages(d.to_path_buf());
        assert_eq!(autre.ui.minicarte.taille, app.ui.minicarte.taille);
        autre.montrer_les_reglages();
        let (q, _) = autre.ui.question.as_ref().expect("les réglages");
        assert!(q.texte.contains("Minicarte : 125 %"), "{}", q.texte);

        app.repondre_a_la_minicarte(ORIGINE);
        assert_eq!(vu(&app).2, origine);
        assert_eq!(retenue(&d), Taille::default());
    }

    /// **Le même appui répété ne fait jamais l'inverse** : les réponses restent à leur place, celle
    /// qu'on donne garde l'évidence, et au bout elle le dit sans plus rien changer.
    #[test]
    fn minicarte_455_au_bout_le_meme_appui_ne_fait_pas_l_inverse() {
        let mut app = GlucoseApp::new();
        app.montrer_la_minicarte(None);
        let places = vu(&app).0;
        for (rang, sens, dit) in [
            (0, PLUS_GRANDE, "C'est la plus grande ici"),
            (1, PLUS_PETITE, "C'est la plus petite ici"),
        ] {
            let mut largeurs = vec![vu(&app).2];
            for _ in 0..20 {
                app.repondre_a_la_minicarte(sens);
                let (reponses, _, largeur) = vu(&app);
                assert_eq!(reponses, places);
                let (q, _) = app.ui.question.as_ref().expect("la fenêtre");
                assert_eq!(q.choix[q.focus].1, sens, "Entrée la redonne");
                largeurs.push(largeur);
            }
            let monte = largeurs.windows(2).all(|l| l[0] <= l[1]);
            let descend = largeurs.windows(2).all(|l| l[0] >= l[1]);
            assert!(if rang == 0 { monte } else { descend }, "{largeurs:?}");
            assert_eq!(vu(&app).1[rang], dit);
        }
    }

    /// Le clic suit la taille : là où la minicarte agrandie se dessine, il la vise ; sans
    /// l'agrandir, le même point est au canevas.
    #[test]
    fn minicarte_455_le_clic_suit_la_taille() {
        let mut app = GlucoseApp::new();
        let (w, h) = (1_440.0, 900.0);
        let cible = |app: &GlucoseApp| {
            // À gauche de la minicarte d'origine, dedans quand elle a deux crans de plus.
            let (x, y) = (w - 12.0 - 200.0, h - 12.0 - 60.0);
            let vue = (1.0, app.ui.ecran_visible((w, h)));
            crate::ui::point_minimap(&app.store, x, y, (w, h), vue)
        };
        assert!(cible(&app).is_none());
        app.ui.minicarte.taille = Taille(2);
        assert!(cible(&app).is_some());
    }

    /// Le même bouton fait le tour des quatre choix ; le dernier revient au lancement suivant, et la
    /// fenêtre des réglages le dit.
    #[test]
    fn minicarte_575_sa_presence_se_choisit_et_revient_au_lancement() {
        let d = crate::epreuve::Dossier::nouveau("minicarte-575");
        let mut app = GlucoseApp::new();
        app.retrouver_les_reglages(d.to_path_buf());
        app.montrer_la_minicarte(None);
        assert_eq!(
            app.ui.minicarte.presence.quand(),
            Quand::Toujours,
            "sur un ordinateur"
        );
        for (quand, dit, tient) in [
            (
                Quand::ToutNeSeVoitPas,
                "Se montre : quand tout ne se voit pas",
                false,
            ),
            (Quand::QuandCaBouge, "Se montre : quand la vue bouge", false),
            (Quand::Jamais, "Se montre : jamais", false),
            (Quand::Toujours, "Se montre : toujours", true),
            (
                Quand::ToutNeSeVoitPas,
                "Se montre : quand tout ne se voit pas",
                false,
            ),
            (Quand::QuandCaBouge, "Se montre : quand la vue bouge", false),
        ] {
            app.repondre_a_la_minicarte(QUAND);
            assert_eq!(app.ui.minicarte.presence.quand(), quand);
            let (q, _) = app.ui.question.as_ref().expect("la fenêtre reste");
            assert_eq!(q.choix[3].0, dit);
            assert_eq!(q.choix[q.focus].1, QUAND, "Entrée la redonne");
            let visible = app.lieu_de_la_minicarte().0;
            assert_eq!(visible.minicarte_tient, tient);
            // On la règle : de passage, elle se montre ; jamais, c'est jamais.
            assert_eq!(visible.minicarte_opacite > 0.0, quand != Quand::Jamais);
        }
        let mut autre = GlucoseApp::new();
        autre.retrouver_les_reglages(d.to_path_buf());
        assert_eq!(autre.ui.minicarte.presence.quand(), Quand::QuandCaBouge);
        autre.montrer_les_reglages();
        let (q, _) = autre.ui.question.as_ref().expect("les réglages");
        assert!(
            q.texte.contains("se montre : quand la vue bouge"),
            "{}",
            q.texte
        );
        std::fs::write(d.join(FICHIER_QUAND), "parfois").unwrap();
        assert_eq!(presence_retenue(&d).quand(), Quand::Toujours);
    }

    /// **Partie, elle ne prend plus le doigt, et les barres ne sautent pas** ; tenue, elle reste.
    #[test]
    fn minicarte_575_de_passage_elle_ne_garde_pas_sa_place() {
        use crate::ui::minimap::{emprise, place};
        let mut app = GlucoseApp::new();
        let (w, h) = (1_440.0, 900.0);
        let sous_le_doigt = |app: &GlucoseApp| {
            let vue = (1.0, app.ui.ecran_visible((w, h)));
            crate::ui::point_minimap(&app.store, w - 60.0, h - 60.0, (w, h), vue).is_some()
        };
        assert!(sous_le_doigt(&app));
        assert!(emprise(app.ui.ecran_visible((w, h)), 1.0).is_some());
        app.ui.minicarte.presence = Presence::de(Quand::QuandCaBouge);
        assert!(!sous_le_doigt(&app), "rien n'a bougé");
        app.minimap_tenue = true;
        assert!(app.attente_de_la_minicarte().is_some(), "elle s'en ira");
        assert!(sous_le_doigt(&app));
        let visible = app.ui.ecran_visible((w, h));
        assert_eq!(emprise(visible, 1.0), None, "les barres ne l'évitent pas");
        let la = place(visible, 1.0).expect("elle est là");
        assert_eq!((la.0 + la.2, la.1 + la.3), (w - 12.0, h - 12.0));
        let presque_partie = Visible {
            minicarte_opacite: 0.1,
            ..visible
        };
        assert_eq!(
            place(presque_partie, 1.0),
            Some(la),
            "elle s'efface sur place"
        );
    }

    #[test]
    fn minicarte_455_un_reglage_illisible_vaut_la_taille_d_origine() {
        let d = crate::epreuve::Dossier::nouveau("minicarte-455-illisible");
        assert_eq!(retenue(&d), Taille::default());
        for ecrit in ["", "grande", "4000", "1.5"] {
            std::fs::write(d.join(FICHIER), ecrit).unwrap();
            assert_eq!(retenue(&d), Taille::default(), "{ecrit:?}");
        }
        assert!(retenir(Path::new(""), FICHIER, "1").is_err());
    }
}
