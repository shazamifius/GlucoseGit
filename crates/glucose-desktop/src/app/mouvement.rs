//! Ce que l'image doit montrer avant d'etre peinte : le mouvement de la camera, et la
//! finesse a laquelle la scene merite d'etre rendue.
//!
//! Les deux vont ensemble et n'allaient nulle part ailleurs. Le mouvement decide de ce qu'on
//! regarde ; la finesse decide de ce que cela coute. Ils se lisent a la meme seconde de
//! l'image -- juste avant de peindre -- et une boucle de rendu qui les portait en plus du
//! reste ne laissait plus voir sa propre structure.

use super::GlucoseApp;
use tiny_skia::Pixmap;

/// **Ce que la vue a été** : à l'image précédente, pour mesurer de combien elle bouge ; à la
/// dernière image au repos, dont un geste proche garde les textures (REPOS-4, fiche 109 ; la
/// translation entière de la fiche 100, [`crate::renderer::Regard::repos`]).
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct VuesRetenues {
    precedente: Option<glucose_core::types::Viewport>,
    repos: Option<glucose_core::types::Viewport>,
    /// **Le pas de caméra en cours** (RETOUR-2).
    pas: Option<PasDeLaCamera>,
    /// **L'heure de l'image qui vient** : la caméra et la peinture lisent la même, sans quoi ce que la vue tient tremblerait.
    pub(super) heure: Option<f64>,
}

/// **Le pas de caméra en cours** (RETOUR-2) : quand la vue a bougé, ou la main l'a tenue, pour la
/// dernière fois — et si la main la tenait alors. Une main qui tient sans bouger ne fait dessiner
/// aucune image : c'est ce drapeau, et non une image, qui dit qu'elle n'a pas lâché.
#[derive(Debug, Clone, Copy)]
struct PasDeLaCamera {
    /// En millisecondes de l'horloge des clics ([`GlucoseApp::now_ms`]).
    depuis: i64,
    tenu: bool,
}

impl GlucoseApp {
    /// Accorde le tampon de la scene reduite au palier courant. Rend vrai s'il a change.
    ///
    /// Un changement de palier rend l'image precedente inutilisable : elle n'a plus la meme
    /// taille, donc plus rien a dire de ce qui est deja a l'ecran. L'appelant le traite comme
    /// un tampon neuf, ce qui force un rendu complet -- et c'est exact.
    pub(super) fn accorder_le_tampon_reduit(&mut self, largeur: u32, hauteur: u32) -> bool {
        let f = self.resolution.facteur();
        if f == 1 {
            return self.tampons.reduit.take().is_some();
        }
        // Le plafond arrondit vers le haut : une fenetre de 1001 pixels reduite de moitie en
        // demande 501, pas 500 -- sinon la derniere colonne n'aurait pas de source.
        let (w, h) = (largeur.div_ceil(f).max(1), hauteur.div_ceil(f).max(1));
        if self
            .tampons
            .reduit
            .as_ref()
            .is_some_and(|p| p.width() == w && p.height() == h)
        {
            return false;
        }
        self.tampons.reduit = Pixmap::new(w, h);
        true
    }

