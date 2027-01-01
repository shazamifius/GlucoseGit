//! **Poser une question, et suivre sa réponse** (QUESTION-1, fiche 56 ; POPUP-1, fiche 58).
//!
//! Glucose dessine la question ([`crate::ui::question`]), **partout** : les boîtes du système
//! tenaient sa boucle tant qu'elles étaient ouvertes, et laissaient sa fenêtre noire (fiche
//! 58). Elle prend tout ce qui la touche — le doigt, la souris, le clavier — jusqu'à sa
//! réponse ; ce qui est derrière attend. Sa suite part à ce moment-là.
//!
//! # Une question remplacée n'a rien décidé
//!
//! Une question en chasse une autre (la croix pendant que le journal technique attend, un
//! menu rouvert) : celle qui part n'a reçu aucune réponse, donc n'a rien fait. Chaque suite est
//! écrite pour cela — ne rien recevoir vaut « Annuler » : le travail reste, rien ne s'envoie,
//! la question reviendra.

use crate::app::GlucoseApp;
use crate::commandes::palette::Etat;
use crate::params::{Pointer, ScreenFrame};
use crate::persist::close::Ensuite;
use crate::ui::question::{
    champ_sous, deplacer_le_focus, echappatoire, evidence_retenue, pastilles, placer,
    reponse_en_evidence, reponse_sous, Question, Reponse, Suite,
};
use winit::keyboard::{Key, NamedKey};

pub(crate) mod frappe;
mod lire;

impl GlucoseApp {
    /// **Pose cette question** ; sa réponse déclenchera `suite`.
    pub(crate) fn demander(&mut self, mut question: Question, suite: Suite) {
        debug_assert!(
            (question.choix.iter().enumerate())
                .all(|(i, (_, r))| question.choix[..i].iter().all(|(_, autre)| autre != r)),
            "deux rangées répondent la même chose : {:?}",
            question.choix
        );
        question.venue_seule = suite.vient_seule();
        question.choisis = Some(self.store.choisis());
        question.a_lire_d_abord(&suite, &self.ui.texte_lu);
        self.ui.coller = None;
        if let Some((_, remplacee)) = self.ui.question.replace((question, suite)) {
            self.laisser(remplacee);
        }
        self.voir_si_un_texte_se_colle();
        self.sonder();
    }

    /// **Pose sur un geste une question qui vient d'habitude seule** (🐞 433) : Entrée y donne la réponse en évidence.
    pub(crate) fn demander_sur_un_geste(&mut self, question: Question, suite: Suite) {
        self.demander(question, suite);
        if let Some((question, _)) = &mut self.ui.question {
            question.venue_seule = false;
        }
    }

    /// **La question prend tout ce qui la touche** tant qu'elle est posée : ce qui est
    /// derrière attend. L'appui retient la réponse pressée ; elle part au relâchement
    /// ([`Self::relacher_la_question`]).
    pub(crate) fn cliquer_la_question(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let ecran = self.ui.ecran_de_la_question((screen.width, screen.height));
        let Some((question, _)) = &mut self.ui.question else {
            return false;
        };
        let placee = placer(question, &self.renderer.typography, ecran, screen.scale);
        question.sous_le_doigt = reponse_sous(&placee, pointer.x, pointer.y);
        // Toucher le champ ressort le clavier, que le geste retour a pu rentrer.
        if champ_sous(&placee, pointer.x, pointer.y) {
            self.lancement.clavier.redemander();
        }
        // Une pastille touchée est choisie (PASTILLES-1) ; la question le dit.
        let touchee = placee
            .pastilles
            .as_ref()
            .and_then(|p| pastilles::sous(p, pointer.x, pointer.y));
        if let (Some(i), Some(p)) = (touchee, question.pastilles.as_mut()) {
            p.choisie = i;
            self.la_couleur_a_change();
        }
        self.sonder();
        true
    }

