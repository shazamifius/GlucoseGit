//! **Le souvenir d'un partage, tel qu'il s'écrit** : une version d'avant en ignore les clés qu'elle ne connaît pas, et les retire en
//! le récrivant.

use super::absence::{Absence, Vu};
use super::en_cours::EnCours;
use super::{MesRideaux, Souvenir};
use crate::agents::json::Json;
use crate::persist::ecriture::trace::Trace;
use glucose_core::store::journal::par_propriete::Lecture;

impl Souvenir {
    /// Celui d'avant REVENIR-2 (`confirme`, `null` après un arrêt net) se lit encore : il était dedans, et sa borne vaut au moins
    /// zéro.
    pub(super) fn lu(s: &Json) -> Option<Self> {
        let nombre = |cle| s.get(cle).and_then(Json::as_f64).map(|n| n as u64);
        let retenu = nombre("retenu").or_else(|| nombre("confirme")).unwrap_or(0);
        Some(Self {
            code: s.get("code")?.as_str()?.to_string(),
            retenu,
            salle: (s.get("salle").and_then(Json::as_str).unwrap_or_default()).to_string(),
            dedans: s.get("dedans").and_then(Json::as_bool).unwrap_or(true),
            lecture: lecture_de(s),
            intact: s.get("intact").and_then(Json::as_bool).unwrap_or(false),
            trace: s.get("trace").and_then(Json::as_str).and_then(Trace::lire),
            attendaient: nombre("attendaient").map(|n| n as usize),
            ouvert: s.get("ouvert").and_then(Json::as_bool).unwrap_or(false),
            rideaux: MesRideaux::lus(s),
            vu: Vu::lu(s, retenu),
            absences: Absence::lues(s),
            en_cours: EnCours::lu(s),
            jete_de: (s.get("jete_de").and_then(Json::as_str)).map(str::to_string),
        })
    }

    /// Jamais « confirme » : un Glucose d'avant y lirait un numéro exact.
    pub(super) fn en_ligne(&self) -> Json {
        let trace = self.trace.map_or_else(String::new, |t| t.ecrire());
        let mut cles = vec![
            ("code", Json::texte(self.code.clone())),
            ("retenu", Json::Nombre(self.retenu as f64)),
            ("dedans", Json::Bool(self.dedans)),
            ("salle", Json::texte(self.salle.clone())),
            (
                "par_champ",
                Json::Bool(self.lecture != Lecture::NoeudEntier),
            ),
            ("sans_blocs", Json::Bool(self.lecture == Lecture::ParChamp)),
            ("intact", Json::Bool(self.intact)),
            ("trace", Json::texte(trace)),
            self.rideaux.ecrits(),
            ("vu", self.vu.ecrit()),
            ("absences", Absence::ecrites(&self.absences)),
            ("ouvert", Json::Bool(self.ouvert)),
        ];
        let attendaient = self.attendaient.map(|n| Json::Nombre(n as f64));
        cles.extend(attendaient.map(|n| ("attendaient", n)));
        let jete_de = self.jete_de.clone().map(Json::texte);
        cles.extend(jete_de.map(|d| ("jete_de", d)));
        cles.extend(self.en_cours.as_ref().map(|r| ("en_cours", r.ecrit())));
        Json::Objet(cles.into_iter().map(|(c, v)| (c.to_string(), v)).collect())
    }
}

/// La règle de la version qui a écrit ce souvenir : une version d'avant ne connaît pas la clé, et la retire en le récrivant.
fn lecture_de(s: &Json) -> Lecture {
    let dit = |cle| s.get(cle).and_then(Json::as_bool).unwrap_or(false);
    match (dit("par_champ"), dit("sans_blocs")) {
        (true, true) => Lecture::ParChamp,
        (true, false) => Lecture::EnBlocs,
        (false, _) => Lecture::NoeudEntier,
    }
}
