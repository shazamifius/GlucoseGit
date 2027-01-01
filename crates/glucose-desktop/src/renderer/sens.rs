//! **PARENTE-2 — le halo d'un texte dit sa parenté** (fiche 106) : ce que l'IA dit de chaque texte
//! ([`crate::parente`]), en couleurs.
//!
//! La règle (VISION § 5) : des textes qui ont un rapport ont des couleurs proches ; si l'IA n'est
//! pas sûre, pas de liaison ; *« et du coup le système d'opacité et de niveaux de blanc ou noir
//! prend sens »*. La grammaire est celle des membranes — une seule pour tout Glucose :
//!
//! * **la teinte** dit la famille : celle que la sériation lui donne sur le cercle, la famille du
//!   premier texte du document prenant la teinte du bleu de Tauri ;
//! * **la clarté** est celle du bleu de Tauri, la clarté d'une membrane sans couleur (NEUTRE-1).
//!   Elle dira l'accessibilité (demande du 11/11/2026) quand l'IA saura la lire ; d'ici là elle
//!   ne varie pas, et ne dit donc rien ;
//! * **la vivacité** dit la sûreté : du gris d'une membrane sans couleur, pour un texte dont l'IA
//!   n'est pas sûre (*« pas de liaison de couleur »*), au plus grand cercle de teintes que l'écran
//!   montre à cette clarté, pour un texte sûr — toutes les familles également vives, aucune ne
//!   crie parce que l'écran la montre mieux ;
//! * **un texte seul** prend le gris d'une membrane sans couleur ;
//! * **l'opacité** dit aussi la sûreté — de la lueur d'un bloc à la lueur sûre, le halo la peint
//!   ([`super::halo::Eclat::alpha`]) ;
//! * **la couleur qu'on a choisie** pour un texte passe devant, sûre (COULEUR-4 : *« le halo
//!   lumineux autour du bloc — PAS son background ! »*).
//!
//! **Une seule fonction pour tout ce qui lit la couleur d'un texte** — sa lueur, ses ornements, ses
//! passages qui brillent ([`SensDesTextes::lueur`]) : elle s'écrivait en deux copies, et la lueur
//! d'un passage prenait une autre teinte que sa carte.

use super::card::Fonds;
use crate::parente::Avis;
use glucose_core::arrow::aspect::Teintes;
use glucose_core::couleur::{Oklch, DIFFERENCE_A_PEINE_VISIBLE};
use glucose_core::types::Annotation;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Une couleur sRGB, en octets.
type Rgb = (u8, u8, u8);

/// **Le sens des textes du tableau, en couleurs** : la couleur de chacun et la sûreté qu'elle porte
/// — et le fil qui les calcule, comme le magasin tient ceux qui décodent les images.
pub struct SensDesTextes {
    par_texte: HashMap<String, (Rgb, f32)>,
    /// La couleur que l'IA demandait quand celle que montre chaque texte d'une famille a été
    /// posée : c'est à elle qu'un avis neuf se compare ([`SensDesTextes::poser`]).
    demandees: HashMap<String, Oklch>,
    /// Le gris d'un texte seul, ou que l'IA n'a pas encore lu.
    gris: Rgb,
    /// Ce que l'IA dit des textes, et le fil qui le calcule (PARENTE-2).
    pub(crate) parente: crate::parente::Parente,
    /// **Ce qu'elle a dit, tel quel**, et de quel tableau : un agent le lit (PARENTE-3) — ce que
    /// l'humain voit, une IA doit pouvoir le lire.
    avis: Option<crate::parente::AvisDuTableau>,
    /// **Le dégradé de chaque paire de couleurs**, retenu, avec la dernière image qui l'a demandé
    /// ([`SensDesTextes::degrade`]).
    degrades: RefCell<HashMap<(Rgb, Rgb), (Teintes, u64)>>,
    /// **L'encre de chaque couleur choisie** sur ces fonds, retenue de même ([`SensDesTextes::encre`]).
    encres: RefCell<HashMap<(Rgb, Fonds), (Rgb, u64)>>,
    /// L'image en cours, pour les dégradés et les encres.
    image: Cell<u64>,
    /// **Avance quand une couleur montrée change** (🐞 114) : ce qui garde une image des textes
    /// (la mini-carte) la refait sur elle, et seulement sur elle.
    revision: u64,
}

