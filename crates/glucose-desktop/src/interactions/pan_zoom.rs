//! Interaction de navigation caméra : molette, pavé tactile, pan à la souris.
//!
//! # NAV-2 — un événement de défilement dit **zoom** ou **pan**, jamais les deux
//!
//! La règle est celle de Glucose Tauri (`src/canvas/navigation.ts`), et elle vaut d'être
//! reprise telle quelle : c'est la seule qui rende un pavé tactile utilisable.
//!
//! * pincement — que le pilote livre en `Ctrl` + défilement — : **zoom** ;
//! * cran de molette de souris : **zoom** ;
//! * tout le reste, c'est-à-dire un glissement à deux doigts : **pan**.
//!
//! # Reconnaître un cran de souris sans rien inventer
//!
//! Tauri distingue les deux en testant `wheelDeltaY % 120 == 0` : sous Windows, une souris
//! rend exactement 120 unités par cran, un pavé tactile rend ce que vaut le doigt. Winit
//! livre la **même** grandeur déjà divisée par 120 — donc « multiple de 120 » s'écrit ici
//! « nombre entier ». Aucune constante nouvelle : la même information, mieux dite.
//!
//! Le piège que cela corrige : l'ancienne version décidait sur le **type** winit, `LineDelta`
//! contre `PixelDelta`. Or Windows livre tout en `LineDelta`, pavé tactile compris — alors
//! deux doigts vers le bas zoomaient, et le pan vertical au pavé tactile était littéralement
//! inatteignable.

use crate::app::GlucoseApp;
use winit::event::MouseScrollDelta;

/// Bornes du zoom **au geste** — molette et pincement (fiche 07 § 7.1) : de ×50 dézoomé au
/// zoom maximal du modèle ([`glucose_core::types::Viewport::MAX_SCALE`], ×256). Vers le bas,
/// plus étroite que celle du modèle, qu'un signet ou un fichier peuvent atteindre sans que la
/// main y arrive. Vers le haut, la main va **aussi loin que le modèle** : la borne de ×20,
/// héritée de Tauri, s'arrêtait « trop proche » (sa parole du 15/10, fiche 72).
pub const WHEEL_SCALE_RANGE: (f64, f64) = (0.02, glucose_core::types::Viewport::MAX_SCALE);

/// Ce qu'un cran de molette de souris change d'échelle, en **octaves**.
///
/// # Pourquoi l'octave, et pas un facteur
///
/// L'échelle est multiplicative : la dire en octaves, c'est la dire dans son unité naturelle,
/// où l'addition a un sens. Huit crans doublent la taille apparente, huit crans en arrière la
/// divisent par deux, et le geste est exactement réversible — ce que `0.999^(-delta·40)` ne
/// laissait ni lire ni vérifier.
///
/// La valeur d'avant valait 0,058 octave par cran : dix-sept crans pour doubler. C'est ce que
/// l'utilisateur a décrit comme « la sensibilité est un peu faible ». À 0,125 — huit crans pour
/// doubler —, essayée pour la première fois à la souris le 07/10 : « la molette pour dézoomer
/// et zoomer n'est pas du tout assez rapide ». Un tiers d'octave : trois crans doublent, un cran
/// vaut x1,26 — l'ordre des outils de références d'images.
pub(crate) const OCTAVES_PAR_CRAN: f64 = 1.0 / 3.0;

