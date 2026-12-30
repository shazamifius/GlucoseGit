//! **Les copies de secours se demandent**.
//!
//! « Alléger » et « Réparer » rangent d'abord le fichier d'avant, entier, dans `recuperation/`.
//! Elles y restaient pour toujours, sans un mot. Désormais Glucose demande : la garder trois
//! jours, l'enregistrer ailleurs, ou la supprimer — et redemande au bout des trois jours.
//!
//! # Aucune copie ne part sans son geste
//!
//! Le seul `remove_file` d'une copie est la réponse « Supprimer » ([`GlucoseApp::repondre_a_la_copie`]).
//! L'enregistrer ailleurs **ne la déplace pas** : elle s'écrit là-bas, se relit et se compare
//! octet pour octet, puis la question revient sur celle d'ici. Échap ne répond pas : la question
//! se repose au lancement suivant.
//!
//! # Le dossier est la liste
//!
//! Rien ne tient le compte des copies à part : c'est le contenu du dossier, relu au moment de
//! demander. Une copie retirée à la main ne se demande plus ; une copie d'avant cette fiche, en
//! `.glucose`, se demande comme les autres. À côté d'une copie gardée, `<copie>.garder` dit
//! l'instant où redemander ; absent ou illisible, c'est maintenant.
//!
//! # Pas en `.glucose`
//!
//! Dans la liste de Ctrl+O, une copie se prendrait pour le document lui-même : elle porte
//! `.glucose-copie`. Déposée sur les onglets, elle s'ajoute comme un document ; ouverte, elle ne
//! s'écrit jamais sur place.

use super::recuperation::DOSSIER;
use crate::app::GlucoseApp;
use crate::ui::question::{retenue::Retenue, Question, Reponse, Suite};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

/// L'extension d'une copie de secours.
pub const EXTENSION: &str = "glucose-copie";
/// Trois jours, en millisecondes : le temps de voir si le document neuf convient.
const TROIS_JOURS: i64 = 3 * 24 * 3600 * 1000;

pub(crate) const GARDER: Reponse = Reponse::Choix(0);
pub(crate) const AILLEURS: Reponse = Reponse::Choix(1);
pub(crate) const SUPPRIMER: Reponse = Reponse::Choix(2);

/// Ce qui a fait naître une copie : le mot que porte son nom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    Allegement,
    Reparation,
}

impl Raison {
    const TOUTES: [Raison; 2] = [Raison::Allegement, Raison::Reparation];

    /// Le mot dans le nom du fichier.
    pub fn mot(self) -> &'static str {
        match self {
            Raison::Allegement => "avant-allegement",
            Raison::Reparation => "abime",
        }
    }
}

/// Une copie de secours trouvée dans le dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copie {
    pub chemin: PathBuf,
    /// Le nom du document qu'elle garde.
    pub document: String,
    pub raison: Raison,
    /// L'instant où elle est née.
    pub nee: i64,
    pub octets: u64,
    /// L'instant où la redemander.
    pub rappel: i64,
}

/// Ce que porte en plus le nom du fichier qui dit quand la redemander.
const FIN_DU_VOISIN: &str = ".garder";

/// Est-ce une copie de secours, à son nom ?
pub fn est_une_copie(chemin: &Path) -> bool {
    chemin
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Le nom d'une copie : son document, sa raison, l'instant — et la place de son voisin [`garde`].
pub fn nom_de_la_copie(document: &str, raison: Raison, instant: i64) -> String {
    let suite = format!("-{}-{instant}.{EXTENSION}{FIN_DU_VOISIN}", raison.mot());
    let nom = super::atomic::nom_suivi_de(document, &suite);
    nom.strip_suffix(FIN_DU_VOISIN).unwrap_or(&nom).to_string()
}

/// Ce que dit ce nom de fichier, si c'est celui d'une copie — d'aujourd'hui, ou d'avant cette fiche.
fn lire_le_nom(nom: &str) -> Option<(String, Raison, i64)> {
    let ancienne = format!(".{}", glucose_core::persist::FILE_EXTENSION);
    let base = nom
        .strip_suffix(&format!(".{EXTENSION}"))
        .or_else(|| nom.strip_suffix(&ancienne))?;
    let (base, instant) = base.rsplit_once('-')?;
    let instant = instant.parse().ok()?;
    Raison::TOUTES.into_iter().find_map(|raison| {
        let document = base.strip_suffix(raison.mot())?.strip_suffix('-')?;
        Some((document.to_string(), raison, instant))
    })
}

/// Ce document, dans une phrase : un brouillon n'a pour nom que des chiffres, qui ne disent rien à personne.
fn nom_a_dire(document: &str) -> String {
    let mut morceaux = document.split('-');
    let chiffres = |m: &str| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit());
    if morceaux.clone().count() == 3
        && morceaux.all(chiffres)
        && document.len() > "2026-12-24".len()
    {
        return "un document sans nom".into();
    }
    format!("« {document} »")
}

