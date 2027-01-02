//! Ce que le canevas partagé dit des gestes que la salle a sautés (🐞 83, fiche 337).

use super::croisements::{
    ce_qui_devait_rester, ce_qui_est_a_cote, ce_qui_est_parti_sans_etre_vu, ce_qui_est_revenu,
    ce_qui_est_supprime, ce_qui_m_est_revenu, ce_qui_n_a_pas_tenu,
};
use super::CanevasPartage;
use crate::app::GlucoseApp;
use crate::ui::toast::Toast;
use glucose_core::store::journal::par_propriete::du_noeud_s_il_y_est;
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::Croisement;
use std::collections::HashSet;

/// **Le refus de la salle à un code qui ne fait que lire** (`outils/porte/src/salle.js`) : le seul
/// qu'un geste valide puisse recevoir, et il vaut pour tous les suivants.
const REFUS_DU_LECTEUR: &str = "ce code ne fait que lire";

/// **Le refus d'une salle qui n'a plus de place** (`outils/porte/src/messages.js`) : le geste attend ici, et repart à la
/// connexion suivante.
const REFUS_FAUTE_DE_PLACE: &str = "ce canevas partagé est plein";

/// Ce que l'écran en dit.
pub(super) const PLEIN: &str =
    "Ce document partagé est plein. Ton travail reste ici, mais il ne part plus chez les autres.";
/// À qui l'administre : des codes neufs ouvrent une salle neuve, avec le canevas tel qu'il est et sans ses anciens gestes.
const PLEIN_QUE_FAIRE: &str =
    " Pour refaire de la place : « Collaborer », « Changer les codes… », puis redonne les \
     nouveaux codes à qui doit rester.";

/// À qui ne peut que prévenir.
const PLEIN_PREVENIR: &str = " Préviens la personne qui l'a partagé.";

/// Ce que l'écran dit d'une membrane revenue.
const PORTE_REPOSEE: &str =
    "Un autre avait retiré la membrane où vit ton rideau : elle est revenue.";

/// Ce qu'on lit d'une salle pleine.
pub(super) fn plein(cp: &CanevasPartage) -> String {
    let que_faire = match cp.code.peut_administrer() {
        true => PLEIN_QUE_FAIRE,
        false => PLEIN_PREVENIR,
    };
    format!("{PLEIN}{que_faire}")
}

impl GlucoseApp {
    /// **La salle refuse** : la raison se dit ; si c'est qu'on ne peut plus écrire, ce Glucose
    /// devient lecteur, et reprend la salle telle qu'elle est.
    pub(super) fn la_salle_refuse(&mut self, pourquoi: &str) {
        crate::dire_erreur!("[Glucose] la salle refuse : {pourquoi}");
        if pourquoi == REFUS_DU_LECTEUR {
            self.reprendre_la_salle();
        }
        if pourquoi == REFUS_FAUTE_DE_PLACE {
            self.la_salle_est_pleine();
        }
        if pourquoi.starts_with("message inconnu") {
            self.le_relais_n_efface_pas();
        }
    }

