//! **Ce qui se rouvre au lancement** : on reprend là où l'on s'était arrêté.
//!
//! # Pourquoi pas seulement après un plantage
//!
//! La première version ne rouvrait que ce qu'un plantage avait laissé : un brouillon, ou un
//! texte en cours de frappe. L'utilisateur, au premier essai : il avait fermé Glucose — par
//! « Fin de tâche », qui demande poliment à une fenêtre de se fermer —, son texte s'était
//! enregistré jusqu'à la dernière lettre, et le lancement suivant l'accueillait… sur le
//! document d'accueil. *« Ce serait super qu'au lancement Glucose regarde quel fichier il a
//! dernièrement utilisé, ou qui a crashé, et l'ouvre automatiquement, tout le temps. »*
//!
//! Glucose retient donc **le dernier document qu'il a ouvert ou enregistré**, et le lancement
//! rouvre le plus récent de ce qui l'attend : ce document, un brouillon qu'un plantage a
//! laissé sans nom, ou le document d'un texte en cours de frappe. Le plus récent, parce que
//! c'est celui sur lequel on travaillait. Un document qu'une autre fenêtre de Glucose tient
//! déjà n'est jamais choisi : il est ouvert là-bas.
//!
//! Le souvenir vit dans le dossier des brouillons — celui du travail à reprendre, que les
//! épreuves remplacent par le leur.
//!
//! # Un brouillon d'abord (BROUILLON-1)
//!
//! Un document nommé est en sûreté sur le disque, et `Ctrl+O` le rouvre. Un brouillon n'a que
//! le lancement pour reparaître : si un document plus récent passait devant lui, il attendait
//! dans son dossier sans que rien ne le dise, lancement après lancement. Le plus récent des
//! brouillons se rouvre donc **avant** tout document, et le compte rendu dit combien d'autres
//! attendent encore ; chacun reparaît à son tour.

mod liberes;
pub mod seconde;
pub mod tombe;
pub mod tour;

pub use liberes::Liberes;

use super::disque::Abime;
use super::frappe::Attente;
use super::recuperation::dans;
use super::verrou::tenu_ailleurs;
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::Saisie;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Le fichier du souvenir, dans le dossier des brouillons.
const DERNIER_DOCUMENT: &str = "dernier-document.txt";

/// Ce qui attend d'être rouvert.
enum Interrompu {
    /// Un document sans nom, qu'un plantage a laissé dans son brouillon.
    Brouillon(PathBuf),
    /// Un document qui a un nom : le dernier utilisé, ou celui d'un texte en cours.
    Document(PathBuf),
}

impl GlucoseApp {
    /// Retient ce document comme le dernier utilisé : le lancement suivant le rouvrira. Un
    /// souvenir qui ne s'écrit pas ne coûte qu'une réouverture à la main — l'échec se tait.
    pub(crate) fn retenir_le_document(&mut self, chemin: &Path) {
        self.disque.recenseur.connaitre(chemin);
        let dossier = &self.disque.brouillons;
        if std::fs::create_dir_all(dossier).is_ok() {
            let _ = super::atomic::write_atomic(
                &dossier.join(DERNIER_DOCUMENT),
                chemin.to_string_lossy().as_bytes(),
            );
        }
    }

