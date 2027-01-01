//! **DOCUMENTS-2 — renommer, dupliquer, jeter un document** (fiches 57 et 732).
//!
//! Un appui long sur un document de la liste (APPUI-1), ou le clic droit, demande ce qu'on en fait — comme dans
//! Infinite Painter et Concepts —, et la liste revient ensuite : le résultat se voit là où on
//! l'a demandé. Jeter se défait ([`super::jeter`]).
//!
//! # Le document ouvert
//!
//! Son scribe y écrit, geste après geste. Le renommer passe donc par « Enregistrer sous » —
//! copier le fichier, histoire comprise, et continuer dans la copie (HISTOIRE-1) —, puis
//! effacer l'ancien ; le dupliquer attend que le scribe ait tout posé sur le disque ; le
//! jeter ouvre d'abord un document vierge, qui le remplace sous les yeux.

use super::nom_de;
use crate::app::GlucoseApp;
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::persist::FILE_EXTENSION;
use glucose_core::text::Selection;
use std::path::{Path, PathBuf};

/// Ce qu'un nom de document ne porte pas : `/`, qu'aucun système n'accepte, et ce que Windows
/// refuse — un document part un jour vers un autre appareil.
const INTERDITS: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// **La longueur d'un nom, en caractères** : un nom de fichier tient en 255 octets partout, son
/// extension et son point compris, et un caractère en prend jusqu'à quatre.
const LONGUEUR_MAX: usize = (255 - 1 - FILE_EXTENSION.len()) / 4;

/// **Le nom qu'on peut donner à un document**, tiré de ce qu'on a tapé — ou pourquoi non.
pub(crate) fn nom_valide(brut: &str) -> Result<String, String> {
    let nom = brut.trim();
    let extension = format!(".{FILE_EXTENSION}");
    let nom = nom.strip_suffix(extension.as_str()).unwrap_or(nom).trim();
    if nom.is_empty() {
        return Err("Un document a besoin d'un nom.".into());
    }
    if let Some(c) = nom.chars().find(|c| INTERDITS.contains(c)) {
        return Err(format!("Un nom ne peut pas contenir « {c} »."));
    }
    if nom.chars().any(char::is_control) {
        return Err("Un nom ne peut pas contenir de caractère invisible.".into());
    }
    // « . » et « .. » désignent des dossiers ; un point au bout, Windows le retire en silence.
    if nom.starts_with('.') || nom.ends_with('.') {
        return Err("Un nom ne commence ni ne finit par un point.".into());
    }
    if nom.chars().count() > LONGUEUR_MAX {
        return Err(format!("Un nom tient en {LONGUEUR_MAX} caractères."));
    }
    Ok(nom.to_string())
}

/// **Les noms d'une copie, dans l'ordre** : « X copie », puis « X copie 2 »… La copie prend le
/// premier libre d'un seul geste ([`crate::persist::atomic::copier_sous_un_nom_libre`]) ; ceux
/// qu'on voit pris sont sautés d'avance, sans que la sûreté en dépende (🐞 116).
pub(crate) fn noms_de_copie(chemin: &Path) -> impl Iterator<Item = PathBuf> {
    let nom = nom_de(chemin);
    let dossier = chemin.parent().unwrap_or(Path::new("")).to_path_buf();
    (1u32..)
        .map(move |n| match n {
            1 => format!(" copie.{FILE_EXTENSION}"),
            n => format!(" copie {n}.{FILE_EXTENSION}"),
        })
        .map(move |suite| dossier.join(crate::persist::atomic::nom_suivi_de(&nom, &suite)))
        .filter(|p| !p.exists())
}

impl GlucoseApp {
    /// **Ce qu'on fait de ce document** : la question de l'appui long.
    pub(crate) fn gerer_un_document(&mut self, chemin: PathBuf) {
        let mut choix = vec![
            ("Renommer…".into(), Reponse::Choix(0)),
            ("Dupliquer".into(), Reponse::Choix(1)),
        ];
        if crate::plateforme::partager::disponible() {
            choix.push((
                "Garder une copie hors de Glucose…".into(),
                Reponse::Choix(3),
            ));
        }
        choix.extend([
            ("Jeter".into(), Reponse::Choix(2)),
            ("Annuler".into(), Reponse::Annuler),
        ]);
        let question = Question {
            titre: format!("« {} »", nom_de(&chemin)),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Gerer(chemin));
    }

    /// La réponse à [`Self::gerer_un_document`] ; « Annuler » rend la liste.
    pub(crate) fn suivre_la_gestion(&mut self, chemin: PathBuf, reponse: Reponse) {
        match reponse {
            Reponse::Choix(0) => {
                let nom = nom_de(&chemin);
                self.demander_un_nom(chemin, nom, String::new());
            }
            Reponse::Choix(1) => self.dupliquer_le_document(&chemin),
            Reponse::Choix(2) => self.jeter_le_document(&chemin),
            Reponse::Choix(3) => self.sortir_les_documents(&[chemin]),
            _ => self.choisir_un_document(),
        }
    }