    /// **Le bouton se relève** : la réponse part s'il se relève sur celle qu'il a pressée
    /// (APPUI-1). Rend `true` si l'appui était à elle. Sinon, le relâchement termine le geste
    /// que l'appui avait commencé — un canevas qui glissait sous le doigt quand la question a
    /// paru ne doit pas continuer de le suivre.
    pub(crate) fn relacher_la_question(&mut self) -> bool {
        let (pointer, (largeur, hauteur)) = (self.pointer(), self.taille_de_la_fenetre());
        let screen = self.screen_frame(largeur, hauteur);
        let ecran = self.ui.ecran_de_la_question((screen.width, screen.height));
        let Some((question, _)) = &mut self.ui.question else {
            return false;
        };
        let Some(pressee) = question.sous_le_doigt.take() else {
            return false;
        };
        let placee = placer(question, &self.renderer.typography, ecran, screen.scale);
        if reponse_sous(&placee, pointer.x, pointer.y) == Some(pressee) {
            let attend = pressee == Reponse::Oui && self.la_question_attend(Some(pressee));
            if !attend {
                self.repondre_a_la_question(Some(pressee));
            }
        }
        self.sonder();
        true
    }

    /// **Au clavier** (POPUP-1) : Entrée donne la réponse en évidence ; Tab, Maj + Tab et les
    /// flèches la déplacent ; Échap — et le retour d'Android — donne « Annuler », ou retire la
    /// question sans réponse. Une question qui porte un champ y écrit le reste (`texte`, ce que
    /// la composition du clavier a produit — CHAMP-QUESTION-1). Rend `true` tant qu'une
    /// question est posée : aucune touche ne passe derrière elle, un `Suppr` n'efface rien
    /// sous le voile.
    pub(crate) fn touche_de_la_question(
        &mut self,
        touche: &Key,
        appuyee: bool,
        texte: Option<&str>,
    ) -> bool {
        if !appuyee {
            self.lacher_l_epingle();
        }
        // La palette prend ses flèches et ses pages : sa fenêtre suit l'évidence (fiche 72).
        if appuyee && self.touche_de_la_palette(touche, self.modifiers.shift_key()) {
            return true;
        }
        if appuyee && self.changer_de_pastille(touche) {
            return true;
        }
        if appuyee && self.frapper_dans_la_question(touche, texte) {
            return true;
        }
        let tab = matches!(touche, Key::Named(NamedKey::Tab));
        if appuyee && tab && self.decrire_la_voisine(self.modifiers.shift_key()) {
            return true;
        }
        let arriere = self.modifiers.shift_key();
        let Some((question, _)) = &mut self.ui.question else {
            return false;
        };
        if !appuyee {
            return true;
        }
        match touche {
            Key::Named(NamedKey::Tab) => deplacer_le_focus(question, if arriere { -1 } else { 1 }),
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => {
                deplacer_le_focus(question, 1);
            }
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => {
                deplacer_le_focus(question, -1);
            }
            Key::Named(NamedKey::Enter) => {
                let retenue = evidence_retenue(question) || question.venue_seule;
                if self.lire_avant_d_accorder() {
                    return true;
                }
                if !retenue && !self.la_question_attend(None) {
                    let reponse =
                        (self.ui.question.as_ref()).and_then(|(q, _)| reponse_en_evidence(q));
                    self.repondre_a_la_question(reponse);
                }
            }
            Key::Named(NamedKey::PageDown) => self.lire_la_suite(),
            Key::Named(NamedKey::Escape | NamedKey::BrowserBack) => {
                let reponse = echappatoire(question);
                self.repondre_a_la_question(reponse);
            }
            _ => {}
        }
        self.sonder();
        true
    }

    /// **Gauche et droite changent de pastille** (PASTILLES-1) — avec `Alt` quand la question a
    /// un champ : ses flèches seules y déplacent le curseur. Rend `true` si la touche a servi.
    fn changer_de_pastille(&mut self, touche: &Key) -> bool {
        let pas = match touche {
            Key::Named(NamedKey::ArrowLeft) => -1,
            Key::Named(NamedKey::ArrowRight) => 1,
            _ => return false,
        };
        let alt = self.modifiers.alt_key();
        let Some((question, _)) = &mut self.ui.question else {
            return false;
        };
        let libre = alt || question.champ.is_none();
        let Some(p) = question.pastilles.as_mut().filter(|_| libre) else {
            return false;
        };
        p.avancer(pas);
        self.la_couleur_a_change();
        self.sonder();
        true
    }

    /// **Un appui long sur une question** n'y répond rien : la réponse pressée s'oublie — sauf
    /// sur un document de la palette, au téléphone, qui demande alors ce qu'on en fait
    /// (DOCUMENTS-2, RECENTS-2). Rend `true` s'il y avait une question.
    pub(crate) fn appui_long_sur_la_question(&mut self) -> bool {
        let Some((question, suite)) = &mut self.ui.question else {
            return false;
        };
        let tenue = question.sous_le_doigt.take();
        if let (Suite::Palette(etat), Some(Reponse::Choix(i))) = (suite, tenue) {
            let etat = etat.clone();
            self.tenir_une_rangee(&etat, i);
        }
        self.sonder();
        true
    }

