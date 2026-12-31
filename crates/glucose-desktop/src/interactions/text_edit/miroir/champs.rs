//! **Les champs d'une ligne hors des questions** : le nom d'un onglet, d'un domaine, d'un jalon, le
//! code d'une couleur, les nombres des panneaux.
//!
//! Chacun filtre ce qu'on y tape (un nombre refuse une lettre), et agit parfois à chaque touche (la
//! couleur suit son code). Ce que le clavier du téléphone a réécrit leur arrive donc **en touches**,
//! celles d'un vrai clavier : un champ n'a qu'une façon d'être écrit, et ce qu'il refuse revient au
//! clavier. La discussion, elle, est un champ de question : elle se réécrit d'un coup.

use super::fenetre::Reecriture;
use crate::app::GlucoseApp;
use crate::dock::champ::{Champ as Nombre, Saisie};
use crate::dock::TabId;
use crate::plateforme::clavier::Genre;
use glucose_core::text::{lettres, Selection};
use winit::keyboard::{Key, NamedKey};

/// Le champ qu'on tape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Frappe {
    Code,
    Jalon,
    Discussion,
    Nombre(Nombre),
    Onglet(String),
    Domaine(String),
}

impl Frappe {
    pub fn genre(&self) -> Genre {
        match self {
            Self::Nombre(_) => Genre::Nombre,
            _ => Genre::Ligne,
        }
    }
}

impl GlucoseApp {
    /// **Le champ ouvert**, son texte et sa sélection, dans l'ordre où les touches se prennent
    /// (`prendre_la_touche`).
    pub(crate) fn champ_tape(&self) -> Option<(Frappe, &str, Selection)> {
        // Sous une question ou une lecture, aucun ne reçoit de touche.
        if self.ui.question.is_some() || self.ui.lecture.is_some() {
            return None;
        }
        let dock = &self.dock_manager;
        // La roue ouverte prend toutes les touches, que son code s'écrive ou non.
        if let Some(roue) = &self.ui.roue {
            let e = roue.code.as_ref()?;
            return Some((Frappe::Code, e.text(), e.selection));
        }
        if let Some(e) = &dock.temps.nom {
            return Some((Frappe::Jalon, e.text(), e.selection));
        }
        let discussion = &dock.discussion;
        if discussion.tape && dock.is_open(TabId::Discussion) {
            let e = &discussion.entree;
            return Some((Frappe::Discussion, &e.texte, e.selection));
        }
        if let Some(Saisie::Frappe { champ, entree }) = &dock.champ {
            if dock.is_open(champ.panneau()) {
                // Une valeur à remplacer se présente vide : un chiffre tapé sur un texte choisi
                // fait refermer la connexion du clavier à `games-activity` 4.4.0, et le chiffre
                // suivant se perd.
                let (texte, s) = match entree.est_choisi() {
                    true => ("", Selection::default()),
                    false => (entree.text(), entree.selection),
                };
                return Some((Frappe::Nombre(*champ), texte, s));
            }
        }
        if let Some((id, e)) = &self.ui.onglets.renomme {
            return Some((Frappe::Onglet(id.clone()), e.text(), e.selection));
        }
        let domaine = dock.domains.rename.as_ref();
        let r = domaine.filter(|_| dock.is_open(TabId::Domains))?;
        let quoi = Frappe::Domaine(r.domain_id.clone());
        Some((quoi, r.entry.text(), r.entry.selection))
    }

    /// Écrit-on dans un champ d'une ligne ?
    pub(crate) fn un_champ_est_ouvert(&self) -> bool {
        self.champ_tape().is_some()
    }

    /// Ressort le clavier, si un champ d'une ligne est ouvert.
    pub(crate) fn redemander_pour_un_champ(&mut self) {
        if self.champ_tape().is_some() {
            self.lancement.clavier.redemander();
        }
    }

    /// **Ce que le clavier a réécrit, en touches** : aller au bout de ce qui part, l'effacer,
    /// écrire, puis poser le curseur où le clavier l'a mis.
    pub(super) fn taper_la_reecriture(&mut self, r: &Reecriture) {
        let Some((_, texte, choisi)) = self.champ_tape() else {
            return;
        };
        let tout = !choisi.is_empty() && r.plage == (0..texte.len());
        let r = &par_lettres_entieres(texte, r);
        let part = texte.get(r.plage.clone()).map_or(0, |t| lettres(t).count());
        if tout {
            // Choisi en entier : la première touche le remplace.
            if r.ecrit.is_empty() {
                self.toucher_le_champ(NamedKey::Backspace, 1);
            }
        } else if part > 0 || !r.ecrit.is_empty() {
            if !choisi.is_empty() {
                self.toucher_le_champ(NamedKey::ArrowRight, 1);
            }
            self.mener_le_curseur(r.plage.end);
            self.toucher_le_champ(NamedKey::Backspace, part);
        }
        for c in r.ecrit.chars() {
            let c = c.to_string();
            self.donner_au_champ(&Key::Character(c.as_str().into()));
        }
        if r.selection.is_empty() {
            self.mener_le_curseur(r.selection.head);
        }
    }

    /// Mène le curseur du champ à cet octet ; un texte choisi se lâche.
    fn mener_le_curseur(&mut self, octet: usize) {
        let Some((_, texte, s)) = self.champ_tape() else {
            return;
        };
        let (de, a) = (s.head.min(octet), s.head.max(octet));
        let pas = texte.get(de..a).map_or(0, |t| lettres(t).count());
        let vers = if octet < s.head {
            NamedKey::ArrowLeft
        } else {
            NamedKey::ArrowRight
        };
        self.toucher_le_champ(vers, pas);
    }

    fn toucher_le_champ(&mut self, touche: NamedKey, fois: usize) {
        for _ in 0..fois {
            self.donner_au_champ(&Key::Named(touche));
        }
    }

    fn donner_au_champ(&mut self, touche: &Key) {
        let _ = self.prendre_la_touche(touche, true, None);
    }
}

/// **La même réécriture, par lettres entières** (557) : le champ efface et avance d'une lettre à la fois, et un « é » décomposé, un
/// drapeau, une famille en font une seule. Comptés en caractères, l'effacement mangeait aussi la lettre d'avant. Le clavier, lui, peut
/// ne remplacer qu'un morceau de lettre, un accent : ce qui en reste se récrit avec elle.
fn par_lettres_entieres(texte: &str, r: &Reecriture) -> Reecriture {
    let bords = || lettres(texte).map(|(i, l)| (i, i + l.len()));
    let dedans = |octet: usize| bords().find(|(d, f)| *d < octet && octet < *f);
    let debut = dedans(r.plage.start).map_or(r.plage.start, |(d, _)| d);
    let fin = dedans(r.plage.end).map_or(r.plage.end, |(_, f)| f);
    Reecriture {
        plage: debut..fin,
        ecrit: [
            &texte[debut..r.plage.start],
            r.ecrit.as_str(),
            &texte[r.plage.end..fin],
        ]
        .concat(),
        ..r.clone()
    }
}