    /// **La caméra bouge une fois par image** : le pavé avance d'abord, puis tout ce que la main
    /// et le vol demandent se montre.
    ///
    /// **Le pavé avance ici, et nulle part ailleurs** (fiche 53 § 8). Il avançait au réveil de
    /// la boucle, qui ne bat pas avec les images : l'une recevait deux pas du système, la
    /// suivante aucun — le tressaut ×5,8 de sa session du 07/10, en horizontal et en biais.
    /// Chromium le fait avancer à chaque pas d'animation, pour la même raison.
    ///
    /// **Un nœud tenu près du bord fait défiler la vue** (DEFILE-1), du pas même de l'image ; et
    /// ce que la main tient suit la vue qui a bougé, d'où que vienne le mouvement.
    pub fn bouger_la_camera(&mut self, largeur: u32, hauteur: u32) {
        // Pendant une lecture, la caméra est la sienne : la case montrée, à la taille de
        // l'écran — qui peut changer (fiche 67) ; et ce qu'on lui demande se perd (fiche 68).
        if self.cadrer_la_lecture(largeur, hauteur) {
            self.oublier_ce_qu_on_demande_a_la_camera();
            return;
        }
        let avant = self.store.viewport();
        let ms = self.horloge_ms();
        self.vues.heure = Some(ms);
        self.suivre_l_ancre(ms);
        self.suivre_le_pave();
        let pas = self.horloge.pas().as_secs_f64();
        self.defiler_au_bord((largeur as f32, hauteur as f32), pas);
        self.appliquer_l_elan(largeur, hauteur);
        if self.store.viewport() != avant {
            self.les_gestes_suivent_la_camera(avant);
        }
    }

    /// Publique pour que les bancs et les tests puissent jouer une image sans fenetre : le
    /// geste ne deplace plus rien tout seul, donc le verifier demande de jouer l'image.
    ///
    /// Deux sources de mouvement, dans cet ordre : ce que la main demande, puis le vol vers
    /// une destination decidee. L'ordre ne les departage pas -- un geste **annule** le vol au
    /// moment ou il arrive, donc les deux ne se disputent jamais la meme image.
    pub fn appliquer_l_elan(&mut self, largeur: u32, hauteur: u32) {
        // **Le pas vient de l'horloge**, donc de ce que l'ecran a montre -- et non du temps
        // qu'il a fallu pour calculer quoi que ce soit. Une seule horloge pour l'elan, le vol
        // et la mesure : deux d'entre elles divergeaient, et c'est ce qui se voyait.
        let pas = self.horloge.pas();
        let dt = pas.as_secs_f64();
        // Le lieu que ce mouvement quitte, s'il en ouvre un pas (RETOUR-2) : la vue d'avant CETTE
        // image — un retour posé entre deux images n'en a dessiné aucune.
        let quitte = self.store.active_board().map(|b| b.viewport);
        self.appliquer_la_demande(largeur, hauteur, pas);
        // Avant le départ d'un vol, qui note le sien (RETOUR-1) : un cran et `F` dans la même
        // image laissent deux lieux, dans l'ordre où la vue les a quittés.
        self.noter_le_pas_de_la_camera(quitte);
        self.appliquer_le_vol(largeur, hauteur, dt);
        // La vue vient de bouger : entre-t-on en focus, en sort-on (MEMB-2) ?
        self.suivre_le_focus((largeur, hauteur));
        self.mesurer_ce_que_l_oeil_voit_bouger((largeur, hauteur), dt);
    }

