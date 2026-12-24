//! **Ce que le pavé tactile donne à Glucose** (fiches 53 et 54) : la similitude que les doigts
//! ont faite ([`Mouvement`]), la source qui la rend ([`Pave`] : la voie de Windows, de Wayland, ou
//! celle d'une épreuve) et les signes de vie de sa voie. Des données seulement : ce que Glucose en
//! fait vit dans [`crate::interactions::pave`] (audit de l'architecture du 11/12, point 4 : le
//! système ne nomme pas les gestes).

use std::time::Instant;

/// **Ce que les doigts ont fait depuis l'image précédente** : chaque point `q` de la fenêtre va
/// en `echelle · q + decalage`, en pixels de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouvement {
    pub echelle: f64,
    pub decalage: (f64, f64),
}

impl Mouvement {
    /// **Un pincement** (fiche 93) : le contenu grandit de `echelle` autour de `centre` — le
    /// centre des doigts, en pixels de la fenêtre —, et le suit quand il glisse de `glissement`.
    /// Chaque point va en `r · (q − c) + c + d` : la similitude `r · q + (1 − r) · c + d`. C'est ce
    /// que Wayland (`pointer-gestures`) et macOS disent d'un pincement, pas à pas.
    pub fn pincement(echelle: f64, centre: (f64, f64), glissement: (f64, f64)) -> Self {
        let k = 1.0 - echelle;
        Self {
            echelle,
            decalage: (k * centre.0 + glissement.0, k * centre.1 + glissement.1),
        }
    }

    /// **La même similitude, dite comme Glucose l'applique** : un déplacement `p`, puis un zoom de
    /// tant d'octaves autour de `ancre` ([`crate::app::GlucoseApp::appliquer_l_elan`] fait dans
    /// cet ordre). De `r · (q + p − a) + a = r · q + b` : `p = (b − (1 − r) · a) / r`.
    pub fn autour_de(&self, (ax, ay): (f64, f64)) -> ((f64, f64), f64) {
        let r = self.echelle;
        let (bx, by) = self.decalage;
        let p = ((bx - (1.0 - r) * ax) / r, (by - (1.0 - r) * ay) / r);
        (p, r.log2())
    }

    /// **Le point que le système a gardé fixe** : `b / (1 − r)` — aucun quand l'échelle n'a pas
    /// bougé. Une mesure (la chronique le compare au curseur) : rien ne s'en sert pour bouger.
    pub fn point_fixe(&self) -> Option<(f64, f64)> {
        let k = 1.0 - self.echelle;
        (k != 0.0).then_some((self.decalage.0 / k, self.decalage.1 / k))
    }

    /// **Le zoom l'emporte-t-il à l'écran ?** — pour compter, et seulement pour compter : un coin
    /// de la fenêtre bouge de `diagonale / 2 · |r − 1|` sous le zoom, et de `|p|` sous le
    /// déplacement. Le plus grand des deux est ce que l'œil a vu.
    pub fn zoom_domine(&self, deplacement: (f64, f64), diagonale: f64) -> bool {
        diagonale / 2.0 * (self.echelle - 1.0).abs() > deplacement.0.hypot(deplacement.1)
    }
}

/// **Un signe de vie de la voie du pavé**, pour la boîte noire : un contact confié au système,
/// un changement d'état, un geste qui commence ou finit. Sa coupure de 7 à 10 secondes, le
/// 07/10, ne laissait aucune trace : ces signes disent à quel étage elle s'arrête (fiche 54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signe {
    pub quand: Instant,
    /// Un nom fixé à la compilation : la boîte noire n'écrit jamais rien d'autre.
    pub quoi: &'static str,
    /// Ce qui le précise : l'état d'avant pour un changement d'état, le code d'un refus.
    pub valeur: u64,
}

/// **Tous les noms qu'un [`Signe`] peut porter** — le serveur de la boîte noire n'accepte que
/// ceux-là (`outils/telemetrie/src/valider.js`), et une épreuve tient les deux listes égales.
pub const NOMS_DES_SIGNES: [&str; 12] = [
    "contact",
    "cadre_refuse",
    "interaction_debut",
    "interaction_fin",
    "statut_en_construction",
    "statut_actif",
    "statut_desactive",
    "statut_en_cours",
    "statut_inertie",
    "statut_pret",
    "statut_suspendu",
    "statut_inconnu",
];

/// **Une source de gestes du pavé** : la voie de Windows, ou celle qu'une épreuve fournit.
pub trait Pave {
    /// Un geste est-il en cours — les doigts posés, ou l'inertie qu'ils ont laissée ? C'est la
    /// seule raison de faire avancer le système : hors geste, Glucose dort.
    fn en_geste(&self) -> bool;
    /// Fait avancer le système d'une image, et rend ce qui a bougé — une similitude, deux au
    /// plus quand le geste vient de finir.
    fn avancer(&mut self) -> Vec<Mouvement>;
    /// La fenêtre a changé de taille : le *viewport* fictif la suit.
    fn cadrer(&mut self, _largeur: u32, _hauteur: u32) {}
    /// Les signes de vie reçus depuis le dernier appel.
    fn signes(&mut self) -> Vec<Signe> {
        Vec::new()
    }
}

/// **La lecture de la transformation** que le système applique à son contenu, depuis le début
/// du geste : `(échelle, décalage x, décalage y)` — un point `c` du contenu est montré en
/// `échelle · c + décalage`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lecteur {
    dernier: (f32, f32, f32),
}

/// La transformation qui ne bouge rien : celle d'un geste qui commence.
pub const IDENTITE: (f32, f32, f32) = (1.0, 0.0, 0.0);

impl Default for Lecteur {
    fn default() -> Self {
        Self { dernier: IDENTITE }
    }
}

impl Lecteur {
    /// Le geste est fini et le *viewport* revenu à l'identité : la lecture repart de zéro.
    pub fn remettre(&mut self) {
        *self = Self::default();
    }

    /// **Ce qui a changé** depuis la dernière transformation lue. De `v₁ = s₁ · c + t₁` et
    /// `v₂ = s₂ · c + t₂` : `v₂ = r · v₁ + b`, avec `r = s₂ / s₁` et `b = t₂ − r · t₁` — en `f64`,
    /// pour que les échelles d'un geste se composent exactement en la sienne.
    pub fn lire(&mut self, transformation: (f32, f32, f32)) -> Option<Mouvement> {
        let (s1, x1, y1) = std::mem::replace(&mut self.dernier, transformation);
        let (s2, x2, y2) = transformation;
        // Une échelle nulle ou négative n'est pas une transformation que le système donne.
        if transformation == (s1, x1, y1) || s1 <= 0.0 || s2 <= 0.0 {
            return None;
        }
        let r = f64::from(s2) / f64::from(s1);
        Some(Mouvement {
            echelle: r,
            decalage: (
                f64::from(x2) - r * f64::from(x1),
                f64::from(y2) - r * f64::from(y1),
            ),
        })
    }
}
