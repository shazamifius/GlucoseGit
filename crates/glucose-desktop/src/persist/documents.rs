//! **DOCUMENTS-1 — les documents que Glucose range** (fiche 56 ; au bureau aussi depuis la 743).
//!
//! Glucose fait comme les applications de dessin du téléphone (Infinite Painter,
//! Concepts, Procreate) : **rien ne se demande, tout se garde**. Un travail sans nom qu'on quitte
//! se range dans le dossier des documents de Glucose, sous ses premiers mots (fiche 743), et il s'y écrit désormais geste après
//! geste comme tout document nommé.

use crate::app::GlucoseApp;
use crate::interactions::tools;
use glucose_core::persist::FILE_EXTENSION;
use std::path::{Path, PathBuf};

mod gestion;
pub(crate) mod jeter;
pub(crate) mod recus;
pub mod sortir;

/// **Les noms où ranger, dans l'ordre** : `Courses.glucose`, puis « Courses 2 », « Courses 3 »… Ceux qu'on voit pris sont sautés
/// d'avance, sans que la sûreté en dépende ([`GlucoseApp::ranger_sous`]).
pub(crate) fn noms_libres(dossier: &Path, nom: &str) -> impl Iterator<Item = PathBuf> {
    let (dossier, nom) = (dossier.to_path_buf(), nom.to_string());
    (1u32..)
        .map(|n| match n {
            1 => format!(".{FILE_EXTENSION}"),
            n => format!(" {n}.{FILE_EXTENSION}"),
        })
        .map(move |suite| dossier.join(crate::persist::atomic::nom_suivi_de(&nom, &suite)))
        .filter(|chemin| !chemin.exists())
}

/// Le nom d'un travail qui n'a aucun mot : le jour de cet instant, « 1er janvier 2027 ».
pub(crate) fn nom_du_jour(instant: i64) -> String {
    crate::plateforme::heure::heure_locale(instant)
        .map_or_else(|| super::UNTITLED.to_string(), |h| h.jour_en_mots())
}

/// Ces deux fichiers sont-ils la copie l'un de l'autre ? Le poids seul confondait deux fenêtres qui se rangent au même instant.
fn memes_octets(a: &Path, b: &Path) -> bool {
    use std::io::{BufRead, BufReader};
    let (Ok(a), Ok(b)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    let (mut a, mut b) = (BufReader::new(a), BufReader::new(b));
    loop {
        let (Ok(x), Ok(y)) = (a.fill_buf(), b.fill_buf()) else {
            return false;
        };
        let n = x.len().min(y.len());
        if x[..n] != y[..n] || (n == 0 && x.len() != y.len()) {
            return false;
        }
        if n == 0 {
            return true;
        }
        a.consume(n);
        b.consume(n);
    }
}

/// Prend ce nom d'un seul geste, d'un fichier vide ; un nom pris est refusé.
fn reserver(place: &Path) -> std::io::Result<()> {
    let mut neuf = std::fs::OpenOptions::new();
    neuf.write(true).create_new(true).open(place).map(drop)
}

/// Le nom d'un document, tel que la liste le montre : son fichier, sans l'extension.
pub(crate) fn nom_de(chemin: &Path) -> String {
    chemin
        .file_stem()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Combien de documents la liste montre au plus : ce qu'un téléphone tient debout, en
/// rangées de 48 points, sous son titre.
pub(crate) const MONTRES: usize = 10;

/// **Les documents de ce dossier**, du plus récemment touché au plus ancien.
pub(crate) fn les_documents(dossier: &Path) -> Vec<PathBuf> {
    let documents = les_documents_dates(dossier).into_iter();
    documents.map(|(_, p)| p).collect()
}

/// Les mêmes, chacun avec l'instant où il a été touché.
pub(crate) fn les_documents_dates(dossier: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut documents: Vec<(std::time::SystemTime, PathBuf)> = entrees
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(FILE_EXTENSION))
        })
        .map(|p| {
            let quand = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (quand, p)
        })
        .collect();
    documents.sort_by_key(|(quand, _)| std::cmp::Reverse(*quand));
    documents
}

impl GlucoseApp {
    /// **« Ouvrir un document… »** : la palette de ses documents (RECENTS-1) — au bureau, les
    /// récents, les introuvables, ceux qu'il n'a jamais ouverts, et « Parcourir ce PC… » ; au
    /// téléphone, les documents rangés, du plus récent au plus ancien (DOCUMENTS-1, RECENTS-2).
    pub(crate) fn choisir_un_document(&mut self) {
        self.montrer_les_documents(None);
    }

    /// **« Importer un document… » au téléphone** (ACCES-1) : les documents rangés, sauf celui
    /// qu'on regarde ; celui qu'on touche s'ajoute en onglets (BOARDS-2).
    pub(crate) fn montrer_les_documents_a_ajouter(&mut self) {
        use crate::ui::question::{Question, Reponse, Suite};
        let mut documents: Vec<PathBuf> = les_documents(&self.disque.documents)
            .into_iter()
            .filter(|p| self.project_path.as_deref() != Some(p.as_path()))
            .collect();
        documents.truncate(MONTRES);
        let mut choix: Vec<(String, Reponse)> = documents
            .iter()
            .enumerate()
            .map(|(i, p)| (nom_de(p), Reponse::Choix(i)))
            .collect();
        choix.push(("Annuler".into(), Reponse::Annuler));
        let texte = if documents.is_empty() {
            "Aucun autre document rangé."
        } else {
            "Ses tableaux s'ajoutent ici, en onglets."
        };
        let question = Question {
            titre: "Importer un document".into(),
            texte: texte.into(),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Ajouter(documents));
    }

