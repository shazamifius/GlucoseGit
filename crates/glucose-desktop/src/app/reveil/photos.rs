//! **Ce que les photos demandent à la boucle** : l'image suivante d'un GIF, une photo décodée.

use crate::app::GlucoseApp;
use crate::salissure::Salissure;
use std::time::Instant;

impl GlucoseApp {
    /// **Un GIF bouge à l'écran** (GIF-2) : revenir à l'heure de sa toile suivante,
    /// et ne demander une image qu'à cette heure-là — un GIF de dix toiles par seconde en coûte
    /// dix. Une toile encore en préparation n'attend rien d'ici : son fil réveille la boucle en la
    /// tendant. Une animation parmi les autres : le masque des raisons est plein (seize bits, la
    /// chronique avec lui).
    pub(super) fn attente_des_gifs(&mut self) -> Option<u64> {
        let heure = self.renderer.magasin.prochaine_toile()?;
        let reste = heure.saturating_duration_since(Instant::now());
        if reste.is_zero() {
            // L'image suivante d'un GIF : la sonde ne la voit pas.
            self.tout_repeindre();
        }
        Some(u64::try_from(reste.as_millis()).unwrap_or(u64::MAX))
    }

    /// **Des images se décodent sur les fils de fond** (DECODE-1) : une photo paraît dès qu'elle
    /// est prête, même si personne ne touche à rien.
    ///
    /// **L'attente ne redessine rien.** L'ouvrier qui rend une photo réveille la boucle ; tant
    /// qu'aucun n'a rien rendu, il n'y a rien de neuf à montrer. Une image prend tout ce qui est
    /// arrivé, et part tout de suite : attendre le balayage de l'écran gardait en mémoire les
    /// photos rendues ensemble, pendant que leurs ouvriers en décodaient d'autres (400 Mo de
    /// plus, à mille photos).
    ///
    /// Une image demandée par autre chose — la main qui survole — prend aussi ce qui est arrivé,
    /// et la sonde ne voit pas une photo décodée : tant qu'il en reste en chemin, toute image
    /// repeint donc tout.
    pub(super) fn attente_du_decodage(&mut self) -> Option<u64> {
        // Sans surface, aucune image ne peut venir : le retour repeint tout.
        if self.en_arriere_plan() {
            return None;
        }
        let bande = self.ui.bande_vivante.atelier();
        let ateliers = [Some(&self.renderer.magasin.atelier), bande];
        let mut en_chemin = ateliers
            .into_iter()
            .flatten()
            .filter(|a| a.en_travail() > 0)
            .peekable();
        en_chemin.peek()?;
        let arrivee = en_chemin.any(|a| a.du_neuf());
        self.salissure.set(Salissure::Tout);
        if !arrivee {
            return None;
        }
        // Demandée, et rien à attendre après elle : la boucle dormait, aucun mouvement n'est en
        // cours — le dire attendue ferait sauter d'autant le premier geste (`Horloge::presentee`).
        self.tout_repeindre();
        None
    }
}

#[cfg(test)]
mod tests;
