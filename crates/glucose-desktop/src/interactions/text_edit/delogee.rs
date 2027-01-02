//! **Un autre ôte à la saisie sa place** pendant qu'on tape : un autre appareil ou une IA supprime le nœud, le range ailleurs,
//! ou le canevas ne se modifie plus. Rien ne se ferme sans un mot, et ce qui est tapé ne se perd pas.
//!
//! Regardé là où un autre agit — les gestes reçus de la salle, ceux d'une IA —, et nulle part ailleurs : un nœud que
//! l'utilisateur supprime lui-même ne revient pas.

use super::TextEditSession;
use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::Travail;
use crate::interactions::tools::text_card;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::journal::Main;
use glucose_core::store::noms_de_tableaux::est_d_ici;
use glucose_core::store::retour::Lieu;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};

impl GlucoseApp {
    /// **Ce que l'utilisateur tape est de sa main**, même écrit au milieu de l'appel d'une IA : pendant
    /// l'appel, le journal signe du nom de l'IA, et son texte à lui aurait porté ce nom.
    pub(super) fn de_sa_main(&mut self, geste: impl FnOnce(&mut Self)) {
        let main = std::mem::replace(&mut self.store.journal.main, Main::Humain);
        geste(self);
        self.store.journal.main = main;
    }

    /// **Cette touche ajoute-t-elle au texte qu'on écrit ?** Alors elle ne lit pas le message : il se dit justement à qui tape, et
    /// la lettre suivante l'effaçait avant qu'il soit lu (🐞 617). `Échap`, un raccourci, un clic l'ôtent.
    pub(crate) fn la_touche_ecrit(&self, texte: Option<&str>) -> bool {
        let m = self.modifiers;
        let raccourci = m.super_key() || (m.control_key() && !m.alt_key());
        self.editing_session.is_some()
            && !raccourci
            && texte.is_some_and(|t| !t.is_empty() && t != "\u{1b}")
    }

    /// **Après ce qu'un autre a fait** : la saisie a-t-elle encore sa place ?
    pub(crate) fn suivre_la_saisie_delogee(&mut self) {
        let Some(s) = self.editing_session.as_ref() else {
            return;
        };
        let change = s.buffer != self.poussee.depart;
        if self.store.lecteur() {
            if change {
                self.rendre_ce_qui_ne_s_ecrit_plus();
            }
            return;
        }
        let id = s.ann_id.clone();
        let (p, ici) = (&self.store.project, self.tableau_de_la_saisie());
        if p.annotation(&ici, &id).is_some() {
            // Un passé à annuler ou à rétablir ne se perd pas sous les doigts : la fermeture en décidera.
            let libre = self.historique_du_texte.est_vierge();
            if let Some(dit) = self.mots_d_un_autre().filter(|_| libre) {
                self.prendre_les_mots_d_un_autre(dit);
            }
            self.dire_qui_recrit(&ici, &id);
            return;
        }
        let la = self.store.tableau_du_noeud(&id).map(|b| b.id.clone());
        let (acte, ou) = match la {
            // Rangé dans un dossier : la saisie y va, et s'y valide.
            Some(la) if !self.store.lecteur_de(&la) => {
                self.poussee.tableau.clone_from(&la);
                return self.suivre_le_bloc_range(&ici, la, id);
            }
            Some(_) => ("ranger", " dans son rideau, où il est seul à écrire"),
            None => ("supprimer", ""),
        };
        // Cette phrase dit déjà sa suppression.
        if let Some(p) = self.store.partage.as_mut() {
            p.supprimes_sans_voir.retain(|parti| parti.id != id);
        }
        let dit = |tu: &str| format!("Quelqu'un d'autre vient de {acte} le bloc où tu {tu}{ou}.");
        if change {
            self.continuer_dans_une_carte_neuve(&dit("écrivais"));
        } else {
            self.editing_session = None;
            self.ui.show_toast_a_lire(dit("allais écrire"));
        }
        self.sonder();
    }

