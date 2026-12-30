//! Les commandes de fichier vues depuis l'application : état « modifié », titre de fenêtre,
//! dialogues natifs, et les trois raccourcis qui les déclenchent.
//!
//! Le module voisin [`super`] fait l'I/O pure (encoder, écrire atomiquement, relire) sans rien
//! savoir de `GlucoseApp`. Ici on ne fait que l'orchestrer et remonter chaque échec par un
//! toast (standard § 6.4) : un enregistrement raté doit se voir.

use super::disque::Abime;
use super::import::message_d_import;
use super::objets::Source;
use super::recuperation::dans;
use super::{human_size, now_millis, SaveReport, APP_TITLE, DIRTY_MARK, UNTITLED};
use crate::app::GlucoseApp;
use crate::error::{DesktopError, DesktopResult};
use glucose_core::error::CoreError;
use glucose_core::persist::histoire::Genre;
use glucose_core::persist::FILE_EXTENSION;
use glucose_core::types::Project;
use std::io::Read;
use std::path::{Path, PathBuf};

// ── Dialogues ───────────────────────────────────────────────────────────────

/// Le sélecteur qui demande où enregistrer un document, en proposant ce nom.
fn ou_enregistrer(suggere: &str) -> crate::dialogue::Fichier {
    crate::dialogue::fichier()
        .filtre("Projet Glucose", &[FILE_EXTENSION])
        .nom(format!("{suggere}.{FILE_EXTENSION}"))
}

/// Le sélecteur qui choisit un document à ouvrir.
pub(super) fn un_document() -> crate::dialogue::Fichier {
    let [obsidian, excalidraw] = super::canevas::EXTENSIONS;
    crate::dialogue::fichier().filtre(
        "Glucose, Obsidian ou Excalidraw",
        &[FILE_EXTENSION, obsidian, excalidraw],
    )
}

// ── Commandes de l'application ──────────────────────────────────────────────

impl GlucoseApp {
    /// Y a-t-il des changements non enregistrés ?
    ///
    /// `store.version` n'avance que sur une vraie mutation du document : `push_undo` la fait
    /// avancer, la navigation non (UNDO-1). Comparer à la version du dernier enregistrement
    /// est donc exactement la question posée, sans compteur supplémentaire à tenir à jour.
    pub fn is_dirty(&self) -> bool {
        self.store.version != self.saved_version
    }

    /// **Comment enregistrer, dit à qui lit** : l'accord du clavier, ou « Enregistrer » dans le
    /// menu sous un doigt (🐞 124).
    pub(crate) fn dire_enregistrer(&self) -> String {
        crate::commandes::dire_la_commande(
            &self.ui.clavier,
            crate::commandes::Commande::Enregistrer,
        )
    }

    /// Le même, pour l'enregistrer ailleurs.
    pub(crate) fn dire_enregistrer_ailleurs(&self) -> String {
        crate::commandes::dire_la_commande(
            &self.ui.clavier,
            crate::commandes::Commande::EnregistrerSous,
        )
    }