    /// Ce que demande une rangée de la palette qu'on tient : gérer ce document, ou dire qui a écrit cette trouvaille.
    fn tenir_une_rangee(&mut self, etat: &Etat, rang: usize) {
        if let Some(chemin) = self.document_a_gerer(etat, rang) {
            self.ui.question = None;
            self.gerer_un_document(chemin);
        } else if let Some(main) = self.main_a_reconnaitre(etat, rang) {
            self.demander_si_c_est_moi(main, etat.filtre.clone());
        }
    }

    /// **Le clic droit sur une rangée** : ce que fait le doigt qui la tient.
    pub(crate) fn clic_droit_sur_la_question(&mut self) {
        if let (Some(rang), Some((_, Suite::Palette(etat)))) =
            (self.rangee_sous(self.mouse_pos), &self.ui.question)
        {
            let etat = etat.clone();
            self.tenir_une_rangee(&etat, rang);
        }
    }

    /// Tenir le doigt ici demande-t-il quelque chose ([`Self::appui_long_sur_la_question`]) ?
    pub(crate) fn une_rangee_se_tient_sous(&self, ici: (f64, f64)) -> bool {
        let (Some(i), Some((_, Suite::Palette(etat)))) = (self.rangee_sous(ici), &self.ui.question)
        else {
            return false;
        };
        self.document_a_gerer(etat, i).is_some() || self.main_a_reconnaitre(etat, i).is_some()
    }

    /// Le rang de la réponse sous ce point.
    fn rangee_sous(&self, (x, y): (f64, f64)) -> Option<usize> {
        let (question, _) = self.ui.question.as_ref()?;
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let screen = self.screen_frame(largeur, hauteur);
        let ecran = self.ui.ecran_de_la_question((screen.width, screen.height));
        let placee = placer(question, &self.renderer.typography, ecran, screen.scale);
        match reponse_sous(&placee, x as f32, y as f32) {
            Some(Reponse::Choix(i)) => Some(i),
            _ => None,
        }
    }

    /// La question se retire ; sa suite part s'il y a une réponse — sans réponse, rien ne
    /// part (VUE-1).
    pub(crate) fn repondre_a_la_question(&mut self, reponse: Option<Reponse>) {
        // Défiler n'est pas répondre : la question reste posée (la palette, fiche 72).
        if let Some(Reponse::Defiler(rangees)) = reponse {
            self.defiler_la_palette(rangees);
            return;
        }
        // Épingler non plus (RECENTS-3).
        if let Some(Reponse::Epingler(rang)) = reponse {
            self.epingler_dans_la_palette(rang);
            return;
        }
        // Coller non plus : le champ se remplit, la question attend (🐞 445).
        if reponse == Some(Reponse::Coller) {
            self.coller_le_texte_dans(self.le_champ(frappe::OuEcrire::Question));
            return;
        }
        // Lire la suite, ou voir les autres réponses, non plus (LIRE-1).
        if self.tourner_la_page(reponse) {
            return;
        }
        let Some((question, suite)) = self.ui.question.take() else {
            return;
        };
        self.echanges.la_question_se_retire();
        match reponse {
            Some(reponse) => {
                let pastille = question.pastilles.as_ref().map(|p| p.choisie);
                // Sous le choix de la question, jamais celui d'un collage arrivé pendant qu'elle attendait (🐞 509).
                let ecarte = (question.choisis.as_ref())
                    .and_then(|alors| self.store.remettre_le_choix(alors));
                self.suivre(suite, reponse, (question.champ.map(|c| c.texte), pastille));
                if let Some(ecarte) = ecarte {
                    self.store.redonner_le_choix(&ecarte);
                }
            }
            None => self.laisser(suite),
        }
    }