    /// **La vue suit le bloc rangé** (🐞 617), et il reste au même endroit de l'écran : restée là, elle fermait la saisie sans un
    /// mot, et les lettres suivantes devenaient des raccourcis. `Alt+Z` ramène où l'on était.
    fn suivre_le_bloc_range(&mut self, ici: &str, la: String, id: String) {
        let place = |s: &Store, tableau: &str| {
            let boite = s.project.annotation(tableau, &id)?.rect()?;
            Some((boite.left, boite.top))
        };
        if self.store.project.active_board_id != ici {
            return;
        }
        // De loin, il s'en était approché : il écrit à cette échelle-ci, et c'est l'autre qu'il connaît.
        let (vue, approchee) = (self.vue_de_la_frappe(), self.la_vue_est_a_nous());
        let neuve = place(&self.store, &la);
        if self.store.try_set_active_board_id(la.clone()).is_err() {
            return;
        }
        self.vol.poser();
        // Ce départ-ci se retient plus bas, une seule fois.
        self.vol.prendre_le_depart();
        self.fermer_le_pas_de_la_camera();
        let mut connue = None;
        if let (Some(avant), Some((x, y))) = (self.poussee.place, neuve) {
            let y_est = |v: Viewport| {
                let (ex, ey) = v.vers_l_ecran(avant);
                let (x, y) = (ex - x * v.scale, ey - y * v.scale);
                Viewport { x, y, ..v }
            };
            self.store.set_viewport(&la, y_est(vue));
            connue = self.l_aller_suit_le_bloc(approchee, y_est);
        }
        let vue = connue.unwrap_or(vue);
        let tableau = ici.to_string();
        self.store.histoire_de_la_vue.noter(Lieu { tableau, vue });
        self.poussee.place = neuve;
        self.poussee.membrane = (self.store.project.annotation(&la, &id))
            .and_then(Annotation::membrane_id)
            .map(str::to_owned);
        self.store.select_annotation(id, false);
        let dossier = self.store.board(&la).map_or("", |b| b.name.as_str());
        let dit = format!(
            "Quelqu'un d'autre vient de ranger ce bloc dans « {dossier} ». Tu l'y as suivi : continue d'écrire."
        );
        self.ui.show_toast_a_lire(dit);
        self.sonder();
    }

    /// **Un autre vient de récrire le nœud où il tape** (🐞 451) : ses mots à lui les recouvriront en se posant. Une fois par saisie,
    /// et rien ne bouge sous ses doigts.
    fn dire_qui_recrit(&mut self, tableau: &str, id: &str) {
        let Some(s) = self
            .editing_session
            .as_ref()
            .filter(|_| !self.poussee.prevenu)
        else {
            return;
        };
        let dit = self.texte_au_document(tableau, id);
        if dit == self.poussee.laisse || dit == s.buffer {
            return;
        }
        let qui = match self.store.journal.qui_a_ecrit(tableau, id, &dit) {
            Some(Main::Participant { nom, .. }) if !nom.trim().is_empty() => nom,
            Some(Main::Agent(nom)) => format!("L'IA {nom}"),
            _ => "Quelqu'un".into(),
        };
        self.poussee.prevenu = true;
        let dit = format!(
            "{qui} vient de récrire ce bloc. Si tu gardes ce que tu tapes, ses mots resteront dans la Time Machine."
        );
        // Un message que l'écran n'a pas encore montré — un retour qui dit ce qu'il a changé — se lit avant.
        let en_attente =
            (self.ui.current_toast.as_ref()).is_some_and(|t| t.montre_depuis.get().is_none());
        match en_attente {
            true => self.ui.ajouter_au_toast(dit),
            false => self.ui.show_toast_a_lire(dit),
        }
    }

