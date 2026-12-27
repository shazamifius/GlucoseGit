//! **Ce que l'histoire d'ici n'a pas de la salle**, et où elle le met au retour (fiche 582) : les gestes faits sans qu'on y soit
//! s'écrivent un par un. Ils portent l'heure du retour ; à côté du code de la salle, cet appareil retient lesquels, et entre quels
//! deux moments ils se sont faits. Jamais dans le document : son format ne le dit pas.

use super::super::revenir::Retour;
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::persist::ecriture::trace::Trace;
use crate::persist::now_millis;
use crate::plateforme::heure::heure_locale;
use glucose_core::persist::histoire::{Auteur, Ouvert};
use glucose_core::store::journal::Main;
use glucose_core::store::Manquee;
use std::collections::HashMap;

/// **Jusqu'où l'histoire de ce document va dans la salle.** Plus loin que sa borne quand une lettre a été refusée : celle-ci
/// s'arrête avant elle, l'histoire continue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vu {
    pub n: u64,
    /// Sous quelle marque on y écrivait : ces lettres-là sont les miennes, l'histoire les a.
    pub marque: String,
    /// La dernière fois qu'on y était, en millisecondes Unix ; zéro : on ne sait pas.
    pub le: i64,
    /// Combien de gestes le fichier portait, la dernière fois que la salle avait tout de lui, et lui tout d'elle (🐞 417).
    /// `None` : écrit par une version d'avant.
    pub calme: Option<usize>,
}

impl Vu {
    /// Une version d'avant ne l'écrivait pas : on sait seulement ce que le fichier contient.
    pub(super) fn lu(souvenir: &Json, retenu: u64) -> Self {
        let Some(vu) = souvenir.get("vu") else {
            return Self {
                n: retenu,
                ..Self::default()
            };
        };
        let nombre = |cle| vu.get(cle).and_then(Json::as_f64).unwrap_or(0.0);
        Self {
            n: nombre("n") as u64,
            marque: (vu.get("marque").and_then(Json::as_str).unwrap_or_default()).to_string(),
            le: nombre("le") as i64,
            calme: vu.get("calme").and_then(Json::as_f64).map(|c| c as usize),
        }
    }

    pub(super) fn ecrit(&self) -> Json {
        let calme = (self.calme).map_or(Json::Nul, |c| Json::Nombre(c as f64));
        Json::objet([
            ("n", Json::Nombre(self.n as f64)),
            ("marque", Json::texte(self.marque.clone())),
            ("le", Json::Nombre(self.le as f64)),
            ("calme", calme),
        ])
    }

    /// Cette lettre est-elle de moi ?
    fn est_de_moi(&self, lettre: &Manquee) -> bool {
        let suite = lettre.id.strip_prefix(self.marque.as_str());
        !self.marque.is_empty() && suite.is_some_and(|s| s.starts_with('-'))
    }
}

/// **Des gestes de suite, faits pendant qu'on n'était pas là** : leur place dans l'histoire, et les deux moments qui les encadrent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Absence {
    pub depuis: usize,
    pub combien: usize,
    /// Zéro : on ne sait pas quand on y était la dernière fois.
    pub du: i64,
    pub au: i64,
}

impl Absence {
    /// Le geste de ce rang en est-il ?
    pub fn contient(&self, rang: usize) -> bool {
        (self.depuis..self.depuis + self.combien).contains(&rang)
    }

    /// Entre quels deux moments : ces gestes portent l'heure du retour, pas la leur.
    pub fn entre(&self) -> String {
        let dit = |t| heure_locale(t).map_or_else(String::new, |h| h.to_string());
        match self.du {
            0 => format!("avant le {}", dit(self.au)),
            du => format!("entre le {} et le {}", dit(du), dit(self.au)),
        }
    }

    pub(super) fn lues(souvenir: &Json) -> Vec<Self> {
        let Some(Json::Liste(toutes)) = souvenir.get("absences") else {
            return Vec::new();
        };
        let une = |a: &Json| {
            let nombre = |cle| a.get(cle).and_then(Json::as_f64);
            Some(Self {
                depuis: nombre("depuis")? as usize,
                combien: nombre("combien")? as usize,
                du: nombre("du")? as i64,
                au: nombre("au")? as i64,
            })
        };
        toutes.iter().filter_map(une).collect()
    }

