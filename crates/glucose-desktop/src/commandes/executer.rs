//! **Ce que fait chaque commande** — un appel au geste qui existait déjà, et rien d'autre : la
//! table nomme, les modules de gestes font (§ 1.7). Un seul `match`, sans joker : une commande
//! ajoutée sans son geste ne compile pas.

use super::palette::But;
use super::Commande;
use crate::app::GlucoseApp;
use crate::interactions::detourer::Maniere;
use crate::interactions::zoom_clavier::Zoom;
use glucose_core::store::{StackMove, Voisine};

use Commande::{Collaborer, CopieMd, Minicarte, MisesAJour, OublierLesAgents, Reglages, TexteNu};

impl GlucoseApp {
    /// **Exécute cette commande** ; rend `false` si elle ne s'applique pas (APPLIQUE-1, la loi
    /// que la palette et le menu lisent aussi) — rien d'autre n'est alors touché, et l'accord
    /// passe à la suivante de sa liste : sans flèche choisie, un chiffre vole au signet.
    pub(crate) fn executer(&mut self, commande: Commande) -> bool {
        if let Some(fait) = self.executer_dans_le_passe(commande) {
            return fait;
        }
        // Le passé regardé ne se modifie pas : la commande le dit, et l'accord s'arrête là.
        if !commande.se_fait_dans_le_passe() && self.refuser_dans_le_passe() {
            return true;
        }
        // La fenêtre des liens est passagère : ce qui ne la regarde pas la ferme d'abord, même
        // pour ne rien faire ensuite — `Suppr` sans rien à supprimer la ferme aussi —, et ne
        // s'exécute que sur le document (LIEN-3, fiche 102).
        if !commande.regarde_la_fenetre() {
            self.fermer_la_fenetre_des_liens();
        }
        if !self.s_applique(commande) {
            return false;
        }
        self.faire(commande)
    }

