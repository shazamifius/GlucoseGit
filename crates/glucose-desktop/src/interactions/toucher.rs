//! **Le toucher** (fiches 50 et 54) : les doigts sur un écran — un téléphone, une tablette.
//!
//! Jusqu'ici Glucose ignorait les doigts : sur un téléphone, rien n'aurait bougé. Trois gestes,
//! et aucun n'invente sa propre logique :
//!
//! * **Un doigt** se comporte comme le bouton gauche de la souris — l'interface, les menus, les
//!   nœuds le reçoivent par le chemin qu'ils connaissent. Sauf **qu'un doigt qui glisse déplace le canevas**, avec son élan, sur
//!   le vide comme sur un nœud : il n'emporte que ce qui est déjà choisi (🐞 611). La souris, elle, trace un cadre ou prend le nœud.
//! * **Deux doigts** font subir au canevas la similitude exacte qu'ils décrivent : l'échelle est
//!   le rapport de leurs écarts, et le point entre eux suit leur milieu. C'est exactement le
//!   [`super::pave::Mouvement`] du pavé tactile, appliqué par le même code — un pincement et un
//!   déplacement à la fois, sans rien classer (fiche 54).
//! * Un **troisième** doigt ne change rien : les deux premiers mènent.
//! * **Les gestes à plusieurs doigts** (GESTES-1, fiche 58, [`plusieurs`]) : deux doigts touchés
//!   annulent, trois rétablissent ; après l'appui long, lever ouvre le menu, glisser trace un
//!   rectangle, un autre doigt ajoute des nœuds à la sélection.
//!
//! Le deuxième doigt **termine** ce que le premier faisait — un glisser se pose où il est — :
//! on ne pince pas en déplaçant un nœud.
//!
//! # Sous Windows
//!
//! `winit` y livre les doigts **et** la souris que Windows simule à partir du premier : tout
//! arriverait deux fois. Une procédure devant celle de `winit` l'écarte (DOIGTS-WINDOWS-1,
//! fiche 212, `plateforme::doigts_windows`) ; si Windows la refuse, les doigts restent à elle
//! ([`Toucher::souris_simulee`]).

mod annule;
mod attente;
mod coller;
mod plusieurs;

use crate::app::GlucoseApp;
use crate::plateforme::pave::{Mouvement, Pave};
use winit::event::{MouseButton, Touch, TouchPhase};

/// Les entrées au doigt : le pavé de précision, et les doigts posés sur l'écran.
#[derive(Default)]
pub struct Toucher {
    /// Ce que le geste retour d'Android refermerait (🐞 249).
    pub(crate) retour: crate::app::geste_retour::Retour,
    /// **Le pavé de précision par *Direct Manipulation*** (fiche 53), quand le système le donne.
    pub pave: Option<Box<dyn Pave>>,
    pub doigts: Doigts,
    /// **Le doigt posé qui n'a pas encore agi** : au bord, sur une icône sans mot, sur une liste ([`attente`]).
    attente_du_doigt: Option<attente::Attente>,
    /// **Le système simule-t-il encore la souris des doigts ?** Vrai sous Windows quand la
    /// procédure qui l'écarte n'a pas pu se poser (fiche 212) : les doigts ne passent alors pas
    /// par ici, sinon tout arriverait deux fois.
    pub souris_simulee: bool,
    /// **Tout ce que les doigts et le pavé ont fait depuis l'image précédente**, en une seule
    /// similitude, composée exactement ([`composer`]) : l'image l'applique d'un coup. Deux
    /// doigts qui bougent l'un après l'autre en donnent deux ; les additionner (les
    /// déplacements sommés, les échelles multipliées) faisait dériver le point entre les doigts
    /// de 12,5 unités sur un pincement du double — l'épreuve l'a vu.
    pub(crate) attente: Option<Mouvement>,
    /// **Un doigt posé qui pourrait devenir un appui long** (APPUI-1, fiche 57) : où il s'est
    /// posé, et quand il aura tenu assez — tant qu'il ne bouge pas plus qu'une main qui tremble.
    pub(crate) appui: Option<Appui>,
    /// **Un toucher à plusieurs doigts qui se décide** (GESTES-1) : annuler, rétablir.
    pub(crate) bref: Option<plusieurs::Bref>,
    /// **Le doigt posé est parti** : il glisse, il ne touche plus.
    pub(crate) parti: bool,
    /// Le geste finit parce que son doigt se lève : ce qu'il glisse en partant n'est pas voulu.
    pub(crate) se_leve: bool,
    /// **L'appui long a pris**, et ce qui le suit décide (GESTES-1).
    pub(crate) pris: Option<plusieurs::Pris>,
}

