//! **Un doigt posé n'a qu'une attente** (fiche 629). Trois raisons de ne pas agir dès l'appui, et une seule loi pour les
//! départager :
//!
//! * **le bord** (🐞 249) : le geste retour d'Android en part, mais l'application reçoit d'abord l'appui — Glucose posait un
//!   post-it sous un doigt qui voulait revenir. La loi est celle du système (`EdgeBackGestureHandler`, Android 13 comme 16) : un
//!   doigt qui part de côté est à lui, un doigt qui monte ou descend est à nous ;
//! * **une icône sans mot** (fiche 600) : tenue, elle dit son nom ; levée, elle fait ce qu'elle dit. La souris apprend ce nom en
//!   s'arrêtant, le doigt n'a pas de survol ;
//! * **une liste qui ne montre pas tout** (🐞 422, [`liste`]) : de haut en bas, elle défile ; levé sur place, la rangée est
//!   pressée. La molette les faisait toutes défiler, le doigt aucune : il pressait la rangée où il se posait ;
//! * **un bouton** (🐞 625, [`bouton`]) : la rangée du bas, une feuille, un menu, la barre d'un choix, un message. Il agit quand le doigt
//!   se lève dessus, sans avoir glissé : un pouce posé sur « Supprimer » pour faire défiler supprimait.
//!
//! * **le dehors du texte qu'on écrit** (🐞 626) : le toucher valide la saisie. Deux doigts qui reprennent un mot commençaient par là, et
//!   l'annulation emportait le texte entier. Un second doigt qui se pose laisse donc la saisie ouverte.
//!
//! Annulé tant qu'il attend, l'appui n'a jamais eu lieu. Un doigt posé ailleurs n'attend pas.

use super::Appui;
use crate::app::GlucoseApp;
use crate::params::Pointer;
use crate::ui::nom_du_bouton::muet_sous;
use std::time::{Duration, Instant};
use winit::event::TouchPhase;

mod bouton;
mod liste;

/// **Combien de temps un doigt parti de côté attend son annulation.** Android l'envoie avec le
/// mouvement qui la décide ; il n'en envoie aucune à un doigt resté immobile 250 ms avant de partir
/// (`MAX_LONG_PRESS_TIMEOUT`). Passé ce même délai, le doigt est donc à Glucose. Compté depuis l'appui,
/// il prenait une image lente pour un doigt immobile.
const ANNULATION: Duration = Duration::from_millis(250);

/// Ce qu'il y a sous le doigt, et qui le fait attendre.
#[derive(Debug, Clone, Copy, Default)]
struct Sous {
    icone: bool,
    bord: bool,
    liste: bool,
    bouton: bool,
    /// Hors du texte qu'on écrit, sur le canevas.
    dehors: bool,
}

impl Sous {
    /// Se poser, ici, c'est presser quelque chose.
    fn se_presse(self) -> bool {
        self.icone || self.liste || self.bouton
    }
}

/// Où en est le doigt.
#[derive(Debug, Clone, Copy)]
enum Etat {
    /// Il n'a rien dit encore.
    Attend,
    /// Il part de côté depuis le bord : le système le prend, son annulation arrive.
    DeCote(Instant),
    /// Il fait défiler la liste, et il en était là.
    Defile((f64, f64)),
    /// Il ne fera plus rien, jusqu'à son lever.
    Rien,
}

/// Le doigt qui attend, et d'où il part.
#[derive(Debug, Clone, Copy)]
pub(super) struct Attente {
    id: u64,
    depart: (f64, f64),
    sous: Sous,
    etat: Etat,
}

impl GlucoseApp {
    /// Rend `true` si cet événement est à l'attente : Glucose n'a rien d'autre à en faire.
    pub(super) fn faire_attendre(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) -> bool {
        match self.toucher.attente_du_doigt {
            Some(a) if a.id == id => self.suivre_l_attente(a, phase, ici),
            _ if phase != TouchPhase::Started => false,
            Some(a) => self.un_autre_doigt(a, id, ici),
            None => self.commencer_l_attente(id, ici),
        }
    }

    fn commencer_l_attente(&mut self, id: u64, ici: (f64, f64)) -> bool {
        let sous = self.ce_qui_attend_sous(ici);
        if self.un_doigt_est_pose() || !(sous.se_presse() || sous.bord || sous.dehors) {
            return false;
        }
        if sous.se_presse() || sous.dehors {
            self.taire_le_nom_du_bouton();
            self.toucher.appui = Some(Appui::nouveau(ici));
        }
        self.toucher.attente_du_doigt = Some(Attente {
            id,
            depart: ici,
            sous,
            etat: Etat::Attend,
        });
        true
    }