    /// **Le geste de chaque commande** : un seul `match`, sans joker.
    pub(crate) fn faire(&mut self, commande: Commande) -> bool {
        use Commande as C;
        match commande {
            // Les documents, puis ses couches, faits à part (le cliquet des 80 lignes).
            C::NouveauDocument | C::OuvrirUnDocument => self.sur_les_documents(commande),
            C::JeterLeDocument => self.sur_les_documents(commande),
            C::Enregistrer | C::EnregistrerSous | C::Exporter => self.sur_les_documents(commande),
            C::ImporterDesImages | C::ImporterDesFichiers => self.sur_les_documents(commande),
            C::DossierDuDisque | C::NouvelOnglet => self.sur_les_documents(commande),
            C::ImporterUnDocument => self.sur_les_documents(commande),
            C::ChangerUnRaccourci | C::RetablirLesRaccourcis => self.sur_ses_couches(commande),
            C::RemettreLesTiroirs
            | C::ChoisirUnPreset
            | C::InstallerUnPlugin
            | C::GererLesPlugins => self.sur_ses_couches(commande),
            C::EnregistrerUnPreset | C::CouleurDeLInterface => self.sur_ses_couches(commande),
            C::TimeMachine | C::Frise | C::Arbre => return self.sur_la_vue(commande),
            Commande::NePlusRegarder => self.store.set_domaine_regarde(None),
            Commande::Annuler => self.annuler(),
            Commande::Retablir => self.retablir(),
            C::Copier | C::Couper | C::Coller => self.sur_le_presse_papiers(commande),
            Commande::Grouper => return self.grouper_la_selection(),
            C::ToutChoisir | C::ChoisirLesRelies => self.sur_la_selection(commande),
            C::Dupliquer | C::Supprimer | C::Empiler => self.sur_la_selection(commande),
            C::PremierPlan | C::ArrierePlan | C::Verrouiller => self.sur_la_selection(commande),
            // Les gestes sur les images choisies, faits à part (le cliquet des 80 lignes).
            C::RetirerLesBordures | C::Retourner(_) | C::Video(_) => self.sur_les_images(commande),
            C::Detourer | C::Remettre(_) | C::Affichage(_) => self.sur_les_images(commande),
            C::RetirerLeFondUni | C::EnregistrerLImage => self.sur_les_images(commande),
            C::TournerDUnQuart | C::ArmerLaPhoto(_) => self.sur_les_images(commande),
            C::RetrouverLeFichier | C::RemplacerParLImage => self.sur_les_images(commande),
            C::EnregistrerLeScript | C::EnregistrerLeScriptSous => self.sur_le_script(commande),
            C::MontrerLAncienScript => self.sur_le_script(commande),
            Commande::Echelle(vers) => self.changer_l_echelle(vers),
            Commande::Pousser(sens, dix) => self.nudge(sens.pas(), dix),
            C::Aligner(_) | C::Distribuer(_) | C::Normaliser(_) => self.ordonner(commande),
            // La vue, faite à part (le cliquet des 80 lignes).
            C::ToutCadrer | C::CadrerLaSelection | C::Zoomer => return self.sur_la_vue(commande),
            C::Dezoomer | C::ZoomCent | C::VuePrecedente => return self.sur_la_vue(commande),
            C::VueSuivante | C::NoeudVoisin(_) => return self.sur_la_vue(commande),
            C::ImageSuivante | C::ImagePrecedente => return self.sur_la_vue(commande),
            Commande::SuivreLeLien => return self.suivre_le_lien_choisi(),
            Commande::RedresserLaFleche => self.redresser_les_fleches_choisies(),
            Commande::MontrerLesLiens => return self.montrer_les_liens(),
            Commande::AllerAuNoeud => return self.aller_au_noeud_montre(),
            C::DisposerEnColonnes | C::Ranger | C::DefaireLeRangement => self.agencer(commande),
            Commande::EntrerDansLaMembrane => self.entrer_dans_la_membrane(),
            C::OuvrirLeChoisi | C::NommerLaMembrane => return self.ouvrir(commande),
            Commande::SortirDeLaMembrane => _ = self.sortir_de_la_membrane(),
            Commande::ModeReference => self.basculer_le_mode_reference(),
            Commande::PleinEcran => self.basculer_le_plein_ecran(),
            Commande::BarreDuSysteme => self.basculer_la_barre_du_systeme(),
            Commande::RenommerLeDossier => self.renommer_le_dossier(),
            Commande::GarderLesPhotos => self.garder_les_photos(),
            Commande::ModeZen => self.basculer_le_mode_zen(),
            Commande::Naviguer => self.enter_pan_mode(),
            Commande::Echap => self.escape_gesture(),
            Commande::PoserLeSignet(n) => self.geste_du_signet(n, true),
            Commande::AllerAuSignet(n) => self.geste_du_signet(n, false),
            Commande::Outil(outil) => self.prendre_l_outil(outil),
            Commande::Dater => self.demander_la_date(),
            Commande::Repondre => self.repondre_au_noeud_choisi(),
            C::QuoiDeNeuf | C::ReponseSuivante => self.montrer_du_neuf(commande),
            Commande::OuvrirLEmplacement => self.ouvrir_l_emplacement(),
            C::StoryboardDeLaSelection | C::LireLeStoryboard => self.sur_le_storyboard(commande),
            C::ExporterLesPlanches => self.sur_le_storyboard(commande),
            C::Signets | C::JournalTechnique | C::VoirCeQuiPart => self.acces(commande),
            Commande::Relation(rang) => return self.qualifier_les_fleches(rang),
            Commande::Operateur(voulu) => return self.poser_l_operateur(voulu),
            C::Couleur(_) | C::Entourer(_) => return self.sur_la_couleur(commande),
            Commande::RoueDeCouleur => return self.ouvrir_la_roue(),
            C::Chercher | C::Palette => self.sur_la_recherche(commande),
            C::ResultatSuivant | C::ResultatPrecedent => self.sur_la_recherche(commande),
            OublierLesAgents | Collaborer | CopieMd | C::InterfaceNeuve => self.acces(commande),
            MisesAJour | Minicarte | TexteNu | Reglages => self.acces(commande),
            C::Barre(_) => self.acces(commande),
        }
        self.sonder();
        true
    }

    /// **Ce qu'on choisit, et ce qu'on fait de tout ce qui est choisi.**
    fn sur_la_selection(&mut self, commande: Commande) {
        match commande {
            Commande::ToutChoisir => self.select_all(),
            Commande::ChoisirLesRelies => _ = self.store.choisir_les_relies(),
            Commande::Dupliquer => self.duplicate_selection(),
            Commande::Empiler => self.ordonner(commande),
            Commande::PremierPlan => self.restack(StackMove::Front),
            Commande::ArrierePlan => self.restack(StackMove::Back),
            Commande::Verrouiller => self.toggle_lock(),
            _ => self.delete_selection(),
        }
    }