    /// **« Enregistrer » du menu** (ACCES-1) : `Ctrl+S` au bureau ; au téléphone, un travail
    /// sans nom se range d'abord dans les documents — il n'y a pas de dossier à demander.
    pub(crate) fn enregistrer_depuis_le_menu(&mut self) {
        if self.ui.documents_ranges && self.project_path.is_none() {
            self.ranger_dans_les_documents();
            return;
        }
        self.save_project();
    }

    /// **« Enregistrer sous… » du menu** : `Ctrl+Maj+S` au bureau ; au téléphone, sans dossiers,
    /// c'est lui donner un autre nom — rangé d'abord s'il n'en a pas (DOCUMENTS-2).
    pub(crate) fn enregistrer_sous_depuis_le_menu(&mut self) {
        if !self.ui.documents_ranges {
            self.save_project_as();
            return;
        }
        if self.project_path.is_none() && !self.ranger_dans_les_documents() {
            return;
        }
        if let Some(chemin) = self.project_path.clone() {
            let nom = nom_de(&chemin);
            self.demander_un_nom(chemin, nom, String::new());
        }
    }

    /// **Le nom d'un travail qui n'en a pas** : celui du document d'où il vient (un import), sinon ses premiers mots.
    pub(crate) fn nom_propose(&self) -> Option<String> {
        let projet = &self.store.project;
        let neufs = ["", super::UNTITLED, crate::chemins::NOM_D_UN_DOCUMENT_NEUF];
        let donne = projet.name.trim();
        (!neufs.contains(&donne))
            .then(|| glucose_core::copie_md::nom_sur(donne))
            .or_else(|| {
                let siens = [
                    &tools::DE_NAISSANCE[..],
                    &crate::mots_d_accueil::ses_textes()[..],
                ]
                .concat();
                glucose_core::store::premiers_mots(projet, &siens)
            })
    }

    /// Celui sous lequel il se range. Un document qu'on n'écrivait plus à sa place garde le sien, et dit que c'est notre version.
    pub(super) fn nom_a_prendre(&self) -> String {
        match &self.project_path {
            Some(p) => format!("{} (ma version)", nom_de(p)),
            None => (self.nom_propose()).unwrap_or_else(|| nom_du_jour(super::now_millis())),
        }
    }

    /// **Range le travail sans nom dans les documents**, sous le premier nom libre, et rend
    /// `true` s'il y est en sûreté — sinon le document reste celui qu'on regarde, et
    /// l'échec s'est dit.
    pub(crate) fn ranger_dans_les_documents(&mut self) -> bool {
        let dossier = self.disque.documents.clone();
        // Un dossier qui ne se crée pas, l'écriture le dira : c'est elle qui rend compte.
        let _ = std::fs::create_dir_all(&dossier);
        self.ranger_sous(noms_libres(&dossier, &self.nom_a_prendre()))
    }

    /// **DOCUMENTS-3 — ranger n'écrase jamais** (fiche 693) : le document prend le premier de ces noms que rien ne porte, et
    /// c'est le geste même qui le refuse. Regarder d'abord laissait un trou : une autre fenêtre, une synchronisation, un
    /// raccourci vers un disque débranché, que `exists` ne voit pas.
    fn ranger_sous(&mut self, noms: impl IntoIterator<Item = PathBuf>) -> bool {
        for place in noms {
            if self.disque.ecriture.is_none() {
                match reserver(&place) {
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    // Réservé, il y naît ; refusé, l'enregistrement dit pourquoi.
                    _ => return self.naitre_a_sa_place(place),
                }
            }
            self.changer_le_nom_du_document(place.clone());
            if self.project_path.as_deref() == Some(place.as_path()) {
                return !self.is_dirty();
            }
            // Refusé, et rien ne porte ce nom, ou seulement notre copie, posée et pas reprise : c'est le disque qui refuse. C'est
            // dit, et un autre nom n'y changerait rien.
            let brouillon = self.disque.ecriture.as_ref().map(|e| e.chemin.as_path());
            let la_notre = brouillon.is_some_and(|b| memes_octets(b, &place));
            if la_notre || std::fs::symlink_metadata(&place).is_err() {
                return false;
            }
        }
        false
    }

    /// **Un travail dont aucun brouillon n'a pu naître** naît sur ce nom réservé ; refusé là aussi, le nom se rend.
    fn naitre_a_sa_place(&mut self, place: PathBuf) -> bool {
        self.save_to(place.clone());
        let ne = self.project_path.as_deref() == Some(place.as_path());
        if !ne && std::fs::metadata(&place).is_ok_and(|m| m.len() == 0) {
            let _ = std::fs::remove_file(&place);
        }
        ne && !self.is_dirty()
    }
}

#[cfg(test)]
mod tests;