    /// **Le nœud n'est plus là**, ou plus à lui : une carte neuve prend sa place, et la saisie y continue, le curseur où il était.
    fn continuer_dans_une_carte_neuve(&mut self, pourquoi: &str) {
        let Some(s) = self.editing_session.take() else {
            return;
        };
        let place = self.poussee.place;
        let sien = self.tableau_de_la_saisie();
        let encore = self.store.board(&sien).is_some();
        if !encore && est_d_ici(&sien) {
            // Écrit dans un rideau fermé : une carte ailleurs le montrerait aux autres.
            return self.proposer_de_copier(s.buffer);
        }
        let ((tableau, (x, y)), chez) = match place.filter(|_| encore) {
            Some(place) => ((sien, place), self.poussee.membrane.clone()),
            None => {
                let ici = self.store.project.active_board_id.clone();
                ((ici, self.drop_origin(None)), None)
            }
        };
        let id = self.store.generate_id("text");
        let r = &self.renderer;
        let carte = text_card(&r.typography, &r.math, &id, x, y, s.buffer.clone());
        let avant = self.store.poser_chez(chez);
        self.de_sa_main(|app| app.store.add_annotation(&tableau, carte));
        self.store.poser_chez(avant);
        let dit = format!("{pourquoi} Ton texte continue ici, dans un bloc neuf.");
        self.ui.show_toast_a_lire(dit);
        if tableau == self.store.project.active_board_id {
            self.store.select_annotation(id.clone(), false);
            self.echanges.la_saisie_change_de_noeud(&s.ann_id, &id);
            (self.lancement.clavier).la_saisie_change_de_noeud(&s.ann_id, &id);
            self.start_text_edit_at(id, s.buffer, s.selection);
        }
    }

    /// **Le journal technique compte une saisie que le document ne porte pas** (fiche 593) : qu'elle a eu lieu, jamais un mot.
    pub(crate) fn noter_une_saisie_perdue(&self, s: &TextEditSession) {
        let noeud = (self.store.project).annotation(&self.tableau_de_la_saisie(), &s.ann_id);
        let ecrit = noeud.and_then(|a| a.own_text()).unwrap_or_default();
        if ecrit != s.buffer {
            (self.chronique).noter_le_travail(Travail::SaisieNonEcrite);
        }
    }

    /// **Le canevas ne se modifie plus**, ou le rideau fermé où l'on tapait n'est plus là : le texte ne peut plus y entrer. Il reste à l'écran, à copier, avec la raison.
    fn rendre_ce_qui_ne_s_ecrit_plus(&mut self) {
        if let Some(s) = self.editing_session.take() {
            self.noter_une_saisie_perdue(&s);
            self.proposer_de_copier(s.buffer);
        }
    }

    fn proposer_de_copier(&mut self, texte: String) {
        let (titre, pourquoi) = match self.store.lecteur() {
            true => (
                "Ce document ne se modifie plus",
                "Ton code n'y fait plus que regarder",
            ),
            false => (
                "Ce rideau n'est plus là",
                "Le rideau où tu écrivais a été retiré",
            ),
        };
        self.rendre_les_mots((titre, pourquoi), texte);
    }

    /// **Ces mots n'ont plus où aller** : ils restent à l'écran, à copier, avec la raison.
    pub(crate) fn rendre_les_mots(&mut self, (titre, pourquoi): (&str, &str), texte: String) {
        let question = Question {
            titre: titre.into(),
            texte: format!(
                "{pourquoi}, et ce que tu tapais n'a pas pu y entrer :\n\n{}",
                extrait(&texte)
            ),
            choix: vec![
                ("Copier ce texte".into(), Reponse::Oui),
                ("L'abandonner".into(), Reponse::Non),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::TexteDeloge(texte));
    }

    /// Sa réponse. Échap ne l'abandonne pas : il le copie aussi. Le presse-papiers refuse : le texte reste à l'écran.
    pub(crate) fn repondre_au_texte_deloge(&mut self, texte: String, reponse: Reponse) {
        if reponse != Reponse::Non && !self.ecrire_presse_papiers(texte.clone()) {
            self.proposer_de_copier(texte);
        }
    }
}

/// Le début d'un texte, assez court pour une question ; la copie, elle, le porte entier.
fn extrait(texte: &str) -> String {
    const LETTRES: usize = 400;
    let mut dit: String = texte.chars().take(LETTRES).collect();
    if dit.len() < texte.len() {
        dit.push('…');
    }
    dit
}