    /// Nom du document affiché : celui du fichier s'il en a un, sinon celui du projet.
    pub fn document_label(&self) -> String {
        self.project_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                if self.store.project.name.is_empty() {
                    UNTITLED.to_string()
                } else {
                    self.store.project.name.clone()
                }
            })
    }

    /// Titre complet de la fenêtre, marqueur de modification compris.
    pub fn window_title(&self) -> String {
        let mark = if self.is_dirty() { DIRTY_MARK } else { "" };
        format!("{mark}{} — {APP_TITLE}", self.document_label())
    }

    /// Pose le titre sur la fenêtre s'il a changé. Appelé à chaque frame : le marqueur
    /// apparaît dès la première modification et disparaît dès l'enregistrement, sans qu'aucune
    /// mutation n'ait à y penser.
    pub fn sync_window_title(&mut self) {
        let title = self.window_title();
        if self.window_title_cache == title {
            return;
        }
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
        self.window_title_cache = title;
    }

    /// Enregistre, en demandant un chemin si le projet n'en a pas encore.
    pub fn save_project(&mut self) {
        self.enregistrer_puis(super::close::Puis::Rien);
    }

    /// **Enregistre, puis ce qui suit** : tout de suite s'il a un chemin ; sinon, le sélecteur
    /// demande où, et la suite attend son choix (DIAL-2).
    pub(crate) fn enregistrer_puis(&mut self, puis: super::close::Puis) {
        self.retrouver_sa_place();
        // Un document qui ne s'écrit pas sur place n'a pas de chemin où enregistrer (🐞 100), ni celui dont un autre
        // programme a pris le nom (🐞 281), ni celui où un changement ne s'écrit pas (🐞 286).
        let sur_place = self.project_path.clone();
        let pris = self.il_lui_faut_un_autre_nom();
        match sur_place.filter(|p| !pris && self.disque.intouchable.as_ref() != Some(p)) {
            Some(path) => {
                self.save_to(path);
                self.apres_l_enregistrement(puis);
            }
            None => self.enregistrer_sous_puis(puis),
        }
    }

    /// Enregistre sous un nouveau chemin, qui devient celui du projet.
    pub fn save_project_as(&mut self) {
        self.enregistrer_sous_puis(super::close::Puis::Rien);
    }

    fn enregistrer_sous_puis(&mut self, puis: super::close::Puis) {
        // Au téléphone, aucun sélecteur : notre version se range parmi les documents, sous un nom libre (🐞 281).
        if self.ui.documents_ranges && self.il_lui_faut_un_autre_nom() {
            self.ranger_dans_les_documents();
            return self.apres_l_enregistrement(puis);
        }
        let sous = ou_enregistrer(&self.document_label());
        let demande = super::choix::Demande::Enregistrer(puis);
        self.demander_un_fichier(sous, crate::dialogue::Mode::Enregistrer, demande);
    }

    /// Ouvre un projet, en remplaçant le document courant — après avoir demandé ce que devient
    /// le travail sans nom qu'on quitte (BROUILLON-1). Le fichier se choisit d'abord : renoncer
    /// au choix ne change rien.
    pub fn open_project(&mut self) {
        let demande = super::choix::Demande::Ouvrir;
        self.demander_un_fichier(un_document(), crate::dialogue::Mode::Un, demande);
    }

    /// Le chemin est connu : enregistrer, confirmer ou dire pourquoi ça a échoué.
    pub(crate) fn save_to(&mut self, path: PathBuf) {
        let _ = self.enregistrer_a(path, true);
    }

    /// **Le document ouvert prend ce nom, sans jamais écraser ce qui le porte** (🐞 119) : un nom
    /// pris entre la question et la copie est refusé dans le geste même.
    /// Rend l'ancien fichier, si son nom est encore le nôtre.
    pub(crate) fn changer_le_nom_du_document(&mut self, path: PathBuf) -> Option<PathBuf> {
        self.enregistrer_a(path, false)
    }

    fn enregistrer_a(&mut self, path: PathBuf, ecraser: bool) -> Option<PathBuf> {
        let mut quitte = None;
        let neuf = self.project_path.as_ref() != Some(&path);
        let message = match self.try_save(&path, ecraser, &mut quitte) {
            Ok(report) => {
                self.retenir_le_document(&path);
                self.project_path = Some(path);
                self.saved_version = self.store.version;
                save_message(&report, &self.document_label())
            }
            Err(err) => {
                // Copié là, mais ce disque refuse aussi la suite : c'est là qu'il continue, et le témoin le dit (🐞 278).
                if (self.disque.ecriture.as_ref()).is_some_and(|e| !e.brouillon && e.chemin == path)
                {
                    self.project_path = Some(path);
                }
                err.to_string()
            }
        };
        self.ui.show_toast(message);
        if neuf {
            self.dire_que_seul_ce_poste_le_sait();
        }
        // Ctrl+S pose un jalon : la Time Machine ouverte le montre aussitôt.
        if self.dock_manager.is_open(crate::dock::TabId::Temps) {
            self.lire_l_histoire();
        }
        self.sync_window_title();
        self.sonder();
        quitte
    }

    /// **Enregistrer ne réécrit plus rien** (HISTOIRE-1). Le document s'écrit déjà, geste
    /// après geste ; enregistrer, c'est :
    ///
    /// * au même endroit — poser un jalon, et attendre que tout soit sur le disque ;
    /// * ailleurs (« Enregistrer sous », ou le premier nom d'un brouillon) — copier le fichier
    ///   tel quel, histoire comprise, et continuer dans la copie ;
    /// * pour un document qui n'a encore aucun fichier — l'écrire là : sa base, ses gestes,
    ///   ses images.
    ///
    /// `quitte` reçoit l'ancien fichier, si son nom est encore le nôtre.
    fn try_save(
        &mut self,
        path: &Path,
        ecraser: bool,
        quitte: &mut Option<PathBuf>,
    ) -> DesktopResult<SaveReport> {
        let echec = |reason: String| DesktopError::SaveFailed {
            path: path.display().to_string(),
            reason,
        };
        let protege = self.disque.intouchable.as_deref();
        if protege.is_some_and(|p| super::verrou::meme_fichier(p, path)) {
            // 🐞 100 : le brouillon copié par-dessus recouvrait ce que le fichier gardait après
            // le geste qui ne se rejoue pas.
            return Err(echec(
                "il ne s'écrit pas sur place : enregistre-le sous un autre nom".to_string(),
            ));
        }
        let instant = now_millis();
        let ancien = self.disque.ecriture.as_ref().map(|e| e.chemin.clone());
        // Effacé, déplacé, jeté : rien n'est plus à ce nom, et c'est notre version qui s'y pose (🐞 281, 455).
        match (self.disque.ecriture.as_ref()).map(|e| e.chemin == path && path.exists()) {
            Some(true) => {}
            Some(false) => {
                // Ce qui attend s'écrit d'abord dans l'ancien fichier : la copie l'emporte.
                self.consigner();
                let avant = self.nom_du_document();
                if self.un_changement_ne_s_ecrit_pas() {
                    self.recommencer_ailleurs(path, ecraser, instant)
                        .map_err(echec)?;
                } else {
                    *quitte = (self.disque.ecriture.as_mut())
                        .ok_or_else(|| echec("aucun fichier ouvert".to_string()))?
                        .deplacer(path.to_path_buf(), ecraser)
                        .map_err(echec)?;
                }
                self.ce_qui_est_pose_suit(&avant, &self.nom_du_document());
            }
            // Sans écriture, il naîtrait par-dessus ce qui porte ce nom.
            None if !ecraser => {
                return Err(echec(
                    "il ne s'écrit pas ici : il ne change pas de nom".into(),
                ))
            }
            None => self
                .naitre(path.to_path_buf(), false, instant)
                .map_err(echec)?,
        }
        if ancien.as_deref() != Some(path) {
            let ancien = ancien.map(|p| p.display().to_string());
            self.la_salle_suit(ancien.as_deref(), path);
        }
        self.consigner();
        let ecriture = self
            .disque
            .ecriture
            .as_mut()
            .ok_or_else(|| echec("aucun fichier ouvert".to_string()))?;
        ecriture
            .jalon(&self.store.project, Genre::Enregistrement, "", instant)
            .map_err(echec)?;
        Ok(SaveReport {
            bytes: std::fs::metadata(path)
                .map(|m| m.len() as usize)
                .unwrap_or(0),
            assets: self.store.nombre_d_images(),
            unreadable: self.images_hors_du_document(),
        })
    }

    /// Les images dont les octets ne sont pas encore dans le document, et qu'aucun fichier ne
    /// porte plus : elles s'afficheront vides à la prochaine ouverture. L'utilisateur doit le
    /// savoir (standard § 6.4).
    fn images_hors_du_document(&self) -> usize {
        self.store
            .project
            .toutes_les_images()
            .filter_map(|i| i.src.as_deref())
            .filter(|cle| {
                !self.disque.objets.est_scellee(cle)
                    && !matches!(
                        self.disque.objets.source(cle),
                        Some(Source::Fichier(_) | Source::Dehors(_) | Source::Memoire(_))
                    )
            })
            .count()
    }

    /// Le chemin est connu : lire, adopter le document ou dire pourquoi ça a échoué.
    pub fn open_from(&mut self, path: PathBuf) {
        match self.ouvrir_et_dire(path) {
            // Ce qu'une ouverture dit de ses données reste, au jaune (🐞 100).
            (message, true) => self.ui.show_alerte(message),
            (message, false) => self.ui.show_toast_a_lire(message),
        }
    }

    /// Ouvre, et **rend** ce que l'ouverture a à dire sans le dire : le lancement l'ajoute à
    /// son propre compte rendu — un geste, un compte rendu. Vrai : c'est une alerte sur ses
    /// données — le document ouvert ne s'écrit pas sur place.
    pub(crate) fn ouvrir_et_dire(&mut self, path: PathBuf) -> (String, bool) {
        if super::canevas::est_un_canevas(&path) {
            self.importer_un_canevas(&path);
            return ("Le canevas se lit…".into(), false);
        }
        let mut alerte = false;
        let nom_lu = super::documents::nom_de(&path);
        let recu = self.disque.recus.contains(&path);
        let message = match self.try_open(&path) {
            Ok(Ouverture::Glucose(report)) => {
                self.disque.recus.remove(&path);
                self.retenir_le_document(&path);
                // Venu d'un fichier, il en garde le nom d'une session à l'autre (fiche 80).
                self.store.identite = path.display().to_string();
                self.project_path = Some(path);
                self.saved_version = self.store.version;
                alerte = report.abime != Abime::Intact || report.refus.is_some();
                let nom = self.document_label();
                let message =
                    open_message(&self.store.project, &nom, &report, &self.dire_enregistrer());
                let (message, de_plus) = self.dire_ce_qui_est_rendu(message);
                alerte |= de_plus;
                match recu && report.abime() {
                    true => et_l_original(message),
                    false => message,
                }
            }
            Ok(Ouverture::Tauri(importe)) => {
                message_d_import(&self.store.project.name, &importe, &self.dire_enregistrer())
            }
            Err(err) if recu => et_l_original(dire_l_echec(nom_lu, err)),
            Err(err) => dire_l_echec(nom_lu, err),
        };
        self.sync_window_title();
        self.sonder();
        (message, alerte)
    }

    fn try_open(&mut self, path: &Path) -> DesktopResult<Ouverture> {
        let ouvrir_err = |e: std::io::Error| DesktopError::OpenFailed {
            path: path.display().to_string(),
            reason: e.to_string(),
        };
        let mut tete = [0u8; 16];
        let lus = std::fs::File::open(path)
            .and_then(|mut f| f.read(&mut tete))
            .map_err(ouvrir_err)?;
        if glucose_core::persist::tauri::reconnaitre(&tete[..lus]).is_some() {
            let octets = std::fs::read(path).map_err(ouvrir_err)?;
            return self.importer_de_tauri(path, &octets).map(Ouverture::Tauri);
        }
        // Un document qu'une autre fenêtre de Glucose écrit s'ouvre là-bas, pas ici : deux
        // fenêtres au même titre, dont une qui n'écrit rien, c'est à ne plus savoir laquelle
        // fermer. Celle-ci garde son document.
        let ecrit_ici = self
            .disque
            .ecriture
            .as_ref()
            .is_some_and(|e| super::verrou::meme_fichier(&e.chemin, path));
        if !ecrit_ici && super::verrou::ecrit_ailleurs(path) {
            // Elle ne se tait pas : l'autre fenêtre clignote (🐞 56).
            super::attention::prevenir(&self.disque.attention.dossier, path);
            return Err(DesktopError::DejaOuvertAilleurs {
                nom: path.file_stem().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                ),
            });
        }
        // Relu à part : sous Windows, une poignée de lecture que celle-ci garderait ouverte
        // pendant la question « un autre l'écrit-il ? » ferait répondre oui pour tout fichier
        // en lecture seule — c'était elle qui le tenait.
        if ecrit_ici && (self.disque.ecriture.as_ref()).is_some_and(|e| e.en_attente() > 0) {
            self.lacher_son_fichier(path);
        }
        self.rendre_ce_qui_attendait(path);
        let f = std::fs::File::open(path).map_err(ouvrir_err)?;
        let ouvert = self.lire_et_accorder(path, f)?;
        let adoption = self.adopter_un_ouvert(&ouvert, path.to_path_buf());
        Ok(Ouverture::Glucose(OpenReport {
            repaired: adoption.repares,
            fin_ignoree: ouvert.fin_ignoree,
            mise_de_cote: adoption.mise_de_cote,
            repare: adoption.repare,
            abime: self.disque.abime,
            refus: adoption.refus,
            texte_rendu: adoption.texte_rendu,
            au_telephone: self.ui.documents_ranges,
        }))
    }
}