/// Le fichier qui dit quand redemander cette copie.
fn garde(copie: &Path) -> PathBuf {
    let mut nom = copie.as_os_str().to_owned();
    nom.push(FIN_DU_VOISIN);
    PathBuf::from(nom)
}

/// Retient de redemander cette copie dans trois jours ; dit si c'est retenu.
fn garder(copie: &Path) -> bool {
    let rappel = super::now_millis().saturating_add(TROIS_JOURS);
    !copie.exists() || std::fs::write(garde(copie), rappel.to_string()).is_ok()
}

/// L'instant où redemander. Plus loin que trois jours, l'horloge a reculé : c'est maintenant.
fn rappel(copie: &Path, maintenant: i64) -> i64 {
    std::fs::read_to_string(garde(copie))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .filter(|&r| r <= maintenant.saturating_add(TROIS_JOURS))
        .unwrap_or(0)
}

/// **Les copies de secours de ce dossier**, la plus ancienne d'abord.
pub fn lister(brouillons: &Path, maintenant: i64) -> Vec<Copie> {
    let Ok(lus) = std::fs::read_dir(brouillons.join(DOSSIER)) else {
        return Vec::new();
    };
    let mut copies: Vec<Copie> = lus
        .flatten()
        .filter_map(|e| {
            let (document, raison, nee) = lire_le_nom(e.file_name().to_str()?)?;
            let chemin = e.path();
            let m = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some(Copie {
                rappel: rappel(&chemin, maintenant),
                octets: m.len(),
                chemin,
                document,
                raison,
                nee,
            })
        })
        .collect();
    copies.sort_by(|a, b| (a.nee, &a.chemin).cmp(&(b.nee, &b.chemin)));
    copies
}

/// Une copie qui s'écrit ailleurs, sur son fil.
struct EnRoute {
    copie: PathBuf,
    vers: PathBuf,
    reponse: Receiver<std::io::Result<()>>,
}

/// **Ce que Glucose sait des copies à demander.**
#[derive(Default)]
pub struct Copies {
    /// L'instant de la prochaine demande ; rien à demander, rien.
    prochaine: Option<i64>,
    en_route: Option<EnRoute>,
    /// Ce qui vient d'arriver à cette copie, que sa prochaine question dira.
    note: Option<(PathBuf, String)>,
}

impl Copies {
    /// Relit le dossier : quand demander ?
    pub fn relire(&mut self, brouillons: &Path) {
        let copies = lister(brouillons, super::now_millis());
        self.prochaine = copies.iter().map(|c| c.rappel).min();
    }

    /// Une copie s'écrit-elle ailleurs en ce moment ?
    #[cfg(test)]
    pub(crate) fn en_route(&self) -> bool {
        self.en_route.is_some()
    }
}

/// **Écrit la copie là-bas, et la relit** : le même contenu, octet pour octet, ou une erreur.
fn ecrire_ailleurs(copie: &Path, vers: &Path) -> std::io::Result<()> {
    super::atomic::copier_d_un_bloc(copie, vers)?;
    if meme_contenu(copie, vers)? {
        return Ok(());
    }
    Err(std::io::Error::other(
        "ce qui est écrit là-bas ne se relit pas pareil",
    ))
}

