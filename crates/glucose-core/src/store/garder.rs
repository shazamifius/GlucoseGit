//! **« Garder ses photos dans le document »** (fiche 504) : un dossier lâché devient son miroir
//! (DISQUE-1), et ses photos restent sur le disque. Envoyé ailleurs, ou le dossier parti, le document
//! ne les a plus. Ce geste le fait dossier du document : rien ne bouge à l'écran, il ne relit plus le
//! disque, et ses photos s'écrivent avec le reste.
//!
//! **Une photo gardée change de clé** (🐞 242) : dans le miroir, sa clé est le chemin de son fichier, et
//! montre toujours le disque ; dans le document, c'est celle d'un fichier posé. Sous une clé commune, la
//! photo rendue par `Ctrl+Z` montrait encore l'ancienne après une retouche. Son chemin n'y reste pas non
//! plus : il partirait chez les autres.
//!
//! Un niveau, celui qu'on a lu : ses sous-dossiers restent des miroirs, chacun avec son geste. Un
//! arbre de vingt mille photos n'entre pas dans un document par surprise.

use super::miroir_disque::MiroirOuvert;
use super::Store;
use crate::miroir_disque::{reste_dehors, tableaux_du_disque};
use crate::types::{BoardImage, CanvasFolder};
use std::collections::HashMap;

/// **Ce qu'un dossier vient de garder** : son nom, combien de photos entrent, et combien de ses
/// sous-dossiers restent sur le disque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Garde {
    pub nom: String,
    pub photos: usize,
    pub sous_dossiers: usize,
}

impl Store {
    /// Le miroir dont on garderait les photos : le seul dossier choisi, sinon celui où l'on est.
    pub fn miroir_a_garder(&self) -> Option<MiroirOuvert> {
        let Some((id, _)) = self.dossier_choisi_et_son_nom() else {
            let ici = self.miroir_ouvert()?;
            return (ici.tableau == self.active_board_id()).then_some(ici);
        };
        let parent = self.active_board_id();
        let f = self.board(parent)?.dossier(id)?;
        Some(MiroirOuvert {
            parent: parent.to_string(),
            dossier: f.id.clone(),
            tableau: f.child_board_id.clone(),
            source: f.mirror_source.clone()?,
        })
    }

    /// **Les photos que ce miroir montre du disque** : la clé de chacune.
    pub fn photos_du_miroir(&self, m: &MiroirOuvert) -> Vec<String> {
        let photos = self.images_du_miroir(&m.tableau);
        photos.filter_map(|i| i.src.clone()).collect()
    }

    fn images_du_miroir<'a>(&'a self, tableau: &str) -> impl Iterator<Item = &'a BoardImage> {
        let disque = tableaux_du_disque(&self.project);
        let b = self.board(tableau);
        b.into_iter().flat_map(move |b| {
            let dehors = |i: &&BoardImage| !i.video.a_cote && reste_dehors(&disque, &b.id, i);
            b.images.iter().filter(dehors).collect::<Vec<_>>()
        })
    }

    /// **Le miroir devient un dossier du document**, en un geste : chacune de ses photos prend sa
    /// nouvelle clé. Rend ce qu'il garde ; rien, sans photo à garder.
    pub fn garder_les_photos(
        &mut self,
        m: &MiroirOuvert,
        cles: &HashMap<String, String>,
    ) -> Option<Garde> {
        let f: &CanvasFolder = self.board(&m.parent)?.dossier(&m.dossier)?;
        let nom = f.name.clone();
        let photos: Vec<(String, String)> = self
            .images_du_miroir(&m.tableau)
            .filter_map(|i| Some((i.id.clone(), cles.get(i.src.as_deref()?)?.clone())))
            .collect();
        if photos.is_empty() {
            return None;
        }
        let dedans = &self.board(&m.tableau)?.folders;
        let garde = Garde {
            nom,
            photos: photos.len(),
            sous_dossiers: dedans.iter().filter(|d| d.mirror_source.is_some()).count(),
        };
        self.en_un_geste(|s| {
            for (id, cle) in photos {
                s.update_image(&m.tableau, &id, |i| (i.src, i.asset) = (Some(cle), None));
            }
            s.update_folder(&m.parent, &m.dossier, |f| f.mirror_source = None);
        });
        Some(garde)
    }
}

#[cfg(test)]
mod tests;