/// Ce qu'une ouverture a rendu : un document de Glucose Rust, ou un import de Glucose Tauri.
enum Ouverture {
    Glucose(OpenReport),
    Tauri(super::import::Importe),
}

/// Ce qu'une ouverture a dû rattraper. Tout se dit à l'utilisateur plutôt que de se faire en
/// silence (§ 6.4).
struct OpenReport {
    /// Assignations de domaine réparées.
    repaired: usize,
    /// Octets de fin ignorés : un enregistrement interrompu (un plantage, une coupure).
    fin_ignoree: u64,
    /// Où ces octets ont été mis de côté avant que l'écriture ne les recouvre (FIN-1).
    mise_de_cote: Option<PathBuf>,
    /// Où le fichier abîmé a été rangé avant la réparation de ses en-têtes (fiche 330).
    repare: Option<PathBuf>,
    /// Ce que l'histoire avait d'abîmé (fiche 328).
    abime: Abime,
    /// Pourquoi le fichier ne s'écrit pas sur place, s'il ne s'écrit pas : les changements
    /// iront dans un brouillon.
    refus: Option<String>,
    /// Le texte qu'on tapait quand Glucose s'est arrêté est revenu.
    texte_rendu: bool,
    /// Au téléphone, aucun outil n'atteint ce que Glucose met de côté : son chemin ne se dit pas (🐞 332).
    au_telephone: bool,
}