    /// **La couleur, le contour et le halo de ce qui est choisi** : ce que porte la barre de couleur.
    fn sur_la_couleur(&mut self, commande: Commande) -> bool {
        match commande {
            Commande::Couleur(rang) => self.colorer_la_selection(rang),
            Commande::Entourer(voulu) => self.entourer_la_selection(voulu),
            _ => false,
        }
    }

    /// **Le storyboard** : le faire, le lire, en exporter les planches.
    fn sur_le_storyboard(&mut self, commande: Commande) {
        match commande {
            Commande::StoryboardDeLaSelection => self.storyboard_de_la_selection(),
            Commande::LireLeStoryboard => self.lire_depuis_la_case_choisie(),
            _ => self.exporter_les_planches(),
        }
    }

    /// **Le script choisi et son fichier** (SCRIPT-DISQUE-1).
    fn sur_le_script(&mut self, commande: Commande) {
        match commande {
            Commande::EnregistrerLeScript => self.enregistrer_le_script(),
            Commande::EnregistrerLeScriptSous => self.enregistrer_le_script_sous(),
            _ => self.montrer_l_ancien_du_script(),
        }
    }

    /// **La palette, et les résultats qu'elle a trouvés.**
    fn sur_la_recherche(&mut self, commande: Commande) {
        match commande {
            Commande::Chercher => self.ouvrir_la_palette(But::Chercher),
            Commande::ResultatSuivant => self.resultat_voisin(1),
            Commande::ResultatPrecedent => self.resultat_voisin(-1),
            _ => self.ouvrir_la_palette(But::Lancer),
        }
    }

    /// **Les fenêtres des accès et des copies** : les agents de cette machine, Collaborer, la copie
    /// de secours en `.md` ; et ce que seul un bouton savait faire.
    fn acces(&mut self, commande: Commande) {
        match commande {
            Commande::OublierLesAgents => self.demander_a_oublier_les_agents(),
            Commande::Collaborer => self.montrer_collaborer(),
            Commande::MisesAJour => self.montrer_les_mises_a_jour(None),
            Commande::Minicarte => self.montrer_la_minicarte(None),
            Commande::TexteNu => self.basculer_le_texte_nu(),
            Commande::InterfaceNeuve => self.basculer_l_interface(),
            Commande::Reglages => self.montrer_les_reglages(),
            Commande::Barre(b) => self.faire_la_barre(b),
            Commande::Signets => self.montrer_les_signets(),
            Commande::JournalTechnique => self.revoir_la_telemetrie(),
            Commande::VoirCeQuiPart => self.voir_ce_qui_part(),
            _ => self.montrer_la_copie_md(None),
        }
    }

    /// **Les gestes sur la vue** : cadrer, zoomer au clavier (fiche 222), revenir —
    /// [`Self::faire`] n'envoie ici que ceux-là.
    fn sur_la_vue(&mut self, commande: Commande) -> bool {
        match commande {
            Commande::VuePrecedente => return self.revenir(true),
            Commande::VueSuivante => return self.revenir(false),
            Commande::ToutCadrer => self.cadrer(false),
            Commande::CadrerLaSelection => self.cadrer(true),
            Commande::Zoomer => self.zoomer_au_clavier(Zoom::Plus),
            Commande::Dezoomer => self.zoomer_au_clavier(Zoom::Moins),
            Commande::ZoomCent => self.zoomer_au_clavier(Zoom::Cent),
            Commande::ImageSuivante => self.regarder_l_image_voisine(Voisine::Suivante),
            Commande::ImagePrecedente => self.regarder_l_image_voisine(Voisine::Precedente),
            Commande::NoeudVoisin(vers) => self.aller_au_voisin(vers),
            Commande::TimeMachine => self.basculer_la_machine(),
            Commande::Frise => self.basculer_la_frise(),
            Commande::Arbre => self.basculer_l_arbre(),
            _ => {}
        }
        self.sonder();
        true
    }