    pub(super) fn ecrites(toutes: &[Self]) -> Json {
        let une = |a: &Self| {
            Json::objet([
                ("depuis", Json::Nombre(a.depuis as f64)),
                ("combien", Json::Nombre(a.combien as f64)),
                ("du", Json::Nombre(a.du as f64)),
                ("au", Json::Nombre(a.au as f64)),
            ])
        };
        Json::Liste(toutes.iter().map(une).collect())
    }
}

/// **Ce que l'histoire d'ici n'a pas de la salle**, et les lettres qui le disent.
#[derive(Default)]
pub(in crate::app::collaborer) struct CeQuiManque {
    /// À écrire une par une.
    pub manquees: Vec<Manquee>,
    /// D'après la borne, et pourtant dans le fichier.
    pub deja: Vec<u64>,
    /// Les miennes de la dernière fois, et la main qui a fait chacune.
    pub miennes: Vec<(u64, Main)>,
}

/// La salle signe mes gestes de mon nom chez les autres ; ici, ils sont de moi.
fn ma_main(main: &Main) -> Main {
    match main {
        Main::Agent(_) => main.clone(),
        _ => Main::Humain,
    }
}

/// **Combien de lettres de chaque autre ce fichier porte après cette trace** : écrites juste avant un arrêt net, sans que le
/// souvenir ait eu le temps de le dire. Les agents n'y sont pas : le même nom peut écrire ici et ailleurs.
pub(super) fn recues_apres(trace: &Trace, ouvert: &Ouvert) -> HashMap<u64, usize> {
    let mut recues = HashMap::new();
    for geste in ouvert.gestes.iter().skip(trace.gestes()) {
        if (ouvert.auteurs.get(&geste.auteur)).is_some_and(|a| !a.agent) {
            *recues.entry(geste.auteur).or_default() += 1;
        }
    }
    recues
}

/// **La date d'un geste, en mots** : la sienne ou, fait pendant une absence, les deux moments qui l'encadrent.
pub(crate) fn date_d_un_geste(absences: &[Absence], rang: usize, instant: i64) -> String {
    match absences.iter().find(|a| a.contient(rang)) {
        Some(a) => a.entre(),
        None => heure_locale(instant).map_or_else(String::new, |h| h.to_string()),
    }
}

impl GlucoseApp {
    /// Où en est l'histoire d'ici dans la salle, à cet instant.
    pub(super) fn vu_maintenant(&self) -> Option<Vu> {
        Some(Vu {
            n: self.store.partage.as_ref()?.confirme,
            marque: self.lancement.agents.partage.as_ref()?.qui.marque.clone(),
            le: now_millis(),
            calme: self.gestes_au_calme(),
        })
    }

    /// **Ce qui manque à l'histoire d'ici** parmi ce que la salle a donné. Les lettres d'un même autre s'y sont écrites dans l'ordre
    /// de la salle : après la borne, celles que le fichier porte déjà sont donc les premières.
    pub(in crate::app::collaborer) fn ce_qui_manque(&self, retour: &Retour) -> CeQuiManque {
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return Default::default();
        };
        let (vu, (retenu, _)) = (&cp.borne.vu, retour.retenu);
        let recues = (self.disque.recues.as_ref()).filter(|r| Some(r.0) == cp.borne.trace);
        let mut recues = recues.map_or_else(HashMap::new, |r| r.1.clone());
        let mut manque = CeQuiManque::default();
        for lettre in &retour.lettres {
            if vu.est_de_moi(lettre) {
                manque.miennes.push((lettre.n, ma_main(&lettre.main)));
                continue;
            }
            if lettre.n <= vu.n.max(retenu) {
                continue;
            }
            let id = match &lettre.main {
                Main::Participant { marque, nom } => Auteur::d_un_participant(marque, nom).id,
                _ => 0,
            };
            match recues.get_mut(&id).filter(|reste| **reste > 0) {
                Some(reste) => {
                    *reste -= 1;
                    manque.deja.push(lettre.n);
                }
                None => manque.manquees.push(lettre.clone()),
            }
        }
        manque
    }
}
