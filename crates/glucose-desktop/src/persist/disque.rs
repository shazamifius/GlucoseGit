//! **Ce que le document a sur le disque**, vu depuis l'application.
//!
//! Trois moments, et c'est tout :
//!
//! * **à chaque image**, [`GlucoseApp::consigner`] confie au scribe ce que le journal a
//!   appliqué au document (JRN-5). Un document qui a un nom est alors enregistré — il n'y a
//!   plus d'état « modifié » à rattraper. Un document sans nom écrit dans son **brouillon**,
//!   qui naît au premier geste, dans le dossier de l'application ;
//! * **en changeant de document** ou en fermant, [`GlucoseApp::fermer_le_document`] écrit la
//!   vue et attend que tout soit sur le disque ;
//! * **au lancement**, [`GlucoseApp::retrouver_le_travail`] rouvre le dernier document, ou
//!   ce qu'un plantage a interrompu ([`super::reprise`]).
//!
//! Rien ici ne s'exécute dans le constructeur de l'application : les centaines d'épreuves
//! qui en créent une n'écrivent donc jamais de brouillon chez l'utilisateur.

use super::ecriture::{nouveau_brouillon, Ecriture};
use super::now_millis;
use super::objets::{Objets, Source};
use super::scribe::chute::{tenter, Chute, NE_S_ECRIT_PAS};
use crate::app::GlucoseApp;
use crate::interactions::script_disque::connu;
use glucose_core::persist::histoire::{self, Auteur};
use glucose_core::store::journal::{suivre_l_ecriture, Main};
use glucose_core::types::Project;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// **Ce qu'une ouverture a trouvé d'abîmé dans l'histoire** (🐞 100 ; fiche 328).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abime {
    Intact,
    /// Des entrées abîmées sautées, et un instantané après elles : tout ce qui les suit est là.
    Saute,
    /// Le rejeu s'est arrêté à un geste — abîmé, ou qui ne se rejoue pas : ce geste et ceux qui
    /// le suivent, au nombre de…, ne sont pas montrés. Ils restent dans le fichier.
    Arrete(usize),
}

impl Abime {
    pub fn de(o: &histoire::Ouvert) -> Self {
        match o.geste_en_echec {
            Some(rang) => Abime::Arrete(o.gestes.len() - rang),
            None if !o.abimees.is_empty() => Abime::Saute,
            None => Abime::Intact,
        }
    }
}

