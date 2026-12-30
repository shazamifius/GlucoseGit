//! **La lueur d'une carte désignée s'avive, puis s'éteint** (LUEUR-2).
//!
//! Chez Tauri, la carte qu'une flèche vise passe de sa lueur de repos à une lueur vive en
//! 0,2 s (`transition: box-shadow 0.2s`). Ici, la désignation sautait d'un état à l'autre : il
//! demandait des indices visuels *et des animations* pendant qu'on tire une flèche.
//!
//! Une carte n'a donc plus deux états mais une **vivacité**, de 0 au repos à 1 désignée, qui
//! glisse en deux cents millisecondes sur l'amorti universel de Glucose. Une carte qui cesse
//! d'être désignée repart de là où elle en était : une souris qui passe vite d'une carte à
//! l'autre ne fait pas clignoter la première.
//!
//! La vivacité est une **fonction du temps écoulé**, sans horloge : ce module se prouve sans
//! attendre, comme les courbes du noyau (`glucose_core::anim`).

use super::fil::Fil;
use glucose_core::anim::{timing, Curve};
use std::collections::HashMap;

/// Une carte en transition : d'où sa vivacité part, où elle va, et depuis quand.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Transition {
    depart: f32,
    cible: f32,
    debut_ms: f64,
}

impl Transition {
    fn vivacite(&self, ms: f64) -> f32 {
        let t = (ms - self.debut_ms) / f64::from(timing::DESIGNATION_MS);
        let avance = Curve::EaseOutCubic.at(t) as f32;
        self.depart + (self.cible - self.depart) * avance
    }

    fn finie(&self, ms: f64) -> bool {
        ms - self.debut_ms >= f64::from(timing::DESIGNATION_MS)
    }
}

/// **La vivacité de ce nœud** dans la liste de [`Designation::vivacites`], rangée par nom. Chaque nœud du tableau la demande à
/// chaque image de la transition : lue d'un bout à l'autre, un fil de cinq cents textes la ferait attendre (fiche 681).
pub fn de(vivacites: &[(String, f32)], id: &str) -> Option<f32> {
    let rang = vivacites.binary_search_by(|(c, _)| c.as_str().cmp(id));
    rang.ok().map(|r| vivacites[r].1)
}

/// Les cartes désignées, et celles qui s'éteignent encore.
#[derive(Debug, Default)]
pub struct Designation {
    cartes: HashMap<String, Transition>,
    /// Une transition est partie, ou courait au dernier réveil : si elle a fini depuis, il reste une image à
    /// peindre — celle où chaque lueur est posée, que la dernière image du glissement n'est pas.
    due: std::cell::Cell<bool>,
}

impl Designation {
    /// **Suit l'ensemble désigné à l'instant `ms`**, chacune pleinement.
    pub fn suivre(&mut self, designees: &[String], ms: f64) {
        let pleines = designees.iter().map(|id| (id.as_str(), 1.0));
        self.suivre_vers(&pleines.collect(), ms);
    }

    /// **Suit l'ensemble désigné à l'instant `ms`**, chacune vers sa vivacité : une carte qui entre, ou qui en change, glisse
    /// depuis sa vivacité du moment, une carte qui sort s'éteint depuis la sienne, et celle qui s'est éteinte tout à fait est
    /// oubliée.
    pub fn suivre_vers(&mut self, vers: &HashMap<&str, f32>, ms: f64) {
        for (&id, &cible) in vers {
            let deja = self.cartes.get(id);
            if deja.is_some_and(|t| t.cible == cible) {
                continue;
            }
            let depart = deja.map_or(0.0, |t| t.vivacite(ms));
            self.due.set(true);
            self.cartes.insert(
                id.to_string(),
                Transition {
                    depart,
                    cible,
                    debut_ms: ms,
                },
            );
        }
        for (id, t) in &mut self.cartes {
            if t.cible > 0.0 && !vers.contains_key(id.as_str()) {
                self.due.set(true);
                *t = Transition {
                    depart: t.vivacite(ms),
                    cible: 0.0,
                    debut_ms: ms,
                };
            }
        }
        self.cartes.retain(|_, t| t.cible > 0.0 || !t.finie(ms));
    }

