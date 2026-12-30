//! **Le filet de la frappe** : ce qu'une carte en édition contient ne se perd pas dans un
//! arrêt brutal.
//!
//! Une saisie entière est un seul geste, écrit quand elle se valide. Avant cela, son texte ne
//! vivait qu'en mémoire : dix minutes de note disparaissaient avec la fenêtre. À chaque image
//! où il a changé, il est maintenant confié au scribe, qui le garde à côté du document
//! ([`glucose_core::persist::histoire::saisie`]) ; rouvrir le document le rend, par le même
//! chemin qu'une saisie validée — un geste, que `Ctrl+Z` retire.

pub(super) mod illisible;

use crate::app::GlucoseApp;
use glucose_core::persist::histoire::Saisie;
use glucose_core::types::{Annotation, Project};
use std::path::{Path, PathBuf};

impl GlucoseApp {
    /// Confie au scribe le texte de la carte en édition, s'il a changé depuis l'image
    /// précédente — ou l'oubli de ce texte, quand la saisie s'est refermée.
    ///
    /// Un document sans fichier en reçoit un dès que la frappe y change quelque chose : un
    /// texte tapé est du travail, comme un geste.
    pub(crate) fn garder_la_saisie(&mut self) {
        if self.disque.ecriture.is_none() {
            // Des gestes attendent déjà un fichier : ils y entrent les premiers, la frappe derrière eux. Avant eux, elle
            // tiendrait à un geste d'avant, et se croirait périmée à la réouverture (🐞 279).
            if self.disque.sans_fichier.attente().is_some() || !self.la_frappe_a_change() {
                return;
            }
            if let Err(e) = self.s_assurer_d_un_fichier() {
                // Dit une fois ; l'essai suivant est celui des gestes, à son heure.
                self.disque.sans_fichier.garder(Vec::new());
                self.dire_l_echec(&e);
                return;
            }
        }
        let tableau = self.tableau_de_la_saisie();
        let Some(e) = self.disque.ecriture.as_mut() else {
            return;
        };
        let en_cours = self
            .editing_session
            .as_ref()
            .map(|s| (s.ann_id.as_str(), s.buffer.as_str(), s.selection));
        e.saisir(&tableau, en_cours);
    }

    /// La carte en édition dit-elle autre chose que le document ?
    fn la_frappe_a_change(&self) -> bool {
        self.editing_session.as_ref().is_some_and(|s| {
            let p = &self.store.project;
            texte_porte(p, &self.tableau_de_la_saisie(), &s.ann_id) != Some(s.buffer.as_str())
        })
    }

    /// **Reprend la saisie qu'un arrêt a interrompue**, comme s'il n'avait pas eu lieu : la
    /// carte se rouvre en édition, **sélectionnée**, le curseur **où il était**, la vue posée
    /// dessus à la taille où on l'écrivait. Rien n'est validé — le texte reste gardé à côté
    /// jusqu'à ce que la saisie se ferme. Rend vrai si le texte tapé n'était pas dans le
    /// document.
    ///
    /// La première version validait aussitôt, par crainte d'une carte en édition hors de la
    /// vue. L'utilisateur voulait l'inverse — *« retomber directement sur le texte en mode
    /// édition avec la caméra dessus »* —, et la caméra posée sur la carte lève la crainte.
    ///
    /// La seconde rouvrait la carte en édition sans la sélectionner, le curseur au bout : le
    /// mode d'édition ne ressemblait pas à celui qu'il avait quitté — un double-clic
    /// sélectionne avant d'ouvrir —, et il a cru ne pas y être (fiche 38 § 2). Une carte
    /// ouverte sans rien de tapé se rouvre aussi : il était en train de l'éditer.
    pub(crate) fn rendre_la_saisie(&mut self, s: Saisie) -> bool {
        let porte = texte_porte(&self.store.project, &s.tableau, &s.annotation).map(str::to_owned);
        match porte {
            Some(t) => {
                // On revient là où l'on tapait : c'est là que le texte doit se voir.
                let _ = self.store.try_set_active_board_id(s.tableau.clone());
                self.poser_la_vue_sur(&s.tableau, &s.annotation);
                self.store.select_annotation(s.annotation.clone(), false);
                let tape = t != s.texte;
                self.start_text_edit_at(s.annotation, s.texte, s.selection);
                return tape;
            }
            // La carte a disparu — ce qui ne devrait pas arriver : rien ne change le document
            // pendant qu'on tape. Le texte ne se perd pas pour autant.
            None => self.rendre_dans_une_carte_neuve(&s.texte, 0),
        }
        true
    }