/// L'état « disque » du document ouvert.
pub struct Disque {
    /// Où sont les octets de chaque image — partagé avec l'atelier et le scribe.
    pub objets: Arc<Objets>,
    /// L'histoire en train de s'écrire, dès qu'il existe un fichier.
    pub ecriture: Option<Ecriture>,
    /// L'état de départ d'un document qui n'a encore aucun fichier : la base qu'écrira son
    /// brouillon, ou son premier enregistrement.
    pub depart: Option<Project>,
    /// Qui avait poussé qui avant l'ouverture, et les portes des rideaux : relus de l'histoire sur un autre fil.
    pub poussees_du_passe: Option<std::sync::mpsc::Receiver<super::poussees::Passe>>,
    /// **Le fichier ouvert qui ne s'écrit pas sur place** (🐞 100, fiche 327) : un geste ne s'y
    /// rejoue pas, il est en lecture seule, ou une autre fenêtre le tient. Ce qu'on y change part
    /// dans un brouillon ; enregistrer ne le recouvre jamais — on lui donne un autre nom.
    pub intouchable: Option<PathBuf>,
    /// Ce que son ouverture a trouvé d'abîmé. Arrêté à un geste, il ne s'écrit pas : un
    /// brouillon ainsi abîmé se range dès que son remplaçant naît, au lieu d'en faire naître un
    /// à chaque lancement.
    pub abime: Abime,
    /// Les gestes qu'aucun fichier n'a encore pris (🐞 279).
    pub sans_fichier: sans_fichier::SansFichier,
    /// La salle qu'on rejoint a tout donné : le jour de l'arrivée s'écrit après ses gestes.
    pub arrivee_a_dire: bool,
    /// Un document vient de s'ouvrir : s'il était dans sa salle, il y revient au prochain tour (🐞 365).
    pub salle_a_reprendre: bool,
    /// À l'ouverture, combien de lettres de chaque autre le fichier portait après cette trace.
    pub(crate) recues: Option<(crate::persist::ecriture::trace::Trace, HashMap<u64, usize>)>,
    /// Ce qu'on touche pendant que la salle se relit (🐞 417). `None` : elle ne se relit pas, ou on ne sait pas le dire.
    pub(crate) touches: Option<glucose_core::store::Touches>,
    /// Il a dit de le quitter sans l'enregistrer : fait quand un autre document prendra sa place.
    pub sans_le_garder: bool,
    /// Des images à sceller dès qu'un fichier existera : celles, en base64, d'un vieux document Tauri.
    pub a_sceller: Vec<(String, Arc<Vec<u8>>)>,
    /// Le passé qu'on regarde dans la Time Machine, et ce qu'on a mis de côté pour revenir.
    pub voyage: Option<crate::interactions::temps::Voyage>,
    /// **L'allègement en cours** (fiche 331) : la réponse du scribe, lue à chaque tour de la boucle.
    pub allegement: Option<super::alleger::EnCours>,
    /// **La réparation qui demande** (fiche 334) : celle en cours, puis celle faite, que `Ctrl+Z` défait.
    pub reparation: super::reparer::Reparations,
    /// Ce que le disque avait refusé, et que l'ouverture vient de rendre (🐞 278).
    pub rendu: super::ecriture::attente::Rendu,
    /// Il les refuse encore, et pourquoi : le document se montre, et ne s'écrit pas sur place.
    pub refuse_encore: Option<String>,
    /// **Les copies de secours à demander** (fiche 455).
    pub copies: super::copies::Copies,
    /// **Le canevas d'Obsidian qu'on importe** (fiche 503).
    pub canevas_importe: super::canevas::Import,
    /// Les documents lus, dont un nom de domaine attend une réponse (fiche 504).
    pub imports: super::sujets::Imports,
    /// Les documents dont une copie part hors de Glucose.
    pub sortie: super::documents::sortir::EnRoute,
    /// Où naissent les brouillons, où se gardent les textes en cours de frappe et le souvenir
    /// du dernier document.
    ///
    /// **Seul le vrai lancement y met le dossier de l'utilisateur**, par
    /// [`GlucoseApp::habiter`] ; toute autre application — les centaines que créent les
    /// épreuves, les bancs, les exemples — habite un dossier temporaire qui n'appartient à
    /// personne.
    pub brouillons: PathBuf,
    /// **Les documents du téléphone** (DOCUMENTS-1) : là où un travail sans nom se range
    /// d'office quand on le quitte. Le vrai lancement seul y met le dossier de l'utilisateur.
    pub documents: PathBuf,
    /// Ceux qu'une autre application a donnés et qui ne se sont pas encore ouverts : l'original est chez elle (🐞 332).
    pub recus: std::collections::HashSet<PathBuf>,
    /// **Ce qui part par la feuille de partage** (PARTAGE-2) : un export, une image enregistrée
    /// — le seul dossier qu'Android laisse lire à l'application choisie.
    pub partages: PathBuf,
    /// **Ses raccourcis** (P4, fiche 74) : la couche de l'utilisateur, écrite à chaque
    /// changement. Le vrai lancement seul y met le dossier de l'utilisateur.
    pub raccourcis: PathBuf,
    /// **Pourquoi ce fichier ne doit pas se réécrire**, s'il ne doit pas : il ne s'est pas lu,
    /// ou porte des lignes fausses — écrites à la main, qu'on n'efface pas en silence.
    pub raccourcis_proteges: Option<String>,
    /// **Son thème** (THEME-1, fiche 218) : la couche de couleurs qu'il pose sur celle de
    /// Glucose, lue au lancement. Le vrai lancement seul y met le dossier de l'utilisateur.
    pub theme: PathBuf,
    /// **Sa disposition des tiroirs** (DISPOSITION-1, fiche 219) : le côté de chacun, écrit quand
    /// il en glisse un de l'autre côté. Le vrai lancement seul y met le dossier de l'utilisateur.
    pub disposition: PathBuf,
    /// **Pourquoi ce fichier ne doit pas se réécrire**, comme ses raccourcis.
    pub disposition_protegee: Option<String>,
    /// **Le preset choisi** (PRESET-2) : `preset.txt` le nomme ; ses couches se posent sous les siennes.
    pub preset: PathBuf,
    /// Le dossier de ses presets : un sous-dossier par preset.
    pub presets: PathBuf,
    /// Le preset choisi, ses couches lues.
    pub preset_choisi: crate::presets::Preset,
    /// **La porte aux IA publiques** (fiche 116) : son secret, si elle est ouverte, qui l'a.
    pub porte_publique: PathBuf,
    /// **Son nom et sa couleur** dans un canevas partagé (fiche 117).
    pub identite: PathBuf,
    /// Les copies des lettres des canevas partagés ; au vrai lancement, dans le cache du système.
    pub lettres: PathBuf,
    /// La marque de cet appareil (PARTAGE-4).
    pub appareil: PathBuf,
    /// **Les canevas partagés, retenus d'un lancement à l'autre** (PARTAGE-SURVIT) : leur code, et le numéro que
    /// leur fichier contient.
    pub canevas: PathBuf,
    /// **Ce que chaque dossier miroir a vu** (DISQUE-2) : un fichier par miroir.
    pub miroirs: PathBuf,
    /// **Les vidéos que cet appareil a posées à côté** (fiche 239) : seules celles-là se servent à un
    /// autre appareil. Le vrai lancement seul y met le dossier de l'utilisateur.
    pub videos_posees: PathBuf,
    /// **Les dossiers du disque que cet appareil a posés** : seuls ceux-là se lisent.
    pub dossiers_poses: PathBuf,
    /// **Les scripts que cet appareil a posés**, et le fichier de chacun : le seul où Glucose propose d'écrire.
    pub scripts_poses: PathBuf,
    /// **Où la main d'ici a déjà dit oui**, et ce qu'il y avait alors.
    pub accords_des_scripts: PathBuf,
    /// **Ce que ces fichiers contenaient avant** qu'il y écrive.
    pub anciens_fichiers: PathBuf,
    /// **Où arrivent les vidéos qu'on fait venir d'un autre appareil** (fiche 239).
    pub videos_recues: PathBuf,
    /// **Qui frappe à la porte de ce document** (🐞 56, fiche 289) : le guet des autres fenêtres.
    pub attention: crate::persist::attention::Attention,
    /// Ce que les autres fichiers disent de leurs domaines, lu sans y écrire (fiche 88).
    pub recenseur: crate::recensement::Recenseur,
    /// **Les documents jamais ouverts de ce PC**, cherchés quand on demande la liste (RECENTS-1).
    pub fouille: crate::persist::recents::fouille::Fouille,
    pub recents: crate::persist::recents::epingles::Recents,
}

