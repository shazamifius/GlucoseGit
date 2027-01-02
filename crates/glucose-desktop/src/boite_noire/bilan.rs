//! **Comment la session d'avant a fini**, relu au lancement suivant — et ce que la boîte noire
//! garde sur le disque.
//!
//! # Ce qu'on peut dire, et rien de plus
//!
//! Une session qui a fini proprement l'a écrit. Une panique du fil principal aussi — le témoin
//! l'a notée avant que le programme tombe. Sans l'une ni l'autre, la session s'est **arrêtée
//! sans rien dire** : tuée, plantée hors de Rust (un pilote), gelée puis fermée de force — ou
//! l'appareil s'est éteint. Ce dernier cas se reconnaît à une chose sûre : **sa dernière trace
//! précède le démarrage de l'appareil présent**. On le dit tel quel, « l'appareil a redémarré
//! depuis », avec la dernière batterie écrite ; conclure « la batterie » serait deviner.
//!
//! **Et ce que le système a vu** : une session arrêtée sans rien dire a peut-être planté, ou gelé
//! jusqu'à ce que le système la ferme — il l'a noté ([`super::plantage`]). Elle se dit alors
//! « plantée dans tel module » ou « gelée ».
//!
//! **Et Android** (SORTIE-1, fiche 72) : il garde la raison de chaque mort d'un processus de
//! Glucose ([`super::sortie`]). Une session tuée faute de mémoire pendant qu'on la regardait se
//! dit alors « faute de mémoire » — et non plus « arrêtée sans rien dire ».

use super::enregistrement::{ligne_de_plantage, Enregistrement};
use super::plantage::{self, Plantage};
use super::sondes::EtatMachine;
use super::sortie::{self, Fermeture};
use crate::plateforme::journal::Evenement;
use crate::plateforme::sortie::Sortie;
use glucose_core::persist::tauri::json;
use std::path::{Path, PathBuf};

/// Comment une session a fini.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Fermée par l'utilisateur : la dernière ligne le dit.
    Propre,
    /// Une panique du fil principal l'a fait tomber.
    Panique,
    /// Arrêtée sans rien dire.
    Interrompue,
    /// Arrêtée sans rien dire, et le système a vu un plantage.
    Plantee,
    /// Arrêtée sans rien dire, et le système l'a fermée gelée.
    Gelee,
    /// **Fermée par le système pendant qu'elle était en arrière-plan** (BOITE-ANDROID, fiche
    /// 65) : la fin ordinaire d'une application de téléphone, que rien ne prévient. Sans elle,
    /// toute session d'Android paraissait interrompue, et un vrai plantage s'y confondait.
    ArrierePlan,
    /// **Tuée par Android faute de mémoire, pendant qu'on la regardait** (SORTIE-1).
    FauteDeMemoire,
    /// **Fermée par Android pour être mise à jour** (fiche 593) : chaque version neuve en comptait une « interrompue ».
    MiseAJour,
}

impl Fin {
    pub fn nom(self) -> &'static str {
        match self {
            Fin::Propre => "propre",
            Fin::Panique => "panique",
            Fin::Interrompue => "interrompue",
            Fin::Plantee => "plantee",
            Fin::Gelee => "gelee",
            Fin::ArrierePlan => "arriere_plan",
            Fin::FauteDeMemoire => "faute_de_memoire",
            Fin::MiseAJour => "mise_a_jour",
        }
    }

    /// **Une fin ordinaire** : fermée par l'utilisateur, par le système en arrière-plan, ou par une mise à jour.
    /// Aucune faute à chercher, rien à garder.
    pub fn est_ordinaire(self) -> bool {
        matches!(self, Fin::Propre | Fin::ArrierePlan | Fin::MiseAJour)
    }
}

/// Ce qu'on sait de la fin d'une session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilan {
    /// Quand elle a commencé, en millisecondes d'époque.
    pub debut_ms: u64,
    pub fin: Fin,
    /// L'appareil a redémarré depuis la dernière trace d'une session qui n'a pas fini proprement.
    pub appareil_redemarre: bool,
    /// De la première trace à la dernière.
    pub duree_ms: u64,
    /// Le dernier état de la machine qu'elle a écrit.
    pub machine: EtatMachine,
    /// Ce que le système a vu de sa fin, si elle s'est arrêtée sans rien dire.
    pub plantage: Option<Plantage>,
    /// Ce qu'Android a vu de sa fin, si elle ne l'a pas écrite (SORTIE-1).
    pub sortie: Option<Fermeture>,
}

