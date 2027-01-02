//! **Les commandes qui attendent des pixels** (ETAGES-1, ORDONNER-2).
//!
//! Un `Ctrl+B` attend les originaux des images qu'il recadre ; un rangement par la couleur,
//! la couleur de chacune. Ni l'une ni l'autre ne fige l'écran : elles réclament ce qui leur
//! manque, l'écran continue de vivre, et chacune s'applique d'un bloc — une seule entrée
//! d'annulation — à l'image où ce qu'elle attendait est là. Elles vivent ensemble parce que
//! la boucle les relance au même instant, avant la peinture, et que le réveil les attend
//! pour la même raison.
//!
//! **L'avis de l'IA sur les textes** (PARENTE-2, fiche 106) entre au même instant : un fil le
//! calcule quand les textes changent, et il se pose ici, avant la peinture, pour que l'image qui
//! suit le montre — une seule.

use super::rangement::RangementEnAttente;
use super::GlucoseApp;
use crate::interactions::recadrage::LotDeBordures;
use crate::ui::question::Suite;

/// Ce qui attend des pixels pour s'appliquer.
#[derive(Default)]
pub struct Attentes {
    /// Ce qu'on a quitté pour se voir écrire, et qui attend qu'on ait fini (fiche 756).
    pub approcher: crate::interactions::text_edit::approcher::Approcher,
    /// Les nœuds de chaque vidéo arrivée d'un autre appareil, à mettre au document.
    pub videos_recues: Vec<Vec<(String, String)>>,
    /// Un `Ctrl+B` dont les originaux reviennent de chez le système.
    pub bordures: Option<LotDeBordures>,
    /// Un rangement par la couleur qui attend ses couleurs.
    pub rangement: Option<RangementEnAttente>,
    /// **Un export en image**, sur son fil (EXPORT-PNG-1). Il ne compte pas dans
    /// [`Attentes::aucune`] : il réveille la boucle lui-même à chaque bande, et rien n'est à
    /// redessiner entre deux.
    pub export: Option<crate::persist::export::png::EnCours>,
    /// **Les brouillons tenus au lancement** (LIBERE-1, fiche 72), attendus chacun sur son
    /// fil ; comme l'export, ils réveillent la boucle eux-mêmes.
    pub liberes: Option<crate::persist::reprise::Liberes>,
    /// **Un détourage** (DETOURER-1, fiche 121) : tant qu'il attend ses originaux, la boucle
    /// repasse ; son fil, lui, la réveille quand il a fini.
    pub detourage: Option<crate::interactions::detourer::Detourage>,
    /// **Les gestes du nœud choisi**, comptés sur leur fil, qui réveille la boucle.
    pub noeud: Option<crate::interactions::temps::CompteDuNoeud>,
    /// **Ce que restaurer retirerait aux autres**, lu sur son fil, qui réveille la boucle (🐞 420).
    pub perte: Option<crate::interactions::temps::CompteDeLaPerte>,
    /// **Un autre est revenu en arrière** : ce qu'il a changé de mon travail, compté sur un fil.
    pub retours: Vec<crate::app::collaborer::RetourVenu>,
    /// L'état dont on a déjà dit que cette perte ne se lisait pas : le clic suivant passe.
    pub perte_illisible: Option<usize>,
    /// **Des rangements qui se calculent** (ORDRE-2), chacun sur son fil, qui réveille la boucle.
    pub ordres: Vec<crate::interactions::ordre::OrdreEnCours>,
    /// **Mon dernier « Revenir » dans un canevas partagé** : retiré par la salle, il rend son bouton (🐞 380).
    pub retour: Option<crate::ui::toast::ARevenir>,
    /// **Un retour dans un canevas partagé, annoncé** : il se fait quand une image a montré son message.
    pub annonce: Option<super::collaborer::revenir::annonce::Annonce>,
    /// Le nœud que la vue tient en place pendant qu'un rangement glisse.
    pub ancre: Option<crate::interactions::ancre::Ancre>,
    /// **Le document où les nœuds couchés ont été cherchés** (EXIF-1) : son identité, pour les
    /// chercher encore dans un autre qu'on ouvre.
    pub redresse_pour: String,
    /// La feuille qui se souvient (fiche 715) : vide, sauf si on l'essaie.
    pub feuille: super::feuille::Feuille,
}

impl Attentes {
    /// Rien n'attend : le réveil n'a pas à repasser pour elles.
    pub fn aucune(&self) -> bool {
        self.bordures.is_none()
            && self.rangement.is_none()
            && self.detourage.as_ref().is_none_or(|d| d.au_travail())
    }
}