impl Disque {
    pub fn nouveau(depart: Project) -> Self {
        let mut disque = Self {
            objets: Objets::nouveau(),
            ecriture: None,
            depart: Some(depart),
            poussees_du_passe: None,
            intouchable: None,
            abime: Abime::Intact,
            sans_fichier: Default::default(),
            arrivee_a_dire: false,
            salle_a_reprendre: false,
            recues: None,
            touches: None,
            sans_le_garder: false,
            a_sceller: Vec::new(),
            voyage: None,
            allegement: None,
            reparation: Default::default(),
            rendu: Default::default(),
            refuse_encore: None,
            copies: Default::default(),
            canevas_importe: Default::default(),
            imports: Default::default(),
            sortie: None,
            brouillons: PathBuf::new(),
            documents: PathBuf::new(),
            recus: Default::default(),
            partages: PathBuf::new(),
            raccourcis: PathBuf::new(),
            raccourcis_proteges: None,
            theme: PathBuf::new(),
            disposition: PathBuf::new(),
            disposition_protegee: None,
            preset: PathBuf::new(),
            presets: PathBuf::new(),
            preset_choisi: crate::presets::Preset::de_glucose(),
            porte_publique: PathBuf::new(),
            identite: PathBuf::new(),
            appareil: PathBuf::new(),
            canevas: PathBuf::new(),
            lettres: PathBuf::new(),
            miroirs: PathBuf::new(),
            videos_posees: PathBuf::new(),
            dossiers_poses: PathBuf::new(),
            scripts_poses: PathBuf::new(),
            accords_des_scripts: PathBuf::new(),
            anciens_fichiers: PathBuf::new(),
            videos_recues: PathBuf::new(),
            attention: crate::persist::attention::Attention::nouveau(PathBuf::new()),
            recenseur: crate::recensement::Recenseur::default(),
            fouille: Default::default(),
            recents: Default::default(),
        };
        disque.habiter(&crate::chemins::dossier_hors_lancement());
        disque
    }