impl OpenReport {
    /// Ce document n'était pas entier.
    fn abime(&self) -> bool {
        self.abime != Abime::Intact || self.fin_ignoree > 0 || self.repare.is_some()
    }
}

fn save_message(report: &SaveReport, label: &str) -> String {
    let mut msg = format!("« {label} » enregistré — {}", human_size(report.bytes));
    if report.assets > 0 {
        msg.push_str(&format!(", {} image(s) dans le document", report.assets));
    }
    if report.unreadable > 0 {
        msg.push_str(&format!(", {} introuvable(s)", report.unreadable));
    }
    msg
}

/// Un fichier que Glucose ne sait pas lire : lequel, et pourquoi. Les autres échecs nomment déjà le leur.
fn dire_l_echec(nom: String, err: DesktopError) -> String {
    match err {
        DesktopError::Core(CoreError::DeserializationError(raison)) => {
            format!("« {nom} » ne s'ouvre pas : {raison}")
        }
        autre => autre.to_string(),
    }
}

/// **Un document reçu d'une autre application, et abîmé** : ce qui manque ici est peut-être entier là-bas (🐞 332).
fn et_l_original(mut dit: String) -> String {
    if !dit.ends_with('.') {
        dit.push('.');
    }
    dit + " C'est une copie : Glucose n'a pas touché à l'original, dans l'application d'où il vient."
}

