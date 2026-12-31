//! **Les essais qui ont déjà leur réglage à eux** (fiches 670 et 708) : l'interface neuve, le texte nu. La fenêtre les montre avec
//! les autres ; leur fichier, leur commande dans la palette et leur code restent où ils sont.
//!
//! En ajouter un, c'est une ligne ici et son petit dessin dans [`vignette::Dessin`].

use crate::app::GlucoseApp;
use crate::renderer::essais::vignette::Dessin;
use crate::ui::question::Reponse;

pub(crate) const NEUVE: Reponse = Reponse::Choix(101);
pub(crate) const TEXTE_NU: Reponse = Reponse::Choix(102);

/// Ce qu'il dit, son image, et ses deux gestes.
pub(super) struct Ailleurs {
    pub reponse: Reponse,
    pub dit: (&'static str, &'static str),
    pub dessin: Dessin,
    pub allume: fn(&GlucoseApp) -> bool,
    pub basculer: fn(&mut GlucoseApp),
}

pub(super) const AILLEURS: [Ailleurs; 2] = [
    Ailleurs {
        reponse: NEUVE,
        dit: (
            "Interface neuve",
            "Six mots en bas, le reste derrière le nom du document.",
        ),
        dessin: Dessin::Neuve,
        allume: |app| app.ui.neuve.is_some(),
        basculer: GlucoseApp::basculer_l_interface,
    },
    Ailleurs {
        reponse: TEXTE_NU,
        dit: (
            "Texte nu",
            "Les textes sans leur papier, sauf le temps d'écrire.",
        ),
        dessin: Dessin::Nu,
        allume: |app| app.lancement.texte_nu,
        basculer: GlucoseApp::basculer_le_texte_nu,
    },
];
