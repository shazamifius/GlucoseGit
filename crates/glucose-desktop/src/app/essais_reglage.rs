//! **« Essais… »** (fiche 715) : tout ce qu'on essaie, au même endroit, à la demande du 31/12 : *« on doit arrêter de choisir mais
//! utilise TOUT et laissez comme option »*. Une rangée par essai ; la fenêtre reste ouverte tant qu'on en bascule.

mod ailleurs;
mod rien;

use crate::app::GlucoseApp;
use crate::essais::{Essai, Essais};
use crate::renderer::essais::vignette;
use crate::ui::question::interrupteurs::{cote, Interrupteur};
use crate::ui::question::tuiles::Image;
use crate::ui::question::{Question, Reponse, Suite};
use ailleurs::AILLEURS;
#[cfg(test)]
pub(crate) use ailleurs::{LUMIERE_DE_LOIN, NEUVE, TEXTE_NU};
use std::path::Path;

/// Le fichier : un nom par ligne. Absent, tout est éteint.
const FICHIER: &str = "essais";
/// Après les essais, dont chacun répond son rang.
pub(crate) const TOUT_ETEINDRE: Reponse = Reponse::Non;
/// La fenêtre du grain.
pub(super) const GRAIN: Reponse = Reponse::Choix(100);
/// La fenêtre de sa couleur.
pub(super) const TEINTE: Reponse = Reponse::Choix(105);
/// « Chercher », où un mot allume ses textes : rien à basculer, un mot à taper.
const UN_MOT: Reponse = Reponse::Choix(104);

/// **L'ordre de la fenêtre** (fiche 726) : ce qui se voit d'un geste d'abord, ce qui change toute l'interface à la fin.
const ORDRE: [Reponse; 12] = [
    Reponse::Choix(Essai::Fenetre as usize),
    TEINTE,
    UN_MOT,
    Reponse::Choix(Essai::Feuille as usize),
    Reponse::Choix(Essai::Lampe as usize),
    Reponse::Choix(Essai::Franche as usize),
    Reponse::Choix(Essai::Couleurs as usize),
    GRAIN,
    Reponse::Choix(Essai::Papier as usize),
    ailleurs::LUMIERE_DE_LOIN,
    ailleurs::TEXTE_NU,
    ailleurs::NEUVE,
];

/// Ceux qu'on avait laissés allumés. Un dossier de réglages vide n'en a pas (🐞 281).
pub(super) fn retenus(reglages: &Path) -> Essais {
    if reglages.as_os_str().is_empty() {
        return Essais::default();
    }
    std::fs::read_to_string(reglages.join(FICHIER))
        .map_or_else(|_| Essais::default(), |t| Essais::lire(&t))
}

pub(super) fn retenir(reglages: &Path, essais: Essais) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    std::fs::create_dir_all(reglages)?;
    std::fs::write(reglages.join(FICHIER), essais.ecrire())
}

impl GlucoseApp {
    fn essais_allumes(&self) -> usize {
        let ailleurs = AILLEURS.iter().filter(|a| (a.allume)(self)).count();
        self.ui.essais.combien() as usize + ailleurs
    }

    /// La réponse qui l'ouvre, dans la fenêtre des réglages.
    pub(super) fn les_essais_en_bref(&self) -> String {
        match self.essais_allumes() {
            0 => "Essais…".to_string(),
            1 => "Essais… (un allumé)".to_string(),
            n => format!("Essais… ({n} allumés)"),
        }
    }