    /// **Refusé, on revient dans la salle, et elle l'emporte partout** (🐞 398) : elle seule sait ce qu'elle a reçu. Jusque-là,
    /// l'on ne fait que regarder.
    fn reprendre_la_salle(&mut self) {
        self.store.la_salle_refuse_d_ecrire();
        let partage = self.lancement.agents.partage.as_ref();
        let Some((retenu, cp)) = self.store.borne_sure().zip(partage) else {
            return;
        };
        let (code, lecture, salle) = (cp.code.clone(), cp.borne.lecture, cp.salle.clone());
        self.revenir_par_le_code(code, (retenu, lecture), salle);
        let partage = self.lancement.agents.partage.as_mut();
        if let Some(retour) = partage.and_then(|cp| cp.retour.as_mut()) {
            retour.refuse = true;
        }
        self.sonder();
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
            self.dire_ce_qui_arrive_au_canevas(match perdues {
                1 => "Une modification n'a pas atteint les autres appareils".into(),
                n => format!("{n} modifications n'ont pas atteint les autres appareils"),
            });
        }
    }

    /// **Ce qui est supprimé ou revenu sans que l'un ait vu l'autre** (🐞 568), en phrases, puis les nœuds supprimés : ceux qui le sont
    /// encore, et ceux qu'on a remis depuis. Revenu, un nœud supprimé n'a manqué à personne ; supprimé de nouveau, un nœud revenu non plus.
    fn dire_les_suppressions_croisees(&mut self) -> (Vec<String>, [HashSet<String>; 2]) {
        let Some(p) = self.store.partage.as_mut() else {
            return Default::default();
        };
        let mut remis = std::mem::take(&mut p.remis_par_un_autre);
        let mut partis = std::mem::take(&mut p.supprimes_sans_voir);
        let projet = &self.store.project;
        let la = |id: &String| du_noeud_s_il_y_est(projet, id).is_some();
        let noms = partis.iter().map(|s| s.id.clone());
        let (revenus, encore_partis) = noms.partition(&la);
        remis.retain(|r| la(&r.id));
        partis.retain(|s| !la(&s.id));
        let phrases = ce_qui_m_est_revenu(&remis, projet)
            .into_iter()
            .chain(ce_qui_est_parti_sans_etre_vu(&partis, &self.ui.clavier));
        (phrases.collect(), [encore_partis, revenus])
    }

    /// **Ce que les autres viennent de changer ici** : une membrane revenue parce qu'un de mes rideaux personnels y vit,
    /// un nœud revenu avec mes mots, un onglet supprimé avec eux, puis ce qui n'a pas tenu. Des premiers, la rencontre dirait qu'on les a
    /// remplacés : elle se tait.
    pub(crate) fn dire_les_croisements(&mut self, mut croises: Vec<Croisement>, defaits: usize) {
        let p = self.store.partage.as_mut();
        let (revenues, mots, mut perdus, (rendus, a_cote)) = p.map_or_else(Default::default, |p| {
            let portes = std::mem::take(&mut p.portes_reposees);
            let mots = std::mem::take(&mut p.mots_reposes);
            let perdus = std::mem::take(&mut p.onglets_perdus);
            let a_cote = std::mem::take(&mut p.versions_a_cote);
            (
                portes,
                mots,
                perdus,
                (std::mem::take(&mut p.rendus), a_cote),
            )
        });
        // Remis entre-temps : il n'a manqué à personne.
        perdus.retain(|o| self.store.board(&o.id).is_none());
        let revenu = |nom: &String| {
            revenues.contains(nom)
                || mots.iter().any(|(id, _)| id == nom)
                || perdus.iter().any(|o| o.id == *nom)
        };
        let (suppressions, [partis, remis]) = self.dire_les_suppressions_croisees();
        // Supprimé puis remis, sa suppression ne se dit plus ; des mots remplacés avant elle, si (🐞 596).
        let deja_dit = |nom: &String, champs: &[&str]| {
            revenu(nom) || partis.contains(nom) || remis.contains(nom) && champs == ["le tout"]
        };
        croises.retain(
            |c| !matches!(&c.rencontre, Rencontre::Conflit(nom, champs) if deja_dit(nom, champs)),
        );
        let porte = (!revenues.is_empty()).then(|| PORTE_REPOSEE.to_string());
        let mots = ce_qui_est_revenu(&mots, &self.store.project);
        let supprime = ce_qui_est_supprime(&perdus, &self.ui.clavier);
        let reste = ce_qui_n_a_pas_tenu(&croises, &self.store.project, defaits, &self.ui.clavier);
        let rideaux = self.dire_les_rideaux();
        let (range, bouton) = self.dire_les_rangements_retires().unzip();
        let rendus = ce_qui_devait_rester(&rendus);
        let a_cote = ce_qui_est_a_cote(&a_cote, &self.store.project);
        let phrases: Vec<String> = (porte.into_iter().chain(mots).chain(supprime))
            .chain(suppressions)
            .chain(reste)
            .chain(rendus)
            .chain(a_cote)
            .chain(range)
            .chain(rideaux)
            .collect();
        let dit = phrases.join("\n");
        match bouton {
            Some(true) => self.ui.current_toast = Some(Toast::a_revenir(dit)),
            _ if !dit.is_empty() => self.ui.show_toast_a_lire(dit),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Entree, QUITTER};
    use super::*;
    use crate::salle::lien::{self, Nouvelle};
    use glucose_core::salle::code::Code;
    use glucose_core::store::journal::partage::{EditionPartagee, GestePartage};
    use glucose_core::store::journal::{Edit, Main, Slot};
    use glucose_core::store::{Arrivee, Envoi};
    use glucose_core::text::Selection;
    use glucose_core::types::{Annotation, BoardImage};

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
        let bob = Main::Participant {
            marque: "b0b".into(),
            nom: "Bob".into(),
        };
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
                main: bob.clone(),
                geste: GestePartage {
                    editions: editions.clone(),
                },
            });
        }
        app.store.appliquer_les_arrivees();
        assert_eq!(app.store.project.boards[0].images.len(), 1);
        app.annuler();
        assert_eq!(
            app.ui.toast_message(),
            Some("« Bob » a supprimé la photo : rien à défaire ici.")
        );
        app.annuler();
        assert_eq!(app.ui.toast_message(), Some("Geste annulé"));
        assert_eq!(app.store.project.boards[0].images[0].x, 0.0);
    }

    /// **MOTS-410 — « Bob » supprime la note où j'écris, sans avoir lu mes mots** : elle revient, l'écran le dit une fois, et ce que
    /// je tape encore continue dedans.
    #[test]
    fn mots_410_la_note_revient_la_saisie_y_reste_et_cela_se_dit() {
        let mut app = partage(Code::neuf([7; 32]));
        let board = app.store.project.active_board_id.clone();
        app.store
            .add_annotation(&board, Annotation::text("n", 0.0, 0.0, "avant"));
        let lue = app.store.project.annotation(&board, "n").cloned();
        app.store.ecrire_le_texte(&board, "n", "mes mots");
        app.start_text_edit_at("n".into(), "mes mots, et la suite".into(), Selection::at(8));
        app.store.partager_les_gestes();
        // La salle a numéroté ce que j'ai écrit.
        let mut n = 0;
        for s in app.store.prendre_les_sortants() {
            let geste = match s.envoi {
                Envoi::Geste(geste) => geste,
                Envoi::Base(_) => GestePartage::default(),
                Envoi::Ecrit { .. } => continue,
            };
            n += 1;
            app.store.recevoir(Arrivee {
                n,
                id: s.id,
                main: s.main,
                geste,
            });
        }
        app.store.appliquer_les_arrivees();
        let edit = Edit::Annotation {
            board: board.clone(),
            slot: Slot::removed(0, lue.unwrap()),
        };
        let par = Main::Participant {
            marque: "b0b".into(),
            nom: "Bob".into(),
        };
        let geste = GestePartage {
            editions: vec![EditionPartagee::Telle(edit)],
        };
        app.store.recevoir(Arrivee {
            n: n + 1,
            id: "b0b-1".into(),
            main: par,
            geste,
        });
        app.suivre_le_canevas_partage();
        let ecrit = app
            .store
            .project
            .annotation(&board, "n")
            .and_then(Annotation::own_text);
        assert_eq!(ecrit.as_deref(), Some("mes mots"));
        let saisie = app.editing_session.as_ref().expect("la saisie continue");
        assert_eq!(
            (saisie.ann_id.as_str(), saisie.buffer.as_str()),
            ("n", "mes mots, et la suite")
        );
        let dit = app.ui.toast_message().unwrap_or_default().to_string();
        assert!(
            dit.starts_with("« Bob » a supprimé le texte « mes mots » sans avoir vu"),
            "{dit}"
        );
        assert!(!dit.contains("a remplacé"), "{dit}");
        app.ui.show_toast("autre chose");
        app.suivre_le_canevas_partage();
        assert_eq!(
            app.ui.toast_message(),
            Some("autre chose"),
            "une seule fois"
        );
    }

    /// 🐞 596 : « Bob » renomme la membrane que j'ai renommée, la supprime, puis la remet, et tout m'arrive d'un coup. Mon titre n'y est plus,
    /// et l'écran le dit ; remise sans que rien ait été remplacé, elle ne dit rien.
    #[test]
    fn mots_596_remplaces_puis_supprimes_et_remis_cela_se_dit() {
        let nommer = |a: &mut Annotation, mots: &str| {
            let Annotation::Membrane { text, .. } = a else {
                panic!("une membrane");
            };
            *text = Some(mots.into());
        };
        for recrit in [true, false] {
            let mut app = partage(Code::neuf([7; 32]));
            let board = app.store.project.active_board_id.clone();
            (app.store).add_annotation(&board, Annotation::membrane("n", 0.0, 0.0, 300.0, 200.0));
            let lue = app.store.project.annotation(&board, "n").cloned().unwrap();
            if recrit {
                (app.store).update_annotation(&board, "n", |a| nommer(a, "mon titre"));
            }
            // Déplacée aussi : « Bob » la supprime sans l'avoir vu, et sa suppression se croise.
            (app.store).update_annotation(&board, "n", |a| a.translate(9.0, 0.0));
            app.store.partager_les_gestes();
            let mut siens = lue.clone();
            nommer(&mut siens, "le sien");
            let la = if recrit { &siens } else { &lue };
            let cases = [
                recrit.then(|| Slot::changed(0, lue.clone(), siens.clone())),
                Some(Slot::removed(0, la.clone())),
                Some(Slot::inserted(0, la.clone())),
            ];
            let mut arrivees: Vec<(String, Main, GestePartage)> = Vec::new();
            for s in app.store.prendre_les_sortants() {
                match s.envoi {
                    Envoi::Geste(geste) => arrivees.push((s.id, s.main, geste)),
                    Envoi::Base(_) => arrivees.push((s.id, s.main, GestePartage::default())),
                    Envoi::Ecrit { .. } => {}
                }
            }
            for (k, slot) in cases.into_iter().flatten().enumerate() {
                let par = Main::Participant {
                    marque: "b0b".into(),
                    nom: "Bob".into(),
                };
                let board = board.clone();
                let editions = vec![EditionPartagee::Telle(Edit::Annotation { board, slot })];
                arrivees.push((format!("b0b-{k}"), par, GestePartage { editions }));
            }
            for (n, (id, main, geste)) in (1..).zip(arrivees) {
                app.store.recevoir(Arrivee { n, id, main, geste });
            }
            app.suivre_le_canevas_partage();
            let Some(Annotation::Membrane { text, .. }) = app.store.project.annotation(&board, "n")
            else {
                panic!("elle est là");
            };
            let dit = app.ui.toast_message().unwrap_or_default();
            if recrit {
                assert_eq!(text.as_deref(), Some("le sien"), "le décor");
                assert!(dit.starts_with("« Bob » a remplacé"), "{dit}");
            } else {
                assert!(!dit.contains("a remplacé"), "{dit}");
            }
        }
    }
}