    /// **La vivacité de chaque carte encore allumée**, à l'instant `ms`, par ordre de nom : [`de`] les y cherche.
    pub fn vivacites(&self, ms: f64) -> Vec<(String, f32)> {
        let mut allumees: Vec<(String, f32)> = (self.cartes.iter())
            .map(|(id, t)| (id.clone(), t.vivacite(ms)))
            .filter(|(_, v)| *v > 0.0)
            .collect();
        allumees.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        allumees
    }

    /// Une transition court-elle encore à l'instant `ms` ?
    pub fn en_cours(&self, ms: f64) -> bool {
        self.cartes.values().any(|t| !t.finie(ms))
    }

    fn demande_une_image(&self, ms: f64) -> bool {
        let court = self.en_cours(ms);
        self.due.replace(court) || court
    }
}

/// **Ce qui glisse en deux cents millisecondes, sur l'amorti commun** : la lueur des cartes
/// désignées (LUEUR-2), et l'effacement des pastilles de relation que la souris survole
/// (BADGE-1). Deux ensembles, une seule mécanique, et le réveil ne demande qu'à elle si
/// quelque chose glisse encore.
#[derive(Debug, Default)]
pub struct Vivacites {
    pub cartes: Designation,
    pub badges: Designation,
    /// Le fil du nœud choisi (fiche 681) : ses textes s'avivent avec les cartes.
    pub fil: Fil,
}

impl Vivacites {
    /// Une transition court-elle encore, de l'un ou de l'autre ?
    pub fn en_cours(&self, ms: f64) -> bool {
        self.cartes.en_cours(ms) || self.badges.en_cours(ms)
    }