/// Un appui qui se décide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Appui {
    pub depart: (f64, f64),
    pub echeance: std::time::Instant,
    /// L'échéance est passée, et la boucle est repartie lire les doigts.
    pub relu: bool,
}

impl Appui {
    /// Un doigt se pose ici, maintenant.
    pub(crate) fn nouveau(depart: (f64, f64)) -> Self {
        Self {
            depart,
            echeance: std::time::Instant::now() + crate::plateforme::doigt::appui_long(),
            relu: false,
        }
    }
}

impl Toucher {
    /// Ajoute une similitude à ce qui attend l'image.
    pub(crate) fn attendre(&mut self, m: Mouvement) {
        self.attente = Some(match self.attente {
            Some(avant) => composer(avant, m),
            None => m,
        });
    }
}

/// **`a` puis `b`, en une similitude** : `q ↦ r_b · (r_a · q + b_a) + b_b`, soit l'échelle
/// `r_a · r_b` et le décalage `r_b · b_a + b_b`.
pub fn composer(a: Mouvement, b: Mouvement) -> Mouvement {
    Mouvement {
        echelle: a.echelle * b.echelle,
        decalage: (
            b.echelle * a.decalage.0 + b.decalage.0,
            b.echelle * a.decalage.1 + b.decalage.1,
        ),
    }
}

/// Les doigts posés, dans l'ordre où ils se sont posés.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Doigts {
    poses: Vec<(u64, (f64, f64))>,
    /// Le premier doigt mène-t-il encore un geste de souris ? Faux dès que le deuxième s'est
    /// posé, et jusqu'à ce que tous se soient levés.
    pub(crate) seul: bool,
}

/// **La similitude que deux doigts décrivent** en passant de `avant` à `apres` : chaque point `q`
/// va en `r · q + b`, avec `r` le rapport des écarts et `b` tel que le milieu des doigts suive
/// leur milieu. Aucune quand les deux doigts étaient au même point — l'échelle n'y a pas de
/// sens.
pub fn similitude(avant: [(f64, f64); 2], apres: [(f64, f64); 2]) -> Option<Mouvement> {
    let ecart = |[a, b]: [(f64, f64); 2]| (b.0 - a.0).hypot(b.1 - a.1);
    let milieu = |[a, b]: [(f64, f64); 2]| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (e0, e1) = (ecart(avant), ecart(apres));
    if e0 == 0.0 || e1 == 0.0 {
        return None;
    }
    let r = e1 / e0;
    let (c0, c1) = (milieu(avant), milieu(apres));
    Some(Mouvement {
        echelle: r,
        decalage: (c1.0 - r * c0.0, c1.1 - r * c0.1),
    })
}

impl Doigts {
    /// Combien de doigts sont posés.
    pub(crate) fn nombre(&self) -> usize {
        self.poses.len()
    }

    /// Les deux doigts qui mènent, s'ils sont là.
    fn les_deux(&self) -> Option<[(f64, f64); 2]> {
        match self.poses.as_slice() {
            [(_, a), (_, b), ..] => Some([*a, *b]),
            _ => None,
        }
    }

    fn ou(&mut self, id: u64) -> Option<&mut (f64, f64)> {
        self.poses
            .iter_mut()
            .find(|(i, _)| *i == id)
            .map(|(_, p)| p)
    }
}

impl GlucoseApp {
    /// **Un doigt** se pose, bouge, se lève — ou le système l'annule.
    pub(crate) fn toucher(&mut self, t: &Touch) {
        self.un_doigt(t.id, t.phase, (t.location.x, t.location.y));
        self.sonder();
    }

    /// Le même, sans le `Touch` de winit, qui ne se construit pas hors de la boucle.
    fn un_doigt(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) {
        self.suivre_un_doigt(id, phase, ici);
        self.noter_la_main(true);
        let leve = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        if leve && !self.un_doigt_est_pose() {
            self.la_main_est_partie();
        }
    }

    fn suivre_un_doigt(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) {
        if self.faire_attendre(id, phase, ici) {
            return;
        }
        match phase {
            TouchPhase::Started => self.poser_un_doigt(id, ici),
            TouchPhase::Moved => self.bouger_un_doigt(id, ici),
            TouchPhase::Ended => self.lever_un_doigt(id),
            TouchPhase::Cancelled => self.annuler_un_doigt(id),
        }
    }