/// Ce qu'une unité de défilement change d'échelle quand elle vient d'un **doigt**.
///
/// # Deux gestes physiques, deux gains — et la touche n'en fait pas partie
///
/// Un cran de molette est un **déclic** : quantifié, discret, une secousse par encoche. Une
/// course de doigt est **continue** : le pavé en envoie des dizaines d'unités par seconde
/// tant que le doigt bouge. Windows les encode dans la même grandeur numérique, mais leur
/// appliquer le même gain est faux par construction — quarante unités de doigt valaient
/// quarante crans de molette, c'est-à-dire cinq octaves en un geste.
///
/// Le code d'avant ne séparait que le **pincement**. `Ctrl` + glissement à deux doigts, lui,
/// tombait dans la branche du cran de souris et zoomait donc deux fois trop vite : ce sont
/// pourtant les mêmes doigts sur le même pavé, et seule la touche changeait. C'est corrigé
/// ici — **la nature du geste décide du gain, la touche ne décide que du sens.**
///
/// # Ce que vaut ce chiffre, et d'où il vient
///
/// Le journal de ce réglage, pour que le prochain ajustement parte de ce qui a été essayé
/// plutôt que du vide :
///
/// | valeur | verdict de l'utilisateur |
/// |---|---|
/// | 0,058 (avant l'élan) | « la sensibilité est un peu faible » |
/// | 1,25 | « beaucoup beaucoup trop » |
/// | 0,25 | « ça dézoome et ça zoome trop trop vite » |
/// | 0,0625 | « le pincement sur le pavé est trop lent, il faudrait augmenter légèrement » (07/10) |
/// | 1/12 | « trop d'effet de smooth, et pas du tout rapide : un vrai sentiment de lag » (07/10) |
/// | 1/5, direct | « strate par strate, comme une molette » ; « très très légèrement » plus vite (07/10) |
/// | **0,22**, conduite sans glissade | à juger |
///
/// Les quatre premiers passaient par la conduite **et la glissade** du doigt, qui doublait
/// l'amplitude ressentie et la montrait en retard : 0,25 valait une demi-octave par unité, 1/12
/// un sixième. Depuis la fiche 52 § 9, le zoom au doigt garde la conduite (dix millisecondes,
/// qui fondent les paquets du pavé) et perd la glissade : l'amplitude est celle qu'on demande,
/// et elle s'arrête avec les doigts. Dix pour cent de plus que le cinquième direct.
const OCTAVES_PAR_UNITE_DE_DOIGT: f64 = 0.22;

/// Un cran de molette, en pixels de défilement, là où la plateforme compte en pixels.
///
/// Windows livre tout en crans ; macOS livre tout en pixels. Cette conversion n'existe que
/// pour ramener les seconds aux premiers, et vaut ce qu'elle valait avant.
const ZOOM_LIGNE_PX: f64 = 40.0;

/// Une ligne de défilement, en pixels, pour un **pan**.
///
/// # C'est un nombre de ressenti, et l'expérience a été menée
///
/// Tauri emploie 40 pour le zoom et 16 pour le pan. Cette valeur de 16 en venait, reprise
/// délibérément, avec cette note : *« les unifier est une expérience à mener au doigt, pas
/// une correction à faire sur le papier »*. L'expérience a eu lieu.
///
/// L'utilisateur, après la session du 21/09 au soir : *« on veut être en mode livre, genre on
/// va à droite puis en diagonale en haut puis faire des ronds — la vitesse de translation
/// n'est pas assez élevée »*. Et dans la même phrase : *« le zoom c'est parfait en vrai »*,
/// ce qui isole le pan et lui seul.
///
/// Trente-deux : le doigt parcourt deux fois plus de canevas pour la même course sur le
/// pavé. C'est toujours moins que les quarante du zoom, et cela se juge à la main — comme
/// [`crate::interactions::elan`] le fait pour ses deux constantes de temps.
pub(crate) const PAN_LIGNE_PX: f64 = 32.0;

/// Ce qu'un événement de défilement demande à la caméra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Geste {
    /// Changer l'échelle de tant d'**octaves**, autour du curseur : `+1` double.
    Zoom(f64),
    /// Déplacer le contenu de tant de pixels écran.
    Pan(f64, f64),
}