impl Default for SensDesTextes {
    fn default() -> Self {
        Self {
            par_texte: HashMap::new(),
            demandees: HashMap::new(),
            gris: super::scene::membranes::sans_couleur(),
            parente: Default::default(),
            avis: None,
            degrades: RefCell::new(HashMap::new()),
            encres: RefCell::new(HashMap::new()),
            image: Cell::new(0),
            revision: 0,
        }
    }
}

impl SensDesTextes {
    /// **Ce que l'IA vient de dire**, s'il y a du neuf, se pose ; rend vrai si les couleurs ont
    /// pu changer.
    pub(crate) fn suivre(&mut self, store: &glucose_core::store::Store) -> bool {
        let Some(avis) = self.parente.suivre(store) else {
            return false;
        };
        self.poser(&avis.1);
        self.avis = Some(avis);
        true
    }

    /// **L'avis de l'IA sur les textes de ce tableau**, s'il est celui qu'elle a lu.
    pub(crate) fn avis_du_tableau(&self, tableau: &str) -> Option<&crate::parente::Avis> {
        self.avis
            .as_ref()
            .filter(|(t, _)| t == tableau)
            .map(|(_, a)| a)
    }

    /// **Pose ce que l'IA vient de dire** : chaque teinte sur le cercle de la clarté du bleu de
    /// Tauri, tournée pour que la famille du premier texte prenne sa teinte.
    ///
    /// **Une couleur que l'œil ne distinguerait pas de celle qu'il voit ne change pas** : chaque
    /// avis recalculé fait dériver d'un cheveu la teinte et la vivacité de toutes les familles (le
    /// cercle a pour origine le document, qu'un texte écrit déplace) ; posée telle quelle, cette
    /// dérive repeignait mille halos pour quelques centaines de pixels (fiche 281). Sous la
    /// [`DIFFERENCE_A_PEINE_VISIBLE`], le texte garde la couleur montrée ; la dérive qui s'accumule
    /// au-delà se montre d'un coup.
    pub(crate) fn poser(&mut self, avis: &Avis) {
        let bleu = Oklch::des_octets(super::scene::membranes::BLEU_DE_TAURI);
        // Le cercle ne dépend que de la clarté d'une constante : il se cherche une fois (1,9 ms).
        static VIVACITE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
        let vivacite = *VIVACITE.get_or_init(|| Oklch::cercle_des_teintes(bleu.l));
        // En place : un avis neuf parle des mêmes textes, presque toujours (1,1 ms à tout recopier).
        let avant = self.par_texte.len();
        self.par_texte.retain(|id, _| avis.contains_key(id));
        let mut change = self.par_texte.len() != avant;
        self.demandees.retain(|id, _| avis.contains_key(id));
        for (id, a) in avis {
            // Un texte seul prend le gris, exactement (PIPETTE-3 le reconnaît) : il ne se
            // retient jamais à la place d'une famille, ni une famille à sa place.
            let Some(t) = a.teinte else {
                self.demandees.remove(id);
                change |= ecrire(&mut self.par_texte, id, (self.gris, a.surete));
                continue;
            };
            let voulue = Oklch {
                l: bleu.l,
                c: vivacite * f64::from(a.surete.clamp(0.0, 1.0)),
                h: (t + bleu.h).rem_euclid(std::f64::consts::TAU),
            };
            // La comparaison se fait avant la conversion vers l'écran : seule une couleur qu'on
            // verrait changer la paie.
            // La sûreté fait aussi l'opacité de la lueur : elle se retient avec la couleur. Une
            // sûreté dont la couleur ne change pas visiblement ne change pas visiblement l'opacité
            // non plus — la vivacité y est plus sensible, sur tout fond (épreuve
            // `bug_50_l_opacite_bouge_moins_que_la_couleur`) ; sans quoi 31 halos sur 32 se
            // repeignaient pour un niveau d'opacité.
            let avant = self.demandees.get(id).zip(self.par_texte.get(id));
            let (couleur, surete) = match avant {
                Some((avant, &tenue)) if avant.distance(voulue) < DIFFERENCE_A_PEINE_VISIBLE => {
                    tenue
                }
                _ => {
                    ecrire(&mut self.demandees, id, voulue);
                    (voulue.octets(), a.surete)
                }
            };
            change |= ecrire(&mut self.par_texte, id, (couleur, surete));
        }
        self.revision += u64::from(change);
    }

