//! **Les nœuds poussés glissent jusqu'à leur place** (🐞 57, fiche 292).
//!
//! La **place vraie** d'un nœud — celle que le document garde, que la sauvegarde écrit, que
//! Ctrl+Z défait, que la porte des IA lit — change d'un coup, comme avant. Ce module ne porte que
//! l'écart de la **place vue** : `vue = vraie + décalage`, un décalage qui part de
//! « ancienne place − nouvelle place » (le nœud se voit encore où il était) et rejoint zéro en deux
//! cents millisecondes, sur l'amorti universel — le même qui allume la lueur d'une carte
//! ([`super::designation`]). C'est la couche de présentation de Core Animation à côté de sa couche
//! modèle : la valeur affichée se lit à part, et une animation interrompue repart de ce qu'on voit.
//!
//! **Un décalage neuf s'ajoute à celui d'en cours** : une lettre tapée pendant une glissade repart
//! de la place vue, sans saut (le nœud ne fait jamais demi-tour sur lui-même), et la glissade
//! rejoint la place vraie en un temps borné — deux cents millisecondes après la dernière lettre.
//!
//! Le décalage est une **fonction du temps écoulé**, sans horloge : ce module se prouve sans
//! attendre. Il ne vit jamais dans le document : rien ici ne s'enregistre.

use glucose_core::anim::{timing, Curve};
use std::collections::HashMap;

const DUREE_MS: f64 = timing::MEMBRANE_TWEEN_MS as f64;

/// **L'horloge figée des essais** (`GLUCOSE_HORLOGE_GLISSADE=<ms>`) : toute glissade se voit
/// comme `<ms>` après son départ, et n'avance plus — de quoi la prendre en capture au pilote, où
/// une image met plus de 200 ms. Lue une fois, seulement si la variable existe ; une épreuve
/// tombe si elle est posée dans l'environnement des épreuves, une autre si une ligne d'ailleurs
/// la lit.
pub(crate) fn horloge_figee() -> Option<f64> {
    static FIGEE: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *FIGEE.get_or_init(|| {
        std::env::var("GLUCOSE_HORLOGE_GLISSADE")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|f| *f >= 0.0)
    })
}

/// Un nœud en glissade : d'où son décalage part, et depuis quand.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Glissade {
    depart: (f64, f64),
    debut_ms: f64,
}

impl Glissade {
    /// Le temps écoulé depuis le départ, ou celui de l'horloge figée.
    fn ecoule(&self, ms: f64) -> f64 {
        horloge_figee().unwrap_or(ms - self.debut_ms)
    }

    fn decalage(&self, ms: f64) -> (f64, f64) {
        let reste = 1.0 - Curve::EaseOutCubic.at(self.ecoule(ms) / DUREE_MS);
        (self.depart.0 * reste, self.depart.1 * reste)
    }

    fn finie(&self, ms: f64) -> bool {
        self.ecoule(ms) >= DUREE_MS
    }
}

/// Les nœuds qui glissent encore, par identifiant.
#[derive(Debug, Default)]
pub struct Glissements {
    glissades: HashMap<String, Glissade>,
}

impl Glissements {
    /// **Un nœud vient de changer de place vraie** : il était en `de`, il est en `vers`. Il se voit
    /// encore là où on le voyait — son décalage du moment, plus l'écart —, puis glisse.
    pub fn declarer(&mut self, id: &str, de: (f64, f64), vers: (f64, f64), ms: f64) {
        let (cx, cy) = self.decalage(id, ms);
        let depart = (cx + de.0 - vers.0, cy + de.1 - vers.1);
        if depart == (0.0, 0.0) {
            self.glissades.remove(id);
            return;
        }
        self.glissades.insert(
            id.to_string(),
            Glissade {
                depart,
                debut_ms: ms,
            },
        );
    }