/// NAV-2 — ce qu'un événement de défilement veut dire.
///
/// Fonction pure : c'est elle qui porte toute la décision, et elle se teste sans fenêtre.
pub fn geste(delta: MouseScrollDelta, ctrl: bool, pincement: bool, doigt: bool) -> Geste {
    let (dx, dy, ligne) = deltas(delta);
    let cran = vient_d_une_molette(delta, pincement, doigt);
    if ctrl || pincement || cran {
        let unites = if ligne { dy } else { dy / ZOOM_LIGNE_PX };
        let par_unite = if cran {
            OCTAVES_PAR_CRAN
        } else {
            OCTAVES_PAR_UNITE_DE_DOIGT
        };
        return Geste::Zoom(unites * par_unite);
    }
    let px = if ligne { PAN_LIGNE_PX } else { 1.0 };
    Geste::Pan(dx * px, dy * px)
}

/// Ce défilement vient-il d'une **molette de souris** ? C'est ce qui décide de sa voie : la
/// souris se montre tout de suite, le doigt passe par l'élan (fiche 51 § 1).
///
/// Un pincement est marqué **par le système** : c'est donc certainement un doigt, et le test
/// d'entier — qu'un doigt satisfait parfois par accident — n'a plus à trancher. `doigt` dit que
/// le geste en cours vient déjà d'un pavé : le même geste ne change pas de source en son milieu.
///
/// # Ce que ce test ne sait pas reconnaître, et c'est dit
///
/// Une molette **à haute résolution** (les roues libres de Logitech, le multiplicateur de
/// résolution de HID) envoie des fractions de cran, comme un pavé : elle passe donc pour un
/// doigt, et son défilement **déplace** la vue au lieu de zoomer. Glucose Tauri faisait de
/// même (`% 120`). Windows ne dit pas d'où vient un défilement — `GetCurrentInputMessageSource`
/// répond « souris » pour un pavé —, et la seule réponse exacte connue est celle de Chromium
/// et de Blender : prendre le pavé par *Direct Manipulation*, après quoi tout ce qui arrive
/// encore en molette vient d'une molette — fait sous Windows (fiche 53 § 2), sous Linux (fiche 93).
pub fn vient_d_une_molette(delta: MouseScrollDelta, pincement: bool, doigt: bool) -> bool {
    let (dx, dy, ligne) = deltas(delta);
    !pincement && !doigt && cran_de_souris(dx, dy, ligne)
}

/// Les deux composantes d'un défilement, et s'il s'exprime en lignes.
pub(crate) fn deltas(delta: MouseScrollDelta) -> (f64, f64, bool) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (f64::from(x), f64::from(y), true),
        MouseScrollDelta::PixelDelta(p) => (p.x, p.y, false),
    }
}

/// **Pourquoi** ce geste a été décidé — pour la trace, jamais pour le comportement.
///
/// La décision elle-même reste dans [`geste`], à un seul endroit. Celle-ci n'en lit que la
/// raison, parce qu'un défilement pris pour un cran de souris est le cas ambigu : s'il abonde
/// pendant qu'on glisse à deux doigts, chacun coûte un saut d'échelle visible — et aucune
/// mesure de durée ne le montrerait.
pub fn pourquoi(
    delta: MouseScrollDelta,
    ctrl: bool,
    pincement: bool,
    doigt: bool,
) -> crate::chronique::navigation::Decision {
    use crate::chronique::navigation::Decision;
    if pincement {
        return Decision::Pincement;
    }
    let (dx, dy, ligne) = deltas(delta);
    if !ctrl && !doigt && cran_de_souris(dx, dy, ligne) {
        return Decision::CranDeSouris;
    }
    match geste(delta, ctrl, pincement, doigt) {
        Geste::Zoom(_) => Decision::Zoom,
        Geste::Pan(..) => Decision::Pan,
    }
}

/// Un cran de molette de souris : vertical pur, et d'un nombre **entier** de lignes.
///
/// Un pavé tactile ne remplit ces deux conditions ensemble que par accident — mais l'accident
/// arrive, et il se mesure : six défilements sur huit cent quatre-vingt-neuf dans une session
/// réelle, chacun coûtant un saut de zoom d'un huitième d'octave au milieu d'un glissement.
///
/// D'où le garde-fou de [`source_continue`], qui n'est pas une heuristique de plus : **une
/// source ne change pas au milieu d'un geste.** Si le pavé vient d'émettre un delta qu'une
/// molette ne peut pas produire, celui-ci vient du pavé aussi.
fn cran_de_souris(dx: f64, dy: f64, ligne: bool) -> bool {
    ligne && dx == 0.0 && dy != 0.0 && dy.fract() == 0.0
}