    /// La main qui vient d'agir, un doigt ou une souris : la discussion ne montre « Coller » qu'à un doigt, la barre
    /// d'action et les « + » en prennent la taille.
    pub(crate) fn noter_la_main(&mut self, doigt: bool) {
        let discussion = &mut self.dock_manager.discussion;
        if std::mem::replace(&mut discussion.au_doigt, doigt) != doigt {
            self.sonder();
        }
    }

    /// Un doigt tient déjà l'écran.
    pub(crate) fn un_doigt_est_pose(&self) -> bool {
        !self.toucher.doigts.poses.is_empty()
    }

    fn poser_un_doigt(&mut self, id: u64, ici: (f64, f64)) {
        self.plusieurs_a_la_pose(id, ici);
        let doigts = &mut self.toucher.doigts;
        doigts.poses.push((id, ici));
        match doigts.poses.len() {
            1 => {
                doigts.seul = true;
                self.toucher.parti = false;
                self.handle_cursor_moved(winit::dpi::PhysicalPosition::new(ici.0, ici.1));
                let (largeur, hauteur) = self.taille_de_la_fenetre();
                // Avant ce que l'appui fait : un message touché le prend pour lui.
                self.toucher.appui = Some(Appui::nouveau(ici));
                self.handle_mouse_down(MouseButton::Left, largeur, hauteur);
            }
            2 if doigts.seul => {
                // Le deuxième doigt termine ce que le premier faisait ; pincer ne choisit rien.
                doigts.seul = false;
                self.toucher.appui = None;
                self.cadre.oublier_le_toucher();
                self.handle_mouse_up(MouseButton::Left);
            }
            _ => self.toucher.appui = None,
        }
    }

    /// **Un doigt posé avec un autre**, sans que l'un ni l'autre n'appuie.
    fn poser_sans_presser(&mut self, id: u64, ici: (f64, f64)) {
        self.plusieurs_a_la_pose(id, ici);
        self.toucher.doigts.poses.push((id, ici));
        self.toucher.doigts.seul = false;
    }

    fn bouger_un_doigt(&mut self, id: u64, ici: (f64, f64)) {
        let avant = self.toucher.doigts.les_deux();
        let Some(place) = self.toucher.doigts.ou(id) else {
            return;
        };
        *place = ici;
        if self.plusieurs_au_mouvement(id, ici) {
            return;
        }
        if self.toucher.doigts.seul {
            // Un doigt qui part n'était pas un appui long : il glisse.
            let tremblement = self.tremblement();
            if let Some(a) = self.toucher.appui {
                if (ici.0 - a.depart.0).hypot(ici.1 - a.depart.1) > tremblement {
                    self.glisser_au_lieu_de_toucher();
                }
            }
            self.handle_cursor_moved(winit::dpi::PhysicalPosition::new(ici.0, ici.1));
            return;
        }
        let apres = self.toucher.doigts.les_deux();
        if let (Some(avant), Some(apres)) = (avant, apres) {
            if let Some(m) = similitude(avant, apres) {
                self.toucher.attendre(m);
            }
        }
    }

    /// **Le doigt glisse** : ce n'était ni un appui long ni un toucher. Ce qu'il pressait ne se choisit pas, et deux glissers vifs ne
    /// font pas un double toucher (🐞 611).
    fn glisser_au_lieu_de_toucher(&mut self) {
        (self.toucher.appui, self.toucher.parti) = (None, true);
        self.cadre.oublier_le_toucher();
        self.last_click = None;
        if self.is_panning {
            (self.ui.zones.choisie, self.ui.storyboard.choisie) = (None, None);
        }
    }

    fn lever_un_doigt(&mut self, id: u64) {
        // Levé avant l'échéance : c'était un toucher.
        self.toucher.appui = None;
        self.plusieurs_au_lever(id);
        let doigts = &mut self.toucher.doigts;
        doigts.poses.retain(|(i, _)| *i != id);
        if doigts.poses.is_empty() {
            let seul = std::mem::take(&mut doigts.seul);
            if seul {
                self.toucher.se_leve = true;
                self.handle_mouse_up(MouseButton::Left);
                (self.toucher.se_leve, self.toucher.parti) = (false, false);
            }
            self.plusieurs_tous_leves();
        }
    }
}