    /// **Les gestes sur les images choisies** : leurs octets, leur fichier, leur lecture —
    /// [`Self::faire`] n'envoie ici que ceux-là.
    fn sur_les_images(&mut self, commande: Commande) {
        match commande {
            Commande::RetirerLesBordures => self.retirer_les_bordures_de_la_selection(),
            Commande::Retourner(sens) => self.retourner(sens),
            Commande::TournerDUnQuart => self.tourner_d_un_quart(),
            Commande::ArmerLaPhoto(geste) => self.armer_la_photo(geste),
            Commande::Remettre(remise) => self.remettre(remise),
            Commande::Affichage(affichage) => self.basculer_l_affichage(affichage),
            Commande::Video(choix) => self.choisir_pour_les_videos(choix),
            Commande::Detourer => self.detourer_la_selection(Maniere::FormePrincipale),
            Commande::RetirerLeFondUni => self.detourer_la_selection(Maniere::FondUni),
            Commande::EnregistrerLImage => self.enregistrer_l_image_sous(),
            Commande::RetrouverLeFichier => self.retrouver_le_fichier(),
            Commande::RemplacerParLImage => self.remplacer_les_liens_par_leur_image(),
            _ => {}
        }
    }

    /// **Les gestes sur ses couches** (fiches 74, 219) : [`Self::faire`] n'envoie ici que ceux-là.
    /// **Les documents** : naître, s'ouvrir, s'enregistrer, s'exporter, importer —
    /// [`Self::faire`] n'envoie ici que ceux-là.
    fn sur_les_documents(&mut self, commande: Commande) {
        match commande {
            Commande::NouveauDocument => self.nouveau_document(),
            Commande::OuvrirUnDocument => self.choisir_un_document(),
            Commande::JeterLeDocument => self.jeter_ce_document(),
            Commande::Enregistrer => self.enregistrer_depuis_le_menu(),
            Commande::EnregistrerSous => self.enregistrer_sous_depuis_le_menu(),
            Commande::Exporter => self.export_board(),
            Commande::ImporterDesImages => self.pick_and_import_images(),
            Commande::ImporterDesFichiers => self.choisir_des_fichiers(),
            Commande::DossierDuDisque => self.choisir_un_dossier_du_disque(),
            Commande::NouvelOnglet => self.ajouter_un_onglet(),
            Commande::ImporterUnDocument => self.choisir_un_document_a_ajouter(),
            _ => {}
        }
    }

    fn sur_le_presse_papiers(&mut self, commande: Commande) {
        match commande {
            Commande::Copier => self.copy_selection(false),
            Commande::Couper => self.copy_selection(true),
            Commande::Coller => self.paste_from_clipboard(),
            _ => {}
        }
    }

    fn sur_ses_couches(&mut self, commande: Commande) {
        match commande {
            Commande::ChangerUnRaccourci => self.ouvrir_la_palette(But::ChangerLeRaccourci),
            Commande::RetablirLesRaccourcis => self.demander_a_retablir_les_raccourcis(),
            Commande::RemettreLesTiroirs => self.remettre_les_tiroirs(),
            Commande::ChoisirUnPreset => self.demander_le_preset(),
            Commande::InstallerUnPlugin => self.demander_un_plugin(String::new(), None),
            Commande::GererLesPlugins => self.demander_les_plugins_installes(),
            Commande::EnregistrerUnPreset => {
                self.demander_le_nom_du_preset("Mon preset".into(), None)
            }
            Commande::CouleurDeLInterface => self.ouvrir_la_palette(But::Interface),
            _ => {}
        }
    }

    /// Prendre un outil de la bande : le curseur le dit.
    fn prendre_l_outil(&mut self, outil: crate::ui::ActiveTool) {
        self.ui.active_tool = outil;
        self.update_cursor();
    }

    /// Lire le storyboard depuis la case choisie, ou depuis le début.
    fn lire_depuis_la_case_choisie(&mut self) {
        let depuis = self.ui.storyboard.choisie.clone();
        self.lire_le_storyboard(depuis.as_deref());
    }

    /// Poser un signet, ou y voler, et dire ce qui a eu lieu.
    fn geste_du_signet(&mut self, n: u8, poser: bool) {
        let message = if poser {
            self.poser_le_signet(chiffre(n))
        } else {
            self.voler_vers_le_signet(chiffre(n))
        };
        self.annoncer_le_signet(message);
    }
}

/// Le chiffre d'un signet, tel que ses gestes le nomment.
fn chiffre(n: u8) -> char {
    char::from_digit(u32::from(n), 10).unwrap_or('1')
}
