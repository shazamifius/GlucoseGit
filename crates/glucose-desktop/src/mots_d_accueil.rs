//! **Ce que Glucose écrit lui-même sur la carte d'accueil**, et de quoi le reconnaître. À part, et en bas : l'accueil l'affiche,
//! l'enregistrement demande si quelqu'un y a touché (🐞 672).

use crate::commandes::dire::ctrl;

/// **Ce que dit la carte dans l'interface neuve** (🐞 606), au téléphone comme au PC : les mots qui sont à l'écran. Elle parlait de
/// touches et de molette à un téléphone.
pub(crate) const DANS_LA_NEUVE: &str = "# Bienvenue dans Glucose !\n\n\
     **Texte** écrit une idée. **Flèche** en relie deux.\n\
     **Entourer** les regroupe. **Chercher** les retrouve.\n\
     Tout se garde au fur et à mesure.";

/// **Ce que dit la carte d'accueil** : les gestes, ceux de la main qui la lit. Chacun est
/// joué par une épreuve (`app/accueil/gestes_tests.rs`) : une carte qui ment serait pire que pas de carte.
pub(crate) fn bienvenue(doigt: bool) -> &'static str {
    if doigt {
        "# Bienvenue dans Glucose !\n\n\
         **Deux touchers dans le vide** ouvrent le menu :\n\
         - **Écrire ici**\n\
         - **Relier deux blocs**, puis toucher l'un, et l'autre\n\
         - **Entourer des blocs**, puis glisser autour\n\
         - **Chercher…**, pour retrouver\n\n\
         **Se déplacer** : un doigt glisse, deux doigts zooment.\n\
         **Revenir en arrière** : toucher l'écran à deux doigts.\n\n\
         Tout se garde au fur et à mesure."
    } else {
        concat!(
            "# Bienvenue dans Glucose !\n\n\
         - **Écrire** : `T` puis un clic\n\
         - **Relier** : `A` puis un clic sur l'un, et sur l'autre\n\
         - **Entourer** : `M` puis glisser autour\n\
         - **Se déplacer** : la molette zoome, le clic droit maintenu déplace\n\
         - **Retrouver** : `",
            ctrl!(),
            "+F`\n\
         - **Revenir en arrière** : `",
            ctrl!(),
            "+Z`\n\n\
         Un clic droit dans le vide ouvre le menu.\n\n\
         Tout se garde au fur et à mesure."
        )
    }
}

/// **Ce que Glucose écrit lui-même sur la carte d'accueil** : pour un doigt, pour une souris, dans la neuve.
pub(crate) fn ses_textes() -> [&'static str; 3] {
    [bienvenue(true), bienvenue(false), DANS_LA_NEUVE]
}

/// **Ce texte est encore un des siens** : personne n'y a touché.
pub(crate) fn de_glucose(dit: &str) -> bool {
    ses_textes().contains(&dit)
}
