//! **La porte du canevas, vue de la boucle** (PORTE-CANEVAS-1, fiche 641) : quand elle s'ouvre, ce que son guichet peut servir, et
//! comment elle se rend. Le fil et le relais : [`lien::canevas`] ; les accès : [`crate::agents::publique::canevas`].
//!
//! Elle s'ouvre avec le canevas, si on l'administre, que sa salle sait tenir un registre, et qu'un accès au moins y vaut, ou que
//! l'utilisateur vient de copier son adresse pour en donner un ([`fenetre`]). Elle se rend avec lui : c'est le partage qui la porte ([`crate::app::collaborer::CanevasPartage`]).

use crate::agents::publique::accords::Droits;
use crate::agents::publique::canevas::Cle;
use crate::agents::publique::lien::canevas::{self as fil, Ouverture, Porte, Tour};
use crate::agents::publique::oauth::Guichet;
use crate::app::GlucoseApp;
use crate::plateforme::politique::{coupe, Sortie};
use crate::salle::lien::en_route::DEPART;
use crate::salle::lien::registre::{Fraicheur, Repere};
use glucose_core::store::enclos::Acces;
use std::sync::{Arc, Mutex, PoisonError};

pub mod fenetre;
pub(super) mod ias;
mod mots;
mod passer;
pub mod reglages;

use ias::Ia;

/// Une IA dont l'accès ne peut pas se vérifier maintenant. Rien de ce que l'appel voulait n'est fait.
const PAS_A_JOUR: &str =
    "ce document n'est pas à jour ici pour l'instant : rien n'est fait ; réessaie dans un moment";

/// **La porte de ce canevas**, si elle est ouverte.
#[derive(Default)]
pub(crate) struct SaPorte {
    porte: Option<Porte>,
    /// Ses IA, telles que le registre les disait à ce repère : il ne se relit que s'il a changé.
    vu: Option<Repere>,
    ias: Vec<Ia>,
    /// L'adresse est copiée, et aucun accès n'existe encore : la porte s'ouvre pour qu'on puisse en demander un.
    pub(super) demandee: bool,
    /// Les IA de cet appareil que l'utilisateur fait passer par ici ([`passer`]).
    passages: Vec<passer::Passage>,
    /// La salle a dit tout son registre, une fois au moins ; ou bien elle n'en tient pas, et ce canevas n'a pas de porte à lui.
    registre_vu: bool,
    sans_registre: bool,
}

impl SaPorte {
    #[cfg(target_os = "linux")]
    pub(crate) fn eprouver(&self) {
        if let Some(p) = &self.porte {
            p.eprouver();
        }
    }

    pub(crate) fn guichet(&self) -> Option<Arc<Mutex<Guichet>>> {
        self.porte.as_ref().map(|p| p.guichet.clone())
    }

    /// Qui répond aux IA de ce canevas ; aucun, si sa porte n'est pas ouverte.
    pub(crate) fn tour(&self) -> Option<Tour> {
        self.porte.as_ref().map(Porte::tour)
    }
}

impl GlucoseApp {
    /// **Le canevas partagé et sa porte**, à chaque tour. L'ordre compte : la connexion se lit avant de prendre ce qu'elle a
    /// apporté, et ce document n'est dit à jour d'elle qu'après.
    pub(crate) fn suivre_le_canevas_et_sa_porte(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        let connexion = partage.and_then(|cp| cp.lien.registre()?.connexion_a_jour());
        self.suivre_le_canevas_partage();
        self.suivre_la_porte_du_canevas(connexion);
        // Ce qui vient de changer se montre à ce tour : rien ne promet qu'il y en ait un autre.
        self.suivre_les_marques();
        self.redire_la_porte();
        self.redire_la_porte_du_canevas();
    }

