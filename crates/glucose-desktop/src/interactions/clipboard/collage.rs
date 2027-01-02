//! **Lire le presse-papiers sans jamais attendre une autre application** (🐞 305, fiche 549).
//!
//! Sous Wayland et X11, ce qu'on colle est servi par l'application qui l'a copié ; sous Windows, elle peut
//! ne le fabriquer qu'à la demande. Figée, ou lente exprès, elle tenait l'écran avec elle : la lecture se
//! faisait sur le fil qui dessine.
//!
//! # COLLER-4 — la lecture part, ce qu'elle rapporte se pose
//!
//! Chaque `Ctrl+V` lit sur un fil à lui et retient **où il visait** ([`Cible`]) ; la boucle pose ce qui est
//! revenu ([`GlucoseApp::suivre_les_collages`]). Ce qui tarde se voit au curseur, ce qui ne vient pas se renonce, et dans
//! les deux cas l'écran n'a pas cessé de répondre. Sous Android, le presse-papiers se lit sur place : c'est
//! le système qui le sert, pas l'application qui a copié. Dans un texte, sa place suit ce qu'on tape ([`place`]).

use super::lot::{recevoir, Reponse};
use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
use crate::interactions::presse_papiers::{self, Acces, Lu};
use crate::interactions::question::frappe::OuEcrire;
use crate::memoire::{Machine, Memoire};
use crate::plateforme::disque_d_ici::CheminDAutrui;
use crate::plateforme::presse_papiers::LotALire;
use crate::plateforme::selection::{Image, RENONCE};
use glucose_core::error::CoreError;
use glucose_core::persist::{decode_dans, GlucoseFile};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub(crate) mod place;

use place::Vise;

/// Au-delà, un collage qui n'est pas venu se voit au curseur : on sait que `Ctrl+V` a été pris.
const SE_VOIT: Duration = Duration::from_secs(1);

/// Ce qu'on dit de blocs trop nombreux pour la mémoire libre d'ici.
const PAS_LA_PLACE: &str = "ces blocs prendraient plus de mémoire que cet appareil n'en a de libre. Ferme d'autres applications, \
    ou copies-en moins.";

/// Ce qu'une lecture a trouvé.
#[derive(Debug, PartialEq)]
pub(super) enum Forme {
    Lot(Box<GlucoseFile>),
    Image(Image),
    Fichiers(Vec<CheminDAutrui>),
    Texte(String),
}

/// **Où un collage visait**, au moment du geste.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cible {
    /// Cet endroit d'un tableau.
    Tableau(Endroit),
    /// Le texte qu'on écrivait, par son identifiant.
    Saisie(String),
    /// Le champ d'une question, la discussion ou une ligne ; et laquelle, question ou ligne.
    Champ(OuEcrire, Option<String>),
    /// La question du code, qui se remplit du code copié.
    Code,
}

/// Une lecture en route.
pub(super) struct Collage {
    recu: Receiver<Lu<Forme>>,
    vise: Vise,
    depuis: Instant,
    /// Elle a passé [`SE_VOIT`] : le curseur le montre.
    pub(super) tarde: bool,
}

impl Collage {
    pub(super) fn vise_un_tableau(&self) -> bool {
        matches!(self.vise.cible, Cible::Tableau(_))
    }
}

/// Lit un lot, et le relit.
fn lire_le_lot(lire: LotALire, machine: Machine) -> Lu<Forme> {
    let illisibles = || "ces blocs sont illisibles".to_string();
    let octets = lire().ok_or_else(illisibles)?;
    // Ils viennent peut-être d'ailleurs : ils n'entrent que dans la place libre (🐞 540).
    match decode_dans(&octets, Memoire::place_d_un_document(machine())) {
        Ok(f) => Ok(Some(Forme::Lot(Box::new(f)))),
        Err(CoreError::PasLaPlace) => Err(PAS_LA_PLACE.into()),
        Err(_) => Err(illisibles()),
    }
}

/// Tout ce qu'un `Ctrl+V` sur le tableau sait coller : un lot d'abord, puis la première autre forme. Un lot
/// illisible arrête là (🐞 151).
fn lire_tout(acces: &mut Acces, machine: Machine) -> Lu<Forme> {
    match acces.lot()? {
        Some(lot) => lire_le_lot(lot, machine),
        None => lire_une_forme(acces),
    }
}