    /// Ce que la réponse déclenche ; `champ`, ce qu'on avait écrit dans la question, et la
    /// pastille choisie (PASTILLES-1).
    fn suivre(&mut self, suite: Suite, reponse: Reponse, (champ, pastille): Ecrit) {
        let oui = reponse == Reponse::Oui;
        match suite {
            Suite::NouveauDocument if oui => self.laisser_puis(Ensuite::Vierge),
            Suite::Telemetrie | Suite::InterfaceNeuve => self.suivre_un_reglage(&suite, reponse),
            Suite::Agent(client) => self.repondre_a_l_agent(client, reponse),
            Suite::OublierLesAgents => self.repondre_aux_agents(reponse),
            Suite::Collaborer => self.repondre_a_collaborer(reponse),
            Suite::OuvrirMonRideau(tableau) => self.ouvrir_mon_rideau(&tableau, reponse),
            Suite::EmporterUnRideau(tableau) => self.emporter_un_rideau(&tableau, oui),
            Suite::CopieMd | Suite::MisesAJour => self.suivre_un_reglage(&suite, reponse),
            Suite::Minicarte | Suite::Reglages => self.suivre_un_reglage(&suite, reponse),
            Suite::CEstMoi { main, cherche } => self.repondre_si_c_est_moi((main, cherche), oui),
            Suite::PremierContour(voulu) => _ = oui && self.entourer(voulu),
            Suite::Certificats | Suite::Essais => self.suivre_un_reglage(&suite, reponse),
            Suite::Grain | Suite::Teinte => self.suivre_un_reglage(&suite, reponse),
            Suite::TexteDeloge(texte) => self.repondre_au_texte_deloge(texte, reponse),
            Suite::Canevas => self.repondre_au_canevas(reponse),
            Suite::Sujets => self.repondre_aux_sujets(reponse, champ),
            Suite::Reparer => self.repondre_a_la_reparation(reponse),
            Suite::CopieDeSecours(copie) => self.repondre_a_la_copie(copie, reponse),
            Suite::Rejoindre | Suite::Retrouver(_) => self.suivre_l_entree(suite, reponse, champ),
            Suite::Identite(puis) => self.repondre_a_l_identite(reponse, (champ, pastille), puis),
            Suite::ApiPublique => self.repondre_a_l_api_publique(reponse),
            Suite::ClefIa(fournisseur) => self.enregistrer_la_cle(fournisseur, reponse, champ),
            Suite::PortePublique | Suite::AccordPublic(_) => self.guichet(suite, reponse, champ),
            Suite::PorteDuCanevas(_) | Suite::UnAcces(_) => self.guichet(suite, reponse, champ),
            Suite::SesDocuments { .. } | Suite::RetirerUneIa => self.guichet(suite, reponse, champ),
            Suite::Gerer(chemin) => self.suivre_la_gestion(chemin, reponse),
            Suite::OuvrirLeRecu(recu) if oui => self.laisser_puis(Ensuite::Ouvrir(recu)),
            Suite::Oublier(chemin) => self.repondre_a_l_oubli(&chemin, oui),
            Suite::Renommer(chemin) => self.repondre_au_nouveau_nom(&chemin, reponse, champ),
            Suite::Supprimer(chemin) => self.repondre_a_la_suppression(&chemin, oui),
            Suite::Fermer(apres) => self.repondre_a_la_fermeture(reponse, apres),
            Suite::Laisser(ensuite) => self.repondre_au_depart(reponse, ensuite),
            Suite::MiseAJour(proposition) if oui => self.preparer_la_mise_a_jour(proposition),
            Suite::MiseAJour(proposition) => self.reporter_la_proposition(&proposition),
            Suite::Signets => self.suivre_les_signets(reponse),
            Suite::Palette(etat) => self.lancer_depuis_la_palette(&etat, reponse),
            Suite::Dater { board, ids, ecrit } => {
                self.repondre_a_la_date((board, ids, ecrit), reponse, champ)
            }
            Suite::Raccourci(commande) => self.suivre_le_raccourci(commande, reponse),
            Suite::RetablirLesRaccourcis if oui => self.retablir_les_raccourcis(),
            Suite::Preset(noms) => self.choisir_le_preset(&noms, reponse),
            Suite::EnregistrerLePreset => self.enregistrer_le_preset(reponse, champ),
            Suite::Plugin(etape) => self.suivre_l_installation(etape, reponse, champ),
            Suite::Exporter => self.exporter_au_format(reponse),
            Suite::ExporterEnImage(chemin) => self.exporter_a_la_taille(chemin, reponse),
            Suite::ExporterLesPhotos(ou, format) => self.exporter_les_photos(ou, format, reponse),
            Suite::ArreterLExport => self.arreter_l_export(reponse),
            Suite::RemplacerUnSignet => self.remplacer_le_signet(reponse),
            Suite::Ajouter(chemins) => self.ajouter_le_choisi(&chemins, reponse),
            Suite::EcrireLaCase {
                board,
                case,
                texte,
                champ: ou,
            } => self.repondre_a_la_case((&board, &case), (texte, ou), champ.filter(|_| oui)),
            Suite::FlecheEnDouble {
                board,
                source,
                cible,
                ancienne,
            } => self.repondre_a_la_fleche_en_double((board, source, cible, ancienne), reponse),
            Suite::Script(attend) => self.repondre_au_script(attend, reponse),
            Suite::OuvrirLaTuile(_) | Suite::Ailleurs(_) => self.suivre_un_chemin(suite, reponse),
            Suite::Videos { poses } => self.repondre_aux_videos(&poses, reponse),
            Suite::RenommerLeDossier { board, id } => {
                self.repondre_au_dossier((&board, &id), reponse, champ);
            }
            Suite::NommerLeChamp {
                board,
                storyboard,
                champ: vu,
            } => self.repondre_au_champ((&board, &storyboard), vu, (reponse, champ)),
            Suite::Chemin(attente) => self.repondre_au_chemin(attente, reponse, champ),
            Suite::NouveauDocument | Suite::RetablirLesRaccourcis | Suite::OuvrirLeRecu(_) => {}
        }
    }
}