    fn ce_qui_attend_sous(&self, ici: (f64, f64)) -> Sous {
        let icone = self.icone_sous(ici).is_some();
        Sous {
            icone,
            bord: self.au_bord(ici),
            // La barre passe devant les panneaux : une icône n'est jamais dans une liste.
            liste: !icone && self.une_liste_defile_sous(ici),
            bouton: self.un_bouton_attend_sous(ici),
            dehors: self.hors_du_texte_ecrit(ici),
        }
    }

    /// **Un second doigt ne presse rien** : ni ce que le premier touchait, ni ce qu'il touche lui-même. Au bord, le premier se
    /// pose d'abord, puis ce sont deux doigts comme ailleurs.
    fn un_autre_doigt(&mut self, a: Attente, id: u64, ici: (f64, f64)) -> bool {
        match a.etat {
            // La liste garde le doigt qui la mène.
            Etat::Defile(_) => true,
            // Le premier n'est plus à Glucose : celui-ci est seul.
            Etat::DeCote(_) => self.commencer_l_attente(id, ici),
            _ if a.sous.se_presse() && self.ce_qui_attend_sous(ici).se_presse() => {
                self.changer_l_attente(a, Etat::Rien);
                true
            }
            // Le pouce sur la rangée, l'index sur le canevas : ils pincent (🐞 679). Seul, l'index emportait le bloc choisi. Levés sans
            // avoir bougé, ils n'annulent rien : ce n'étaient pas deux doigts sur le canevas.
            _ if a.sous.se_presse() => {
                self.oublier_l_attente();
                self.poser_sans_presser(a.id, a.depart);
                self.toucher.bref = None;
                false
            }
            // Deux doigts : ils annulent, ou pincent. Le premier n'a rien pressé.
            _ if a.sous.dehors => {
                self.oublier_l_attente();
                self.poser_sans_presser(a.id, a.depart);
                false
            }
            _ => {
                self.rendre_le_doigt(a);
                false
            }
        }
    }

    fn suivre_l_attente(&mut self, a: Attente, phase: TouchPhase, ici: (f64, f64)) -> bool {
        match (a.etat, phase) {
            (_, TouchPhase::Started) => true,
            (_, TouchPhase::Cancelled) => self.oublier_l_attente(),
            (Etat::Attend, TouchPhase::Moved) => self.partir(a, ici),
            // Levé sur place : c'était un toucher, là où il s'est posé.
            (Etat::Attend, TouchPhase::Ended) => {
                self.rendre_le_doigt(a);
                false
            }
            // Un geste très vif se lève avant qu'Android ne l'annule : il l'a pris quand même.
            (Etat::DeCote(depuis), _) if depuis.elapsed() <= ANNULATION => {
                phase == TouchPhase::Moved || self.oublier_l_attente()
            }
            (Etat::DeCote(_), _) if a.sous.bouton => self.oublier_l_attente(),
            (Etat::DeCote(_), _) => {
                self.rendre_le_doigt(a);
                self.bouger_un_doigt(a.id, ici);
                false
            }
            (Etat::Defile(avant), TouchPhase::Moved) => {
                self.mener_la_liste(a, avant, ici);
                true
            }
            (Etat::Defile(_) | Etat::Rien, TouchPhase::Ended) => self.oublier_l_attente(),
            (Etat::Rien, TouchPhase::Moved) => {
                // Un second doigt peut encore venir pincer avec lui : il part d'où il est.
                self.toucher.attente_du_doigt = Some(Attente { depart: ici, ..a });
                true
            }
        }
    }

    /// **Le doigt part, et sa direction se juge une fois** : de haut en bas, la liste ; de côté, le système s'il part du bord,
    /// sinon ce qu'on tire d'une liste. Une icône seule ne se tire pas : plus rien.
    fn partir(&mut self, a: Attente, ici: (f64, f64)) -> bool {
        let (dx, dy) = ((ici.0 - a.depart.0).abs(), (ici.1 - a.depart.1).abs());
        if dx.hypot(dy) <= self.tremblement() {
            return true;
        }
        let de_cote = dx > dy;
        match a.sous {
            Sous { liste: true, .. } if !de_cote => self.mener_la_liste(a, a.depart, ici),
            Sous { icone: true, .. } => self.changer_l_attente(a, Etat::Rien),
            Sous { bord: true, .. } if de_cote => {
                self.changer_l_attente(a, Etat::DeCote(Instant::now()));
            }
            // Parti d'un bouton, il ne le presse plus.
            Sous { bouton: true, .. } => self.changer_l_attente(a, Etat::Rien),
            _ => {
                self.rendre_le_doigt(a);
                return false;
            }
        }
        true
    }