    /// Sa fenêtre ; `evidence`, la rangée qu'on vient de basculer : Entrée la rebascule.
    pub(crate) fn montrer_les_essais(&mut self, evidence: Option<Reponse>) {
        let essais = self.ui.essais;
        let cote = cote(self.ui.scale());
        let theme = &self.renderer.theme;
        let mut choix = Vec::new();
        let mut interrupteurs = Vec::new();
        for a in AILLEURS.iter().filter(|a| (a.la)(self)) {
            let Some(image) = vignette::d_ailleurs(a.dessin, cote, theme) else {
                continue;
            };
            choix.push((a.dit.0.to_string(), a.reponse));
            let interrupteur = Interrupteur {
                image: Image::nouvelle(image),
                phrase: a.dit.1.to_string(),
                allume: (a.allume)(self),
            };
            interrupteurs.push((a.reponse, interrupteur));
        }
        for (rang, essai) in Essai::TOUS.into_iter().enumerate() {
            let (mot, phrase) = essai.dit();
            let Some(image) = vignette::de((essai, (essais.grain, essais.teinte)), cote, theme)
            else {
                continue;
            };
            choix.push((mot.to_string(), Reponse::Choix(rang)));
            let interrupteur = Interrupteur {
                image: Image::nouvelle(image),
                phrase: self.pour_paraitre(essai).unwrap_or(phrase).to_string(),
                allume: essais.a(essai),
            };
            interrupteurs.push((Reponse::Choix(rang), interrupteur));
        }
        if essais.a(Essai::Fenetre) {
            let teinte = essais.teinte.dit().0.to_lowercase();
            choix.push((format!("Couleur de la fenêtre : {teinte}…"), TEINTE));
        }
        if essais.du_grain() {
            let sorte = essais.grain.sorte.dit().0.to_lowercase();
            choix.push((format!("Grain de la lumière : {sorte}…"), GRAIN));
        }
        choix.push((
            "Chercher un mot, et allumer ses textes…".to_string(),
            UN_MOT,
        ));
        let rang = |r: &Reponse| ORDRE.iter().position(|o| o == r).unwrap_or(ORDRE.len());
        choix.sort_by_key(|(_, r)| rang(r));
        interrupteurs.sort_by_key(|(r, _)| rang(r));
        choix.push(("Tout éteindre".to_string(), TOUT_ETEINDRE));
        choix.push(("Fermer".to_string(), Reponse::Annuler));
        let focus = choix.iter().position(|(_, r)| Some(*r) == evidence);
        let question = Question {
            titre: "Essais".into(),
            texte: "Allume, ferme, regarde. Rien n'entre dans ton document, et personne d'autre ne les voit.".into(),
            focus: focus.unwrap_or(0),
            feuille: self.sous_la_bande(),
            choix,
            interrupteurs,
            eteintes: match self.essais_allumes() {
                0 => vec![TOUT_ETEINDRE],
                _ => Vec::new(),
            },
            ..Default::default()
        };
        self.demander(question, Suite::Essais);
    }

    /// Sa réponse : l'essai bascule, se retient, et la fenêtre revient.
    pub(crate) fn repondre_aux_essais(&mut self, reponse: Reponse) {
        if reponse == GRAIN {
            return self.montrer_le_grain(None);
        }
        if reponse == TEINTE {
            return self.montrer_la_teinte(None);
        }
        if reponse == UN_MOT {
            self.executer(crate::commandes::Commande::Chercher);
            return;
        }
        if let Some(a) = AILLEURS.iter().find(|a| a.reponse == reponse) {
            (a.basculer)(self);
            return self.montrer_les_essais(Some(reponse));
        }
        if reponse == TOUT_ETEINDRE {
            // Un à un : éteindre le texte nu éteint déjà la lumière de loin.
            for a in &AILLEURS {
                if (a.allume)(self) {
                    (a.basculer)(self);
                }
            }
        }
        let essais = match reponse {
            Reponse::Choix(rang) => match Essai::TOUS.get(rang) {
                Some(essai) => self.ui.essais.basculer(*essai),
                None => return,
            },
            TOUT_ETEINDRE => self.ui.essais.eteints(),
            _ => return,
        };
        self.prendre_les_essais(essais);
        self.montrer_les_essais(Some(reponse));
    }

    /// Les allume, et les retient.
    pub(super) fn prendre_les_essais(&mut self, essais: Essais) {
        self.ui.essais = essais;
        // Le papier clair change les couleurs ; les autres, la scène.
        self.appliquer_le_theme();
        if let Err(e) = retenir(&self.lancement.reglages, essais) {
            self.ui
                .show_alerte(format!("Cet essai ne sera pas retenu : {e}"));
        }
    }
}

