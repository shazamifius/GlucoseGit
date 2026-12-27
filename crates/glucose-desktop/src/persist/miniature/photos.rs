//! **Les photos d'une miniature** : lues dans le document, la plus grande d'abord, chacune réduite
//! dès qu'elle est décodée.
//!
//! L'atelier de l'écran garde une photo entière jusqu'à la fin de l'image qui la montre : cent photos
//! y tiendraient des gigaoctets. Ici rien ne reste d'une photo que le niveau qu'on voit, et il devient
//! sa pyramide : aucun niveau ne manque, donc aucun ne se redemande.

use crate::persist::objets::Objets;
use crate::plateforme::priorite;
use crate::renderer::atelier::{admission, decoder, est_une_video};
use crate::renderer::photo::{heic, Pyramide};
use glucose_core::types::{Board, BoardImage};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::Instant;

/// **Combien de photos se décodent à la fois** : un quart de la mémoire chacune. Un explorateur
/// demande plusieurs miniatures ensemble ; aucune ne prend toute la machine.
const A_LA_FOIS: usize = 4;

/// Les photos que ce tableau montre, chacune sous sa clé ; `None` pour celles qui ne se lisent pas, ou
/// pas avant `limite` : leur nœud garde son cadre.
pub(super) fn lire(
    tableau: &Board,
    echelle: f64,
    objets: &Arc<Objets>,
    limite: Instant,
) -> HashMap<String, Option<Pyramide>> {
    // Les photos d'iPhone : le démarrage l'apprend à l'application, et la miniature n'en a pas.
    heic::enregistrer();
    let (mut rendues, demandees) = choisir(tableau, echelle, objets);
    let file = Arc::new(Mutex::new(demandees.into_iter()));
    let (envoi, recu) = mpsc::channel();
    for _ in 0..A_LA_FOIS {
        let (file, envoi, objets) = (Arc::clone(&file), envoi.clone(), Arc::clone(objets));
        std::thread::spawn(move || {
            priorite::ceder_au_fil_qui_dessine();
            let prochaine = || file.lock().unwrap_or_else(PoisonError::into_inner).next();
            while let Some((cle, largeur)) = prochaine() {
                let photo = reduite(&cle, largeur, &objets);
                if envoi.send((cle, photo)).is_err() {
                    return;
                }
            }
        });
    }
    drop(envoi);
    // L'heure passée, plus rien n'entre : ce qu'on voit ne dépend pas de qui a couru le plus vite.
    let reste = || limite.checked_duration_since(Instant::now());
    while let Some(Ok((cle, photo))) = reste().map(|r| recu.recv_timeout(r)) {
        rendues.insert(cle, photo);
    }
    rendues
}

/// Une photo à lire : sa clé, et la largeur en pixels où sa source se pose.
type Demandee = (String, f32);

/// Toutes les clés du tableau, muettes ; et, de la plus large à la plus étroite, celles à lire.
fn choisir(
    tableau: &Board,
    echelle: f64,
    objets: &Objets,
) -> (HashMap<String, Option<Pyramide>>, Vec<Demandee>) {
    let mut muettes = HashMap::new();
    let mut largeurs: HashMap<&str, f32> = HashMap::new();
    for img in tableau.les_images() {
        let cles = [img.src.as_deref(), img.affiche.as_deref()];
        muettes.extend(cles.into_iter().flatten().map(|c| (c.to_owned(), None)));
        if let Some(cle) = cles.into_iter().flatten().find(|c| se_lit(c, objets)) {
            let largeur = largeurs.entry(cle).or_default();
            *largeur = largeur.max(largeur_de_la_source(img, echelle));
        }
    }
    let mut demandees: Vec<Demandee> = (largeurs.into_iter())
        .map(|(c, l)| (c.to_owned(), l))
        .collect();
    demandees.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (muettes, demandees)
}

/// Le document porte cette photo, et ce n'est pas une vidéo.
fn se_lit(cle: &str, objets: &Objets) -> bool {
    objets.source(cle).is_some() && !est_une_video(cle, Some(objets))
}

/// Sur quelle largeur la photo entière se pose : plus que son nœud, si elle est recadrée.
fn largeur_de_la_source(img: &BoardImage, echelle: f64) -> f32 {
    let boite = (0.0, 0.0, img.width * echelle, img.height * echelle);
    img.crop.source_pour(boite).2 as f32
}

/// **Une photo décodée, dont ne reste que le niveau qu'on verra.**
fn reduite(cle: &str, largeur: f32, objets: &Objets) -> Option<Pyramide> {
    let lue = decoder(cle, Some(objets), admission::de_la_machine()).ok()?;
    let niveau = lue.meilleur_pour(largeur)?.1.to_owned();
    Some(Pyramide::nouvelle(niveau))
}