impl GlucoseApp {
    /// **L'appui long attend son échéance** (APPUI-1) : la boucle se réveille à l'instant où il
    /// prend, et le fait prendre. Sans doigt posé, rien n'attend.
    ///
    /// **Une image longue n'allonge pas un toucher** : pendant qu'elle se dessine, le doigt se
    /// lève sans que personne ne le lise. L'échéance passée, la boucle relit donc les doigts une
    /// fois ; celui qui est encore là tenait vraiment.
    pub(crate) fn attente_de_l_appui(&mut self) -> Option<u64> {
        let appui = self.toucher.appui.as_mut()?;
        let reste = (appui.echeance).saturating_duration_since(std::time::Instant::now());
        if reste.is_zero() {
            if !std::mem::replace(&mut appui.relu, true) {
                return Some(0);
            }
            self.appui_long();
            return None;
        }
        // Arrondi au-dessus : un réveil d'une milliseconde trop tôt en coûterait un second.
        Some(u64::try_from(reste.as_micros().div_ceil(1000)).unwrap_or(u64::MAX))
    }

    /// **L'appui long a pris : c'est le clic droit du doigt** (APPUI-1, fiche 57). Le geste
    /// que le doigt avait commencé se termine sur place — un toucher —, puis :
    ///
    /// * une icône sans mot dit son nom, une rangée d'une liste attend encore ([`attente`]) ;
    /// * sur l'interface, le doigt reste ce qu'il était : ce n'est pas le canevas, aucun menu n'y répond (🐞 422, 518) ;
    /// * sur une question, rien ne répond ;
    /// * dans un champ, « Coller » se propose ([`coller`]) ;
    /// * dans le texte qu'on écrit, le mot sous le doigt se sélectionne, comme partout sous
    ///   Android ;
    /// * ailleurs, **ce qui suit décide** (GESTES-1, fiche 58) : lever le doigt ouvre le menu
    ///   du clic droit, à la taille du doigt — celui du nœud que le toucher vient de choisir, ou
    ///   celui du vide ; le glisser trace un rectangle ; un autre doigt ajoute des nœuds.
    pub(crate) fn appui_long(&mut self) {
        let Some(appui) = self.toucher.appui.take() else {
            return;
        };
        if self.proposer_de_coller(appui.depart) {
            return;
        }
        if self.la_rangee_tenue_attend() || self.l_interface_tient_le_doigt(appui.depart) {
            return;
        }
        // Un document de la palette a rendu le doigt : son appui a déjà pris.
        self.toucher.appui = None;
        // Le doigt ne mène plus de geste : se lever ne fera plus rien.
        self.toucher.doigts.seul = false;
        crate::plateforme::doigt::sentir_l_appui();
        if self.nommer_le_bouton_tenu() || self.appui_long_sur_la_question() {
            return;
        }
        let ici = self.mouse_pos;
        let tenu = self.toucher.doigts.poses.first().map(|(i, _)| *i);
        self.toucher.bref = None;
        let dans_le_texte = self.text_drag.is_some();
        // **Un appui long n'est pas un clic** : le relâchement ne réduit pas une sélection
        // multiple au nœud touché (SEL-MULTI-1) — le menu s'ouvre sur toute la sélection,
        // comme le clic droit au bureau.
        self.au_relache = None;
        if (self.cadre.vise.as_ref()).is_none_or(|v| self.est_deja_selectionne(v)) {
            self.cadre.oublier_le_toucher();
        }
        // Dans la fenêtre des liens, l'appui long choisit la copie touchée : le menu y mène, et
        // le relâchement n'y va pas (LIEN-3).
        self.choisir_dans_la_fenetre();
        self.handle_mouse_up(MouseButton::Left);
        if dans_le_texte {
            self.click_text_at(ici, 2, false);
            self.end_text_drag();
            return;
        }
        if let Some(tenu) = tenu {
            self.toucher.pris = Some(plusieurs::Pris::nouveau(tenu, ici));
        }
    }

    /// Le geste de souris en cours vient-il d'un doigt ? Sur le vide, il déplace alors le
    /// canevas au lieu d'y tracer un cadre.
    pub(crate) fn au_doigt(&self) -> bool {
        self.toucher.doigts.seul
    }
}

#[cfg(test)]
mod glisser_611_tests;
#[cfg(test)]
mod leve_tests;
#[cfg(test)]
mod tests;