    /// **Le réveil de la transition** : vrai tant qu'elle court, **et une fois de plus quand elle
    /// vient de finir** — la dernière image peinte pendant le glissement a la vivacité d'un
    /// instant avant la fin (0,99…), jamais la posée ; sans cette image, la lueur restait à un
    /// cheveu de sa vivacité tant qu'un autre geste ne repeignait pas (CI du 09/12, le singe,
    /// quand l'image arrive plus de 200 ms après le geste) ; et la première image, si la peindre a duré
    /// plus que la transition, montre encore la lueur d'avant.
    pub fn demande_une_image(&self, ms: f64) -> bool {
        // Les deux se demandent, l'une ne cache pas l'autre.
        self.cartes.demande_une_image(ms) | self.badges.demande_une_image(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vivacite(d: &Designation, id: &str, ms: f64) -> f32 {
        d.vivacites(ms)
            .into_iter()
            .find(|(c, _)| c == id)
            .map_or(0.0, |(_, v)| v)
    }

    /// **Une carte désignée s'avive en deux cents millisecondes**, vive d'abord, posée à la fin.
    #[test]
    fn test_lueur_2_une_carte_designee_s_avive() {
        let mut d = Designation::default();
        d.suivre(&["a".into()], 1_000.0);
        assert_eq!(vivacite(&d, "a", 1_000.0), 0.0);
        let mi = vivacite(&d, "a", 1_100.0);
        assert!(
            mi > 0.8 && mi < 1.0,
            "à mi-course, l'amorti a déjà fait l'essentiel : {mi}"
        );
        assert_eq!(vivacite(&d, "a", 1_200.0), 1.0);
        assert!(d.en_cours(1_150.0) && !d.en_cours(1_200.0));
    }

    /// **Une carte qui cesse d'être désignée s'éteint depuis où elle en était**, puis s'oublie.
    #[test]
    fn test_lueur_2_une_carte_quittee_s_eteint_sans_sauter() {
        let mut d = Designation::default();
        d.suivre(&["a".into()], 0.0);
        let avant = vivacite(&d, "a", 50.0);
        d.suivre(&[], 50.0);
        assert_eq!(
            vivacite(&d, "a", 50.0),
            avant,
            "pas de saut à l'instant du départ"
        );
        assert!(vivacite(&d, "a", 150.0) < avant);
        d.suivre(&[], 300.0);
        assert!(d.vivacites(300.0).is_empty() && !d.en_cours(300.0));
        assert!(
            d.cartes.is_empty(),
            "oubliée : la table ne grandit pas de chaque carte jamais survolée"
        );
    }

    /// **La transition demande une image de plus quand elle vient de finir** : la dernière image
    /// peinte pendant le glissement n'a pas la vivacité posée (CI du 09/12, le singe).
    #[test]
    fn test_lueur_2_la_fin_de_la_transition_demande_son_image() {
        let mut v = Vivacites::default();
        assert!(!v.demande_une_image(0.0), "rien ne glisse : rien à peindre");
        v.cartes.suivre(&["a".into()], 1_000.0);
        assert!(v.demande_une_image(1_150.0), "elle court");
        assert!(
            v.demande_une_image(1_500.0),
            "finie depuis : l'image où tout est posé"
        );
        assert!(!v.demande_une_image(1_510.0), "une seule, puis le repos");
    }

    /// La première image a duré plus que la transition : allumée ou éteinte, la carte s'y voit encore comme avant.
    #[test]
    fn test_lueur_2_une_image_plus_longue_que_la_transition_en_demande_une_autre() {
        let mut v = Vivacites::default();
        v.badges.suivre(&["a".into()], 1_000.0);
        assert!(v.demande_une_image(1_600.0), "elle s'allumait");
        assert!(!v.demande_une_image(1_610.0), "une seule");
        v.badges.suivre(&[], 2_000.0);
        assert!(v.demande_une_image(2_600.0), "elle s'éteignait");
        assert!(!v.demande_une_image(2_610.0), "puis le repos");
    }

    /// **Vers deux vivacités** (fiche 681) : un texte du fil qu'une flèche se met à viser monte de là où il est, et y revient ; et
    /// chacun se retrouve par son nom, dans une longue liste comme dans une courte.
    #[test]
    fn fil_681_deux_vivacites_et_chacune_se_retrouve() {
        let mut d = Designation::default();
        let noms: Vec<String> = (0..500).map(|i| format!("texte-{i}")).collect();
        let fil: HashMap<&str, f32> = noms.iter().map(|n| (n.as_str(), 0.5)).collect();
        d.suivre_vers(&fil, 0.0);
        let mut vise = fil.clone();
        vise.insert("texte-42", 1.0);
        d.suivre_vers(&vise, 1_000.0);
        assert_eq!(vivacite(&d, "texte-42", 1_000.0), 0.5, "sans sauter");
        let liste = d.vivacites(1_200.0);
        for n in &noms {
            let attendue = if n == "texte-42" { 1.0 } else { 0.5 };
            assert_eq!(de(&liste, n), Some(attendue), "{n}");
        }
        assert_eq!(de(&liste, "ailleurs"), None);
        d.suivre_vers(&fil, 2_000.0);
        assert_eq!(vivacite(&d, "texte-42", 2_200.0), 0.5, "il y revient");
        d.suivre_vers(&HashMap::new(), 3_000.0);
        d.suivre_vers(&HashMap::new(), 3_300.0);
        assert!(d.cartes.is_empty(), "lâché, le fil s'oublie");
    }

    /// Suivre deux fois le même ensemble ne redémarre rien : la souris qui bouge sur la carte
    /// visée ne la fait pas clignoter.
    #[test]
    fn test_lueur_2_le_meme_ensemble_ne_redemarre_rien() {
        let mut d = Designation::default();
        d.suivre(&["a".into()], 0.0);
        d.suivre(&["a".into()], 100.0);
        assert_eq!(vivacite(&d, "a", 200.0), 1.0);
    }
}