    /// Combien de fois une couleur montrée a changé ([`Self::poser`]).
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// **La lueur d'un texte** : sa couleur, et la sûreté qu'elle porte — pleine pour la couleur
    /// qu'on a choisie, celle de l'IA sinon, nulle pour un texte qu'elle n'a pas lu (gris).
    pub(crate) fn lueur(&self, ann: &Annotation) -> (Rgb, f32) {
        choisie(ann).map_or_else(
            || {
                self.par_texte
                    .get(ann.id())
                    .copied()
                    .unwrap_or((self.gris, 0.0))
            },
            |c| (c, 1.0),
        )
    }

    /// **PIPETTE-3 — la couleur que la pipette prend d'un texte** : celle que sa lueur montre — la
    /// choisie, sinon celle de sa famille (demande du 23/11 : *« la couleur exacte d'un bloc de
    /// texte »*, celle qu'on voit) ; jamais le gris de ce dont l'IA ne dit rien : il ne dit rien,
    /// et ne se prend pas. Le gris se reconnaît exactement — une famille sans aucune sûreté n'a
    /// plus de vivacité, et tombe sur lui ([`Self::poser`]).
    pub(crate) fn couleur_a_prendre(&self, ann: &Annotation) -> Option<Rgb> {
        choisie(ann).or_else(|| {
            let (couleur, _) = self.par_texte.get(ann.id())?;
            (*couleur != self.gris).then_some(*couleur)
        })
    }

    /// La couleur d'un texte, sans sa sûreté : ses ornements, ses passages qui brillent, le bout
    /// d'une flèche qui le touche.
    pub(crate) fn teinte(&self, ann: &Annotation) -> Rgb {
        self.lueur(ann).0
    }

    /// **L'encre d'un texte nu** (fiche 683) : la couleur qu'on lui a choisie, lisible sur ces fonds ; rien s'il n'en porte pas.
    ///
    /// Retenue comme un dégradé : elle cherche une clarté dans Oklch, et un document n'a que quelques couleurs.
    pub(crate) fn encre(&self, ann: &Annotation, fonds: Fonds) -> Option<Rgb> {
        let choisie = choisie(ann)?;
        let mut encres = self.encres.borrow_mut();
        let (encre, vue) = (encres.entry((choisie, fonds)))
            .or_insert_with(|| (glucose_core::couleur::encre(choisie, &fonds), 0));
        *vue = self.image.get();
        Some(*encre)
    }

    /// Le gris de ce dont l'IA ne dit rien.
    pub(crate) fn gris(&self) -> Rgb {
        self.gris
    }

