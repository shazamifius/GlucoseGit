//! Ce que le canevas partagé dit des gestes que la salle a sautés (🐞 83, fiche 337).

use super::croisements::ce_qui_n_a_pas_tenu;
use super::CanevasPartage;
use crate::app::GlucoseApp;
use crate::ui::toast::Toast;
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::Croisement;

/// **Le refus de la salle à un code qui ne fait que lire** (`outils/porte/src/salle.js`) : le seul
/// qu'un geste valide puisse recevoir, et il vaut pour tous les suivants.
const REFUS_DU_LECTEUR: &str = "ce code ne fait que lire";

/// **Le refus d'une salle qui n'a plus de place** (`outils/porte/src/messages.js`) : le geste attend ici, et repart à la
/// connexion suivante.
const REFUS_FAUTE_DE_PLACE: &str = "ce canevas partagé est plein";

/// Ce que l'écran en dit.
pub(super) const PLEIN: &str = "Ce canevas partagé est plein. Ton travail est gardé ici, mais il ne part plus chez les autres.";
/// À qui l'administre : des codes neufs ouvrent une salle neuve, avec le canevas tel qu'il est et sans ses anciens gestes.
const PLEIN_QUE_FAIRE: &str =
    " Pour refaire de la place : « Collaborer », « Changer les codes… », puis redonne les \
     nouveaux codes à qui doit rester.";

/// Ce que l'écran dit d'une membrane revenue.
const PORTE_REPOSEE: &str =
    "Un autre avait retiré la membrane où vit ton rideau : elle est revenue.";

/// Ce qu'on lit d'une salle pleine.
pub(super) fn plein(cp: &CanevasPartage) -> String {
    let que_faire = match cp.code.peut_administrer() {
        true => PLEIN_QUE_FAIRE,
        false => "",
    };
    format!("{PLEIN}{que_faire}")
}

impl GlucoseApp {
    /// **La salle refuse** : la raison se dit ; si c'est qu'on ne peut plus écrire, ce Glucose
    /// devient lecteur, et ses gestes en attente se défont — l'écran le dit comme pour un lecteur.
    pub(super) fn la_salle_refuse(&mut self, pourquoi: &str) {
        crate::dire_erreur!("[Glucose] la salle refuse : {pourquoi}");
        if pourquoi == REFUS_DU_LECTEUR {
            self.store.la_salle_refuse_d_ecrire();
            self.sonder();
        }
        if pourquoi == REFUS_FAUTE_DE_PLACE {
            self.la_salle_est_pleine();
        }
        if pourquoi.starts_with("message inconnu") {
            self.le_relais_n_efface_pas();
        }
    }

    /// **Une fois à l'écran**, pas à chaque geste ; la fenêtre de Collaborer le garde écrit.
    fn la_salle_est_pleine(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if std::mem::replace(&mut cp.pleine, true) {
            return;
        }
        let dit = plein(cp);
        self.ui.show_toast_a_lire(dit);
        self.rafraichir_la_fenetre_collaborer();
    }

