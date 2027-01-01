//! **Les essais qui ont déjà leur réglage à eux** (fiches 670, 675 et 708) : l'interface neuve, le texte nu, la lumière de loin. La fenêtre les montre avec
//! les autres ; leur fichier, leur commande dans la palette et leur code restent où ils sont.
//!
//! En ajouter un, c'est une ligne ici et son petit dessin dans [`vignette::Dessin`].

use crate::app::GlucoseApp;
use crate::renderer::essais::vignette::Dessin;
use crate::ui::question::Reponse;

pub(crate) const NEUVE: Reponse = Reponse::Choix(101);
pub(crate) const TEXTE_NU: Reponse = Reponse::Choix(102);
pub(crate) const LUMIERE_DE_LOIN: Reponse = Reponse::Choix(103);

/// Ce qu'il dit, son image, et ses deux gestes.
pub(super) struct Ailleurs {
    pub reponse: Reponse,
    pub dit: (&'static str, &'static str),
    pub dessin: Dessin,
    /// Il peut paraître sur cet appareil : sinon, pas de rangée.
    pub la: fn(&GlucoseApp) -> bool,
    pub allume: fn(&GlucoseApp) -> bool,
    pub basculer: fn(&mut GlucoseApp),
}

pub(super) const AILLEURS: [Ailleurs; 3] = [
    Ailleurs {
        reponse: NEUVE,
        dit: (
            "Interface neuve",
            "Six boutons en bas ; tout le reste sous le nom du document.",
        ),
        dessin: Dessin::Neuve,
        la: |_| true,
        allume: |app| app.ui.neuve.is_some(),
        basculer: GlucoseApp::basculer_l_interface,
    },
    Ailleurs {
        reponse: TEXTE_NU,
        dit: (
            "Texte nu",
            "Juste les mots, sans bloc autour, sauf pendant que tu écris.",
        ),
        dessin: Dessin::Nu,
        la: |_| true,
        allume: |app| app.lancement.texte_nu,
        basculer: |app| {
            // Le papier revenu couvre la lumière de loin : elle s'éteint avec, sans revenir seule.
            if app.eclaire_de_loin() {
                app.basculer_la_lumiere_de_loin();
            }
            app.basculer_le_texte_nu();
        },
    },
    Ailleurs {
        reponse: LUMIERE_DE_LOIN,
        dit: (
            "Lumière de loin",
            "De loin, une personne luit chaud, une IA froid. Allume aussi « Texte nu ».",
        ),
        dessin: Dessin::DeLoin,
        la: GlucoseApp::sait_eclairer,
        allume: GlucoseApp::eclaire_de_loin,
        basculer: GlucoseApp::basculer_la_lumiere_de_loin,
    },
];