impl Bilan {
    /// **Écrit sa fin dans la session suivante**, pour que ce bilan voyage avec elle.
    pub(super) fn raconter(&self, b: &super::BoiteNoire) {
        b.envoyer(Enregistrement::Precedente {
            instant_ms: 0,
            fin: self.fin.nom(),
            appareil_redemarre: self.appareil_redemarre,
            duree_ms: self.duree_ms,
            batterie_pct: self.machine.batterie_pct,
            en_charge: self.machine.en_charge,
        });
        if let (Some(plantage), Some(v)) = (&self.plantage, &b.vers) {
            let _ = v.send(super::Ordre::Ligne(ligne_de_plantage(0, plantage)));
        }
        if let Some(fermeture) = self.sortie {
            b.envoyer(Enregistrement::Sortie {
                instant_ms: 0,
                fermeture,
            });
        }
    }

    /// Ce qu'on en dit, en une phrase.
    pub fn dire(&self) -> String {
        let duree = self.duree_ms / 1000;
        let (min, s) = (duree / 60, duree % 60);
        let mut t = match self.fin {
            Fin::Propre => format!("fermée proprement, après {min} min {s} s"),
            Fin::Panique => format!("tombée sur une panique, après {min} min {s} s"),
            Fin::Interrompue => format!("arrêtée sans rien dire, après {min} min {s} s"),
            Fin::ArrierePlan => {
                format!("fermée par le système en arrière-plan, après {min} min {s} s")
            }
            Fin::MiseAJour => format!("fermée par une mise à jour, après {min} min {s} s"),
            Fin::Plantee | Fin::Gelee | Fin::FauteDeMemoire => {
                match (&self.plantage, &self.sortie) {
                    (Some(p), _) => format!("{}, après {min} min {s} s", p.dire()),
                    (None, Some(f)) => format!("{}, après {min} min {s} s", f.dire()),
                    (None, None) => format!("arrêtée sans rien dire, après {min} min {s} s"),
                }
            }
        };
        if self.appareil_redemarre {
            t.push_str(" ; l'appareil a redémarré depuis");
            if let Some(p) = self.machine.batterie_pct {
                let secteur = match self.machine.en_charge {
                    Some(true) => ", sur secteur",
                    Some(false) => ", sur batterie",
                    None => "",
                };
                t.push_str(&format!(" — dernière batterie : {p} %{secteur}"));
            }
        }
        t
    }
}

/// Le bilan d'une session d'après ses lignes, et le démarrage de l'appareil présent.
///
/// `None` si le texte n'est pas une session : aucun début lisible.
pub fn bilan(texte: &str, demarrage_appareil_ms: Option<u64>) -> Option<Bilan> {
    let mut epoque = None;
    let mut dernier = 0u64;
    let mut fin = Fin::Interrompue;
    let mut en_arriere_plan = false;
    let mut machine = EtatMachine::default();
    for ligne in texte.lines() {
        // Une ligne coupée par la fin brutale ne se lit pas : c'est justement cette fin-là
        // qu'on cherche, et les lignes d'avant suffisent à la dire.
        let Ok(v) = json::lire(ligne) else {
            continue;
        };
        let entier = |cle: &str| v.entier(cle).and_then(|n| u64::try_from(n).ok());
        dernier = dernier.max(entier("instant_ms").unwrap_or(0));
        match v.texte("type") {
            Some("debut") => epoque = entier("epoque_ms"),
            Some("machine") => {
                machine = EtatMachine {
                    batterie_pct: entier("batterie_pct").and_then(|n| u8::try_from(n).ok()),
                    en_charge: v.booleen("en_charge"),
                };
            }
            // Un autre fil peut tomber sans emporter le programme : seul le principal finit
            // la session.
            Some("panique") if v.booleen("principal") == Some(true) => fin = Fin::Panique,
            Some("fin") => fin = Fin::Propre,
            Some("arriere_plan") => en_arriere_plan = true,
            Some("premier_plan") => en_arriere_plan = false,
            _ => {}
        }
    }
    if fin == Fin::Interrompue && en_arriere_plan {
        fin = Fin::ArrierePlan;
    }
    let debut_ms = epoque?;
    let derniere_trace = debut_ms + dernier;
    Some(Bilan {
        debut_ms,
        fin,
        appareil_redemarre: fin != Fin::Propre
            && demarrage_appareil_ms.is_some_and(|d| derniere_trace < d),
        duree_ms: dernier,
        machine,
        plantage: None,
        sortie: None,
    })
}

