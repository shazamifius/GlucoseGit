//! **La miniature d'un document** (MINIATURE-1, fiche 518) : `glucose --miniature <document> <image>
//! <côté>`, que l'explorateur de fichiers appelle lui-même (`outils/paquets/glucose.thumbnailer`).
//!
//! C'est l'export en image ([`super::export::png`]), réduit pour tenir dans un carré : le tableau
//! qu'on regardait en dernier, entier. Rien ne s'ajoute au format : une image rangée dans le fichier
//! l'alourdirait à chaque enregistrement.
//!
//! La liste des documents montre la même ([`super::recents::vignettes`], RECENTS-3).
//!
//! **Un rideau personnel ne s'y voit pas** : c'est un carnet, et une miniature se regarde par-dessus
//! l'épaule. Si l'on y était en dernier, elle montre le premier onglet.
//!
//! # MINIATURE-2 — un document inconnu, que personne n'a demandé d'ouvrir
//!
//! * **Le document seul se lit.** Le registre des photos ne reçoit que les octets que le document
//!   porte ; il ne connaît aucun chemin, et une clé qu'il ignore ne se lit nulle part. Une photo
//!   gardée à côté, un dossier du disque montrent leur cadre vide. Aucun réseau, aucun réglage, aucune
//!   fenêtre, et une seule écriture : l'image demandée.
//! * **Aucune vidéo** : elle passerait par les greffons du système. Son affiche, sinon son cadre.
//! * **La mémoire et le temps sont bornés par le noyau** ([`crate::plateforme::bornes`]).
//! * **Un document abîmé, chiffré ou trop récent n'a pas d'image** : ce qui ne se lit pas ne rend
//!   rien, et l'explorateur garde l'icône de Glucose. Rien d'autre ne se dit.

mod photos;

use super::export::png::{rendre_en_png, Scene};
use super::objets::{Objets, Source};
use crate::renderer::Renderer;
use glucose_core::persist::histoire;
use glucose_core::persist::tauri::{self, projet::Provenance};
use glucose_core::store::journal::reste_ici::{reste, tableaux_d_ici};
use glucose_core::store::Store;
use glucose_core::types::Project;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// **La mémoire d'une miniature** : un nombre de ressenti (1 Gio, le 23/12) — quatre photos de vingt
/// mégapixels décodées à la fois, et le document à côté. Une photo qui n'y tient pas garde son cadre.
const MEMOIRE: u64 = 1 << 30;

/// **La durée d'une miniature**, en secondes : un nombre de ressenti (10, le 23/12). Au-delà, plus
/// d'image du tout.
const DUREE: u32 = 10;

/// **Le temps laissé aux photos** : la moitié de sa durée. Celles qui n'y sont pas gardent leur cadre,
/// et l'autre moitié suffit à dessiner.
pub(super) const PHOTOS: Duration = Duration::from_secs(DUREE as u64 / 2);

/// Le plus grand côté qu'un explorateur demande (« xx-large », la norme des miniatures).
const COTE_MAX: u32 = 1024;

/// **Écrit la miniature de ce document** ; rend le code de sortie : 0, ou 1 s'il n'y a pas d'image.
pub fn executer(document: &Path, image: &Path, cote: u32) -> i32 {
    let faite = crate::plateforme::bornes::poser(MEMOIRE, DUREE)
        .ok()
        .and_then(|()| dessiner(document, cote, Instant::now() + PHOTOS))
        .is_some_and(|png| std::fs::write(image, png).is_ok());
    i32::from(!faite)
}

/// **Le tableau de ce document, en PNG**, dans un carré de ce côté ; les photos lues avant `limite`.
pub fn dessiner(document: &Path, cote: u32, limite: Instant) -> Option<Vec<u8>> {
    let (projet, objets) = lire(document)?;
    du_projet(projet, &objets, cote, limite)
}

/// La même, d'un projet déjà lu : ses photos sont dans `objets`, et nulle part ailleurs.
pub(crate) fn du_projet(
    projet: Project,
    objets: &Arc<Objets>,
    cote: u32,
    limite: Instant,
) -> Option<Vec<u8>> {
    let mut store = Store::new(String::new());
    store.load_project(projet);
    let tableau = a_montrer(&store)?;
    store.try_set_active_board_id(tableau).ok()?;
    let mut moteur = Renderer::new();
    // Un registre vide : le moteur ne demande jamais une photo lui-même.
    moteur
        .magasin
        .atelier
        .brancher_les_objets(Objets::nouveau());
    let scene = Scene::reduite(moteur.telle_que_montree(store), cote.clamp(1, COTE_MAX))?;
    let echelle = scene.vue.scale;
    for (cle, photo) in photos::lire(scene.store.active_board()?, echelle, objets, limite) {
        moteur.magasin.poser_reduite(cle, photo);
    }
    let mut png = Vec::new();
    let vue = (scene.vue, scene.largeur, scene.hauteur);
    let hauteur = scene.hauteur;
    rendre_en_png(
        &mut moteur,
        &scene.store,
        vue,
        hauteur,
        &mut png,
        &mut |_| Ok(()),
    )
    .ok()?;
    Some(png)
}

/// Le tableau qu'on regardait en dernier ; vide ou personnel, le premier onglet qui montre quelque
/// chose.
fn a_montrer(store: &Store) -> Option<String> {
    let personnels = tableaux_d_ici(&store.project, None);
    std::iter::once(store.active_board_id())
        .chain(store.onglets().map(|(id, ..)| id))
        .filter(|id| !reste(id, &personnels))
        .find(|id| store.content_bounds(id).is_some())
        .map(str::to_owned)
}

/// **Le présent du document, et où sont ses photos** : dans lui, et nulle part ailleurs.
fn lire(document: &Path) -> Option<(Project, Arc<Objets>)> {
    // Un tube ou un périphérique ferait attendre sans fin à l'ouverture.
    if !std::fs::metadata(document).ok()?.is_file() {
        return None;
    }
    let mut tete = [0u8; 16];
    let lus = std::fs::File::open(document).ok()?.read(&mut tete).ok()?;
    let objets = Objets::nouveau();
    if tauri::reconnaitre(&tete[..lus]).is_some() {
        let projet = lire_de_tauri(&std::fs::read(document).ok()?, &objets)?;
        return Some((projet, objets));
    }
    let fichier = std::fs::File::open(document).ok()?;
    let place = crate::memoire::Memoire::place_d_un_document(crate::memoire::Memoire::du_systeme());
    let ouvert = histoire::ouvrir_dans(&mut BufReader::new(fichier), place).ok()?;
    objets.porter(Some(document.to_path_buf()));
    super::objets::tranches::porter_ses_tranches(&objets, &ouvert);
    Some((ouvert.projet, objets))
}

/// Un document de Glucose Tauri : ses photos qu'il porte lui-même, jamais celles qu'il nomme.
fn lire_de_tauri(octets: &[u8], objets: &Objets) -> Option<Project> {
    let (mut projet, rapport) = tauri::projet::traduire(&tauri::lire(octets).ok()?.0);
    let mut portees = std::collections::HashMap::new();
    for (id, provenance) in rapport.provenances {
        if let Provenance::Octets(o) = provenance {
            portees.insert(id, o);
        }
    }
    for img in projet.toutes_les_images_mut() {
        img.src = portees.remove(&img.id).map(|o| {
            let cle = format!("tauri:{}", img.id);
            objets.poser(&cle, Source::Memoire(Arc::new(o)));
            cle
        });
    }
    Some(projet)
}

#[cfg(test)]
mod tests;
