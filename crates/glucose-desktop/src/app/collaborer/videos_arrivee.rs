//! **Faire venir une vidéo d'un autre appareil, et la mettre dans le document** (fiche 239) : le
//! geste du menu, la demande, l'arrivée des morceaux, la barre, la fin. Le fichier entier devient
//! la source de la clé de la vidéo : « Mettre dans le document » la scelle alors comme n'importe
//! quelle vidéo d'ici.

use super::videos_venues::{Suite, Venue};
use crate::app::GlucoseApp;
use crate::persist::objets::Source;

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
        let (venue, noeuds) = (cp.photos.venues.entry(cle.clone())).or_insert_with(|| {
            (
                Venue::commencer(&dossier, &crate::chemins::nom_d_une_video_recue(&cle)),
                Vec::new(),
            )
        });
        // Chaque nœud avec son tableau : la même vidéo se demande depuis deux onglets.
        let noeud = (board.to_string(), id.to_string());
        if !noeuds.contains(&noeud) {
            noeuds.push(noeud);
        }
        let depuis = venue.recu;
        cp.photos.demander_la_video(cle, depuis);
        self.toast_if(true, &String::from("Vidéo demandée à l'autre appareil…"));
        true
    }

    /// **Les vidéos arrivées entrent au document**, chacune d'un geste à elle.
    pub(crate) fn mettre_les_videos_au_document(&mut self) {
        if self.la_main_tient() {
            return;
        }
        for noeuds in std::mem::take(&mut self.attentes.videos_recues) {
            self.store.begin_live_edit();
            for (board, id) in noeuds {
                self.store.mettre_dans_le_document(&board, &[id]);
            }
            self.store.end_live_edit();
        }
    }

    /// **Un morceau de vidéo arrive** : il s'ajoute au fichier, on demande le suivant, la barre le
    /// dit ; au bout, la vidéo entre au document.
    pub(super) fn une_video_arrive(
        &mut self,
        cle: &str,
        debut: u64,
        total: u64,
        octets: &[u8],
        empreinte: Option<[u8; 32]>,
    ) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let Some((venue, noeuds)) = cp.photos.venues.get_mut(cle) else {
            return; // Personne ici ne l'a demandée.
        };
        venue.attendue = venue.attendue.or(empreinte);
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
            Suite::Abimee => {
                cp.photos.venues.remove(cle);
                self.toast_if(
                    true,
                    "La vidéo n'est pas arrivée intacte : demande-la de nouveau",
                );
            }
            Suite::Entiere => {
                let (entier, noeuds) = (venue.entier.clone(), noeuds.clone());
                cp.photos.venues.remove(cle);
                self.disque.objets.poser(cle, Source::Fichier(entier));
                // Le dessin la tenait pour introuvable (son affiche, « Vidéo restée chez… ») : il
                // la relit maintenant que son fichier est là.
                self.renderer.magasin.oublier(cle);
                self.attentes.videos_recues.push(noeuds);
                self.mettre_les_videos_au_document();
                self.toast_if(
                    true,
                    &String::from("Vidéo arrivée : elle est dans le document"),
                );
                // Une vidéo arrive : ses pixels changent, pas sa donnée (fiche 281).
                self.tout_repeindre();
            }
        }
    }
}