    /// **Le dégradé d'une flèche qui va de la couleur `depart` à la couleur `arrivee`**
    /// ([`glucose_core::arrow::aspect::teintes`]), **retenu** (fiche 108).
    ///
    /// Une fonction des deux couleurs seules, qui passe par Oklch — puissances, racines cubiques,
    /// l'arc du plus court chemin —, et que chaque image refaisait pour chacune des mille sept
    /// cents flèches de sa carte de Wikipédia : 8 % du temps d'une image de loin. Les familles
    /// donnent peu de paires ; ce que l'image d'avant n'a pas demandé s'oublie
    /// ([`SensDesTextes::nouvelle_image`]), la loi des lettres et des mises en page.
    pub(crate) fn degrade(&self, depart: Rgb, arrivee: Rgb) -> Teintes {
        let image = self.image.get();
        let mut degrades = self.degrades.borrow_mut();
        if let Some((teintes, vue)) = degrades.get_mut(&(depart, arrivee)) {
            *vue = image;
            return *teintes;
        }
        let teintes = glucose_core::arrow::aspect::teintes(depart, arrivee);
        degrades.insert((depart, arrivee), (teintes, image));
        teintes
    }

    /// **Une image commence** : les dégradés et les encres que la précédente n'a pas demandés s'oublient.
    pub(crate) fn nouvelle_image(&self) {
        let image = self.image.get();
        self.degrades
            .borrow_mut()
            .retain(|_, (_, vue)| *vue == image);
        (self.encres.borrow_mut()).retain(|_, (_, vue)| *vue == image);
        self.image.set(image + 1);
    }

    /// Combien de dégradés la mémoire retient.
    #[cfg(test)]
    pub(crate) fn degrades_retenus(&self) -> usize {
        self.degrades.borrow().len()
    }

    /// **La sûreté d'un lien** (PARENTE-4) : que les deux textes qu'il relie parlent de la même
    /// chose ; rien pour un lien que l'IA n'a pas jugé — un bout qui n'est pas un texte lu.
    pub(crate) fn surete_d_un_lien(&self, lien: &Annotation) -> Option<f32> {
        match lien {
            Annotation::Arrow { id, .. } => self.par_texte.get(id).map(|&(_, s)| s),
            _ => None,
        }
    }
}

/// Pour une épreuve qui regarde la lueur et non l'IA : chaque texte du tableau actif sûr, dans la
/// famille de la teinte d'origine.
#[cfg(test)]
impl SensDesTextes {
    pub(crate) fn tous_surs(store: &glucose_core::store::Store) -> Self {
        let avis = store
            .active_board()
            .map(|b| {
                glucose_core::sens::textes_du_tableau(b)
                    .map(|(id, _)| {
                        let sur = crate::parente::AvisDUnNoeud {
                            famille: Some(0),
                            teinte: Some(0.0),
                            surete: 1.0,
                            parent: None,
                        };
                        (id.to_string(), sur)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut sens = Self::default();
        sens.poser(&avis);
        sens
    }

    /// Pour une épreuve qui regarde ce qu'on fait de l'avis de l'IA, et non l'IA : cet avis-là,
    /// sur ce tableau, comme si le fil venait de le rendre.
    pub(crate) fn avec_l_avis(tableau: &str, avis: Avis) -> Self {
        let mut sens = Self::default();
        sens.poser(&avis);
        sens.avis = Some((tableau.to_string(), avis));
        sens
    }
}

/// Écrit la valeur d'un texte, sans recopier son nom s'il est déjà là ; rend vrai si elle change.
fn ecrire<V: PartialEq>(table: &mut HashMap<String, V>, id: &str, valeur: V) -> bool {
    match table.get_mut(id) {
        Some(v) if *v == valeur => false,
        Some(v) => {
            *v = valeur;
            true
        }
        None => {
            table.insert(id.to_owned(), valeur);
            true
        }
    }
}

/// La couleur qu'on a choisie pour un texte, s'il en porte une : elle passe devant celle de l'IA.
fn choisie(ann: &Annotation) -> Option<Rgb> {
    match ann {
        Annotation::Text { color: Some(c), .. } => super::parse_hex_rgb(c),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