    /// **Chaque chemin du disque, d'un seul dossier** (fiche 322, pas 3) : le dossier temporaire
    /// pour toute application qui n'est pas le vrai lancement ([`Disque::nouveau`]), celui de
    /// l'utilisateur pour le vrai ([`GlucoseApp::habiter`], qui relit ensuite ses couches). Les
    /// noms viennent de [`crate::chemins`] : le disque ne remonte pas à l'application.
    pub fn habiter(&mut self, dossier: &Path) {
        use crate::chemins as c;
        self.brouillons = dossier.join(c::BROUILLONS);
        self.documents = dossier.join(c::DOCUMENTS);
        self.partages = dossier.join(c::PARTAGES);
        self.raccourcis = dossier.join(c::RACCOURCIS);
        self.theme = dossier.join(c::THEME);
        self.disposition = dossier.join(c::DISPOSITION);
        self.preset = dossier.join(c::PRESET);
        self.presets = dossier.join(c::PRESETS);
        self.porte_publique = dossier.join(c::PORTE_PUBLIQUE);
        self.identite = dossier.join(c::IDENTITE);
        self.appareil = dossier.join(c::APPAREIL);
        self.canevas = dossier.join(c::CANEVAS);
        self.lettres = dossier.join(c::LETTRES);
        self.miroirs = dossier.join(c::MIROIRS);
        self.videos_posees = dossier.join(c::VIDEOS_POSEES);
        self.dossiers_poses = dossier.join(c::DOSSIERS_POSES);
        self.scripts_poses = dossier.join(c::SCRIPTS_POSES);
        self.accords_des_scripts = dossier.join(c::ACCORDS_DES_SCRIPTS);
        self.anciens_fichiers = dossier.join(c::ANCIENS_FICHIERS);
        self.videos_recues = dossier.join(c::VIDEOS_RECUES);
        self.attention.dossier = dossier.join(c::ATTENTION);
        self.recents.habiter(dossier);
    }
}