    /// **Mes gestes que la salle a sautés** (🐞 83, fiche 337) : ceux qui repartent se disent dans la
    /// sortie ; ce que rien ne refait (la base d'un canevas) se dit aussi à l'écran.
    pub(super) fn dire_les_sautees(&mut self) {
        let (reparties, perdues) = self.store.prendre_les_sautees();
        if reparties > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {reparties} geste(s) que la salle n'avait pas reçus repartent"
            );
        }
        if perdues > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {perdues} geste(s) perdus en route : rien d'ici ne les refait"
            );
            self.dire_ce_qui_arrive_au_canevas(format!(
                "{perdues} geste(s) n'ont pas atteint tes autres appareils"
            ));
        }
    }

    /// **Ce que les autres viennent de changer ici** : une membrane revenue parce qu'un de mes rideaux personnels y vit,
    /// puis ce qui n'a pas tenu. D'elle, la rencontre dirait qu'on l'a remplacée : elle se tait.
    pub(crate) fn dire_les_croisements(&mut self, mut croises: Vec<Croisement>, defaits: usize) {
        let p = self.store.partage.as_mut();
        let revenues = p.map_or_else(Vec::new, |p| std::mem::take(&mut p.portes_reposees));
        croises.retain(
            |c| !matches!(&c.rencontre, Rencontre::Conflit(nom, _) if revenues.contains(nom)),
        );
        let porte = (!revenues.is_empty()).then(|| PORTE_REPOSEE.to_string());
        let reste = ce_qui_n_a_pas_tenu(&croises, &self.store.project, defaits, &self.ui.clavier);
        let rideaux = self.dire_les_rideaux();
        let (range, bouton) = self.dire_les_rangements_retires().unzip();
        let phrases: Vec<String> = (porte.into_iter().chain(reste))
            .chain(range)
            .chain(rideaux)
            .collect();
        let dit = phrases.join("\n");
        match bouton.flatten() {
            Some(b) => self.ui.current_toast = Some(Toast::a_revenir(dit, b)),
            None if !dit.is_empty() => self.ui.show_toast_a_lire(dit),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Entree, QUITTER};
    use super::*;
    use crate::interactions::shortcuts::PLUS_LA;
    use crate::salle::lien::{self, Nouvelle};
    use glucose_core::salle::code::Code;
    use glucose_core::store::journal::partage::{EditionPartagee, GestePartage};
    use glucose_core::store::journal::{Edit, Main, Slot};
    use glucose_core::store::Arrivee;
    use glucose_core::types::BoardImage;

    fn partage(code: Code) -> GlucoseApp {
        let mut app = GlucoseApp::new();
        let qui = app.qui_je_suis("a11".into());
        let objets = std::sync::Arc::clone(&app.disque.objets);
        let (lien, _) = lien::d_epreuve();
        let cp = CanevasPartage::neuf(lien, code, qui, Entree::Dedans, objets);
        app.lancement.agents.partage = Some(cp);
        assert!(app.store.partager_ce_canevas("a11"));
        app
    }

    /// **PARTAGE-7 — une salle pleine garde mon travail ici** : l'écran le dit une fois, la fenêtre toujours, et rien ne se défait ;
    /// l'administrateur lit aussi quoi faire.
    #[test]
    fn partage_7_une_salle_pleine_se_dit_une_fois_et_ne_defait_rien() {
        for (code, administre) in [
            (Code::neuf_administre([7; 32]), true),
            (Code::neuf([7; 32]), false),
        ] {
            let mut app = partage(code);
            let board = app.store.project.active_board_id.clone();
            app.store
                .add_image(&board, BoardImage::new("i", 0.0, 0.0, 9.0, 9.0));
            app.store.partager_les_gestes();
            let attendent = |app: &GlucoseApp| app.store.partage.as_ref().map(|p| p.en_attente());
            let avant = attendent(&app);
            app.une_nouvelle(Nouvelle::Refus(REFUS_FAUTE_DE_PLACE.into()));
            let dit = app.ui.toast_message().unwrap_or_default().to_string();
            assert!(dit.starts_with(PLEIN), "{dit}");
            assert_eq!(dit.contains("Changer les codes"), administre);
            app.ui.show_toast("autre chose");
            app.une_nouvelle(Nouvelle::Refus(REFUS_FAUTE_DE_PLACE.into()));
            assert_eq!(
                app.ui.toast_message(),
                Some("autre chose"),
                "une seule fois"
            );
            assert_eq!(app.store.project.boards[0].images.len(), 1);
            assert_eq!(attendent(&app), avant, "la lettre attend toujours");
            app.montrer_collaborer();
            let Some((q, _)) = &app.ui.question else {
                panic!("la fenêtre");
            };
            assert!(q.choix.iter().any(|(_, r)| *r == QUITTER));
            assert!(q.texte.contains(PLEIN), "{}", q.texte);
        }
    }

    /// **`Ctrl+Z` sur ce qu'un autre a retiré le dit** ; l'appui suivant défait le geste d'avant.
    #[test]
    fn partage_7_annuler_ce_qu_un_autre_a_retire_se_dit() {
        let mut app = partage(Code::neuf([7; 32]));
        let board = app.store.project.active_board_id.clone();
        for id in ["a", "b"] {
            let photo = BoardImage::new(id, 0.0, 0.0, 9.0, 9.0);
            app.store.add_image(&board, photo);
        }
        for id in ["a", "b"] {
            app.store.update_image(&board, id, |i| i.x = 5.0);
            app.store.partager_les_gestes();
        }
        let slot = Slot::removed(1, app.store.project.boards[0].images[1].clone());
        let editions = vec![EditionPartagee::Telle(Edit::Image { board, slot })];
        // Mes lettres reviennent, puis celle de Bob.
        let mut noms: Vec<String> = (app.store.prendre_les_sortants().into_iter())
            .map(|s| s.id)
            .collect();
        noms.push("b0b-1".into());
        for (n, id) in (1..).zip(noms) {
            app.store.recevoir(Arrivee {
                n,
                id,
                main: Main::Humain,
                geste: GestePartage {
                    editions: editions.clone(),
                },
            });
        }
        app.store.appliquer_les_arrivees();
        assert_eq!(app.store.project.boards[0].images.len(), 1);
        app.annuler();
        assert_eq!(app.ui.toast_message(), Some(PLUS_LA));
        app.annuler();
        assert_eq!(app.ui.toast_message(), Some("Annuler"));
        assert_eq!(app.store.project.boards[0].images[0].x, 0.0);
    }
}