/// Ces deux fichiers disent-ils la même chose, octet pour octet ?
pub(crate) fn meme_contenu(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Le fichier écrit ailleurs : le nom choisi, avec l'extension d'une copie.
pub(crate) fn fichier_ailleurs(choisi: PathBuf) -> PathBuf {
    if est_une_copie(&choisi) {
        return choisi;
    }
    if (choisi.extension()).is_some_and(|e| e == glucose_core::persist::FILE_EXTENSION) {
        return choisi.with_extension(EXTENSION);
    }
    let mut nom = choisi.into_os_string();
    nom.push(format!(".{EXTENSION}"));
    PathBuf::from(nom)
}

impl GlucoseApp {
    /// **À chaque tour de la boucle** : une copie écrite ailleurs a-t-elle fini, et faut-il demander ?
    /// Jamais par-dessus ce qu'il fait — une autre question, un texte, un geste, un sélecteur.
    pub(crate) fn suivre_les_copies(&mut self) {
        self.suivre_la_copie_en_route();
        let maintenant = super::now_millis();
        let occupe = self.ui.question.is_some()
            || self.editing_session.is_some()
            || self.un_geste_suit_le_curseur()
            || self.disque.copies.en_route.is_some();
        if occupe || (self.disque.copies.prochaine).is_none_or(|p| p > maintenant) {
            return;
        }
        let copies = lister(&self.disque.brouillons, maintenant);
        let note = self.disque.copies.note.take();
        let dite = |c: &&Copie| note.as_ref().is_some_and(|(n, _)| *n == c.chemin);
        let copie = (copies.iter().find(dite))
            .or_else(|| copies.iter().find(|c| c.rappel <= maintenant))
            .cloned();
        // Posée une fois : sa réponse relira le dossier. Sans réponse, le lancement suivant.
        self.disque.copies.prochaine = None;
        if let Some(copie) = copie {
            let note = note.filter(|(n, _)| *n == copie.chemin).map(|(_, dit)| dit);
            self.demander_pour_la_copie(copie, note);
        }
    }

    fn demander_pour_la_copie(&mut self, copie: Copie, note: Option<String>) {
        let poids = super::alleger::mo(copie.octets);
        let quand = crate::plateforme::heure::heure_locale(copie.nee)
            .map_or_else(String::new, |h| format!(" ({h})"));
        let avant = match copie.raison {
            Raison::Allegement => "d'alléger",
            Raison::Reparation => "de réparer",
        };
        let etat = format!(
            "Avant {avant} {}, Glucose en a gardé une copie entière{quand} : {poids}. Ton \
             document n'en a pas besoin pour s'ouvrir. Gardée, elle te sera redemandée dans 3 \
             jours ; supprimée, elle ne revient pas.",
            nom_a_dire(&copie.document)
        );
        // Au téléphone, la feuille de partage tient lieu de sélecteur (PARTAGE-2).
        let ailleurs = match crate::plateforme::partager::disponible() {
            true => "Partager…",
            false => "Enregistrer ailleurs…",
        };
        let question = Question {
            titre: "Que faire de la copie de secours ?".into(),
            texte: note.map_or(etat.clone(), |n| format!("{n}\n\n{etat}")),
            // Entrée garde : l'évidence n'est jamais à ce qui détruit.
            choix: vec![
                ("La garder encore 3 jours".to_string(), GARDER),
                (ailleurs.to_string(), AILLEURS),
                (format!("La supprimer ({poids})"), SUPPRIMER),
            ],
            // Muette cinq secondes : une autre copie se demande au même endroit, et le second clic
            // d'un double-clic l'emporterait sans qu'il l'ait lue.
            retenue: Some(Retenue::des_maintenant(SUPPRIMER)),
            ..Default::default()
        };
        self.demander(question, Suite::CopieDeSecours(copie.chemin));
    }

    /// Sa réponse, pour cette copie.
    pub(crate) fn repondre_a_la_copie(&mut self, copie: PathBuf, reponse: Reponse) {
        match reponse {
            // Un rappel qui ne s'écrit pas (disque plein) : la question se tait jusqu'au prochain
            // lancement, au lieu de revenir aussitôt. La copie, elle, est là.
            GARDER if !garder(&copie) => return,
            GARDER => {}
            AILLEURS => return self.choisir_ou_va_la_copie(copie),
            SUPPRIMER => self.supprimer_la_copie(&copie),
            _ => return,
        }
        self.relire_les_copies();
    }

    pub(crate) fn relire_les_copies(&mut self) {
        let brouillons = self.disque.brouillons.clone();
        self.disque.copies.relire(&brouillons);
    }

    /// **Le seul endroit où une copie part**, et c'est lui qui l'a demandé.
    fn supprimer_la_copie(&mut self, copie: &Path) {
        let fait = if self.project_path.as_deref() == Some(copie) {
            Err("elle est ouverte en ce moment".to_string())
        } else {
            match std::fs::remove_file(copie) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        };
        match fait {
            Ok(()) => {
                let _ = std::fs::remove_file(garde(copie));
            }
            Err(e) => self.noter_pour_la_copie(copie, format!("Elle n'est pas supprimée : {e}.")),
        }
    }

    /// Ce que la prochaine question de cette copie dira d'abord.
    fn noter_pour_la_copie(&mut self, copie: &Path, dit: String) {
        self.disque.copies.note = Some((copie.to_path_buf(), dit));
    }

    fn choisir_ou_va_la_copie(&mut self, copie: PathBuf) {
        let lu = (copie.file_name().and_then(|n| n.to_str())).and_then(lire_le_nom);
        let nom = lu.map_or("copie".to_string(), |(document, _, _)| document);
        let nom = format!("{nom}.{EXTENSION}");
        if crate::plateforme::partager::disponible() {
            let vers = self.a_partager(&nom);
            return self.ecrire_la_copie_ailleurs(copie, vers);
        }
        let fichier = crate::dialogue::fichier()
            .filtre("Copie de secours de Glucose", &[EXTENSION])
            .nom(nom);
        let demande = super::choix::Demande::CopieDeSecours(copie);
        self.demander_un_fichier(fichier, crate::dialogue::Mode::Enregistrer, demande);
    }

    /// **L'écrit là-bas**, sur un fil : une clé USB prend son temps, l'écran ne l'attend pas.
    pub(crate) fn ecrire_la_copie_ailleurs(&mut self, copie: PathBuf, choisi: PathBuf) {
        let vers = fichier_ailleurs(choisi);
        let dossier = |c: &Path| c.parent().and_then(|p| p.canonicalize().ok());
        if dossier(&vers) == dossier(&copie) {
            let dit = "Elle est déjà dans ce dossier : choisis-en un autre.".to_string();
            self.noter_pour_la_copie(&copie, dit);
            return self.relire_les_copies();
        }
        let (envoi, reponse) = std::sync::mpsc::channel();
        let reveil = self.lancement.reveil.clone();
        let (de, a) = (copie.clone(), vers.clone());
        std::thread::spawn(move || {
            let _ = envoi.send(ecrire_ailleurs(&de, &a));
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
        self.disque.copies.en_route = Some(EnRoute {
            copie,
            vers,
            reponse,
        });
    }

    fn suivre_la_copie_en_route(&mut self) {
        let Some(e) = &self.disque.copies.en_route else {
            return;
        };
        let fait = match e.reponse.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(fait) => fait.map_err(|e| e.to_string()),
            Err(TryRecvError::Disconnected) => Err("l'écriture s'est arrêtée".to_string()),
        };
        let Some(e) = self.disque.copies.en_route.take() else {
            return;
        };
        let dit = match fait {
            Ok(()) if e.vers.starts_with(&self.disque.partages) => {
                self.offrir_si_partage(&e.vers);
                "Elle est offerte au partage. Celle d'ici est toujours là.".to_string()
            }
            Ok(()) => format!(
                "C'est fait : elle est aussi là, relue et identique — {}. Pour la revoir un jour, \
                 dépose-la sur les onglets de Glucose.",
                e.vers.display()
            ),
            Err(raison) => format!("Elle n'a pas pu s'écrire là-bas : {raison}."),
        };
        // La question revient, sur celle d'ici : l'avoir ailleurs n'est pas l'effacer.
        self.noter_pour_la_copie(&e.copie, dit);
        self.disque.copies.prochaine = Some(0);
    }
}