impl GlucoseApp {
    /// **Écrit ce que le journal a appliqué au document** depuis la dernière image.
    pub fn consigner(&mut self) {
        self.valider_la_saisie_d_un_autre_tableau();
        for (avant, apres) in self.disque.objets.prendre_les_sorties() {
            self.renderer.magasin.changer_de_cle(&avant, &apres);
        }
        // Ce qui part à un canevas partagé part d'abord (CLIENT-1) : rien ne quitte la file sans.
        let transactions = self.store.ecrits_a_consigner();
        self.promettre_le_retour(transactions.len());
        self.noter_les_touches(&transactions);
        if !transactions.is_empty()
            || self
                .disque
                .sans_fichier
                .c_est_l_heure(self.disque.ecriture.is_some())
        {
            self.ecrire_les_gestes(transactions);
        }
        self.dire_l_arrivee();
        if let Some(e) = self.disque.ecriture.as_mut() {
            e.instantane_s_il_est_du(&self.store.project, self.store.in_live_edit());
            // La réglette de la Time Machine s'allonge sans relire le fichier, des gestes
            // vraiment écrits : les pas d'une saisie n'en font qu'un (fiche 326).
            let ecrits = e.prendre_les_gestes_ecrits();
            if ecrits > 0 {
                self.dock_manager.temps.noter(ecrits, now_millis());
            }
        }
        self.poser_les_ecrits_venus();
        // Après les gestes : une saisie qui vient de se valider s'écrit avant que son texte
        // en cours ne s'oublie.
        self.garder_la_saisie();
        self.dire_l_erreur_d_ecriture();
    }

    fn ecrire_les_gestes(&mut self, transactions: Vec<glucose_core::store::journal::Ecrit>) {
        if transactions.iter().any(|e| e.main == Main::Humain) {
            self.ui.la_main_a_ecrit();
        }
        let instant = now_millis();
        // Il naît de ce qu'on voit : ces gestes y sont (🐞 286).
        let compris = self.disque.sans_fichier.tombee;
        if let Err(e) = self.s_assurer_d_un_fichier() {
            if self.disque.sans_fichier.garder(transactions) {
                self.dire_l_echec(&e);
            }
            return;
        }
        let transactions = match compris {
            true => Vec::new(),
            false => self.disque.sans_fichier.rendre(transactions),
        };
        let document = self.nom_du_document();
        connu::suivre(&self.disque.accords_des_scripts, &document, &transactions);
        // RECTIF-1 : ce que ces gestes de l'humain rectifient, lu avant que l'IA ne se refasse.
        let rectifications = crate::parente::rectifications::des_gestes(
            &transactions,
            &self.store.project,
            (
                &self.renderer.sens_des_textes,
                &self.store.journal.des_agents,
            ),
        );
        let Some(ecriture) = self.disque.ecriture.as_mut() else {
            return;
        };
        ecriture.origines(&self.store.journal.provenances);
        // Qui a écrit quoi (MCP-AUTEUR), à l'instant même que l'histoire donne à ces gestes.
        for e in &transactions {
            let qui = Auteur::d_une_main(&e.main);
            suivre_l_ecriture(
                &mut self.store.journal.provenances,
                &e.transaction,
                qui.as_ref(),
                instant,
            );
        }
        let rangs = ecriture.consigner(
            transactions,
            &self.store.project,
            &self.disque.objets,
            instant,
            self.editing_session.is_some(),
        );
        for r in rectifications {
            ecriture.rectifier(Some(rangs[r.geste]), (&r.sujets, &r.texte), instant);
        }
        if !ecriture.brouillon {
            // Un document qui a un nom vient d'être enregistré : c'est l'enregistrement
            // continu de Glucose Tauri, au coût du geste (INVARIANT SAVE-2 inchangé).
            self.saved_version = self.store.version;
        }
    }