/// Ce défilement **ne peut pas** venir d'une molette de souris.
///
/// Une molette rend exactement cent vingt unités par cran, et rien à l'horizontale. Un delta
/// fractionnaire ou latéral dénonce donc un pavé tactile, sans doute possible — et ce verdict
/// vaut pour tout le geste, puisqu'une source ne change pas en son milieu.
pub fn source_continue(delta: MouseScrollDelta) -> bool {
    let (dx, dy, ligne) = deltas(delta);
    !ligne || dx != 0.0 || dy.fract() != 0.0
}

impl GlucoseApp {
    /// Gère les événements de molette et gestes tactiles.
    pub fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        if self.molette_prise_avant_le_canevas(delta) {
            return;
        }
        // Le `Ctrl` d'un pincement est virtuel : il vit dans le message du systeme, pas dans
        // l'etat du clavier que `winit` rapporte. Les deux disent la meme chose -- « ce
        // defilement veut zoomer » -- et se lisent donc ici, et nulle part ailleurs, pour que
        // la decision elle-meme reste une fonction pure.
        let pincement = super::pincement::zoom_du_systeme();
        let ctrl = self.modifiers.control_key();
        // Un vol est une intention passee : le geste present la remplace, sans discuter.
        self.vol.poser();
        // La source du geste, observee : un delta qu'une molette ne peut pas produire dit que
        // ce geste vient d'un pave, et ce verdict tient jusqu'a ce que le geste s'eteigne.
        self.defilement_au_doigt |= source_continue(delta) || pincement;
        // NAV-3 : ce que le doigt a demande entre dans la trace, avec l'instant ou il l'a
        // demande. C'est de la qu'on saura si l'ecran suit la main.
        self.chronique.navigation.evenement(pourquoi(
            delta,
            ctrl,
            pincement,
            self.defilement_au_doigt,
        ));
        // L'evenement ne bouge PLUS la camera : il entre dans l'elan, que l'image videra en
        // une seule fois. Windows livre l'horizontal et le vertical dans deux messages
        // separes -- les appliquer chacun a leur tour faisait d'une diagonale un escalier.
        //
        // La molette entre par la porte de la souris : tout a l'image suivante. Le doigt --
        // pincement compris -- par la sienne : la conduite fond les paquets du pave, et seul
        // le deplacement glisse apres le lacher ; le zoom s'arrete avec les doigts (fiche 52
        // § 9 : « lisse et instantane », ni « trop smooth » ni « strate par strate »).
        let souris = vient_d_une_molette(delta, pincement, self.defilement_au_doigt);
        let maintenant = std::time::Instant::now();
        match geste(delta, ctrl, pincement, self.defilement_au_doigt) {
            // En mode référence, `Alt` donne le pincement à la fenêtre (REFERENCE-2).
            Geste::Zoom(octaves) if self.redimensionner_au_pincement(octaves) => {}
            Geste::Zoom(octaves) if souris => self.elan.placer_zoom(octaves, self.ancre_du_zoom()),
            Geste::Zoom(octaves) => {
                self.elan
                    .pousser_zoom(octaves, self.ancre_du_zoom(), maintenant);
            }
            Geste::Pan(dx, dy) => self.elan.pousser_pan(dx, dy, maintenant),
        }
        self.sonder();
    }

    /// **Ce qui prend la molette avant le canevas** : la palette sous le voile d'une question,
    /// l'éditeur du texte lié, la roue de couleur, la frise chronologique, le panneau Domaines —
    /// dans cet ordre. Rend `true` si l'un d'eux l'a prise.
    fn molette_prise_avant_le_canevas(&mut self, delta: MouseScrollDelta) -> bool {
        // Le canevas, sous le voile d'une question, attend sa réponse (POPUP-1). Pendant une
        // lecture, la molette passe : la lecture tient la caméra, et ce qu'on lui demande se
        // perd (`oublier_ce_qu_on_demande_a_la_camera`, fiche 68).
        if self.ui.question.is_some() {
            // Sauf la palette, qui défile (fiche 72) : une rangée par cran de molette, ou par
            // hauteur de rangée que le pavé parcourt.
            let (_, dy, ligne) = deltas(delta);
            let rangees = if ligne {
                -dy
            } else {
                -dy / (f64::from(crate::theme::CIBLE_DU_DOIGT) * self.densite())
            };
            self.molette_sur_la_palette(rangees as f32);
            return true;
        }
        // La fenêtre de l'éditeur du texte lié prend la molette : elle fait défiler son texte,
        // et le canevas, derrière le voile, ne bouge pas.
        if self.ui.ancrage.is_some() {
            let (_, dy, ligne) = deltas(delta);
            let points = if ligne {
                -dy * PAN_LIGNE_PX
            } else {
                -dy / self.densite()
            };
            self.defiler_l_ancrage(points as f32);
            return true;
        }
        // Ouverte, la roue de couleur garde la molette : la clarté (ROUE-1).
        if self.molette_vers_la_roue(delta) {
            return true;
        }
        // Sur la frise chronologique, la molette zoome son échelle (FRISE-1).
        if self.molette_vers_la_frise(delta) {
            return true;
        }
        // Sur un tiroir qui cache une part de son contenu, la molette la fait défiler (TIROIR-6).
        if self.molette_sur_un_tiroir(delta) {
            return true;
        }
        // Sur le panneau Domaines, la molette fait défiler ses rangées (fiche 88).
        if self.molette_sur_les_domaines(deltas(delta).1) {
            return true;
        }
        // Sur la Time Machine, elle fait défiler ses jalons, son pied à l'écran (🐞 108).
        if self.molette_sur_la_machine(deltas(delta).1) {
            return true;
        }
        false
    }

    /// Le point d'écran autour duquel le zoom tourne.
    ///
    /// Le curseur dès qu'il a été posé — c'est la règle de Glucose Tauri, et un pincement ne
    /// déplace pas le curseur, donc le point reste celui qu'on vise. Tant qu'il ne l'a pas
    /// été, le centre de la fenêtre : zoomer vers un coin qu'on n'a pas choisi donne
    /// exactement l'impression d'un « point d'origine » qui aspire la vue.
    pub(crate) fn ancre_du_zoom(&self) -> (f64, f64) {
        if self.curseur_vu {
            return self.mouse_pos;
        }
        let Some(fenetre) = &self.window else {
            return self.mouse_pos;
        };
        let taille = fenetre.inner_size();
        (
            f64::from(taille.width) / 2.0,
            f64::from(taille.height) / 2.0,
        )
    }

    /// Déplacement relatif de la caméra lors d'un pan souris (bouton milieu, droit, ou l'outil
    /// Pan où la barre d'espace fait entrer).
    pub fn handle_pan_move(&mut self, dx: f64, dy: f64) {
        // Protection contre les sauts anormaux du curseur OS
        if dx.hypot(dy) < 300.0 {
            self.vol.poser();
            // Par la porte de la souris : deux mouvements de curseur arrives entre deux images
            // se rejoignent, la vue suit le curseur au pixel, et lacher le bouton l'arrete net.
            // Elle filait apres le lacher tant que ce geste passait par la glissade du pave.
            // Un doigt sur un ecran, lui, garde son elan : le canevas glisse sous lui (fiche 54).
            if self.au_doigt() {
                self.defilement_au_doigt = true;
                self.elan.pousser_pan(dx, dy, std::time::Instant::now());
            } else {
                self.elan.placer_pan(dx, dy);
            }
        }
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