    /// Rouvre le plus récent de ce qui attend : le dernier document, un brouillon laissé sans
    /// nom, ou le document d'un texte en cours de frappe. Puis le texte en cours dont le
    /// document est introuvable revient dans une carte neuve (FRAPPE-1). Tout se dit d'un seul
    /// compte rendu : le lancement est un geste.
    ///
    /// **OUVRIR-1** (fiche 90) : un document `demande` — `glucose document.glucose`, un double-clic —
    /// passe devant tout cela. Un brouillon qui serait passé devant attend son tour, et le compte
    /// rendu le dit : rien n'attend en silence.
    pub fn retrouver_le_travail(&mut self, demande: Option<PathBuf>) {
        let mut attentes = ce_qui_attend(&self.disque.brouillons);
        let (premier, tombe) = match demande {
            // Demandé de la main : il s'ouvre, tombé ou non.
            Some(_) => (attentes.premier, None),
            None => self.sans_le_tombe(attentes.premier),
        };
        attentes.premier = premier;
        if let Some(chemin) = demande {
            let devance = attentes.premier.replace(Interrompu::Document(chemin));
            attentes.autres_brouillons +=
                usize::from(matches!(devance, Some(Interrompu::Brouillon(_))));
        }
        let trouve = liberes::Trouve {
            brouillons: attentes.autres_brouillons
                + usize::from(matches!(attentes.premier, Some(Interrompu::Brouillon(_)))),
            tenus: attentes.tenus.len(),
            octets: attentes.octets,
        };
        let (mut dit, rouvert, chemin) = self.rouvrir(attentes.premier);
        self.lancement.accueil_a_montrer = rouvert == "rien";
        self.noter_la_reprise(rouvert, trouve, chemin.as_deref());
        // LIBERE-1 : un brouillon qu'un autre Glucose tient encore est attendu.
        self.attendre_les_brouillons_tenus(attentes.tenus);
        match attentes.autres_brouillons {
            0 => {}
            1 => {
                dit.push("un autre brouillon attend : il se rouvrira au prochain lancement".into())
            }
            n => dit.push(format!(
                "{n} autres brouillons attendent : ils se rouvriront aux prochains lancements"
            )),
        }
        for (rang, (fichier, saisie)) in attentes.orphelines.into_iter().enumerate() {
            self.rendre_dans_une_carte_neuve(&saisie.texte, rang);
            let nom = Path::new(&saisie.document).file_name().map_or_else(
                || saisie.document.clone(),
                |n| n.to_string_lossy().into_owned(),
            );
            let range = super::recuperation::ranger(&fichier, &self.disque.brouillons)
                .unwrap_or_else(|_| fichier.clone());
            dit.push(format!(
                "Le texte que tu tapais dans « {nom} », introuvable, est revenu dans une carte \
                 neuve — une copie est gardée{}",
                dans(&range, self.ui.documents_ranges)
            ));
        }
        dit.extend(
            attentes
                .absents
                .iter()
                .map(|d| dire_l_absent(d, self.ui.documents_ranges)),
        );
        dit.extend(attentes.illisibles.iter().map(|i| {
            let phrase = super::commands::en_phrase(&i.dire(self.ui.documents_ranges));
            phrase.trim_start().to_string()
        }));
        // Au lancement, rien n'était ouvert : le document rouvert ne s'écrit pas sur place, ou
        // il était abîmé — c'est une alerte sur ses données (🐞 100 ; fiche 328).
        let alerte = self.disque.intouchable.is_some()
            || self.disque.abime != Abime::Intact
            || !attentes.illisibles.is_empty();
        self.dire_la_reprise(&dit, alerte);
        if let Some(chemin) = tombe {
            self.dire_le_tombe(chemin);
        }
        // Les copies de secours dont le délai est passé (fiche 455).
        self.relire_les_copies();
    }

    /// **🐞 100 : un brouillon abîmé se range dès que son remplaçant est né.** Il garde son
    /// histoire entière, rangée parmi ce qui a été mis de côté — jamais effacé —, et ne se rouvre
    /// plus à chaque lancement pour en faire naître un autre. Un document nommé reste où il est.
    pub(crate) fn ranger_le_brouillon_abime(&mut self) {
        let Some(abime) = self
            .disque
            .intouchable
            .clone()
            .filter(|_| matches!(self.disque.abime, Abime::Arrete(_)))
        else {
            return;
        };
        if abime.parent() != Some(self.disque.brouillons.as_path()) {
            return;
        }
        let dit = match super::recuperation::ranger(&abime, &self.disque.brouillons) {
            Ok(range) => {
                self.disque.abime = Abime::Intact;
                self.disque.objets.suivre_ailleurs(&abime, &range);
                format!(
                    "Ton travail abîmé est gardé entier{} : rien n'est effacé",
                    dans(&range, self.ui.documents_ranges)
                )
            }
            Err(e) => format!(
                "Ton travail abîmé n'a pas pu être rangé ({e}) : il se rouvrira au prochain lancement"
            ),
        };
        // Une adresse se lit : le temps de ses lettres, ajoutée à ce qui est dit déjà.
        match self.ui.current_toast.is_some() {
            true => self.ui.ajouter_au_toast(dit),
            false => self.ui.show_toast_a_lire(dit),
        }
    }

    /// **Ce que la reprise dit**, d'un seul compte rendu — au lancement, et quand un brouillon
    /// tenu se libère (LIBERE-1).
    pub(super) fn dire_la_reprise(&mut self, dit: &[String], alerte: bool) {
        if alerte {
            self.ui.show_alerte(dit.join(" · "));
        } else if !dit.is_empty() {
            // Un compte rendu se lit : le temps de ses lettres (MOTEUR-1) ; son horloge ne part
            // qu'à sa première image, la fenêtre ouverte (🐞 100, ui/toast.rs).
            self.ui.show_toast_a_lire(dit.join(" · "));
        }
    }