    /// Donne un fichier au document qui n'en a pas : un brouillon, dans le dossier de
    /// l'application — le seul dossier qui se crée, parce qu'il appartient à l'application.
    pub(crate) fn s_assurer_d_un_fichier(&mut self) -> Result<(), String> {
        if self.disque.ecriture.is_some() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.disque.brouillons)
            .map_err(|e| format!("dossier des brouillons, {e}"))?;
        let instant = now_millis();
        let brouillon = nouveau_brouillon(&self.disque.brouillons, instant);
        self.naitre(brouillon, true, instant)
            .map_err(|e| format!("brouillon, {e}"))
    }

    /// Crée le fichier d'un document qui n'en avait pas : sa base est l'état de départ, et
    /// ses images s'y scellent aussitôt.
    pub(crate) fn naitre(
        &mut self,
        chemin: PathBuf,
        brouillon: bool,
        instant: i64,
    ) -> Result<(), String> {
        let avant = self.nom_du_document();
        self.repartir_si_elle_est_tombee();
        let depart = self
            .disque
            .depart
            .take()
            .unwrap_or_else(|| self.store.project.clone());
        let objets = &self.disque.objets;
        // Sous un filet (🐞 286) : ce qui fait tomber le scribe peut faire tomber celui-ci, et l'écran avec.
        let nouvelle = tenter(|| {
            Ecriture::nouvelle(
                chemin,
                &depart,
                brouillon,
                objets,
                instant,
                &self.disque.brouillons,
            )
        });
        let nouvelle = nouvelle.unwrap_or_else(|Chute| {
            self.disque.sans_fichier.tombee = true;
            Err(NE_S_ECRIT_PAS.to_string())
        });
        match nouvelle {
            Ok(mut e) => {
                e.premier_regard(&self.store);
                self.disque.ecriture = Some(e);
                self.ce_qui_est_pose_suit(&avant, &self.nom_du_document());
                // Rangé d'abord : le neuf lit ses photos là où il est rangé, pas là d'où il part.
                if brouillon {
                    self.ranger_le_brouillon_abime();
                }
                self.sceller_ce_qui_attend();
                Ok(())
            }
            Err(err) => {
                self.disque.depart = Some(depart);
                Err(err)
            }
        }
    }

    /// Scelle les images qui vivent encore hors du document.
    pub(crate) fn sceller_ce_qui_attend(&mut self) {
        let Some(e) = self.disque.ecriture.as_mut() else {
            return;
        };
        for (cle, octets) in self.disque.a_sceller.drain(..) {
            e.sceller_des_octets(&cle, octets);
        }
        e.sceller_tout(&self.store.project, &self.disque.objets);
    }

    fn dire_l_erreur_d_ecriture(&mut self) {
        if let Some(e) = self
            .disque
            .ecriture
            .as_ref()
            .and_then(Ecriture::prendre_l_erreur)
        {
            self.dire_l_echec(&e);
        }
    }

    /// **La seule voix du disque quand il refuse.** Un brouillon qui ne naît pas, une écriture
    /// refusée, une fermeture qui n'aboutit pas : c'est la même nouvelle pour l'utilisateur,
    /// et la même chose à faire.
    pub(crate) fn dire_l_echec(&mut self, cause: &str) {
        let ailleurs = self.dire_enregistrer_ailleurs();
        self.ui.show_toast(format!(
            "L'enregistrement a échoué : {cause} — le document est intact en mémoire, \
             {ailleurs} pour l'enregistrer ailleurs"
        ));
    }

    /// Fait d'un fichier ouvert le document courant : ses images, son état, son écriture —
    /// et le texte qu'un arrêt y avait laissé en cours de frappe.
    pub(crate) fn adopter_un_ouvert(
        &mut self,
        ouvert: &histoire::Ouvert,
        chemin: PathBuf,
    ) -> Adoption {
        self.quitter_le_document();
        let objets = &self.disque.objets;
        objets.porter(Some(chemin.clone()));
        porter_les_liens(objets, ouvert, &self.disque.videos_recues);
        // Ce que les agents y ont posé et qui a écrit quoi, lus dans son histoire.
        let memoire = super::adopter::Memoire {
            des_agents: ouvert.des_agents.clone(),
            provenances: ouvert.provenances.clone(),
        };
        let repares = self.adopter_le_projet(ouvert.projet.clone(), memoire);
        (self.store.largeurs_des_rideaux).clone_from(&ouvert.largeurs);
        (self.disque.objets).reprendre_les_noms(ouvert.noms.clone());
        self.disque.depart = None;
        self.disque.a_sceller.clear();
        let saisies = self.disque.brouillons.clone();
        let lieu = chemin.clone();
        self.disque.intouchable = None;
        self.disque.abime = Abime::de(ouvert);
        self.reconnaitre_le_document(ouvert, &chemin);
        self.disque.salle_a_reprendre = true;
        self.relire_les_poussees(ouvert, &chemin);
        let reprise = self.reprendre_l_ecriture(ouvert, chemin, &saisies);
        match reprise {
            Ok((mut e, saisie)) => {
                e.reprendre_ses_images(ouvert, &saisies, &self.disque.objets);
                e.partir_de(&ouvert.projet, &self.store.project);
                let mise_de_cote = e.mise_de_cote().map(std::path::Path::to_path_buf);
                let repare = e.repare().map(std::path::Path::to_path_buf);
                self.disque.ecriture = Some(e);
                self.sceller_ce_qui_attend();
                let texte_rendu = saisie.is_some_and(|s| self.rendre_la_saisie(s));
                self.suivre_le_document();
                self.proposer_la_reparation();
                if repare.is_some() {
                    self.relire_les_copies();
                }
                Adoption {
                    repares,
                    refus: None,
                    texte_rendu,
                    mise_de_cote,
                    repare,
                }
            }
            Err(err) => {
                // Un fichier qu'on ne peut pas écrire — lecture seule, clé retirée, document
                // tenu par une autre fenêtre — s'ouvre quand même : ce qu'on y change part
                // dans un brouillon, qui commence à l'état lu. Le fichier, lui, n'est pas
                // touché.
                self.partir_de_ce_qu_on_voit();
                self.disque.intouchable = Some(lieu);
                self.suivre_le_document();
                Adoption {
                    repares,
                    refus: Some(err),
                    texte_rendu: false,
                    mise_de_cote: None,
                    repare: None,
                }
            }
        }
    }

    /// **L'écriture du document qu'on adopte** reprend là où son histoire s'arrête.
    fn reprendre_l_ecriture(
        &self,
        ouvert: &histoire::Ouvert,
        chemin: PathBuf,
        saisies: &Path,
    ) -> Result<(Ecriture, Option<histoire::Saisie>), String> {
        // 🐞 97 : jamais d'écriture après un rejeu incomplet. Un geste qui ne se rejoue pas
        // laissait écrire un instantané de l'état lu, qui recouvrait pour toujours ce qui le
        // suivait — le travail d'une version plus récente, ou ce qu'une version réparée saurait
        // relire. Le fichier reste tel quel ; ce qu'on change part dans un brouillon.
        // Une copie de secours se regarde, elle ne s'écrit pas (fiche 455).
        if super::copies::est_une_copie(&chemin) {
            return Err("c'est une copie de secours".to_string());
        }
        if let Some(e) = &self.disque.refuse_encore {
            return Err(format!(
                "des changements attendent d'y être écrits, et le disque les refuse encore ({e}) : ils sont à l'abri, et \
                 reviendront quand tu le rouvriras, la place faite"
            ));
        }
        match ouvert.geste_en_echec {
            Some(rang) => Err(format!(
                "rien ne s'écrit après son geste n° {rang}, qui ne se rejoue pas"
            )),
            None => {
                // Réparer sans demander : seulement s'il l'a choisi (fiche 334).
                let seul = super::reparer::sans_demander(&self.lancement.reglages);
                Ecriture::reprendre(ouvert, chemin, &self.disque.objets, (saisies, seul))
            }
        }
    }
}