/// `nom` : celui du fichier, que la liste des documents montre aussi ; un document peut en porter un autre au dedans.
fn open_message(project: &Project, nom: &str, report: &OpenReport, enregistrer: &str) -> String {
    let refus = report.refus.as_deref();
    let Some(mut msg) = dire_le_refus(refus, report.abime, Some(nom), enregistrer) else {
        return ouvert_sans_refus(project, nom, report);
    };
    if report.fin_ignoree > 0 {
        msg.push_str(&en_phrase(&dire_la_fin(
            report.fin_ignoree,
            report.mise_de_cote.as_deref(),
            report.au_telephone,
        )));
    }
    if report.repaired > 0 {
        msg.push_str(&format!(
            " {} nœud(s) réparé(s) : domaine disparu ou pondération aberrante.",
            report.repaired
        ));
    }
    if report.texte_rendu {
        msg.push_str(" Le texte que tu tapais quand Glucose s'est arrêté est revenu.");
    }
    msg
}

/// Un fragment (« , la fin … ») devenu sa propre phrase.
pub(super) fn en_phrase(fragment: &str) -> String {
    let f = fragment.trim_start_matches(", ");
    let mut lettres = f.chars();
    lettres.next().map_or_else(String::new, |p| {
        format!(" {}{}.", p.to_uppercase(), lettres.as_str())
    })
}

/// Ce que dit une ouverture ordinaire.
fn ouvert_sans_refus(project: &Project, nom: &str, report: &OpenReport) -> String {
    let boards = project.boards.len();
    let mut msg = format!("« {nom} » ouvert — {boards} tableau(x)");
    if report.repaired > 0 {
        msg.push_str(&format!(
            ", {} nœud(s) réparé(s) : domaine disparu ou pondération aberrante",
            report.repaired
        ));
    }
    if report.fin_ignoree > 0 {
        msg.push_str(&dire_la_fin(
            report.fin_ignoree,
            report.mise_de_cote.as_deref(),
            report.au_telephone,
        ));
    }
    if report.texte_rendu {
        msg.push_str(", le texte que tu tapais quand Glucose s'est arrêté est revenu : continue");
    }
    if let Some(copie) = &report.repare {
        msg.push_str(&format!(
            ". {}",
            dire_la_reparation(copie, report.au_telephone)
        ));
    }
    msg
}

