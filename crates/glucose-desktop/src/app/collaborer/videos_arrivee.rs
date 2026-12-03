//! **Faire venir une vidéo d'un autre appareil, et la mettre dans le document** (fiche 239) : le
//! geste du menu, la demande, l'arrivée des morceaux, la barre, la fin. Le fichier entier devient
//! la source de la clé de la vidéo : « Mettre dans le document » la scelle alors comme n'importe
//! quelle vidéo d'ici.

use super::videos_venues::{Suite, Venue};
use crate::app::GlucoseApp;
use crate::persist::objets::Source;

/// Un nom de fichier stable pour une clé (un chemin d'un autre appareil) : FNV-1a, qui ne change
/// jamais d'une exécution à l'autre — la reprise en dépend.
fn nom_de(cle: &str) -> String {
    let h = cle.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}.video")
}

impl GlucoseApp {
    /// **Demande la vidéo de ces nœuds** à l'appareil qui l'a posée. Rend `false` si l'on n'est pas
    /// dans une salle (rien à demander : l'appelant le dit).
    pub(crate) fn faire_venir_la_video(&mut self, board: &str, id: &str) -> bool {
        let Some(cle) = (self.store.image(board, id)).and_then(|i| i.src.clone()) else {
            return false;
        };
        let dossier = self.disque.videos_recues.clone();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return false;
        };
        let (venue, _, ids) = cp.photos.venues.entry(cle.clone()).or_insert_with(|| {
            (
                Venue::commencer(&dossier, &nom_de(&cle)),
                board.to_string(),
                Vec::new(),
            )
        });
        if !ids.contains(&id.to_string()) {
            ids.push(id.to_string());
        }
        let depuis = venue.recu;
        cp.photos.demander_la_video(cle, depuis);
        self.toast_if(true, &String::from("Vidéo demandée à l'autre appareil…"));
        true
    }

    /// **Un morceau de vidéo arrive** : il s'ajoute au fichier, on demande le suivant, la barre le
    /// dit ; au bout, la vidéo entre au document.
    pub(super) fn une_video_arrive(&mut self, cle: &str, debut: u64, total: u64, octets: &[u8]) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let Some((venue, board, ids)) = cp.photos.venues.get_mut(cle) else {
            return; // Personne ici ne l'a demandée.
        };
        let suite = match venue.recevoir(debut, total, octets) {
            Ok(suite) => suite,
            Err(e) => {
                cp.photos.venues.remove(cle);
                self.toast_if(
                    true,
                    &format!("La vidéo ne s'écrit pas sur ce disque : {e}"),
                );
                return;
            }
        };
        match suite {
            Suite::Jete => {}
            Suite::Encore(pour_cent) => {
                let depuis = venue.recu;
                cp.photos.demander_la_video(cle.to_string(), depuis);
                self.toast_if(true, &format!("Vidéo en chemin : {pour_cent} %"));
            }
            Suite::Entiere => {
                let (entier, board, ids) = (venue.entier.clone(), board.clone(), ids.clone());
                cp.photos.venues.remove(cle);
                self.disque.objets.poser(cle, Source::Fichier(entier));
                // Le dessin la tenait pour introuvable (son affiche, « Vidéo restée chez… ») : il
                // la relit maintenant que son fichier est là.
                self.renderer.magasin.oublier(cle);
                self.store.begin_live_edit();
                self.store.mettre_dans_le_document(&board, &ids);
                self.store.end_live_edit();
                self.toast_if(
                    true,
                    &String::from("Vidéo arrivée : elle est dans le document"),
                );
                self.mark_dirty();
            }
        }
    }
}