/// Les sessions de la boîte noire, de la plus ancienne à la plus récente.
pub fn sessions(dossier: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dossier)
        .map(|entrees| {
            entrees
                .flatten()
                .map(|e| e.path())
                .filter(|p| est_une_session(p))
                .collect()
        })
        .unwrap_or_default();
    // L'ordre du temps est celui des débuts, lus dans la première ligne : le nom porte l'heure
    // locale, que l'heure d'été fait revenir en arrière une fois l'an.
    v.sort_by_cached_key(|p| (super::fichiers::debut_du_fichier(p), p.clone()));
    v
}

fn est_une_session(p: &Path) -> bool {
    let nom = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    super::fichiers::est_une_session(nom)
}

/// **Relit la session d'avant, et range le dossier.**
///
/// Ce qui reste sur le disque, sans aucun nombre choisi :
///
/// * **la session d'avant**, quelle que soit sa fin — c'est elle qu'on raconte ;
/// * **toute session qui a mal fini** : ce sont celles qui ont quelque chose à apprendre ;
/// * une session **encore tenue** par un autre Glucose, qui n'a pas fini du tout.
///
/// Une session plus ancienne qui a fini proprement s'efface : elle a été racontée au lancement
/// qui la suivait. Un fichier sans début lisible aussi : il ne dit rien.
///
/// `systeme` rend ce que le système a noté depuis un instant
/// ([`crate::plateforme::journal::plantages_depuis`]) : il n'est lu que pour une session d'avant
/// qui s'est arrêtée sans rien dire. `sorties` rend ce qu'Android a gardé des morts de Glucose
/// ([`crate::plateforme::sortie::lire`]), lu pour toute session qui n'a pas écrit sa fin.
pub fn ranger(
    dossier: &Path,
    demarrage_appareil_ms: Option<u64>,
    systeme: impl FnOnce(u64) -> Vec<Evenement>,
    sorties: impl FnOnce() -> Vec<Sortie>,
) -> Option<Bilan> {
    let vivantes = |p: &Path| crate::persist::verrou::tenu_ailleurs(p);
    let finies: Vec<PathBuf> = sessions(dossier)
        .into_iter()
        .filter(|p| !vivantes(p))
        .collect();
    let (precedente, anciennes) = finies.split_last()?;
    for p in anciennes {
        let b = std::fs::read_to_string(p)
            .ok()
            .and_then(|t| bilan(&t, demarrage_appareil_ms));
        if b.is_none_or(|b| b.fin.est_ordinaire()) {
            let _ = std::fs::remove_file(p);
        }
    }
    let texte = std::fs::read_to_string(precedente).ok()?;
    let mut b = bilan(&texte, demarrage_appareil_ms)?;
    let processus = precedente
        .file_name()
        .and_then(|n| super::fichiers::processus_de(&n.to_string_lossy()));
    let (Some(debut_ms), Some(processus)) = (super::fichiers::debut_de(&texte), processus) else {
        return Some(b);
    };
    if b.fin == Fin::Interrompue {
        b.plantage = plantage::reconnaitre(&systeme(debut_ms), processus, debut_ms);
        if let Some(p) = &b.plantage {
            b.fin = if p.gel { Fin::Gelee } else { Fin::Plantee };
        }
    }
    if !matches!(b.fin, Fin::Propre | Fin::Panique) {
        b.sortie = sortie::reconnaitre(&sorties(), processus, debut_ms);
        b.fin = fin_selon_android(b.fin, b.sortie.as_ref(), autre_version(&texte));
    }
    Some(b)
}

/// **Ce qu'Android dit change la fin** d'une session qui ne l'a pas écrite : plantée, gelée —
/// au premier plan comme derrière —, ou tuée faute de mémoire pendant qu'on la regardait. Tuée
/// en cache, elle reste ordinaire : Android y prend la mémoire de qui il veut.
fn fin_selon_android(fin: Fin, sortie: Option<&Fermeture>, autre_version: bool) -> Fin {
    match sortie {
        Some(f) if f.plantee() => Fin::Plantee,
        Some(f) if f.gelee() => Fin::Gelee,
        Some(f) if f.faute_de_memoire() => Fin::FauteDeMemoire,
        Some(f) if f.mise_a_jour(autre_version) => Fin::MiseAJour,
        _ => fin,
    }
}

/// La version qui a écrit cette session n'est pas celle qui la relit.
fn autre_version(texte: &str) -> bool {
    let debut = texte.lines().next().and_then(|l| json::lire(l).ok());
    let version = debut.as_ref().and_then(|d| d.texte("version"));
    version.is_some_and(|v| v != env!("CARGO_PKG_VERSION"))
}