/// **Chaque image que le document porte se lit dans sa tranche**, et la copie qu'une vidéo reçue
/// avait laissée à côté s'efface.
fn porter_les_liens(objets: &Objets, ouvert: &histoire::Ouvert, videos_recues: &std::path::Path) {
    porter_ses_tranches(objets, ouvert);
    for cle in ouvert.liens.keys().filter(|c| objets.est_scellee(c)) {
        // La copie qu'une vidéo reçue avait laissée à côté (🐞 35) : la clé que le document porte
        // n'en a plus besoin. Jamais pendant la séance : le décodeur et le lecteur l'ouvrent à
        // leur heure. Le nom vient de la clé : seul un fichier de ce dossier part.
        let _ =
            std::fs::remove_file(videos_recues.join(crate::chemins::nom_d_une_video_recue(cle)));
    }
}

/// Chaque image que le document porte se lit dans sa tranche.
pub(super) fn porter_ses_tranches(objets: &Objets, ouvert: &histoire::Ouvert) {
    for (cle, empreinte) in &ouvert.liens {
        // Un objet vide n'est jamais une image : c'est ce que le défaut COLLER-2 a scellé.
        // Sans lui, l'image est introuvable : son fichier se retrouve à la main (ABSENT-1).
        if let Some(t) = ouvert.objets.get(empreinte).filter(|t| t.longueur > 0) {
            objets.poser(
                cle,
                Source::Tranche {
                    empreinte: *empreinte,
                    offset: t.offset,
                    longueur: t.longueur,
                },
            );
        }
    }
}

