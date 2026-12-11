//! **Le pavé tactile tel que le doigt le fait** (fiches 53 et 54) : le pincement et le
//! déplacement à deux doigts, reçus par *Direct Manipulation* et non plus traduits en molette.
//!
//! # Ce qui n'allait pas, et que trois réglages n'ont pas réparé
//!
//! Une application qui ne prend pas le pavé de précision le reçoit sous la forme que Windows
//! donne à tout le monde : des défilements de molette, `Ctrl` en plus pour un pincement
//! ([`super::pincement`]). Ces paquets arrivent au rythme que Windows choisit, quantifiés, et ont
//! déjà perdu l'échelle du geste. Le 07/10, avec la conduite et la glissade il était « trop
//! smooth » ; tout direct, « strate par strate » ; conduit sans glissade, « légèrement trop
//! lent, et pas fluide, comme s'il sautait ». Aucun gain ni aucun lissage ne rend une continuité
//! perdue en route — alors que dans PureRef ou un navigateur, le pincement est « instantané, de
//! manière fluide ».
//!
//! # Ce que font Chromium, Blender et Flutter
//!
//! Ils prennent le pavé par *Direct Manipulation* (`direct_manipulation_helper_win.cc`,
//! `GHOST_TrackpadWin32.cc`, `direct_manipulation.cc` de Flutter) : un *viewport* fictif, que le
//! système fait glisser et grandir comme le doigt le fait, avec son point de départ, sa cadence
//! et son inertie. L'application lit sa transformation à chaque image.
//!
//! # La transformation entière, et rien d'autre (fiche 54)
//!
//! La première lecture (fiche 53) imitait Chromium et Blender : un geste dont l'échelle bougeait
//! devenait un pincement **jusqu'à la fin**, et son déplacement était jeté. Sa session du 07/10
//! au soir l'a démentie : dix-neuf déplacements pris pour des pincements, le plus petit sur un
//! écart d'échelle de 0,13 % — un biais des doigts —, et le déplacement bloqué jusqu'à ce qu'ils
//! se lèvent : « la multi-direction pose problème ».
//!
//! Il n'y a rien à classer. D'une image à la suivante, le système a fait subir au contenu une
//! **similitude** : chaque point `q` de la fenêtre va en `r · q + b`. C'est exactement ce que les
//! doigts ont fait — l'échelle et le déplacement ensemble, autour du point que le système a
//! choisi —, et c'est ce que Glucose applique ([`Mouvement`]). Un écart d'échelle de 0,13 % est
//! un zoom invisible, et le déplacement continue ; un pincement pur garde fixe le point du
//! système. Le « décalage absurde » de Blender pendant un pincement est le déplacement qui garde
//! ce point fixe : compté **en plus** d'un zoom autour du curseur, il l'était deux fois ; dans la
//! similitude, il n'est compté qu'une fois. Plus de règle, plus de seuil, plus de bascule.
//!
//! Ce que Glucose en fait passe par la porte de la souris ([`super::elan::Elan::placer_pan`]) :
//! montré en entier à l'image suivante. Le lissage et l'inertie sont ceux du système — ceux
//! d'Edge et de Chrome —, et le déplacement à deux doigts garde son élan parce que le système le
//! lui donne. Le pincement n'en a pas : il s'arrête avec les doigts.

use crate::app::GlucoseApp;
use crate::plateforme::pave::Mouvement;

impl GlucoseApp {
    /// **À chaque image, juste avant que la caméra bouge** ([`GlucoseApp::bouger_la_camera`]) :
    /// si un geste du pavé est en cours, le système avance ; ce qu'il rend rejoint ce que les
    /// doigts ont fait depuis l'image précédente, et le tout se montre dans cette image même, en
    /// **une** similitude ([`crate::interactions::toucher::Toucher::attente`]). Les signes de vie,
    /// eux, partent à chaque image dans la boîte noire.
    pub(crate) fn suivre_le_pave(&mut self) {
        if let Some(pave) = self.toucher.pave.as_mut() {
            let signes = pave.signes();
            let mouvements = if pave.en_geste() {
                pave.avancer()
            } else {
                Vec::new()
            };
            for signe in signes {
                self.chronique.signe_du_pave(signe);
            }
            for mouvement in mouvements {
                self.toucher.attendre(mouvement);
            }
        }
        if let Some(mouvement) = self.toucher.attente.take() {
            self.appliquer_le_pave(mouvement);
            self.sonder();
        }
    }

    /// Les signes de vie qui attendent encore : à la fermeture, avant que la boîte noire se
    /// close — sinon ceux d'une coupure suivie d'aucune image se perdraient.
    pub(crate) fn vider_les_signes_du_pave(&mut self) {
        let signes = self
            .toucher
            .pave
            .as_mut()
            .map(|p| p.signes())
            .unwrap_or_default();
        for signe in signes {
            self.chronique.signe_du_pave(signe);
        }
    }

    /// **Le pincement que `winit` donne sous macOS et iOS** (`PinchGesture`, fiche 93) : `delta` est
    /// ce que l'échelle a gagné depuis le pas précédent, autour du curseur. Glucose ne l'écoutait
    /// pas : sur un Mac, pincer ne zoomait pas.
    pub(crate) fn pincement_du_systeme(&mut self, delta: f64) {
        let echelle = 1.0 + delta;
        if echelle > 0.0 && echelle.is_finite() {
            let centre = self.ancre_du_zoom();
            self.toucher
                .attendre(Mouvement::pincement(echelle, centre, (0.0, 0.0)));
            self.sonder();
        }
    }

    /// Une similitude du pavé, montrée en entier à l'image suivante : le système l'a déjà lissée.
    pub(crate) fn appliquer_le_pave(&mut self, mouvement: Mouvement) {
        use crate::chronique::navigation::Decision;
        self.vol.poser();
        self.defilement_au_doigt = true;
        // Les doigts du pavé ne passent pas par `winit` : sans cette ligne, la chronique comptait
        // un geste au pavé comme du repos, et le processeur « au repos » s'en trouvait accusé.
        self.provenance.noter_la_main();
        let ancre = self.ancre_du_zoom();
        let (deplacement, octaves) = mouvement.autour_de(ancre);
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let diagonale = f64::from(largeur).hypot(f64::from(hauteur));
        let decision = if mouvement.zoom_domine(deplacement, diagonale) {
            Decision::Pincement
        } else {
            Decision::Pan
        };
        self.chronique.navigation.evenement_du_pave(decision);
        if let Some((fx, fy)) = mouvement.point_fixe() {
            let ecart = (fx - ancre.0, fy - ancre.1);
            self.chronique.navigation.point_fixe_du_pave(ecart);
        }
        if deplacement != (0.0, 0.0) {
            self.elan.placer_pan(deplacement.0, deplacement.1);
        }
        // Au mode référence, `Alt` + pincer agrandit la fenêtre (REFERENCE-2) ; le déplacement
        // des doigts, lui, reste au canevas.
        if octaves != 0.0 && !self.redimensionner_au_pincement(octaves) {
            self.elan.placer_zoom(octaves, ancre);
        }
    }
}

#[cfg(test)]
mod tests;