    /// **Ce qu'il faut ajouter à la place vraie de ce nœud pour la place où on le voit**, à `ms`.
    pub fn decalage(&self, id: &str, ms: f64) -> (f64, f64) {
        self.glissades
            .get(id)
            .map_or((0.0, 0.0), |g| g.decalage(ms))
    }

    /// Une glissade court-elle encore à `ms` ?
    pub fn en_cours(&self, ms: f64) -> bool {
        self.glissades.values().any(|g| !g.finie(ms))
    }

    /// **Le réveil des glissades** : vrai tant qu'il en reste dans la table, donc une fois de plus pour celle qui vient de
    /// finir : la dernière image peinte n'a pas son nœud à sa place vraie, et la toute première non plus quand la peindre a
    /// duré plus que la glissade. Les finies s'oublient alors.
    pub fn demande_une_image(&mut self, ms: f64) -> bool {
        let due = !self.glissades.is_empty();
        self.glissades.retain(|_, g| !g.finie(ms));
        due
    }

    /// **Le plus grand écart entre une place vue et sa place vraie**, à `ms`, en unités du monde :
    /// de quoi élargir ce qu'on cherche dans l'index des places vraies pour ne perdre aucun
    /// nœud qui se voit ailleurs.
    pub fn debord(&self, ms: f64) -> f64 {
        (self.glissades.values())
            .map(|g| {
                let (x, y) = g.decalage(ms);
                x.abs().max(y.abs())
            })
            .fold(0.0, f64::max)
    }