    /// **Un texte revient dans une carte neuve**, au centre de ce qu'on regarde — décalée de
    /// `rang` crans quand plusieurs reviennent ensemble —, et la vue se pose dessus : la carte
    /// qu'il attendait a disparu, ou son document est introuvable (FRAPPE-1).
    pub(crate) fn rendre_dans_une_carte_neuve(&mut self, texte: &str, rang: usize) {
        /// Le décalage entre deux cartes rendues ensemble : la cascade d'un dépôt.
        const CRAN: f64 = 28.0;
        let (x, y) = self.drop_origin(None);
        let decalage = rang as f64 * CRAN;
        let id = self.store.generate_id("text");
        let carte = crate::interactions::tools::text_card(
            &self.renderer.typography,
            &self.renderer.math,
            &id,
            x + decalage,
            y + decalage,
            texte,
        );
        let tableau = self.store.project.active_board_id.clone();
        self.store.add_annotation(&tableau, carte);
        self.poser_la_vue_sur(&tableau, &id);
    }

    /// La vue se posera sur cette annotation à la prochaine image.
    fn poser_la_vue_sur(&mut self, tableau: &str, annotation: &str) {
        // Là où elle se voit : une minimisée la montre ailleurs qu'à sa place vraie (🐞 341).
        if let Some(boite) = self.store.boite_vue(tableau, annotation) {
            self.vol.poser_sur(boite);
        }
    }
}

/// Le texte qu'une annotation porte dans le document, tel qu'une saisie l'écrit.
pub(crate) fn texte_porte<'a>(p: &'a Project, tableau: &str, annotation: &str) -> Option<&'a str> {
    Some(match p.annotation(tableau, annotation)? {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => text,
        Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } => {
            text.as_deref().unwrap_or("")
        }
    })
}

/// Ce qu'une saisie trouvée au lancement demande.
pub(super) enum Attente {
    /// Le document nommé qu'elle attend : le rouvrir la rendra.
    Document(PathBuf),
    /// Son document est introuvable — renommé, effacé, sur une clé retirée — : son texte
    /// revient ailleurs, et le fichier se range.
    Orpheline(Saisie),
    /// Elle ne se lit pas : de côté, et à dire (🐞 454).
    Illisible(illisible::Illisible),
    /// Rien d'ici : un brouillon se rouvre de lui-même, et un document tenu par une autre
    /// fenêtre y est en train d'être tapé.
    Rien,
}

/// **Ce qu'une saisie attend au lancement.**
///
/// Elle **s'effaçait** quand son document n'existait plus — « il n'y a plus rien où la
/// rendre » — ; or c'est la seule copie d'un texte qui n'a jamais été validé : un document
/// renommé après un plantage, ou resté sur une clé qu'on n'a pas rebranchée, et dix minutes
/// de frappe disparaissaient (FRAPPE-1). Une saisie qui ne se relit plus ne s'efface pas non
/// plus : elle rejoint ce qui a été mis de côté.
pub(super) fn ce_qu_attend_une_saisie(fichier: &Path, brouillons: &Path) -> Attente {
    let s = match illisible::relire(fichier, brouillons) {
        Ok(Some((_, s))) => s,
        Ok(None) => return Attente::Rien,
        Err(i) => return Attente::Illisible(i),
    };
    let d = PathBuf::from(&s.document);
    if !d.is_file() {
        return Attente::Orpheline(s);
    }
    if d.starts_with(brouillons) || super::verrou::tenu_ailleurs(&d) {
        return Attente::Rien;
    }
    Attente::Document(d)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod un_geste_tests;