    fn mener_la_liste(&mut self, a: Attente, avant: (f64, f64), ici: (f64, f64)) {
        self.changer_l_attente(a, Etat::Defile(ici));
        self.defiler_sous(a.depart, ici.1 - avant.1);
    }

    /// Il a dit ce qu'il voulait : ce n'est plus un appui long.
    fn changer_l_attente(&mut self, a: Attente, etat: Etat) {
        self.toucher.appui = None;
        self.toucher.attente_du_doigt = Some(Attente { etat, ..a });
    }

    pub(super) fn oublier_l_attente(&mut self) -> bool {
        self.toucher.appui = None;
        self.toucher.attente_du_doigt = None;
        true
    }

    /// Ce qui attendait encore a lieu.
    pub(super) fn rendre_ce_qui_attend(&mut self) {
        if let Some(a) = self.toucher.attente_du_doigt {
            self.rendre_le_doigt(a);
        }
    }

    /// **À Glucose** : ce qui était retenu a lieu, d'où il est parti.
    fn rendre_le_doigt(&mut self, a: Attente) {
        self.oublier_l_attente();
        self.poser_un_doigt(a.id, a.depart);
    }

    /// Le doigt est-il sur le canevas, hors du texte qu'on écrit ?
    fn hors_du_texte_ecrit(&self, ici: (f64, f64)) -> bool {
        self.editing_session.is_some()
            && !self.un_morceau_sous(ici)
            && !self.dans_le_texte_ecrit(self.store.viewport().vers_le_monde(ici))
    }

    /// Ce point tombe-t-il dans la bande que le système se réserve ? Il en dit la largeur ; zéro quand le retour est un bouton.
    fn au_bord(&self, (x, _): (f64, f64)) -> bool {
        let (gauche, droite) = self.ui.marges.gestes;
        let largeur = f64::from(self.taille_de_la_fenetre().0);
        x < f64::from(gauche) || x >= largeur - f64::from(droite)
    }

    fn icone_sous(&self, (x, y): (f64, f64)) -> Option<crate::ui::boutons::TopbarButtonDef> {
        let barre = (self.taille_de_la_fenetre().0, self.store.nombre_d_images());
        let p = Pointer {
            x: x as f32,
            y: y as f32,
        };
        muet_sous(&self.ui, &self.renderer.typography, barre, p)
    }

    /// L'appui long a pris sur une icône : elle dit son nom, et ne fera rien. Il reste à lire une fois le doigt levé, jusqu'au
    /// toucher suivant : tant qu'il tient, il le cache.
    pub(super) fn nommer_le_bouton_tenu(&mut self) -> bool {
        let tenue = self.toucher.attente_du_doigt;
        let Some(a) = tenue.filter(|a| a.sous.icone && matches!(a.etat, Etat::Attend)) else {
            return false;
        };
        self.changer_l_attente(a, Etat::Rien);
        if let Some(b) = self.icone_sous(a.depart) {
            self.ui.nom_du_bouton.dire(&b);
            self.sonder();
        }
        true
    }

    /// **Tenir une rangée ne la presse pas** : qui lit avant de faire défiler garde son doigt posé, et rien ne part sous lui. Un
    /// document de la palette, lui, se gère d'un appui long : le doigt lui est rendu. Rend `true` si l'attente continue.
    pub(super) fn la_rangee_tenue_attend(&mut self) -> bool {
        let tenue = self.toucher.attente_du_doigt;
        // Tenu hors du texte qu'on écrit, il le valide, et l'appui long suit son cours.
        if let Some(a) = tenue.filter(|a| a.sous.dehors && !a.sous.se_presse()) {
            self.rendre_le_doigt(a);
            return false;
        }
        let Some(a) = tenue.filter(|a| a.sous.liste || a.sous.bouton) else {
            return false;
        };
        if !self.une_rangee_se_tient_sous(a.depart) {
            return true;
        }
        self.rendre_le_doigt(a);
        false
    }
}

#[cfg(test)]
mod tests;
