//! **Un fichier changé sur le disque** (DISQUE-2, fiche 164 § 9) : ce que le magasin en savait
//! s'oublie, et il se redécode à sa prochaine demande — un rendu refait sous le même nom dans un
//! dossier miroir montre la nouvelle image, pas l'ancienne.

use super::Magasin;

impl Magasin {
    /// **Oublie ce fichier** : sa pyramide (rendue à la mémoire sur un ouvrier, comme une éviction),
    /// ses vignettes, son échec et son orientation. Son aperçu sur le disque n'a pas à s'oublier :
    /// il est nommé par la taille et la date du fichier (`renderer::apercu`).
    pub fn oublier(&mut self, src: &str) {
        if let Some(partie) = self.cache.remove(src) {
            self.jeter(partie.pyramide);
            self.changements += 1;
        }
        self.vignettes.oublier_la_source(src);
        self.echecs.remove(src);
        self.tournees.remove(src);
    }

    /// **Une photo change de clé sans changer de pixels** (🐞 242) : la neuve reprend ce que l'ancienne
    /// tenait, et rien ne clignote. Une vidéo, un GIF, ou un niveau parti chez un ouvrier : la neuve se
    /// décode, comme une photo qui arrive.
    pub fn changer_de_cle(&mut self, avant: &str, apres: &str) {
        let en_chemin = |e: &super::Entree| e.pyramide.octets_en(super::Etat::EnChemin) > 0;
        let anime = self.gifs.contains(avant) || self.videos.contains_key(avant);
        if anime || self.cache.contains_key(apres) || self.cache.get(avant).is_none_or(en_chemin) {
            return;
        }
        if let Some(mut entree) = self.cache.remove(avant) {
            (entree.a_revoir, entree.reglee) = (false, None);
            self.cache.insert(apres.to_string(), entree);
            let numero = self.cache.numero(apres);
            self.remettre_a_revoir(numero);
            self.changements += 1;
        }
        if let Some(droite) = self.tournees.get(avant).cloned() {
            self.tournees.insert(apres.to_string(), droite);
        }
    }

    /// **Le document qui portait cette clé se quitte** : ses pixels s'oublient, et sa vidéo s'arrête.
    pub fn quitter(&mut self, src: &str) {
        self.oublier(src);
        self.introuvables.remove(src);
        self.illisibles.remove(src);
        self.trop_grandes.remove(src);
        self.videos.remove(src);
        self.videos_muettes.remove(src);
    }
}
