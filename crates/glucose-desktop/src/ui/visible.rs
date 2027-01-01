//! **L'écran que le bas de l'interface peut occuper, et ce qui y tient déjà** (fiche 455).
//!
//! Les barres d'une sélection et les messages évitent la minicarte ([`super::bas::poser`]) ; la
//! minicarte a la taille que l'utilisateur lui donne. Les deux voyagent donc ensemble : qui
//! reçoit un [`Visible`] sait où finit l'écran **et** où est la minicarte, sans pouvoir oublier
//! l'une en passant l'autre.
//!
//! **Le clavier du téléphone voyage avec eux** (🐞 267, fiche 530) : sorti, il tient le bas de
//! l'écran à lui seul. Les barres d'une sélection et la minicarte montaient au-dessus de lui, et
//! ne laissaient voir du texte qu'on écrit qu'une bande étroite. Elles s'effacent tant qu'il est
//! là, et reviennent quand il rentre : aucun bouton n'est perdu, le geste retour les rend.

use super::minimap::taille::Taille;
use super::UiState;

/// L'écran visible, en pixels, et la taille choisie de la minicarte qui en tient le coin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visible {
    pub w: f32,
    pub h: f32,
    pub minicarte: Taille,
    /// Elle garde son coin, et les barres l'évitent ; sinon elle ne fait que passer, au-dessus d'elles.
    pub minicarte_tient: bool,
    /// Son opacité à cette image, de 0 (partie) à 1 (là).
    pub minicarte_opacite: f32,
    /// Ce qui la porte, en pixels au-dessus de son coin ; `None` : pas la place, elle ne se montre pas.
    pub minicarte_dessous: Option<f32>,
    /// Les gestes d'un choix et ses couleurs sont dans la rangée de l'interface neuve : leurs barres s'effacent.
    pub en_ligne: bool,
    /// Ce que « Supprimer » et ses voisins y prennent, au-dessus de la rangée étroite, en pixels : ce qui se pose là monte au-dessus
    /// d'eux (🐞 591).
    pub au_dessus: f32,
    /// Ce que la minicarte redescend : son coin est resté libre à côté de la rangée du bas (fiche 708).
    pub coin_libre: f32,
    /// Le clavier du téléphone est sorti : ni barre de sélection, ni minicarte.
    pub clavier: bool,
    /// La main est un doigt : les boutons d'une sélection prennent sa taille (fiche 676).
    pub au_doigt: bool,
}

impl Visible {
    /// Largeur et hauteur seules, pour ce qui n'évite pas la minicarte (le clavier).
    pub fn cotes(self) -> (f32, f32) {
        (self.w, self.h)
    }

    /// Un écran nu, la minicarte à sa taille d'origine — pour les épreuves.
    #[cfg(test)]
    pub fn nu((w, h): (f32, f32)) -> Self {
        Self {
            w,
            h,
            minicarte: Taille::default(),
            minicarte_tient: true,
            minicarte_opacite: 1.0,
            minicarte_dessous: Some(0.0),
            en_ligne: false,
            au_dessus: 0.0,
            coin_libre: 0.0,
            clavier: false,
            au_doigt: false,
        }
    }
}

impl UiState {
    /// **L'écran que le bas de l'interface peut occuper** (BORD-1) : sans la navigation du
    /// système — en bas, ou à droite d'un téléphone couché —, ni le clavier quand il est sorti.
    /// Le message, la question, les barres du bas et la minimap s'y posent ; le canevas, lui, va
    /// jusqu'au bord. Son coin bas-droit est celui de la minimap ([`super::minimap::emprise`]) : la
    /// marge de droite manquait ici, et les barres du bas n'auraient pas su où elle est.
    #[inline]
    pub fn ecran_visible(&self, (w, h): (f32, f32)) -> Visible {
        let choisi = self.neuve.as_ref().filter(|n| n.choisi);
        // Au téléphone, ce qu'on a choisi compte plus que la carte.
        let au_dessus = super::neuve::rangee::au_dessus(self);
        let elle_s_efface = choisi.is_some_and(|n| n.etroite);
        let visible = Visible {
            w: w - self.marges.droite,
            h: h - self.sous(),
            minicarte: self.minicarte.taille,
            minicarte_tient: self.minicarte.presence.tient() && !elle_s_efface,
            minicarte_opacite: match elle_s_efface {
                true => 0.0,
                false => self.minicarte.presence.opacite(),
            },
            minicarte_dessous: self.minicarte.presence.dessous(),
            coin_libre: 0.0,
            en_ligne: choisi.is_some(),
            au_dessus,
            clavier: self.marges.clavier > 0.0,
            au_doigt: self.au_doigt,
        };
        let (large, _) = super::minimap::taille::cotes(visible, self.scale());
        let droite = visible.w - super::minimap::BORD * self.scale();
        Visible {
            coin_libre: super::neuve::rangee::coin_libre(self, (w, h), (large, droite)),
            ..visible
        }
    }

    /// **Ce que le bas de l'écran cache** : la navigation du système ou son clavier, et la frise
    /// chronologique quand elle est ouverte — une bande du bas, comme le clavier (FRISE-1) —, et la rangée
    /// de l'interface neuve (fiche 708). La seule
    /// source de cette grandeur : l'écran visible, la minimap et ses gestes la lisent.
    #[inline]
    pub fn sous(&self) -> f32 {
        let frise = self.frise.is_some() && !self.sans_interface();
        self.marges.sous()
            + if frise {
                super::frise::prise_au_bas(self.scale())
            } else {
                0.0
            }
            + super::neuve::rangee::prise_au_bas(self)
    }

    /// **L'écran que le système laisse voir**, sans la frise : celui où elle se pose.
    #[inline]
    pub fn ecran_du_systeme(&self, (w, h): (f32, f32)) -> (f32, f32) {
        (w - self.marges.droite, h - self.marges.sous())
    }

    /// **L'écran où la question se place** : le sien. Une feuille qui monte du bas couvre les six mots et la frise ; leur
    /// hauteur, comptée comme prise, laissait un vide sous elle et cachait des réponses (fiche 726).
    pub fn ecran_de_la_question(&self, ecran: (f32, f32)) -> (f32, f32) {
        let feuille = (self.question.as_ref()).is_some_and(|(q, _)| q.feuille.is_some());
        match feuille {
            true => self.ecran_du_systeme(ecran),
            false => self.ecran_visible(ecran).cotes(),
        }
    }
}