    fn suivre_la_porte_du_canevas(&mut self, connexion: Option<u64>) {
        let a_jour = connexion.filter(|_| self.canevas_a_jour());
        // Deux Glucose du même compte auraient le même secret d'appareil : ils se la prendraient sans fin.
        let une_autre_fenetre = self.lancement.agents.porte_d_un_autre.is_some();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let Some((fraicheur, utile, croisee)) = ce_que_dit_le_registre(cp) else {
            return;
        };
        let tour = cp.porte.porte.as_ref().map(Porte::tour);
        let finie = match tour {
            // Plus personne à servir, ou une salle qui ne tient plus de registre.
            Some(_) if !utile || fraicheur == Fraicheur::SansRegistre => true,
            // On réessaie à la prochaine arrivée dans la salle.
            Some(Tour::RelaisDAvant) => fraicheur != Fraicheur::AJour,
            _ => false,
        };
        if finie {
            cp.porte.porte = None;
        }
        if let Some(p) = &cp.porte.porte {
            let mut g = p.guichet.lock().unwrap_or_else(PoisonError::into_inner);
            g.contient(a_jour);
            drop(g);
            return self.dire_les_reglages_croises(croisee);
        }
        self.dire_les_reglages_croises(croisee);
        if !finie && utile && a_jour.is_some() && !une_autre_fenetre && !coupe(Sortie::IaDuNuage) {
            self.ouvrir_la_porte_du_canevas(a_jour);
        }
    }

    fn ouvrir_la_porte_du_canevas(&mut self, a_jour: Option<u64>) {
        let agents = &self.lancement.agents;
        let (Some(cp), Some(boite)) = (agents.partage.as_ref(), agents.boite.clone()) else {
            return;
        };
        // Sans graine, il ne se nommerait pas, et chasserait qui répond.
        let (Some(registre), Some(porte), Some(graine), Ok(racine)) = (
            cp.lien.registre_partage(),
            cp.code.porte(),
            self.la_graine(),
            self.le_relais(),
        ) else {
            return;
        };
        let ouverture = Ouverture {
            racine,
            porte,
            graine,
            registre,
            en_route: cp.lien.en_route(),
        };
        let porte = match fil::lancer(ouverture, boite) {
            Ok(porte) => porte,
            Err(e) => return crate::dire_erreur!("[Glucose] porte du canevas : {e}"),
        };
        let mut g = porte.guichet.lock().unwrap_or_else(PoisonError::into_inner);
        g.contient(a_jour);
        drop(g);
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.porte.porte = Some(porte);
        }
    }

    /// **Les guichets ouverts** : celui de cet appareil, puis celui du canevas.
    pub(super) fn guichets(&self) -> impl Iterator<Item = Arc<Mutex<Guichet>>> + use<> {
        let agents = &self.lancement.agents;
        let appareil = agents.publique.as_ref().map(|l| Arc::clone(&l.guichet));
        let canevas = agents.partage.as_ref().and_then(|cp| cp.porte.guichet());
        [appareil, canevas].into_iter().flatten()
    }

    /// Les IA que le registre de ce canevas connaît ; aucune, si on ne l'administre pas.
    pub(super) fn les_ia_du_canevas(&self) -> &[Ia] {
        let partage = self.lancement.agents.partage.as_ref();
        let porte = partage
            .map(|cp| &cp.porte)
            .filter(|porte| !porte.sans_registre);
        porte.map_or(&[], |porte| &porte.ias)
    }

    pub(crate) fn le_canevas_a_des_ia(&self) -> bool {
        !self.les_ia_du_canevas().is_empty()
    }

    /// Deux administrateurs ont réglé la même IA sans se voir : elle n'a que ce que les deux permettent, et personne d'autre ne le dirait.
    fn dire_les_reglages_croises(&mut self, croisee: Option<String>) {
        if let Some(qui) = croisee {
            self.dire_ce_qui_arrive_au_canevas(format!(
                "{qui} a reçu deux réglages contraires : touche sa marque, sur sa membrane, pour choisir."
            ));
        }
    }

    /// **Ce que le canevas donne à cette clé**, maintenant ; rien, si elle n'est pas de celles de son registre.
    pub(super) fn l_acces_du_canevas(&self, cle: &str) -> Option<Result<Acces, String>> {
        let porte = (self.lancement.agents.partage.as_ref()?)
            .porte
            .porte
            .as_ref()?;
        let g = porte.guichet.lock().unwrap_or_else(PoisonError::into_inner);
        match g.vaut(cle) {
            Cle::Vaut(a) => match a.droits {
                Droits::Canevas(acces) => Some(Ok(acces)),
                Droits::Membrane(_) | Droits::Tout { .. } => None,
            },
            Cle::PasMaintenant if g.la_connait(cle) => Some(Err(PAS_A_JOUR.into())),
            Cle::PasMaintenant | Cle::Refusee => None,
        }
    }

    /// **Ce qu'une IA du canevas vient d'écrire part avant sa réponse.** L'appareil qui prendra la suite de celui-ci ne lit que la
    /// salle ; une porte ne se rend que quand elle a tout ce qui lui était confié ([`crate::salle::lien::en_route`]).
    pub(super) fn confier_ce_que_l_ia_a_fait(&mut self, cle: Option<&str>) {
        if cle.is_some_and(|cle| self.l_acces_du_canevas(cle).is_some()) {
            self.faire_partir();
        }
    }

    /// **Lâche le partage**, et sa porte avec lui : elle se rend d'elle-même, sur son fil. Dit s'il y en avait un.
    pub(crate) fn lacher_le_partage(&mut self) -> bool {
        let agents = &mut self.lancement.agents;
        let Some(mut cp) = agents.partage.take() else {
            return false;
        };
        let depart = cp.porte.porte.as_mut().and_then(Porte::depart);
        agents.departs.extend(depart);
        // Le tenir garde la salle reliée jusqu'à ce qu'elle ait tout.
        agents.derniers = Some(cp.lien.en_route());
        true
    }

    /// **Glucose se ferme** : les portes lâchées, celle du document qui vient de se fermer comprise, finissent de se rendre, pour
    /// qu'un autre appareil réponde ; et mes derniers gestes arrivent chez les autres au lieu d'attendre que je revienne
    /// (🐞 494). N'attend que si ce Glucose répondait, ou s'il reste un geste en route, et au plus deux secondes.
    pub(crate) fn rendre_la_porte_du_canevas(&mut self) {
        self.lacher_le_partage();
        if let Some(derniers) = self.lancement.agents.derniers.take() {
            derniers.tout_arrive(DEPART);
        }
        for depart in std::mem::take(&mut self.lancement.agents.departs) {
            depart.attendre();
        }
    }
}