#[cfg(test)]
mod rien_ne_sort_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn allumes(app: &GlucoseApp) -> Vec<bool> {
        let Some((q, Suite::Essais)) = &app.ui.question else {
            panic!("la fenêtre des essais");
        };
        q.interrupteurs.iter().map(|(_, i)| i.allume).collect()
    }

    /// **Chaque rangée s'allume, se dit allumée, et s'éteint** ; la fenêtre reste, et le document ne bouge pas.
    #[test]
    fn essais_708_chacun_bascule_et_se_dit() {
        let mut app = GlucoseApp::new();
        let avant = app.store.project.clone();
        app.montrer_les_essais(None);
        let rangees: Vec<Reponse> = match &app.ui.question {
            Some((q, _)) => q.interrupteurs.iter().map(|(r, _)| *r).collect(),
            None => panic!("la fenêtre des essais"),
        };
        assert_eq!(rangees.len(), Essai::TOUS.len() + AILLEURS.len());
        for (rang, reponse) in rangees.into_iter().enumerate() {
            app.repondre_aux_essais(TOUT_ETEINDRE);
            for allume in [true, false] {
                app.repondre_aux_essais(reponse);
                assert_eq!(allumes(&app)[rang], allume, "rangée {rang}");
                let (q, _) = app.ui.question.as_ref().expect("la fenêtre reste");
                assert_eq!(q.choix[q.focus].1, reponse, "Entrée la rebascule");
            }
        }
        app.repondre_aux_essais(TOUT_ETEINDRE);
        assert_eq!(app.essais_allumes(), 0);
        assert_eq!(app.store.project, avant);
    }

    /// Des réglages aux essais, un appui à la fois ; un autre lancement les retrouve ; « Tout éteindre » les éteint.
    #[test]
    fn essais_715_s_allument_se_retiennent_et_s_eteignent() {
        let d = crate::epreuve::Dossier::nouveau("essais-715");
        let mut app = GlucoseApp::new();
        app.retrouver_les_reglages(d.to_path_buf());
        app.montrer_les_reglages();
        app.repondre_aux_reglages(crate::app::reglages::ESSAIS);
        assert!(
            allumes(&app).iter().all(|a| !a),
            "tout est éteint au départ"
        );
        assert_eq!(
            app.ui.question.as_ref().unwrap().0.eteintes,
            [TOUT_ETEINDRE]
        );
        app.repondre_aux_essais(Reponse::Choix(0));
        app.repondre_aux_essais(Reponse::Choix(2));
        app.repondre_aux_essais(TEXTE_NU);
        let trois = [true, false, true, false, false, false, false, true, false];
        assert_eq!(allumes(&app), trois);

        let mut autre = GlucoseApp::new();
        autre.retrouver_les_reglages(d.to_path_buf());
        assert_eq!(autre.ui.essais, app.ui.essais);
        assert_eq!(autre.les_essais_en_bref(), "Essais… (3 allumés)");
        autre.montrer_les_essais(None);
        autre.repondre_aux_essais(TOUT_ETEINDRE);
        assert!(allumes(&autre).iter().all(|a| !a));
        assert_eq!(retenus(&d), Essais::default());
        assert!(!autre.lancement.texte_nu, "le texte nu aussi");
    }

    /// **La fenêtre allumée d'abord, puis le mot qui allume ses textes** : chaque rangée a sa place dite, et le mot ouvre « Chercher ».
    #[test]
    fn essais_726_ce_qui_se_voit_d_un_geste_d_abord() {
        let mut app = GlucoseApp::new();
        app.repondre_aux_essais(Reponse::Choix(Essai::Fenetre as usize));
        let (q, _) = app.ui.question.as_ref().expect("la fenêtre des essais");
        let dites: Vec<Reponse> = q.choix.iter().map(|(_, r)| *r).collect();
        assert_eq!(dites[..ORDRE.len()], ORDRE);
        assert_eq!(dites[ORDRE.len()..], [TOUT_ETEINDRE, Reponse::Annuler]);
        for (rang, essai) in Essai::TOUS.into_iter().enumerate() {
            assert_eq!(essai as usize, rang, "sa réponse est son rang");
        }
        app.repondre_aux_essais(UN_MOT);
        let suite = app.ui.question.as_ref().map(|(_, s)| s);
        assert!(
            matches!(suite, Some(Suite::Palette(_))),
            "« Chercher » s'ouvre"
        );
    }

    /// **Ce qui ne montrerait rien le dit** ; dès qu'un texte a sa couleur, la phrase dit de nouveau ce qu'on verra.
    #[test]
    fn essais_723_un_essai_qui_ne_montrerait_rien_le_dit() {
        let mut app = GlucoseApp::new();
        let phrase = |app: &mut GlucoseApp, mot: &str| {
            app.montrer_les_essais(None);
            let (q, _) = app.ui.question.as_ref().expect("la fenêtre des essais");
            let rang = q
                .choix
                .iter()
                .position(|(m, _)| m == mot)
                .expect("sa rangée");
            let la = |(r, _): &&(Reponse, Interrupteur)| *r == q.choix[rang].1;
            q.interrupteurs
                .iter()
                .find(la)
                .expect("elle bascule")
                .1
                .phrase
                .clone()
        };
        let (lampe, couleurs) = (Essai::Lampe.dit(), Essai::Couleurs.dit());
        assert!(phrase(&mut app, lampe.0).contains("Ici, "));
        assert!(phrase(&mut app, couleurs.0).contains("Ici, "));
        let board = app.store.project.active_board_id.clone();
        let rouge = crate::renderer::essais::tests::texte("r", 10.0, Some("#ff0d4b"), None);
        app.store.add_annotation(&board, rouge);
        assert_eq!(phrase(&mut app, lampe.0), lampe.1);
        assert_eq!(phrase(&mut app, couleurs.0), couleurs.1);
    }

    /// **Au téléphone, une feuille qui monte du bas**, comme les autres : sous la bande, d'un bord à l'autre.
    #[test]
    fn essais_723_au_telephone_une_feuille_monte_du_bas() {
        let mut app = GlucoseApp::new();
        app.montrer_les_essais(None);
        let feuille = |app: &GlucoseApp| app.ui.question.as_ref().and_then(|(q, _)| q.feuille);
        assert_eq!(feuille(&app), None, "sur un bureau, au milieu");
        app.ui.neuve.insert(Default::default()).etroite = true;
        for grain in [false, true] {
            match grain {
                true => app.montrer_le_grain(None),
                false => app.montrer_les_essais(None),
            }
            assert_eq!(feuille(&app), Some(app.ui.header_height()));
        }
    }

    /// **La feuille couvre les six mots, et prend leur place** (fiche 726) : aucun essai ne se cache tant qu'une rangée tient encore
    /// sous « Fermer ».
    #[test]
    fn essais_726_aucun_essai_ne_se_cache_au_dessus_d_un_vide() {
        let mut app = GlucoseApp::new();
        app.ui.scale_factor = 1.0;
        app.ui.neuve.insert(Default::default()).etroite = true;
        app.montrer_les_essais(None);
        let ecran = (393.0, 873.0);
        assert!(app.ui.sous() > 40.0, "les six mots prennent le bas");
        let (q, _) = app.ui.question.as_ref().expect("ouverte");
        let ici = app.ui.ecran_de_la_question(ecran);
        let p = crate::ui::question::placer(q, &app.renderer.typography, ici, 1.0);
        let hauteur = |(_, y, _, h): (f32, f32, f32, f32)| (y + h, h);
        let (bas, _) = hauteur(p.boutons.last().expect("fermer").0);
        let (_, un_essai) = hauteur(p.boutons[0].0);
        assert!(p.boutons.len() < q.choix.len(), "tout ne tient pas");
        assert!(
            bas <= ecran.1 && ecran.1 - bas < un_essai,
            "{bas} sur {}",
            ecran.1
        );
    }

    /// **« Tout éteindre » reste sous les yeux**, à la même place, tout en haut comme tout en bas de la liste.
    #[test]
    fn essais_715_de_quoi_en_revenir_ne_defile_pas() {
        let mut app = GlucoseApp::new();
        app.montrer_les_essais(None);
        let (q, _) = app.ui.question.as_mut().expect("la fenêtre des essais");
        for focus in [0, q.choix.len() - 3] {
            q.focus = focus;
            let montrees = crate::ui::question::rangs_montres(q, 9.0);
            let n = q.choix.len();
            assert!(montrees.len() < n, "tout ne tient pas : {montrees:?}");
            assert_eq!(montrees[montrees.len() - 2..], [n - 2, n - 1]);
        }
    }
}