    /// **Rouvre ce qui attend en premier** : ce que le lancement en dit, ce qui a été rouvert
    /// — par un nom fermé, pour la boîte noire —, et d'où.
    fn rouvrir(
        &mut self,
        premier: Option<Interrompu>,
    ) -> (Vec<String>, &'static str, Option<PathBuf>) {
        match premier {
            None => (Vec::new(), "rien", None),
            Some(Interrompu::Document(chemin)) => {
                let (dit, _) = self.ouvrir_et_dire(chemin.clone());
                let ouvert = self.project_path.as_deref() == Some(chemin.as_path());
                let rouvert = if ouvert { "document" } else { "echec" };
                (vec![dit], rouvert, Some(chemin))
            }
            Some(Interrompu::Brouillon(chemin)) => match self.ouvrir_un_brouillon(&chemin) {
                Ok(dit) => (vec![dit], "brouillon", Some(chemin)),
                Err(e) => {
                    let dit = self.dire_le_brouillon_ferme(&chemin, &e);
                    (vec![dit], "echec", Some(chemin))
                }
            },
        }
    }

    /// Un brouillon qui ne se rouvre pas : pourquoi, et qu'il est toujours là.
    fn dire_le_brouillon_ferme(&self, chemin: &Path, raison: &str) -> String {
        format!(
            "Un brouillon n'a pas pu se rouvrir : {raison} — il est gardé{}",
            dans(chemin, self.ui.documents_ranges)
        )
    }

    /// Rouvre un brouillon, et rend ce que le lancement en dit.
    fn ouvrir_un_brouillon(&mut self, chemin: &Path) -> Result<String, String> {
        self.rendre_ce_qui_attendait(chemin);
        let f = std::fs::File::open(chemin).map_err(|e| e.to_string())?;
        let ouvert = (self.lire_et_accorder(chemin, f)).map_err(|e| e.to_string())?;
        let adoption = self.adopter_un_ouvert(&ouvert, chemin.to_path_buf());
        // Le même brouillon, rouvert : la même identité (fiche 80).
        self.store.identite = chemin.display().to_string();
        self.disque.recenseur.connaitre(chemin);
        if let Some(e) = self.disque.ecriture.as_mut() {
            e.brouillon = true;
        }
        self.project_path = None;
        // Du travail sans nom : le document est « modifié » jusqu'à ce qu'il en ait un.
        self.saved_version = self.store.version.wrapping_sub(1);
        // 🐞 100 : un brouillon qui ne s'écrit pas sur place le dit, comme un document nommé.
        let refus = adoption.refus.as_deref();
        let enregistrer = self.dire_enregistrer();
        let alerte = super::commands::dire_le_refus(refus, self.disque.abime, None, &enregistrer);
        let mut message = alerte.unwrap_or_else(|| {
            let texte = if adoption.texte_rendu {
                ", avec le texte que tu tapais"
            } else {
                ""
            };
            format!("Ton travail non enregistré est revenu{texte}. {enregistrer} pour lui donner un nom.")
        });
        if ouvert.fin_ignoree > 0 {
            message.push_str(&super::commands::en_phrase(&super::commands::dire_la_fin(
                ouvert.fin_ignoree,
                adoption.mise_de_cote.as_deref(),
                self.ui.documents_ranges,
            )));
        }
        if let Some(copie) = &adoption.repare {
            let dit = super::commands::dire_la_reparation(copie, self.ui.documents_ranges);
            message.push_str(&format!(" {dit}."));
        }
        Ok(self.dire_ce_qui_est_rendu(message).0)
    }
}

/// Ce qui attend au lancement.
struct Attentes {
    /// Ce qui se rouvre : le plus récent des brouillons, sinon le plus récent des documents.
    premier: Option<Interrompu>,
    /// Les autres brouillons qu'aucune fenêtre ne tient : ils reparaîtront à leur tour.
    autres_brouillons: usize,
    /// Les textes en cours dont le document est introuvable (FRAPPE-1).
    orphelines: Vec<(PathBuf, Saisie)>,
    /// Ceux qui ne se lisent plus, mis de côté (🐞 454).
    illisibles: Vec<super::frappe::illisible::Illisible>,
    /// Les documents introuvables dont l'abri garde ce que leur disque avait refusé (🐞 278).
    absents: Vec<PathBuf>,
    /// **Les brouillons qu'un autre Glucose tient encore** (LIBERE-1) — au téléphone, le
    /// processus qu'Android vient de tuer, qui n'a peut-être pas fini de mourir.
    tenus: Vec<PathBuf>,
    /// Ce que pèsent tous les brouillons du dossier, tenus compris (REPRISE-1).
    octets: u64,
}