impl GlucoseApp {
    /// **Ce qui attendait était pour le document qu'on quitte** : une photo en chemin, un collage, un
    /// détourage, ce qu'un `Ctrl+X` devait retirer. Le document suivant a ses propres numéros, qui
    /// peuvent être les mêmes : y poser ce qui arrive remplacerait ses nœuds, sans aucun geste.
    pub(crate) fn oublier_ce_qui_attendait(&mut self) {
        self.quitter_les_mesures();
        self.ui.pages.clear();
        self.attentes.videos_recues.clear();
        self.depot.quitter_le_document();
        self.echanges.quitter_le_document();
        self.disque.imports.clear();
        (self.ui.question).take_if(|(_, suite)| matches!(suite, Suite::Sujets));
        self.attentes.bordures = None;
        self.attentes.rangement = None;
        self.attentes.detourage = None;
        self.attentes.noeud = None;
        // L'IA qui attendait lit que sa demande est tombée : son canal se ferme.
        self.attentes.ordres.clear();
        self.attentes.retour = None;
        self.attentes.ancre = None;
        self.ui.oublier_le_rangement();
        self.dock_manager.temps.noeud = None;
    }

    /// **La main tient un geste ouvert** (🐞 624). Ce qu'un fil rapporte se pose d'un geste à lui, et les gestes ne s'imbriquent pas : le
    /// sien fermait celui de la main, et le bloc tenu s'envolait, de tout le chemin à chaque mouvement. Tout ce qui pose plus tard le
    /// demande d'abord ; rien ne se perd, cela attend le lâcher.
    pub(crate) fn la_main_tient(&self) -> bool {
        self.store.in_live_edit()
    }

    /// Chaque commande en attente redemande ce qui lui manque, ou s'applique si tout est là —
    /// avant la peinture, pour que ce qu'elle change se voie dans l'image qui suit.
    pub(crate) fn poursuivre_les_attentes(&mut self) {
        self.lire_le_miroir_ou_l_on_entre();
        self.suivre_les_miroirs();
        self.poursuivre_les_bordures();
        self.poursuivre_le_rangement();
        self.poursuivre_les_ordres();
        self.poursuivre_le_detourage();
        self.mettre_les_videos_au_document();
        self.suivre_la_parente();
        self.suivre_la_feuille();
        self.redresser_les_photos();
        self.dire_le_monde();
    }

    /// **Ce qu'une porte a ramené dans le monde se dit** (fiche 405 § 6.4) : l'ouverture, l'import,
    /// la salle et le collage le laissent au noyau (`Store::ramenes_au_monde`) ; il s'ajoute au
    /// message de l'ouverture au lieu de l'effacer.
    fn dire_le_monde(&mut self) {
        let ramenes = std::mem::take(&mut self.store.ramenes_au_monde);
        if let Some(phrase) = glucose_core::monde::phrase_du_monde(&ramenes) {
            self.ui.ajouter_au_toast(phrase);
        }
    }

    /// **Une photo tournée attend que ses nœuds couchés se redressent** (EXIF-1) — pas pendant un
    /// geste : il attend qu'il se ferme, et une frappe de texte n'a pas à réveiller la boucle.
    pub(crate) fn redressement_en_attente(&self) -> bool {
        let m = &self.renderer.magasin;
        (m.tournees_neuves || m.mesurees_neuves) && !self.store.in_live_edit()
    }

    /// **Les nœuds posés quand leur photo arrivait couchée se redressent** (EXIF-1, fiche 165
    /// § 3.3) : quand une photo tournée arrive, et dans un autre document qu'on ouvre sur celles
    /// déjà là. Un seul geste, signé « Glucose » (`Store::redresser_les_photos`). Le passé qu'on
    /// regarde est un autre document : ce qui s'y redresse ne s'écrit pas, et le présent se
    /// redresse au retour.
    fn redresser_les_photos(&mut self) {
        let autre_document = self.attentes.redresse_pour != self.store.identite;
        let magasin = &mut self.renderer.magasin;
        if !(magasin.tournees_neuves || magasin.mesurees_neuves || autre_document) {
            return;
        }
        let Some(redresses) = self.store.redresser_les_photos(&magasin.tournees) else {
            return;
        };
        // Les vidéos prennent leur forme de la même façon (VIDEO-1, fiche 169).
        let Some(mesurees) = self.store.mesurer_les_videos(&magasin.mesurees) else {
            return;
        };
        (magasin.tournees_neuves, magasin.mesurees_neuves) = (false, false);
        self.attentes.redresse_pour.clone_from(&self.store.identite);
        if redresses + mesurees > 0 {
            self.sonder();
        }
    }

    /// **L'avis de l'IA**, s'il est neuf, passe au rendu ; la sonde trouve chaque halo, chaque
    /// ornement de texte, chaque bout de flèche qui a changé de couleur (fiche 281).
    fn suivre_la_parente(&mut self) {
        if self.renderer.sens_des_textes.suivre(&self.store) {
            // La sonde lit la lueur de chaque nœud et la teinte des bouts de chaque flèche : seul ce
            // dont la couleur change se repeint (fiche 281) — l'avis se refait à chaque changement
            // du document, et repeignait tout l'écran à chaque lettre.
            self.sonder();
        }
    }
}

#[cfg(test)]
mod tests;