/// Ce que l'adoption d'un fichier ouvert a dû faire, pour que l'ouverture le dise.
pub(crate) struct Adoption {
    /// Nœuds réparés au chargement.
    pub repares: usize,
    /// Pourquoi le fichier ne s'écrit pas sur place, s'il ne s'écrit pas.
    pub refus: Option<String>,
    /// Un texte en cours de frappe, laissé par un arrêt, est revenu dans le document.
    pub texte_rendu: bool,
    /// Où la fin ignorée du fichier a été mise de côté avant d'être recouverte (FIN-1).
    pub mise_de_cote: Option<PathBuf>,
    /// Où le fichier abîmé a été rangé avant la réparation de ses en-têtes (fiche 330).
    pub repare: Option<PathBuf>,
}

#[cfg(test)]
mod ajuste_239_tests;
#[cfg(test)]
#[path = "disque/alleger_331_tests.rs"]
mod alleger_331_tests;
#[cfg(test)]
#[path = "disque/coller_tests.rs"]
pub(crate) mod coller_tests;
#[cfg(test)]
mod copies_455_tests;
#[cfg(test)]
#[path = "disque/en_tete_330_tests.rs"]
mod en_tete_330_tests;
mod fermer;
#[cfg(test)]
#[path = "disque/fil_326_tests.rs"]
mod fil_326_tests;
#[cfg(test)]
#[path = "disque/fin_tests.rs"]
mod fin_tests;
#[cfg(test)]
#[path = "disque/futur_tests.rs"]
mod futur_tests;
#[cfg(test)]
#[path = "disque/histoire_tests.rs"]
mod histoire_tests;
#[cfg(test)]
#[path = "disque/ia_au_present_tests.rs"]
mod ia_au_present_tests;
#[cfg(test)]
#[path = "disque/intouchable_100_tests.rs"]
mod intouchable_100_tests;
#[cfg(test)]
mod lot_tests;
#[cfg(test)]
#[path = "disque/noms_329_tests.rs"]
mod noms_329_tests;
#[cfg(test)]
#[path = "disque/note_204_tests.rs"]
mod note_204_tests;
#[cfg(test)]
#[path = "disque/passe_31_tests.rs"]
mod passe_31_tests;
#[cfg(test)]
#[path = "disque/plein_278_tests.rs"]
mod plein_278_tests;
#[cfg(test)]
#[path = "disque/poussees_581_tests.rs"]
mod poussees_581_tests;
#[cfg(test)]
#[path = "disque/promesse_tests.rs"]
mod promesse_tests;
#[cfg(test)]
#[path = "disque/reparer_334_tests.rs"]
mod reparer_334_tests;
pub mod sans_fichier;
#[cfg(test)]
#[path = "disque/saute_328_tests.rs"]
mod saute_328_tests;
#[cfg(test)]
#[path = "disque/sauver_tests.rs"]
mod sauver_tests;
#[cfg(test)]
pub(crate) mod tests;