    /// Le nom à donner, dans un champ que le clavier remplit — tout sélectionné, comme partout :
    /// la première lettre tapée remplace l'ancien nom. `pourquoi` dit, au-dessus du champ, ce
    /// qui n'allait pas dans le nom d'avant.
    pub(crate) fn demander_un_nom(&mut self, chemin: PathBuf, nom: String, pourquoi: String) {
        let selection = Selection::all(&nom);
        let question = Question {
            titre: "Renommer".into(),
            texte: pourquoi,
            champ: Some(Champ {
                texte: nom,
                selection,
            }),
            choix: vec![
                ("Renommer".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Renommer(chemin));
    }

    /// **Renomme ce document** du nom tapé. Un nom refusé, ou déjà pris, se redemande avec ce
    /// qu'on avait tapé — rien n'est perdu de la saisie.
    pub(crate) fn renommer_le_document(&mut self, chemin: &Path, brut: &str) {
        let nom = match nom_valide(brut) {
            Ok(nom) => nom,
            Err(pourquoi) => {
                self.demander_un_nom(chemin.to_path_buf(), brut.to_string(), pourquoi);
                return;
            }
        };
        let cible = chemin.with_file_name(format!("{nom}.{FILE_EXTENSION}"));
        if cible == chemin {
            self.montrer_les_documents(None);
            return;
        }
        if cible.exists() {
            let pourquoi = format!("Un document s'appelle déjà « {nom} ».");
            self.demander_un_nom(chemin.to_path_buf(), nom, pourquoi);
            return;
        }
        let fait = self.changer_de_nom(chemin, &cible);
        if fait.is_ok() {
            self.disque.recents.suivre(chemin, &cible);
        }
        let arrive = match fait {
            Ok(None) => format!("Renommé « {nom} »."),
            Ok(Some(reste)) => format!("Renommé « {nom} ». {reste}"),
            Err(e) => format!("« {} » n'a pas pu être renommé : {e}", nom_de(chemin)),
        };
        self.montrer_les_documents(Some(arrive));
    }

    /// Le fichier change de nom ; s'il est ouvert, son écriture le suit. Rend ce qu'il faut dire si l'ancien reste.
    fn changer_de_nom(
        &mut self,
        chemin: &Path,
        cible: &Path,
    ) -> Result<Option<&'static str>, String> {
        if self.project_path.as_deref() != Some(chemin) {
            let frappe = crate::persist::scribe::chemin_de_saisie(&self.disque.brouillons, chemin);
            if crate::persist::scribe::abri::quelque_chose_attend(&frappe) {
                // Ce que son disque avait refusé, ou des photos, l'attendent sous ce nom-là.
                return Err("des changements attendent d'y être écrits, ouvre-le d'abord".into());
            }
            crate::persist::atomic::renommer_sans_ecraser(chemin, cible)
                .map_err(|e| e.to_string())?;
            self.ce_qui_est_pose_suit(&chemin.to_string_lossy(), &cible.to_string_lossy());
            self.la_salle_suit(Some(&chemin.display().to_string()), cible);
            self.oublier_la_salle(chemin);
            return Ok(None);
        }
        let quitte = self.changer_le_nom_du_document(cible.to_path_buf());
        if self.project_path.as_deref() != Some(cible) {
            return Err("sa copie n'a pas pu prendre ce nom".into());
        }
        // Il ne s'efface que s'il était encore le nôtre : ce qui ne s'écrivait plus sur place garde ce qui n'a pas pu se montrer
        // (🐞 100), et un autre programme a pu y poser sa version (🐞 281). Il garde alors sa salle aussi.
        match quitte.filter(|q| q == chemin) {
            Some(q) => {
                std::fs::remove_file(q).map_err(|e| format!("l'ancien fichier reste : {e}"))?
            }
            None if chemin.exists() => {
                return Ok(Some(
                    "L'ancien fichier reste, entier : tu n'écrivais plus dedans.",
                ))
            }
            None => {}
        }
        self.oublier_la_salle(chemin);
        Ok(None)
    }

    /// **Duplique ce document** sous « X copie », rangé à côté.
    pub(crate) fn dupliquer_le_document(&mut self, chemin: &Path) {
        // Le document ouvert : ce que son scribe tient encore se pose d'abord sur le disque. S'il
        // n'y parvient pas, la copie serait peut-être incomplète : rien ne se copie, et on le dit,
        // comme la fermeture (🐞 115).
        if self.project_path.as_deref() == Some(chemin) {
            self.consigner();
            let ecrit = self.disque.ecriture.as_ref().map(|e| e.synchroniser());
            if let Some(Err(e)) = ecrit {
                let dit = format!("« {} » n'a pas été dupliqué : {e}.", nom_de(chemin));
                self.montrer_les_documents(Some(dit));
                return;
            }
        }
        let copie = crate::persist::atomic::copier_sous_un_nom_libre(chemin, noms_de_copie(chemin));
        let arrive = match copie {
            Ok(cible) => {
                // Une copie est à soi : écrite dans la salle de l'original, elle le changerait.
                self.oublier_la_salle(&cible);
                self.ce_qui_est_pose_suit(&chemin.to_string_lossy(), &cible.to_string_lossy());
                format!("« {} » est rangé dans les documents.", nom_de(&cible))
            }
            Err(e) => format!("« {} » n'a pas pu être dupliqué : {e}", nom_de(chemin)),
        };
        self.montrer_les_documents(Some(arrive));
    }
}

#[cfg(test)]
mod tests;