impl GlucoseApp {
    /// **Sa réponse à une question de la porte**, laquelle que ce soit.
    fn guichet(&mut self, suite: Suite, reponse: Reponse, champ: Option<String>) {
        match suite {
            Suite::RetirerUneIa => self.retirer_une_ia(reponse),
            Suite::AccordPublic(e) => self.repondre_a_l_ia(*e, reponse, champ),
            Suite::PorteDuCanevas(page) => self.repondre_a_la_porte_du_canevas(*page, reponse),
            Suite::UnAcces(ia) => self.repondre_a_la_marque(&ia, reponse),
            Suite::SesDocuments { client, documents } => {
                self.reprendre_un_document(&client, &documents, reponse);
            }
            _ => self.repondre_a_la_porte(reponse),
        }
    }

    /// Le document choisi dans cette liste entre dans celui-ci.
    fn ajouter_le_choisi(&mut self, chemins: &[std::path::PathBuf], reponse: Reponse) {
        if let Some(chemin) = reponse_choisie(reponse).and_then(|i| chemins.get(i)) {
            self.ajouter_un_document(chemin);
        }
    }

    /// Supprimer un document ; y renoncer rend la liste.
    fn repondre_a_la_suppression(&mut self, chemin: &std::path::Path, oui: bool) {
        match oui {
            true => self.supprimer_le_document(chemin),
            false => self.choisir_un_document(),
        }
    }

    /// Le nouveau nom d'un document ; y renoncer rend la liste.
    fn repondre_au_nouveau_nom(
        &mut self,
        chemin: &std::path::Path,
        reponse: Reponse,
        champ: Option<String>,
    ) {
        match (reponse, champ) {
            (Reponse::Oui, Some(nom)) => self.renommer_le_document(chemin, &nom),
            _ => self.choisir_un_document(),
        }
    }

    /// **Les fenêtres des réglages** : chacune revient, avec son état neuf, après sa réponse.
    /// Le journal et l'interface neuve se demandent une fois, et ne reviennent pas.
    fn suivre_un_reglage(&mut self, suite: &Suite, reponse: Reponse) {
        let oui = reponse == Reponse::Oui;
        match suite {
            Suite::Telemetrie => self.repondre_a_la_telemetrie(oui),
            Suite::InterfaceNeuve => self.repondre_a_l_interface_neuve(oui),
            Suite::CopieMd => self.repondre_a_la_copie_md(reponse),
            Suite::MisesAJour => self.repondre_aux_mises_a_jour(reponse),
            Suite::Essais => self.repondre_aux_essais(reponse),
            Suite::Minicarte => self.repondre_a_la_minicarte(reponse),
            Suite::Grain => self.repondre_au_grain(reponse),
            Suite::Teinte => self.repondre_a_la_teinte(reponse),
            #[cfg(target_os = "linux")]
            Suite::Certificats => self.repondre_aux_certificats(reponse),
            _ => self.repondre_aux_reglages(reponse),
        }
    }
}

/// Ce qu'une question rend avec sa réponse : le texte de son champ, et la pastille choisie.
type Ecrit = (Option<String>, Option<usize>);

/// Le rang choisi dans une liste, si la réponse en est un.
fn reponse_choisie(reponse: Reponse) -> Option<usize> {
    match reponse {
        Reponse::Choix(i) => Some(i),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests;
