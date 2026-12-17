//! **Demander une image** : dire ce qui est sale — tout, une zone du monde, ou « regarde ce qui
//! a changé » (la sonde, fiche 281) — et quand l'image est due (GEL-1).

use super::GlucoseApp;

impl GlucoseApp {
    /// **Ce que la prochaine image peut repeindre, au plus**, pris comme la peinture le prend :
    /// une épreuve y lit si un geste a demandé une image, sans avoir à en peindre une. Une sonde
    /// demandée (fiche 281) peut aller jusqu'à tout : elle se lit `Tout`.
    #[cfg(test)]
    pub(crate) fn prendre_la_salissure(&self) -> crate::salissure::Salissure {
        let sale = self.salissure.replace(crate::salissure::Salissure::Rien);
        if self.sonde_demandee.take() {
            return crate::salissure::Salissure::Tout;
        }
        sale
    }

    /// **Une image est-elle demandée, à repeindre ?** Sans rien prendre — le singe y lit si
    /// l'application est au repos (fiche 281).
    #[cfg(test)]
    pub(crate) fn une_image_est_demandee(&self) -> bool {
        let sale = self.salissure.replace(crate::salissure::Salissure::Rien);
        let demandee = !sale.est_propre() || self.sonde_demandee.get();
        self.salissure.set(sale);
        demandee
    }

    /// Un geste a-t-il demandé la sonde (fiche 281) ? Pris comme la peinture le prend.
    #[cfg(test)]
    pub(crate) fn prendre_la_demande_de_sonde(&self) -> bool {
        self.sonde_demandee.take()
    }

    /// **Repeint tout l'écran** — la déclaration de ce que la sonde ne peut pas voir (fiche 281) :
    /// ce que la scène tire de ses caches, sans que le document, la vue ou l'interface changent —
    /// une photo décodée, l'image suivante d'une vidéo ou d'un GIF, un tracé de flèche rattrapé,
    /// la netteté qui revient, ce que dessine un module. Tout le reste demande
    /// [`GlucoseApp::sonder`] — l'avis de l'IA compris : la sonde lit la lueur de chaque nœud.
    pub fn tout_repeindre(&self) {
        self.salissure.set(crate::salissure::Salissure::Tout);
        self.demander_une_image();
    }

    /// **Demande une image, et que la sonde dise ce qui a changé** (🐞 50, fiche 281).
    ///
    /// **La déclaration de tout geste qui change quelque chose** : le document, la sélection, la
    /// vue, l'interface. Il ne dit pas quoi — la sonde compare ce que la scène et la chrome
    /// montrent à l'image d'avant, et ne repeint que ce qui diffère ; un changement du cadre (la
    /// vue, la fenêtre, le thème…) repeint tout. Avant, chaque gestionnaire salissait tout
    /// l'écran (`mark_dirty`, 26 ms sur 3 000 textes, voie processeur), ou devinait sa zone et
    /// l'oubliait un jour (🐞 51, 52).
    pub fn sonder(&self) {
        self.sonde_demandee.set(true);
        self.demander_une_image();
    }

    /// **Demande une image sans rien salir** (NETTETE-1) : ce qui est peint reste juste, seule
    /// la présentation a du travail à finir — des textures que la carte a reportées. La
    /// demande compte pour la raison qui la fait, comme celle d'un `sonder`.
    pub(crate) fn demander_une_image(&self) {
        if self.sans_image_possible() {
            return;
        }
        self.provenance.noter_une_demande();
        self.noter_l_echeance(std::time::Instant::now());
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Marque cette zone du **monde** comme sale, et elle seule (A.1).
    ///
    /// Une zone précise ne peut jamais réduire une salissure déjà posée : si `Tout` a été
    /// demandé par ailleurs pendant la même image, il l'emporte. C'est ce qui rend l'ordre des
    /// déclarations indifférent, et donc ce mécanisme sûr à adopter progressivement.
    pub fn salir(&self, zone: glucose_core::geometry::Rect) {
        if self.sans_image_possible() {
            return;
        }
        self.noter_l_echeance(std::time::Instant::now());
        let sale = self.salissure.replace(crate::salissure::Salissure::Rien);
        self.salissure.set(sale.avec(zone));
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// **Sans surface, aucune image ne se demande** (🐞 142, fiche 378) : aucune ne peut venir,
    /// et le retour repeint tout (`reprendre`). Demander réveillerait la fenêtre pour rien — et
    /// sous Android, où chaque réveil est un tour (fiche 377), une attente qui redemande à
    /// chaque tour ferait tourner la boucle à vide.
    fn sans_image_possible(&self) -> bool {
        self.en_arriere_plan()
    }

    /// **Le retard de la main** (🐞 165) : l'âge de la plus ancienne demande d'image encore due
    /// (GEL-1) — la main qui a bougé et attend de se voir —, en microsecondes ; rien sans demande.
    pub(crate) fn retard_de_la_main(&self) -> Option<u32> {
        (self.image_due.get()).map(|d| u32::try_from(d.elapsed().as_micros()).unwrap_or(u32::MAX))
    }

    /// **L'image commence** : elle prend l'échéance qu'elle honore, et la laisse vide pour la suivante.
    pub(crate) fn prendre_l_echeance(&self) -> Option<std::time::Instant> {
        self.image_due.take()
    }

    /// **Une image est due à cet instant** (GEL-1) : la plus ancienne échéance l'emporte.
    ///
    /// La plus ancienne, parce que c'est elle que l'œil attend depuis le plus longtemps : une
    /// seconde demande pendant qu'une première attend encore ne raccourcit pas le gel.
    pub(crate) fn noter_l_echeance(&self, a: std::time::Instant) {
        let plus_tot = self.image_due.get().map_or(a, |deja| deja.min(a));
        self.image_due.set(Some(plus_tot));
    }
}