/// **La première forme que porte le presse-papiers** : une image, des fichiers, un texte. Une forme qui ne
/// se lit pas n'arrête pas la suivante (une image illisible n'empêche pas son texte d'être collé) ; si rien ne
/// se lit, la première cause est rendue, et le geste la dit (🐞 151). Lue malgré elle, la cause va à la sortie.
pub(super) fn lire_une_forme(acces: &mut Acces) -> Lu<Forme> {
    let mut cause = None;
    let forme = retenir(acces.image(), &mut cause)
        .map(Forme::Image)
        .or_else(|| {
            retenir(acces.fichiers().map(Some), &mut cause)
                .filter(|f| !f.is_empty())
                .map(Forme::Fichiers)
        })
        .or_else(|| retenir(acces.texte(), &mut cause).map(Forme::Texte));
    match (forme, cause) {
        (None, Some(cause)) => Err(cause),
        (forme, cause) => {
            if let Some(e) = cause {
                crate::dire!(
                    "[Glucose] presse-papiers : une forme ne se lisait pas ({e}), une autre est collée"
                );
            }
            Ok(forme)
        }
    }
}

/// Le texte seul : ce qu'on colle **dans** un texte.
fn lire_le_texte(acces: &mut Acces) -> Lu<Forme> {
    Ok(acces.texte()?.map(Forme::Texte))
}

/// Ce qu'une forme du presse-papiers porte ; un échec, retenu dans `cause` s'il est le premier.
fn retenir<T>(lu: Lu<T>, cause: &mut Option<String>) -> Option<T> {
    lu.unwrap_or_else(|e| {
        cause.get_or_insert(e);
        None
    })
}

impl GlucoseApp {
    /// Coller sur le tableau, sous le curseur.
    pub fn paste_from_clipboard(&mut self) {
        let ou = (self.store.viewport()).vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let endroit = self.endroit(ou);
        // Notre propre copie se prépare encore : le collage attend son tour.
        if self.echanges.attendre_la_copie(&endroit) {
            return;
        }
        // **Le presse-papiers d'Android** (fiche 171) : il se lit une fois — chaque lecture des données
        // d'une autre application, Android 12 la dit à l'écran. Un lot de nœuds passe avant.
        #[cfg(any(target_os = "android", test))]
        {
            use crate::plateforme::presse_papiers::telephone::{self, Colle};
            if telephone::disponible().is_ok() {
                if !self.coller_un_lot(&endroit) {
                    if let Some(Colle::Texte(texte)) = telephone::coller(self.mouse_pos) {
                        self.poser_la_forme(&endroit, Forme::Texte(texte));
                    }
                }
                return;
            }
        }
        let machine = self.disque.machine;
        self.lire_pour(Cible::Tableau(endroit), move |a| lire_tout(a, machine));
    }

    /// **Coller un texte** là où l'on écrit.
    pub(crate) fn coller_le_texte_dans(&mut self, cible: Cible) {
        self.lire_pour(cible, lire_le_texte);
    }

    /// Lit pour cette cible : ailleurs, si c'est une autre application qui sert ; sur place, sinon.
    fn lire_pour(
        &mut self,
        cible: Cible,
        lire: impl FnOnce(&mut Acces) -> Lu<Forme> + Send + 'static,
    ) {
        let lu = match presse_papiers::ouvrir() {
            Ok(mut acces) if acces.se_fait_attendre() => {
                return self.lire_ailleurs(cible, move || lire(&mut acces));
            }
            Ok(mut acces) => lire(&mut acces),
            Err(e) => Err(e),
        };
        let vise = self.viser(cible);
        self.finir_un_collage(self.echanges.collages.len(), vise, lu);
    }

