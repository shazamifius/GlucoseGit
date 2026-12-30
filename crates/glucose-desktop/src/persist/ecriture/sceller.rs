//! **Les octets des images, confiés au scribe** : ce qui entre dans le document avant le geste qui le
//! pose, et d'où le scribe le lira.

use super::Ecriture;
use crate::persist::objets::{Objets, Source};
use crate::persist::scribe::{Octets, Ordre};
use glucose_core::miroir_disque::images_hors_du_disque;
use glucose_core::persist::histoire::{self, nature};
use glucose_core::store::journal::Provenances;
use glucose_core::types::{BoardImage, NomsDesPhotos, Project};
use std::path::PathBuf;
use std::sync::Arc;

impl Ecriture {
    /// Confie au scribe les octets d'une image qui n'est pas encore dans le document.
    pub(super) fn sceller(&mut self, img: &BoardImage, objets: &Objets) {
        if let Some(cle) = img.src.as_deref() {
            self.sceller_la_cle(cle, objets);
        }
    }

    /// **L'affiche d'une vidéo gardée à côté** se scelle, elle : la vidéo reste dehors, sa
    /// première image entre au document (fiche 195).
    pub(super) fn sceller_l_affiche(&mut self, img: &BoardImage, objets: &Objets) {
        if let Some(cle) = img.affiche.as_deref() {
            self.sceller_la_cle(cle, objets);
        }
    }

    /// Dit d'où viennent les mots collés, avant le geste qui les pose.
    pub fn origines(&mut self, provenances: &Provenances) {
        for o in provenances.apprises() {
            if self.origines_ecrites.insert(o.mots) {
                self.envoyer(nature::ORIGINE, histoire::contenu_origine(&o));
            }
        }
    }

    /// Écrit le nom de cette photo, à côté de son lien, si le fichier ne le dit pas déjà (fiche 329).
    fn ecrire_le_nom(&mut self, cle: &str, noms: &NomsDesPhotos) {
        let dit = self.noms_ecrits.retenu(cle);
        let Some(nom) = noms.retenu(cle).filter(|n| dit != Some(n)) else {
            return;
        };
        self.envoyer(nature::NOM, histoire::contenu_nom(cle, nom));
        self.noms_ecrits.retenir(cle, nom);
    }

    pub(super) fn sceller_la_cle(&mut self, cle: &str, objets: &Objets) {
        self.ecrire_le_nom(cle, &objets.noms());
        if self.confiees.contains(cle) || objets.est_scellee(cle) {
            return;
        }
        let Some(octets) = octets_a_sceller(cle, objets) else {
            return;
        };
        self.confiees.insert(cle.to_string());
        self.scribe.envoyer(Ordre::Sceller {
            cle: cle.to_string(),
            octets,
        });
    }

    /// **Un fichier qu'on vient de lire** se confie sans être regardé de nouveau : dix mille questions
    /// à un disque réseau figeraient l'écran. Le scribe refuse lui-même ce qui ne se montre pas.
    pub fn sceller_un_fichier_lu(&mut self, cle: &str, chemin: PathBuf, objets: &Objets) {
        self.ecrire_le_nom(cle, &objets.noms());
        if self.confiees.insert(cle.to_string()) {
            self.scribe.envoyer(Ordre::Sceller {
                cle: cle.to_string(),
                octets: Octets::Chemin(chemin),
            });
        }
    }

    /// Scelle des octets qui ne viennent d'aucun fichier — une image d'un vieux document
    /// Tauri, portée en base64 par le document lui-même.
    pub fn sceller_des_octets(&mut self, cle: &str, octets: Arc<Vec<u8>>) {
        self.confiees.insert(cle.to_string());
        self.scribe.envoyer(Ordre::Sceller {
            cle: cle.to_string(),
            octets: Octets::Memoire(octets),
        });
    }

    /// Scelle chaque image du projet qui ne l'est pas encore : un document ouvert dont
    /// certaines images vivaient encore hors de lui, un document importé.
    pub fn sceller_tout(&mut self, projet: &Project, objets: &Objets) {
        // Une photo d'un miroir du disque y reste (DISQUE-1, fiche 164).
        for img in images_hors_du_disque(projet) {
            self.sceller(img, objets);
        }
        for img in projet.toutes_les_images() {
            self.sceller_l_affiche(img, objets);
        }
    }
}

/// **D'où le scribe lira les octets de cette clé**, selon ce que le registre en sait — ou
/// rien : une image déjà scellée, introuvable, ou un fichier vide, qui n'est jamais une image
/// (COLLER-2).
fn octets_a_sceller(cle: &str, objets: &Objets) -> Option<Octets> {
    Some(match objets.source(cle) {
        Some(Source::Tranche { .. }) => return None,
        // Les octets d'une image importée : dans son document d'origine (BOARDS-2).
        Some(Source::Ailleurs {
            fichier,
            empreinte,
            offset,
            longueur,
        }) => Octets::Tranche {
            fichier,
            empreinte,
            offset,
            longueur,
        },
        // Des octets qu'un document de Tauri portait en base64.
        Some(Source::Memoire(octets)) => Octets::Memoire(octets),
        // Une image collée : le scribe attend ses octets à leur place dans la file (COLLER-3).
        Some(Source::Promise(p)) => Octets::Promis(p),
        Some(Source::Fichier(chemin)) => return fichier_non_vide(chemin),
        // Il reste dehors ; et une clé inconnue n'est jamais un chemin.
        Some(Source::Dehors(_)) | None => return None,
    })
}

fn fichier_non_vide(chemin: PathBuf) -> Option<Octets> {
    std::fs::metadata(&chemin)
        .is_ok_and(|m| m.is_file() && m.len() > 0)
        .then_some(Octets::Chemin(chemin))
}