    /// Les identifiants de ceux qui glissent (ou viennent de finir, tant qu'on ne les a pas oubliés).
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.glissades.keys().map(String::as_str)
    }

    /// Tout se pose d'un coup : un autre tableau, un document qu'on ouvre, un Ctrl+Z.
    pub fn poser_tout(&mut self) {
        self.glissades.clear();
    }

    pub fn est_vide(&self) -> bool {
        self.glissades.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Le nœud se voit d'abord où il était** : le décalage de départ est l'écart exact, la place
    /// vue est continue avec l'image d'avant — aucun saut.
    #[test]
    fn glissement_1_le_noeud_se_voit_d_abord_ou_il_etait() {
        let mut g = Glissements::default();
        g.declarer("a", (10.0, 100.0), (10.0, 140.0), 1_000.0);
        let (dx, dy) = g.decalage("a", 1_000.0);
        assert_eq!((10.0 + dx, 140.0 + dy), (10.0, 100.0));
    }

    /// **Il rejoint sa place vraie en deux cents millisecondes, jamais plus**, et sans remonter :
    /// la distance qui reste ne fait que décroître.
    #[test]
    fn glissement_2_il_rejoint_sa_place_en_un_temps_borne_sans_remonter() {
        let mut g = Glissements::default();
        g.declarer("a", (0.0, 0.0), (0.0, 50.0), 0.0);
        let mut avant = f64::MAX;
        for pas in 0..=20 {
            let (_, dy) = g.decalage("a", f64::from(pas) * 10.0);
            assert!(dy.abs() <= avant, "recule à {pas} : {dy} après {avant}");
            avant = dy.abs();
        }
        assert_eq!(g.decalage("a", 200.0), (0.0, 0.0));
        assert!(g.en_cours(199.0) && !g.en_cours(200.0));
    }

    /// **Une glissade interrompue repart de la place vue** : un second déplacement pendant la
    /// glissade s'ajoute à ce qui reste, sans saut à l'instant où il arrive.
    #[test]
    fn glissement_3_une_glissade_interrompue_repart_de_la_place_vue() {
        let mut g = Glissements::default();
        g.declarer("a", (0.0, 0.0), (0.0, 40.0), 0.0);
        let vue_avant = 40.0 + g.decalage("a", 60.0).1;
        g.declarer("a", (0.0, 40.0), (0.0, 80.0), 60.0);
        let vue_apres = 80.0 + g.decalage("a", 60.0).1;
        assert!(
            (vue_avant - vue_apres).abs() < 1e-9,
            "la place vue saute de {vue_avant} à {vue_apres}"
        );
        // Et la glissade neuve, comptée depuis la dernière lettre, rejoint la vraie.
        assert_eq!(g.decalage("a", 260.0), (0.0, 0.0));
    }

    /// **Le réveil demande une image de plus à la fin** (fiche 290), puis le repos ; les glissades
    /// finies s'oublient.
    #[test]
    fn glissement_4_la_fin_demande_son_image_puis_le_repos() {
        let mut g = Glissements::default();
        assert!(!g.demande_une_image(0.0), "rien ne glisse");
        g.declarer("a", (0.0, 0.0), (0.0, 30.0), 100.0);
        assert!(g.demande_une_image(150.0), "elle court");
        assert!(
            g.demande_une_image(400.0),
            "finie : l'image où tout est posé"
        );
        assert!(!g.demande_une_image(410.0), "une seule, puis le repos");
        assert!(g.est_vide(), "la table s'est vidée");
    }

    /// La première image a duré plus que la glissade : elle montre encore la place d'avant.
    #[test]
    fn glissement_6_une_image_plus_longue_que_la_glissade_en_demande_une_autre() {
        let mut g = Glissements::default();
        g.declarer("a", (0.0, 0.0), (0.0, 30.0), 100.0);
        assert!(g.demande_une_image(700.0), "le nœud se voit où il était");
        assert!(!g.demande_une_image(710.0), "une seule, puis le repos");
    }

    /// Le débord dit de combien l'index des places vraies se trompe, et rend zéro au repos.
    #[test]
    fn glissement_5_le_debord_dit_l_ecart_a_chercher() {
        let mut g = Glissements::default();
        assert_eq!(g.debord(0.0), 0.0);
        g.declarer("a", (0.0, 0.0), (-3.0, 80.0), 0.0);
        g.declarer("b", (0.0, 0.0), (20.0, 0.0), 0.0);
        assert_eq!(g.debord(0.0), 80.0);
        assert_eq!(g.debord(DUREE_MS), 0.0);
    }

    /// Un déplacement nul n'ouvre aucune glissade, et en referme une que son retour annule.
    #[test]
    fn glissement_6_un_deplacement_nul_ne_glisse_pas() {
        let mut g = Glissements::default();
        g.declarer("a", (5.0, 5.0), (5.0, 5.0), 0.0);
        assert!(g.est_vide());
        g.declarer("a", (0.0, 0.0), (0.0, 10.0), 0.0);
        g.declarer("a", (0.0, 10.0), (0.0, 0.0), 0.0);
        assert!(g.est_vide(), "revenu à sa place avant d'avoir bougé");
    }

    /// **L'horloge figée n'est jamais posée hors des essais** : posée dans l'environnement des
    /// épreuves, toutes les glissades y seraient arrêtées.
    #[test]
    fn glissement_horloge_figee_absente_des_epreuves() {
        assert_eq!(horloge_figee(), None, "GLUCOSE_HORLOGE_GLISSADE est posée");
    }

    /// Et seul ce fichier la lit : une autre ligne qui la lirait figerait les glissades
    /// d'ailleurs.
    #[test]
    fn glissement_horloge_figee_n_est_lue_que_la() {
        let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut lue = Vec::new();
        let mut piles = vec![racine];
        while let Some(d) = piles.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    piles.push(p);
                } else if p.extension().is_some_and(|x| x == "rs")
                    && std::fs::read_to_string(&p)
                        .unwrap()
                        .contains(concat!("GLUCOSE_HORLOGE", "_GLISSADE"))
                {
                    lue.push(p);
                }
            }
        }
        assert_eq!(lue.len(), 1, "lue ailleurs : {lue:?}");
        assert!(lue[0].ends_with("animation/glissement.rs"));
    }
}