/// Où en est le registre avec sa salle, si la porte sert à quelqu'un, et l'IA dont deux réglages viennent de se croiser ; rien, si
/// l'on n'administre pas ce canevas.
fn ce_que_dit_le_registre(
    cp: &mut crate::app::collaborer::CanevasPartage,
) -> Option<(Fraicheur, bool, Option<String>)> {
    let tenu = cp.lien.registre()?;
    let (repere, fraicheur) = (tenu.repere(), tenu.fraicheur());
    let neuves = (cp.porte.vu != Some(repere)).then(|| ias::lire(&tenu));
    drop(tenu);
    let porte = &mut cp.porte;
    let mut croisee = None;
    if let Some(neuves) = neuves {
        let deja = |ia: &Ia| (porte.ias.iter()).any(|a| a.cle == ia.cle && a.croisee());
        let vient = neuves.iter().find(|ia| ia.croisee() && !deja(ia));
        croisee = vient.map(Ia::signature);
        (porte.vu, porte.ias) = (Some(repere), neuves);
    }
    let un_acces = porte.ias.iter().any(|ia| !ia.reglages.is_empty());
    porte.demandee &= !un_acces;
    match fraicheur {
        Fraicheur::Attend => {}
        Fraicheur::AJour => (porte.registre_vu, porte.sans_registre) = (true, false),
        Fraicheur::SansRegistre => (porte.registre_vu, porte.sans_registre) = (false, true),
    }
    Some((fraicheur, un_acces || porte.demandee, croisee))
}