    /// **La lecture part sur un fil à elle.**
    pub(super) fn lire_ailleurs(
        &mut self,
        cible: Cible,
        lire: impl FnOnce() -> Lu<Forme> + Send + 'static,
    ) {
        let (envoi, recu) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(lire());
        });
        let vise = self.viser(cible);
        self.echanges.collages.push(Collage {
            recu,
            vise,
            depuis: Instant::now(),
            tarde: false,
        });
    }

    /// **Colle un lot** — du presse-papiers, ou d'un glisser. Il se lit et se relit sur un fil à part.
    pub(super) fn coller_ce_lot(&mut self, endroit: Endroit, lot: LotALire) {
        let machine = self.disque.machine;
        self.lire_ailleurs(Cible::Tableau(endroit), move || lire_le_lot(lot, machine));
    }

    /// **Pose ce qui est revenu.** Une lecture qui tarde ne retient pas les suivantes. `attendre` : les
    /// épreuves veulent le résultat.
    pub(super) fn suivre_les_collages(&mut self, attendre: bool, maintenant: Instant) {
        let tenu = self.la_main_tient();
        let mut rang = 0;
        while let Some(collage) = self.echanges.collages.get_mut(rang) {
            // Ce qui va dans un champ ne touche aucun nœud : le code collé dans la roue s'écrit pendant que la roue tient son geste.
            if tenu && matches!(collage.vise.cible, Cible::Tableau(_)) {
                rang += 1;
                continue;
            }
            let attente = maintenant.saturating_duration_since(collage.depuis);
            let lu = match recevoir(&collage.recu, attendre) {
                Reponse::Prete(lu) => lu,
                Reponse::Perdue => Err("la lecture s'est arrêtée".into()),
                Reponse::PasEncore if attente >= RENONCE => {
                    Err("l'autre application ne répond pas, rien n'est collé".into())
                }
                Reponse::PasEncore => {
                    if attente >= SE_VOIT && !collage.tarde {
                        collage.tarde = true;
                        self.update_cursor();
                    }
                    rang += 1;
                    continue;
                }
            };
            let vise = self.echanges.collages.remove(rang).vise;
            self.finir_un_collage(rang, vise, lu);
            self.update_cursor();
        }
    }

    /// Ce qu'une lecture a rapporté va où le geste visait ; un vide se tait, un échec se dit (🐞 151). `rang` : les
    /// collages en route demandés avant lui.
    fn finir_un_collage(&mut self, rang: usize, vise: Vise, lu: Lu<Forme>) {
        let mut ecrit = false;
        match (vise.cible.clone(), lu) {
            // Personne n'a demandé à coller : la question du code reste vide, et c'est tout.
            (Cible::Code, Err(_)) | (_, Ok(None)) => {}
            (_, Err(e)) => self.echec_presse_papiers(e),
            (Cible::Tableau(endroit), Ok(Some(forme))) => self.poser_la_forme(&endroit, forme),
            (Cible::Code, Ok(Some(Forme::Texte(t)))) => self.proposer_le_code_copie(&t),
            (_, Ok(Some(Forme::Texte(t)))) => {
                // Le modèle ne connaît qu'un saut de ligne : un `\r` serait un caractère invisible à
                // l'écran, bien présent dans le document et dans l'export.
                let texte = t.replace("\r\n", "\n").replace('\r', "\n");
                ecrit = self.ecrire_a_sa_place(rang, &vise, &texte);
                if !ecrit {
                    self.echec_presse_papiers("le texte est arrivé trop tard, il n'est pas collé");
                }
            }
            (_, Ok(Some(_))) => {}
        }
        if !ecrit {
            self.rendre_le_choix(&vise);
        }
        self.valider_apres_le_collage(&vise.cible, ecrit);
        self.sonder();
    }

    /// Ce champ, tel qu'il est à l'instant : une autre question posée depuis n'est pas la même cible.
    pub(crate) fn le_champ(&self, ou: OuEcrire) -> Cible {
        let titre = match ou {
            OuEcrire::Question => (self.ui.question.as_ref()).map(|(q, _)| q.titre.clone()),
            OuEcrire::Discussion => None,
            OuEcrire::Ligne => self.la_ligne().map(|l| format!("{l:?}")),
        };
        Cible::Champ(ou, titre)
    }

    /// Pose cette forme là où le geste l'a demandée.
    fn poser_la_forme(&mut self, endroit: &Endroit, forme: Forme) {
        self.poser_a(endroit, |app, board, ou| match forme {
            Forme::Lot(fichier) => app.poser_un_lot_lu(*fichier, endroit.clone()),
            // Une image — navigateur, capture d'écran.
            Forme::Image(image) => app.poser_au_large_d_un_geste(board, ou, |app| {
                app.coller_image(board, image, ou);
            }),
            // Des fichiers copiés dans un gestionnaire de fichiers (fiche 100) : ils se posent sous le
            // curseur comme s'ils y étaient déposés, en un seul geste.
            Forme::Fichiers(fichiers) => app.coller_des_fichiers(fichiers, endroit),
            Forme::Texte(texte) => app.coller_un_texte(board, ou, &texte),
        });
    }
}

#[cfg(test)]
mod tests;