/// **Un en-tête abîmé, réparé** (fiche 330), en français simple : dit une fois — rouvert, le
/// fichier est intact et ne dit plus rien.
pub(super) fn dire_la_reparation(copie: &Path, au_telephone: bool) -> String {
    format!(
        "Un endroit abîmé de son histoire a été réparé : rien n'est perdu. Le fichier d'avant la \
         réparation est gardé{}",
        dans(copie, au_telephone)
    )
}

/// **Ce qu'une ouverture dit d'un fichier abîmé ou qui ne s'écrit pas sur place** (🐞 100 ;
/// fiche 328), en français simple (il ne code pas) — un document nommé
/// (`nom`) comme son travail non enregistré rouvert au lancement (`None`) : ce qui s'est passé,
/// combien de changements ne sont pas montrés, que rien n'a changé, et la sortie. `None` : un
/// fichier intact qui s'écrit sur place, rien à dire.
pub(super) fn dire_le_refus(
    refus: Option<&str>,
    abime: Abime,
    nom: Option<&str>,
    enregistrer: &str,
) -> Option<String> {
    let sortie = format!("{enregistrer} enregistrera ton travail dans un nouveau fichier.");
    const AVANT: &str = "Glucose l'a ouvert tel qu'il était juste avant l'endroit abîmé, sans \
                         rien y changer";
    const SAUTE: &str = "Glucose l'a sauté et a ouvert tout ce qui le suit.";
    let saute = if abime == Abime::Saute {
        format!(" Un endroit de son histoire est abîmé : {SAUTE}")
    } else {
        String::new()
    };
    let dit = match (abime, refus, nom) {
        (Abime::Arrete(n), _, Some(nom)) => {
            format!("« {nom} » est abîmé. {AVANT} : {} {sortie}", pas_montres(n))
        }
        (Abime::Arrete(n), _, None) => format!(
            "Ton travail non enregistré est revenu, mais une partie est abîmée. {AVANT} : {} \
             {sortie}",
            pas_montres(n)
        ),
        (_, Some(r), Some(nom)) => format!(
            "Glucose ne peut pas écrire dans « {nom} » ({r}). Il l'a ouvert sans rien y changer.\
             {saute} {sortie}"
        ),
        (_, Some(r), None) => format!(
            "Ton travail non enregistré est revenu, mais Glucose ne peut pas écrire dans son \
             fichier ({r}).{saute} {sortie}"
        ),
        (Abime::Saute, None, Some(nom)) => format!("« {nom} » est abîmé à un endroit : {SAUTE}"),
        (Abime::Saute, None, None) => format!(
            "Ton travail non enregistré est revenu, mais un endroit de son fichier est abîmé : \
             {SAUTE} {enregistrer} pour lui donner un nom."
        ),
        (Abime::Intact, None, _) => return None,
    };
    Some(dit)
}

/// Combien de changements l'ouverture ne montre pas — le geste où le rejeu s'arrête et ceux
/// qui le suivent —, et qu'ils restent dans le fichier.
fn pas_montres(n: usize) -> String {
    match n {
        1 => "le dernier changement n'est pas montré ; il reste dans le fichier.".to_string(),
        n => format!(
            "les {n} derniers changements ne sont pas montrés ; ils restent dans le fichier."
        ),
    }
}

/// Ce qu'une ouverture dit d'une fin ignorée : sa taille, et où elle a été mise de côté —
/// rien n'est recouvert sans l'avoir été (FIN-1). Sans lieu, le document ne s'écrit pas sur
/// place, et la fin n'a pas été touchée.
pub(super) fn dire_la_fin(octets: u64, cote: Option<&Path>, au_telephone: bool) -> String {
    let taille = human_size(usize::try_from(octets).unwrap_or(usize::MAX));
    match cote {
        Some(p) => format!(
            ", la fin d'un enregistrement interrompu ({taille}) mise de côté{}",
            dans(p, au_telephone)
        ),
        None => format!(", la fin d'un enregistrement interrompu ({taille}) laissée intacte"),
    }
}

#[cfg(test)]
mod tests;
