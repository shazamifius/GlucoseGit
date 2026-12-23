//! **« Garder ses photos dans le document »** (fiche 504) : un dossier lâché devient son miroir
//! (DISQUE-1), et ses photos restent sur le disque. Envoyé ailleurs, ou le dossier parti, le document
//! ne les a plus. Ce geste le fait dossier du document : rien ne bouge à l'écran, il ne relit plus le
//! disque, et ses photos s'écrivent avec le reste.
//!
//! Un niveau, celui qu'on a vu : ses sous-dossiers restent des miroirs, chacun avec son geste. Un
//! arbre de vingt mille photos n'entre pas dans un document par surprise.

use super::Store;
use crate::miroir_disque::{reste_dehors, tableaux_du_disque};
use crate::types::CanvasFolder;

/// **Ce qu'un dossier vient de garder** : son nom, les photos qui entrent (leur source), et combien
/// de ses sous-dossiers restent sur le disque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Garde {
    pub nom: String,
    pub photos: Vec<String>,
    pub sous_dossiers: usize,
}

impl Store {
    /// Le miroir dont on garderait les photos, et le tableau qui le porte : le seul dossier choisi,
    /// sinon celui où l'on est.
    fn miroir_a_garder(&self) -> Option<(&str, &CanvasFolder)> {
        let actif = self.active_board_id();
        if let Some((id, _)) = self.dossier_choisi_et_son_nom() {
            return Some((actif, self.board(actif)?.dossier(id)?));
        }
        let (parent, id) = self.folder_stack.last()?;
        let f = self.board(parent)?.dossier(id)?;
        (f.child_board_id == actif).then_some((parent, f))
    }

    /// **Les photos qu'on garderait** : celles que montre du disque un miroir déjà lu. Aucune : rien à
    /// proposer (APPLIQUE-1).
    pub fn photos_a_garder(&self) -> Vec<String> {
        self.miroir_a_garder()
            .map_or_else(Vec::new, |(_, f)| self.photos_du_disque(f))
    }

    fn photos_du_disque(&self, f: &CanvasFolder) -> Vec<String> {
        let Some(b) = self.board(&f.child_board_id) else {
            return Vec::new();
        };
        if f.mirror_source.is_none() {
            return Vec::new();
        }
        let disque = tableaux_du_disque(&self.project);
        let dehors =
            |i: &&crate::types::BoardImage| !i.video.a_cote && reste_dehors(&disque, &b.id, i);
        let photos = b.images.iter().filter(dehors);
        photos.filter_map(|i| i.src.clone()).collect()
    }

    /// **Le miroir devient un dossier du document**, en un geste. Rend ce qu'il garde, pour que
    /// l'application en écrive les octets ; rien s'il n'y a pas de photo à garder.
    pub fn garder_les_photos(&mut self) -> Option<Garde> {
        let (parent, f) = self.miroir_a_garder()?;
        let photos = self.photos_du_disque(f);
        if photos.is_empty() {
            return None;
        }
        let dedans = &self.board(&f.child_board_id)?.folders;
        let garde = Garde {
            nom: f.name.clone(),
            photos,
            sous_dossiers: dedans.iter().filter(|d| d.mirror_source.is_some()).count(),
        };
        let (parent, id) = (parent.to_string(), f.id.clone());
        self.update_folder(&parent, &id, |f| f.mirror_source = None);
        Some(garde)
    }
}

#[cfg(test)]
mod tests;