/// Une clé débranchée, un document déplacé pendant que Glucose dormait : rien n'attend en silence.
fn dire_l_absent(document: &Path, au_telephone: bool) -> String {
    let nom = super::documents::nom_de(document);
    let la = match au_telephone {
        true => "il n'est plus dans tes documents. Glucose les garde".to_string(),
        false => format!(
            "il est introuvable à {}. Ils y reviendront quand tu le rouvriras là",
            document.display()
        ),
    };
    format!("Des changements attendent « {nom} », que son disque avait refusés ; {la}")
}

/// Ce qui attend dans le dossier des brouillons : les brouillons qu'aucun processus ne tient,
/// le document d'un texte en cours, le dernier document retenu, et les textes en cours dont
/// le document est introuvable.
fn ce_qui_attend(dossier: &Path) -> Attentes {
    let mut brouillons: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut documents: Vec<(SystemTime, PathBuf)> = Vec::new();
    let (mut orphelines, mut tenus, mut octets) = (Vec::new(), Vec::new(), 0u64);
    let (mut illisibles, mut absents) = (Vec::new(), Vec::new());
    let entrees = std::fs::read_dir(dossier).into_iter().flatten().flatten();
    for p in entrees.map(|e| e.path()) {
        let Ok(meta) = std::fs::metadata(&p) else {
            continue;
        };
        let Ok(date) = meta.modified() else {
            continue;
        };
        let extension = p.extension().and_then(|e| e.to_str());
        let brouillon = extension == Some(glucose_core::persist::FILE_EXTENSION);
        octets += if brouillon { meta.len() } else { 0 };
        if brouillon && tenu_ailleurs(&p) {
            tenus.push(p);
        } else if brouillon {
            brouillons.push((date, p));
        } else if extension == Some("saisie") {
            match super::frappe::ce_qu_attend_une_saisie(&p, dossier) {
                Attente::Document(d) => documents.push((date, d)),
                Attente::Orpheline(s) => orphelines.push((p, s)),
                Attente::Illisible(i) => illisibles.push(i),
                Attente::Rien => {}
            }
        } else if extension == Some("attente") {
            match super::scribe::abri::son_document(&p) {
                // Un brouillon est déjà compté pour lui-même.
                Some(d) if d.is_file() && !d.starts_with(dossier) => {
                    // Tenu par une autre fenêtre, il est à elle.
                    if !tenu_ailleurs(&d) {
                        documents.push((date, d));
                    }
                }
                Some(d) if !d.exists() => absents.push(d),
                _ => {}
            }
        }
    }
    documents.extend(dernier_document(dossier));
    let autres_brouillons = brouillons.len().saturating_sub(1);
    let plus_recent =
        |l: Vec<(SystemTime, PathBuf)>| l.into_iter().max_by_key(|(date, _)| *date).map(|(_, p)| p);
    let premier = match plus_recent(brouillons) {
        Some(b) => Some(Interrompu::Brouillon(b)),
        None => plus_recent(documents).map(Interrompu::Document),
    };
    Attentes {
        premier,
        autres_brouillons,
        orphelines,
        illisibles,
        absents,
        tenus,
        octets,
    }
}

/// Le dernier document retenu, daté de sa dernière écriture — s'il existe encore et
/// qu'aucune autre fenêtre ne le tient.
fn dernier_document(dossier: &Path) -> Option<(SystemTime, PathBuf)> {
    let chemin = souvenir(dossier).filter(|c| !tenu_ailleurs(c))?;
    let date = std::fs::metadata(&chemin).ok()?.modified().ok()?;
    Some((date, chemin))
}

/// Le dernier document retenu, s'il existe encore — tenu ou non.
fn souvenir(dossier: &Path) -> Option<PathBuf> {
    let texte = std::fs::read_to_string(dossier.join(DERNIER_DOCUMENT)).ok()?;
    let chemin = PathBuf::from(texte.trim());
    (chemin.is_file() && !chemin.starts_with(dossier)).then_some(chemin)
}

#[cfg(test)]
mod tests;