    /// De combien la vue vient de bouger, et ce que l'œil tolère à cette vitesse.
    ///
    /// # Pourquoi on mesure le **déplacement**, et non la vitesse de l'élan
    ///
    /// L'élan connaît sa propre vitesse, mais il n'est qu'une des sources de mouvement : un
    /// vol de caméra, un geste direct, un signet rappelé déplacent la vue sans passer par
    /// lui. Ce que l'œil voit, c'est le mouvement **résultant**, d'où qu'il vienne.
    ///
    /// Et il se mesure exactement : le déplacement d'un point de l'écran entre deux cadrages
    /// est affine en sa position, donc son maximum est atteint à un coin. C'est déjà ce que
    /// calcule [`crate::interactions::vol::ecart_max_en_pixels`], et c'est la bonne grandeur
    /// — un zoom qui ne translate rien fait pourtant glisser toute l'image sous l'œil.
    fn mesurer_ce_que_l_oeil_voit_bouger(&mut self, (largeur, hauteur): (u32, u32), dt: f64) {
        // **Un pas nul ne dit pas « immobile », il ne dit rien** (🐞 459) : l'image est venue avant que l'écran ait balayé. La
        // vitesse garde sa dernière valeur, et ce que la vue vient de parcourir compte avec l'image qui suit. Prise pour un
        // arrêt, elle faisait basculer la finesse d'une image à l'autre pendant toute une glissade.
        if dt <= 0.0 && self.la_vue_bouge() {
            return;
        }
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let vue = tableau.viewport;
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: f64::from(largeur),
            height: f64::from(hauteur),
        };
        // Le mouvement se **décompose**, parce que l'œil ne les traite pas pareil. Le
        // déplacement d'un point est affine en sa position : sa part **constante** est le
        // déplacement du centre de l'écran — un glissement uniforme, que la poursuite annule
        // — et sa part **linéaire** est le zoom, qui écarte le contenu radialement et
        // qu'aucune poursuite ne peut suivre ailleurs qu'au point fixe.
        let (deplacement, zoom) = match (self.vues.precedente, dt > 0.0) {
            (Some(avant), true) => {
                let centre = (ecran.width / 2.0, ecran.height / 2.0);
                let apres = vue.vers_l_ecran(avant.vers_le_monde(centre));
                let deplacement = (apres.0 - centre.0).hypot(apres.1 - centre.1);
                // Au bord, le zoom écarte de la demi-diagonale fois le rapport des échelles.
                let demi_diagonale = ecran.width.hypot(ecran.height) / 2.0;
                let zoom = demi_diagonale * (vue.scale / avant.scale - 1.0).abs();
                (deplacement / dt, zoom / dt)
            }
            // Première image, ou durée nulle : on ne sait rien, donc on ne dégrade rien.
            _ => (0.0, 0.0),
        };
        self.vues.precedente = Some(vue);
        if !self.la_vue_bouge() {
            self.vues.repos = Some(vue);
        }
        // La vue s'est immobilisee : le geste est fini, et le prochain pourra venir d'une
        // autre source. C'est le seul instant ou l'oubli est sur, et il ne coute aucune
        // constante de temps.
        if deplacement == 0.0 && zoom == 0.0 && !self.elan.en_cours() {
            self.defilement_au_doigt = false;
        }
        self.perception =
            crate::perception::Perception::a_la_vitesse(deplacement, zoom, self.scale_factor);
        // **Ce que cette image montre du mouvement**, retenu pour la presentation (RYTHME-1).
        //
        // Le pas est celui sur lequel le mouvement vient d'etre integre ; la presentation, qui
        // arrive plus tard, le comparera au temps pendant lequel l'image aura ete VUE. Les
        // deux ne coincident que si le rendu coute la meme chose d'une image a l'autre --
        // hypothese que le terrain dement d'un facteur dix.
        //
        // La comparaison precedente -- le rapport de deux vitesses apparentes successives --
        // ne mesurait pas cela. Elle avait aussi un seuil choisi, un pixel par seconde, que
        // la fin de tout amortissement traverse : d'ou un « pire ecart 655x » qui ne disait
        // rien d'autre que « la vitesse est passee pres de zero », ce qui est le contraire
        // d'un defaut.
        self.pas_et_vitesse = (
            std::time::Duration::from_secs_f64(dt.max(0.0)),
            deplacement + zoom,
        );
    }

    /// **RETOUR-2 — `Alt+Z` est le `Ctrl+Z` de la caméra** (demande du 10/11 au soir : *« c'est
    /// vraiment juste le Ctrl+Z, mais pour la caméra »*). Un **pas** de caméra s'ouvre quand la
    /// vue quitte son lieu — un tour de molette, un glisser, un pincement — et y laisse ce lieu,
    /// où `Alt+Z` revient. Il reste ouvert tant que la main tient la vue (un glisser, des doigts
    /// posés, le pavé en geste), et tant que la vue rebouge **en moins qu'un double-clic** : deux
    /// crans de molette séparés de moins que deux clics d'un double-clic sont un seul geste — la
    /// même notion, la même constante (`DBLCLICK_MS`, fiche 07 § 1). `avant` est la vue d'avant
    /// le mouvement de cette image : celle qu'il quitte.
    ///
    /// # Pourquoi une durée, et pourquoi celle-là (fiche 103 § 2)
    ///
    /// La première loi n'en avait pas : la première image immobile fermait le pas. Le pilote l'a
    /// démentie — à la souris, chaque cran se montre d'un coup, et entre deux crans d'une même
    /// main le vrai Glucose dessine des images immobiles (les textures qui reviennent nettes, les
    /// flèches en cascade) : cinq crans faisaient cinq pas. Une molette n'a ni début ni fin de
    /// geste ; les navigateurs bornent leur « transaction de molette » par une durée (1,5 s chez
    /// Firefox). Glucose en avait déjà une pour dire « le même geste » : celle du double-clic.
    ///
    /// Un vol note aussi son départ (RETOUR-1) : le même lieu noté deux fois n'en fait qu'un
    /// ([`glucose_core::store::retour::HistoireDeLaVue::noter`]).
    fn noter_le_pas_de_la_camera(&mut self, avant: Option<glucose_core::types::Viewport>) {
        use glucose_core::hit_priority::pick_consts::DBLCLICK_MS;
        let (maintenant, bouge, tenue) = (
            self.now_ms(),
            self.la_vue_bouge(),
            self.la_main_tient_la_vue(),
        );
        let ouvert = self
            .vues
            .pas
            .is_some_and(|p| (p.tenu && tenue) || maintenant - p.depuis < DBLCLICK_MS);
        if bouge && !ouvert {
            if let (Some(vue), Some(tableau)) = (avant, self.store.active_board()) {
                let tableau = tableau.id.clone();
                self.store
                    .histoire_de_la_vue
                    .noter(glucose_core::store::retour::Lieu { tableau, vue });
            }
        }
        // La main qui tient la vue garde ouvert un pas commencé, jamais n'en ouvre un : un clic
        // sur le vide, sans bouger, ne laisse aucun lieu. Lâchée, elle ne le garde plus.
        if bouge || (ouvert && tenue) {
            self.vues.pas = Some(PasDeLaCamera {
                depuis: maintenant,
                tenu: tenue,
            });
        } else if let Some(pas) = self.vues.pas.as_mut() {
            pas.tenu = false;
        }
    }

    /// **Un retour ferme le pas** (RETOUR-2) : ce que la main fait ensuite en ouvre un neuf,
    /// même aussitôt.
    pub(crate) fn fermer_le_pas_de_la_camera(&mut self) {
        self.vues.pas = None;
    }

    /// **La main tient-elle la vue ?** Un glisser qui la déplace (la souris, un doigt seul),
    /// deux doigts posés, le pavé en geste.
    fn la_main_tient_la_vue(&self) -> bool {
        self.is_panning
            || self.toucher.doigts.nombre() >= 2
            || self.toucher.pave.as_ref().is_some_and(|p| p.en_geste())
    }

    /// L'image en cours montre-t-elle la vue en mouvement ? C'est la question du rendu (ce
    /// qu'on a le droit d'abimer), du tempo (ce qui doit etre regulier) et de la finesse.
    ///
    /// L'elan **bouge** plutot qu'il n'est « en cours » : a la souris, sa dette s'eteint dans
    /// l'image meme qui la montre (fiche 51 § 1), et cette image-la est bien une image de
    /// mouvement. Un vol compte au meme titre : la vue change sous l'oeil.
    pub(super) fn la_vue_bouge(&self) -> bool {
        self.elan.bouge() || self.vol.en_cours()
    }

    /// Ce que l'oeil et la main font en ce moment, pour le rendu : en mouvement, la vue du
    /// dernier repos, dont les textures servent encore de près (REPOS-4).
    pub(crate) fn regard(&self) -> crate::renderer::Regard {
        let en_mouvement = self.la_vue_bouge();
        crate::renderer::Regard {
            degradation_permise: self.perception.autorise_a_degrader(),
            en_mouvement,
            repos: self.vues.repos.filter(|_| en_mouvement),
        }
    }

    /// Ce que cette image a coute decide de la finesse de la suivante.
    ///
    /// Deux questions, et il faut les deux : le budget dit ce dont on a **besoin**, la
    /// perception ce qui est **licite**. La seconde manquait, et c'est elle qui faisait
    /// persister les gros blocs pendant que l'amortissement s'eteignait.
    pub(super) fn accorder_la_finesse(&mut self, ecoule: std::time::Duration) {
        // Ce que cette image a coute decide de la finesse de la suivante. `en_cours` dit si la
        // main demande encore quelque chose : des qu'elle se tait, la nettete revient.
        let scene = crate::perf::valeur_du_compteur("img_scene_us").unwrap_or(0.0);
        let mesure = crate::resolution::Mesure {
            image: ecoule,
            scene: std::time::Duration::from_micros(scene.max(0.0) as u64),
        };
        // **Ce que le tempo vise pour descendre d'un cran, et non un plancher abstrait.**
        //
        // La premiere version visait `budget_rendu`, deux millisecondes et demie : la
        // reduction se declenchait des qu'une image depassait ce chiffre -- presque toujours
        // -- et rendait la scene a MOITIE resolution. L'utilisateur l'a tranche sur capture :
        // « c'est ultra pixelise, sur un ecran comme le mien ca passe pas ».
        //
        // La deuxieme visait le plancher de la charte, dix millisecondes. Et la chronique a
        // montre que ce n'etait toujours pas la bonne question : le TEMPO tenait quatre
        // balayages, soit 16,7 ms par image, pendant qu'on degradait 48 % des images pour en
        // tenir dix. On abimait ce qui se voit pour un budget que personne n'attendait -- et
        // l'utilisateur l'a redit : « mon ordinateur est plutot puissant, pourquoi cette
        // pixelisation ».
        //
        // La cible est donc un cran sous ce que le tempo tient DEJA : y arriver le fait
        // descendre, et la cible descend avec lui, jusqu'au plancher de la charte. L'ordre
        // des leviers ne change pas : le filtre pixelise d'abord -- il se decide par
        // prevision, AVANT le rendu -- et la resolution ne cede que si l'image mesuree
        // depasse malgre lui. On abime d'abord ce qui se voit le moins.
        let plancher = self.tempo.cible_pour_descendre();
        // Un vol compte comme un mouvement au meme titre que l'elan : la vue change sous
        // l'oeil, et c'est cela seul qui autorise a rendre plus grossier.
        let en_mouvement = self.la_vue_bouge();
        // Ce que l'oeil tolere a la vitesse a laquelle la vue vient de bouger. Le budget dit
        // ce dont on a BESOIN, ceci dit ce qui est LICITE -- et degrader demande les deux.
        let plafond = self.perception.facteur_admissible();
        self.resolution
            .observer(mesure, plancher, en_mouvement, plafond);
    }

    /// Ce que la main a demande et que l'image n'a pas encore montre.
    fn appliquer_la_demande(&mut self, largeur: u32, hauteur: u32, pas: std::time::Duration) {
        let diagonale = f64::from(largeur).hypot(f64::from(hauteur));
        let Some(m) = self.elan.avancer(std::time::Instant::now(), pas, diagonale) else {
            return;
        };
        if m.pan != (0.0, 0.0) {
            self.store.pan(m.pan.0, m.pan.1);
        }
        if m.octaves != 0.0 {
            // Le zoom se dit en octaves et s'applique en facteur : `2^n`, et rien d'autre.
            let facteur = m.octaves.exp2();
            let bornes = crate::interactions::pan_zoom::WHEEL_SCALE_RANGE;
            self.store.zoom(facteur, m.ancre.0, m.ancre.1, bornes);
        }
    }

    /// Un pas de vol vers la destination en cours, s'il y en a une.
    fn appliquer_le_vol(&mut self, largeur: u32, hauteur: u32, dt: f64) {
        if self.arriver_ailleurs() {
            return;
        }
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        let (id, vue) = (tableau.id.clone(), tableau.viewport);
        // Le lieu qu'un départ quitte, pour `Alt+Z` (RETOUR-1) : cette image le connaît.
        if self.vol.prendre_le_depart() {
            let tableau = id.clone();
            self.store
                .histoire_de_la_vue
                .noter(glucose_core::store::retour::Lieu { tableau, vue });
        }
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: f64::from(largeur),
            height: f64::from(hauteur),
        };
        if let Some(boite) = self.vol.prendre_la_boite_a_poser() {
            let bandeau = f64::from(self.ui.header_height());
            let vue = crate::interactions::vol::vue_sur(boite, ecran, bandeau);
            self.store.set_viewport(&id, vue);
            return;
        }
        if let Some(suivante) = self.vol.avancer(vue, ecran, dt) {
            self.store.set_viewport(&id, suivante);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const ECRAN: (u32, u32) = (2560, 1440);

    /// **🐞 459, sa phrase : « je m'arrête net, à ce moment-là il va commencer à trembler ».** Une glissade montrée toutes les
    /// 6,06 ms à une horloge qui croit l'écran à `crue` : combien de fois la finesse permise remonte, et combien de fois la vue
    /// recule. Ni l'un ni l'autre n'a de raison d'être quand elle ne fait que ralentir.
    fn glissade(crue: Duration) -> (u32, u32) {
        let mut app = GlucoseApp::new();
        app.horloge.accorder(crue);
        let depart = Instant::now();
        app.horloge.presentee(depart, true);
        app.appliquer_l_elan(ECRAN.0, ECRAN.1); // la vue immobile : ce dont la première image s'éloigne
        app.elan.pousser_pan(20_000.0, 0.0, depart);
        let (mut remontees, mut reculs) = (0, 0);
        let (mut facteur, mut x) = (None, f64::NEG_INFINITY);
        for n in 1..400u32 {
            app.appliquer_l_elan(ECRAN.0, ECRAN.1);
            let (f, vu) = (app.perception.facteur_admissible(), app.store.viewport().x);
            // La vitesse n'est connue qu'au premier pas.
            if app.horloge.pas() > Duration::ZERO || facteur.is_some() {
                remontees += u32::from(facteur.is_some_and(|avant| f > avant));
                facteur = Some(f);
            }
            reculs += u32::from(vu < x);
            x = vu;
            let gigue = Duration::from_micros(u64::from(n * 37 % 100));
            app.horloge
                .presentee(depart + Duration::from_nanos(6_062_152) * n + gigue, true);
            if !app.elan.en_cours() {
                break;
            }
        }
        assert!(
            facteur.is_some() && !app.elan.en_cours(),
            "le montage : la glissade finit"
        );
        (remontees, reculs)
    }

    #[test]
    fn bug_459_une_glissade_ne_fait_pas_basculer_la_finesse() {
        for crue in [6_062_152, 16_666_667] {
            assert_eq!(glissade(Duration::from_nanos(crue)), (0, 0), "{crue} ns");
        }
    }

    /// La vue arrêtée pour de bon, elle, le dit tout de suite.
    #[test]
    fn bug_459_la_vue_arretee_retrouve_sa_nettete() {
        let mut app = GlucoseApp::new();
        app.perception = crate::perception::Perception::a_la_vitesse(1e6, 1e6, 1.0);
        app.appliquer_l_elan(ECRAN.0, ECRAN.1);
        assert!(!app.la_vue_bouge() && !app.perception.autorise_a_degrader());
    }
}
