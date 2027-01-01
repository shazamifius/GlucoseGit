//! **Un clic sur une vidéo** (VIDEO-1, fiche 169) : sur ▶, elle joue ou s'arrête ; sur l'icône du
//! son, il se rallume ou se coupe. Un clic qui n'a rien déplacé, et sur le nœud du dessus
//! seulement : un glisser déplace la vidéo, comme toute photo, et la sélectionne toujours.

use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
use crate::renderer::video::commandes::{touche, Touche};
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::hit_priority::PickOwner;
use std::path::{Path, PathBuf};

/// Une vidéo qui attend sa réponse : son fichier, et l'endroit où elle a été lâchée.
pub(crate) type Pose = (PathBuf, Endroit);

/// **La forme d'une vidéo avant sa première image** : 16:9, le format le plus courant ; elle
/// prend la sienne quand l'atelier l'a décodée (`Store::mesurer_les_videos`).
const FORME_D_ATTENTE: (f64, f64) = (1920.0, 1080.0);

/// **Un choix sur les vidéos choisies** (VIDEO-2, fiche 170), une commande chacun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choix {
    /// Qu'elles jouent seules, ou à leur ▶ : une bascule, comme le verrou.
    LectureAutomatique,
    /// Que celles gardées à côté entrent dans le document.
    DansLeDocument,
}

impl Choix {
    /// Les deux, dans l'ordre de la palette.
    pub const TOUS: [Choix; 2] = [Choix::LectureAutomatique, Choix::DansLeDocument];

    /// La fin de son identifiant, `video.<id>` : stable, une couche de raccourcis l'écrit.
    pub fn id(self) -> &'static str {
        match self {
            Choix::LectureAutomatique => "lecture-auto",
            Choix::DansLeDocument => "dans-le-document",
        }
    }

    /// Son nom à l'écran.
    pub fn nom(self) -> &'static str {
        match self {
            Choix::LectureAutomatique => "Vidéo : lecture automatique, ou au bouton ▶",
            Choix::DansLeDocument => "Vidéo : la mettre dans le document",
        }
    }
}

impl GlucoseApp {
    /// **Une vidéo déposée** — si ce fichier en est une et que ce système sait la lire : la
    /// question d'abord, dans le document ou à côté (VIDEO-2 ; demande du 25/11 : « que ce soit
    /// l'utilisateur qui choisit à chaque fois »). Le scribe scelle une vidéo dès qu'elle est
    /// posée : le choix vient avant. Des vidéos déposées ensemble partagent une question. Sinon
    /// `false`, et elle reste un lanceur, comme avant VIDEO-1.
    pub(crate) fn poser_une_video(&mut self, board: &str, path: &Path, ou: (f64, f64)) -> bool {
        use crate::renderer::video::{lisible_ici, signature};
        use std::io::Read;
        let mut debut = Vec::new();
        let lu = std::fs::File::open(path)
            .and_then(|f| f.take(signature::LONGUEUR as u64).read_to_end(&mut debut));
        if lu.is_err() || !signature::est_video(&debut) || !lisible_ici() || path.to_str().is_none()
        {
            return false;
        }
        let mut poses = match self.ui.question.take() {
            Some((_, Suite::Videos { poses })) => poses,
            autre => {
                if let Some((_, suite)) = autre {
                    self.laisser(suite);
                }
                Vec::new()
            }
        };
        poses.push((path.to_path_buf(), self.endroit_sur(board, ou)));
        let question = question_des_videos(&poses);
        self.demander(question, Suite::Videos { poses });
        true
    }

    /// Combien de vidéos déposées attendent leur question.
    pub(crate) fn videos_en_question(&self) -> usize {
        match &self.ui.question {
            Some((_, Suite::Videos { poses })) => poses.len(),
            _ => 0,
        }
    }

    /// **La réponse** : les vidéos se posent, dans le document ou à côté, d'un seul geste ;
    /// « Annuler » n'en pose aucune.
    pub(crate) fn repondre_aux_videos(&mut self, poses: &[Pose], reponse: Reponse) {
        let a_cote = match reponse {
            Reponse::Oui => false,
            Reponse::Non => true,
            _ => return self.rendre_les_copies_recues(poses),
        };
        self.store.begin_live_edit();
        for (path, endroit) in poses {
            let posee = self.poser_a(endroit, |app, board, ou| {
                app.poser_au_large(board, ou, |app| app.poser_la_video(board, path, ou, a_cote))
            });
            let Some(cle) = posee else {
                self.rendre_les_copies(std::slice::from_ref(path));
                continue;
            };
            // Dans le document, une copie reçue y est deux fois : elle se retire une fois scellée.
            if let Some(cle) = cle.filter(|_| !a_cote && self.est_recue(path)) {
                self.depot.a_retirer.push((cle, path.clone()));
            }
        }
        self.store.end_live_edit();
        self.sonder();
    }

    /// **RECUE-1 — une copie reçue que plus rien ne désigne se retire** (fiche 172 § 8). Une
    /// vidéo partagée au téléphone se copie dans le dossier privé de Glucose, que l'utilisateur ne
    /// voit pas : « Annuler », ou la question fermée sans réponse, l'y laissaient pour rien.
    pub(crate) fn rendre_les_copies_recues(&mut self, poses: &[Pose]) {
        for (chemin, _) in poses {
            self.rendre_les_copies(std::slice::from_ref(chemin));
        }
    }

    /// Parmi ces fichiers, ceux que Glucose avait reçus se retirent : rien ne les désignera.
    pub(crate) fn rendre_les_copies(&mut self, fichiers: &[PathBuf]) {
        for chemin in fichiers.iter().filter(|p| self.est_recue(p)) {
            retirer(chemin);
        }
    }

    /// **Une suite qu'aucune réponse ne suivra** — la question fermée, ou remplacée : ce
    /// qu'elle tenait se rend.
    pub(crate) fn laisser(&mut self, suite: Suite) {
        match suite {
            Suite::Videos { poses } => self.rendre_les_copies_recues(&poses),
            // Un chemin qu'on n'écrira pas : on a renoncé, et ce qui l'attendait le sait.
            Suite::Chemin(attente) => self.suivre_le_choix(attente.demande, None),
            Suite::AccordPublic(e) => self.reposer_a_l_ia(&e),
            _ => {}
        }
    }

    /// Les copies mises dans le document, retirées dès que le scribe les a scellées : le
    /// document ne dépend plus d'elles. Une copie dont le document s'est fermé avant reste.
    pub(crate) fn retirer_les_copies_scellees(&mut self) {
        let objets = &self.disque.objets;
        self.depot.a_retirer.retain(|(cle, chemin)| {
            let scellee = objets.est_scellee(cle);
            if scellee {
                retirer(chemin);
            }
            !scellee
        });
    }

    /// Ce fichier est-il une copie reçue, à Glucose seul ?
    pub(crate) fn est_recue(&self, chemin: &Path) -> bool {
        (self.depot.recues.as_deref()).is_some_and(|dossier| chemin.starts_with(dossier))
    }

    /// Pose cette vidéo, et rend sa clé : son chemin à côté, celle d'un fichier posé sinon.
    fn poser_la_video(
        &mut self,
        board: &str,
        path: &Path,
        ou: (f64, f64),
        a_cote: bool,
    ) -> Option<String> {
        let chemin = path.to_str()?;
        let src = match a_cote {
            true => chemin.to_string(),
            false => self.disque.objets.poser_un_fichier(chemin),
        };
        let taille = crate::interactions::clipboard::taille_posee(FORME_D_ATTENTE);
        let id = self.store.generate_id("img");
        let mut img = glucose_core::types::BoardImage::new(id, ou.0, ou.1, taille.0, taille.1);
        // À côté, son lien le dit, avec sa taille (comme une photo d'un dossier miroir).
        if a_cote {
            img.asset = Some(glucose_core::types::AssetRef::Link {
                href: src.clone(),
                sha256: None,
                size_bytes: std::fs::metadata(path).ok().map(|m| m.len()),
            });
        }
        if a_cote {
            img.affiche = Some(self.promettre_l_affiche(&img.id, &src));
            self.retenir_une_video_posee(&src);
        }
        img.src = Some(src.clone());
        (img.original_width, img.original_height) = FORME_D_ATTENTE;
        img.is_video = true;
        img.video.a_cote = a_cote;
        self.store.add_image(board, img);
        Some(src)
    }

    /// **L'affiche d'une vidéo gardée à côté** (fiche 195) : sa clé, promise au registre avant le
    /// geste — le scribe et le facteur l'attendent —, tenue par un fil qui lit sa première image.
    fn promettre_l_affiche(&mut self, id: &str, src: &str) -> String {
        use crate::persist::objets::{Promesse, Source};
        let horloge = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let cle = format!("affiche:{horloge}:{id}");
        let (promesse, parole) = Promesse::nouvelle();
        self.disque.objets.poser(&cle, Source::Promise(promesse));
        crate::renderer::video::affiche::promettre(src.to_string(), parole);
        cle
    }

    /// **Un choix sur les vidéos choisies**, d'un seul geste annulable : basculer leur lecture
    /// automatique, ou faire entrer dans le document celles gardées à côté (VIDEO-2).
    pub(crate) fn choisir_pour_les_videos(&mut self, choix: Choix) {
        let board = self.store.project.active_board_id.clone();
        let mut ids = self.store.selected_image_ids.to_vec();
        if choix == Choix::DansLeDocument {
            let ailleurs = self.celles_d_ailleurs(&board, &mut ids);
            // Leur fichier est sur un autre appareil : on le fait venir (fiche 239), et elles
            // entrent au document à leur arrivée. Hors d'une salle, rien ne peut le faire venir.
            let sans_salle = ailleurs
                .iter()
                .filter(|id| !self.faire_venir_la_video(&board, id))
                .count();
            if sans_salle > 0 {
                self.ui.show_toast(
                    "Son fichier n'est pas sur cet appareil : la vidéo reste à côté, son affiche aussi",
                );
            }
        }
        self.store.begin_live_edit();
        match choix {
            Choix::LectureAutomatique => _ = self.store.basculer_la_lecture_auto(&board, &ids),
            Choix::DansLeDocument => _ = self.store.mettre_dans_le_document(&board, &ids),
        }
        self.store.end_live_edit();
    }

    /// **Seules entrent au document les vidéos dont le fichier est ici** (fiche 195) : sur un
    /// autre appareil, « à côté » perdrait son affiche pour un fichier que rien n'apporte. Rend
    /// celles qu'il a écartées : leur fichier est ailleurs, on le fait venir (fiche 239).
    fn celles_d_ailleurs(&self, board: &str, ids: &mut Vec<String>) -> Vec<String> {
        let (ici, ailleurs) = ids.drain(..).partition(|id| {
            let img = self.store.image(board, id);
            let src = img
                .filter(|i| i.video.a_cote)
                .and_then(|i| i.src.as_deref());
            src.is_none_or(|src| !self.disque.objets.introuvable(src))
        });
        *ids = ici;
        ailleurs
    }

    /// **Le clic relâché touche-t-il une commande de vidéo ?** Rend `true` s'il en a actionné une. Tirer une poignée n'est pas un
    /// clic : elle mord parfois le bouton du son, et le suit jusqu'au lâcher. Touchée sans bouger, elle laisse le son répondre.
    pub(crate) fn toucher_une_video(&mut self) -> bool {
        // Sous « Plusieurs », la toucher la choisit : elle ne se lance pas (🐞 594).
        let choisit = self.ui.active_tool == crate::ui::ActiveTool::Plusieurs;
        if choisit || self.resize_session.as_ref().is_some_and(|s| s.moved) {
            return false;
        }
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let Some(dessus) = self.pick_candidates_at(wx, wy).into_iter().next() else {
            return false;
        };
        if dessus.owner != PickOwner::Image {
            return false;
        }
        let board = self.store.project.active_board_id.clone();
        let Some(img) = self.store.image(&board, &dessus.id).filter(|i| i.is_video) else {
            return false;
        };
        let Some(src) = img.src.clone() else {
            return false;
        };
        let magasin = &mut self.renderer.magasin;
        // En échec, elle n'a pas de ▶ (ABSENT-1) : le clic va au nœud.
        if magasin.echecs.contains(&src) {
            return false;
        }
        let lancee = magasin.etat_video(&src).is_some();
        match touche(img, self.mouse_pos, &vp, lancee) {
            Some(Touche::Lecture) => magasin.basculer_la_video(&src),
            Some(Touche::Son) => drop(magasin.basculer_le_son(&src)),
            None => return false,
        }
        // Lancer ou couper une vidéo change ce que le magasin montre, pas le document (fiche 281).
        self.tout_repeindre();
        true
    }
}

/// Retire une copie reçue ; déjà partie, rien à dire.
pub(crate) fn retirer(chemin: &Path) {
    match std::fs::remove_file(chemin) {
        Ok(()) => crate::dire!("[Glucose] copie reçue retirée : {}", chemin.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => crate::dire_erreur!("[Glucose] copie reçue gardée ({e}) : {}", chemin.display()),
    }
}

/// **La question d'une ou de plusieurs vidéos déposées** : ce que chaque réponse coûte, en mots.
fn question_des_videos(poses: &[Pose]) -> Question {
    let octets: u64 = (poses.iter())
        .filter_map(|(p, _)| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    let (titre, texte) = match poses.len() {
        1 => (
            "Une vidéo".to_string(),
            format!(
                "Dans le document, elle voyage avec lui ({} de plus). À côté, il reste léger, \
                 mais elle ne se joue plus si son fichier bouge, et un autre appareil n'en voit \
                 que la première image tant qu'il ne la demande pas.",
                taille_lisible(octets)
            ),
        ),
        n => (
            format!("{n} vidéos"),
            format!(
                "Dans le document, elles voyagent avec lui ({} de plus). À côté, il reste \
                 léger, mais chacune ne se joue plus si son fichier bouge, et un autre appareil \
                 n'en voit que la première image tant qu'il ne la demande pas.",
                taille_lisible(octets)
            ),
        ),
    };
    Question {
        titre,
        texte,
        choix: vec![
            ("Dans le document".into(), Reponse::Oui),
            ("À côté".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// Une taille comme on la lit : en Ko sous le mégaoctet, en Mo au-delà.
fn taille_lisible(octets: u64) -> String {
    match octets {
        0..1_000_000 => format!("{} Ko", octets.div_ceil(1000)),
        _ => format!("{} Mo", (octets + 500_000) / 1_000_000),
    }
}

/// **La question au dépôt** (VIDEO-2, fiche 170), jouée sur le vrai `GlucoseApp` avec la vraie
/// vidéo de téléphone en miniature.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use glucose_core::types::AssetRef;

    const ROUGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/donnees/rouge-64x48.mp4");

    /// Deux vidéos déposées ensemble, par le chemin de la fenêtre : une seule question, rien de
    /// posé avant la réponse — et rien ne se dit « posé ».
    fn deux_videos_deposees() -> Option<GlucoseApp> {
        if !crate::renderer::video::presence::present() {
            return None;
        }
        let mut app = GlucoseApp::new();
        app.ui.current_toast = None; // l'accueil
        app.drop_files(&[PathBuf::from(ROUGE), PathBuf::from(ROUGE)]);
        let toast = app.ui.current_toast.as_ref().map(|t| t.message.clone());
        assert_eq!(toast, None, "la question parle pour elles");
        let (question, _) = app.ui.question.as_ref().expect("la question");
        assert_eq!(
            question.titre, "2 vidéos",
            "une seule question pour les deux"
        );
        assert!(videos(&app).is_empty(), "rien n'est posé avant la réponse");
        Some(app)
    }

    fn videos(app: &GlucoseApp) -> Vec<glucose_core::types::BoardImage> {
        app.store.active_board().expect("le tableau").images.clone()
    }

    /// **VIDEO-6** : une vidéo à côté dont le fichier est chez un autre appareil propose « Mettre
    /// dans le document » dans une salle (c'est là qu'on la fait venir), pas hors d'une salle, pas
    /// à un lecteur.
    #[test]
    fn video_6_le_menu_propose_de_faire_venir_la_video_d_un_autre_appareil() {
        use crate::commandes::{applique::s_applique, Commande};
        let mut app = GlucoseApp::new();
        let board = app.store.project.active_board_id.clone();
        let mut film = glucose_core::types::BoardImage::new("film", 0.0, 0.0, 100.0, 60.0);
        film.is_video = true;
        film.video.a_cote = true;
        film.src = Some("/nulle/part/film.mp4".into());
        app.store.add_image(&board, film);
        app.store.select_image("film".into(), false);
        let commande = Commande::Video(Choix::DansLeDocument);
        assert!(
            !s_applique(&app.store, &app.ui, commande),
            "hors d'un partage"
        );
        assert!(app.store.partager_ce_canevas("a7"));
        assert!(s_applique(&app.store, &app.ui, commande), "dans un partage");
    }

    #[test]
    fn video_2_a_cote_les_videos_se_posent_d_un_seul_geste_et_restent_dehors() {
        let Some(mut app) = deux_videos_deposees() else {
            return;
        };
        app.repondre_a_la_question(Some(Reponse::Non));
        let posees = videos(&app);
        assert_eq!(posees.len(), 2);
        for v in &posees {
            assert!(v.is_video && v.video.a_cote, "à côté");
            assert!(
                matches!(v.asset, Some(AssetRef::Link { .. })),
                "son lien le dit"
            );
            // Son affiche (fiche 195) : promise au registre, tenue par sa première image.
            let cle = v.affiche.as_deref().expect("une affiche");
            let png = app.disque.objets.lire_en_attendant(cle).expect("tenue");
            let image = image::load_from_memory(&png).expect("un PNG").to_rgba8();
            assert_eq!(image.dimensions(), (64, 48), "sa première image");
            // Posée par la main d'ici : inscrite au registre, donc servable entière (fiche 239).
            let chemin = v.src.as_deref().expect("son chemin");
            assert!(
                app.registre(&app.disque.videos_posees).est_posee(chemin),
                "inscrite au registre des vidéos posées ici"
            );
        }
        let cles: Vec<_> = posees.iter().flat_map(|v| v.cles_qui_voyagent()).collect();
        assert_eq!(
            cles.len(),
            2,
            "deux affiches qui voyagent, aucun fichier : {cles:?}"
        );
        assert_ne!(cles[0], cles[1], "chacune la sienne");
        app.annuler();
        assert!(videos(&app).is_empty(), "un seul Ctrl+Z les retire toutes");
    }

    #[test]
    fn video_2_dans_le_document_ou_annuler() {
        let Some(mut app) = deux_videos_deposees() else {
            return;
        };
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert!(videos(&app).iter().all(|v| v.is_video && !v.video.a_cote));
        assert!(
            videos(&app).iter().all(|v| v.affiche.is_none()),
            "aucune affiche dedans"
        );
        let Some(mut app) = deux_videos_deposees() else {
            return;
        };
        app.repondre_a_la_question(Some(Reponse::Annuler));
        assert!(videos(&app).is_empty(), "Annuler n'en pose aucune");
    }

    /// AFFICHE-1 (fiche 195) — **L'affiche d'une vidéo à côté se scelle, le fichier non** : le
    /// document rouvert la relit, même le fichier parti.
    #[test]
    fn affiche_1_l_affiche_se_scelle_et_se_relit_sans_le_fichier() {
        use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};
        if !crate::renderer::video::presence::present() {
            return;
        }
        let d = dossier("affiche-1");
        let video = d.join("rouge.mp4");
        std::fs::write(&video, std::fs::read(ROUGE).expect("la vidéo")).expect("une copie");
        let doc = d.join("doc.glucose");
        let mut app = application(&d);
        app.save_to(doc.clone());
        app.drop_files(std::slice::from_ref(&video));
        app.repondre_a_la_question(Some(Reponse::Non));
        image_suivante(&mut app);
        let cle = videos(&app)[0].affiche.clone().expect("une affiche");
        let src = videos(&app)[0].src.clone().expect("son lien");
        assert!(app.disque.objets.est_scellee(&cle), "l'affiche entre");
        assert!(
            !app.disque.objets.est_scellee(&src),
            "le fichier reste dehors"
        );
        drop(app);
        std::fs::remove_file(&video).expect("le fichier part");
        let mut autre = rouvrir(&d, &doc);
        assert_eq!(videos(&autre)[0].affiche.as_deref(), Some(cle.as_str()));
        let png = autre.disque.objets.lire(&cle).expect("relue du document");
        let image = image::load_from_memory(&png).expect("un PNG").to_rgba8();
        assert_eq!(image.dimensions(), (64, 48));
        // Sans son fichier, elle n'entre pas au document : elle garderait le vide pour l'affiche.
        let id = videos(&autre)[0].id.clone();
        autre.store.set_selected_image_ids(vec![id]);
        autre.choisir_pour_les_videos(Choix::DansLeDocument);
        assert!(videos(&autre)[0].video.a_cote, "elle reste à côté");
        let dit = autre.ui.toast_message().map(str::to_string);
        assert!(
            dit.is_some_and(|t| t.contains("pas sur cet appareil")),
            "et le dit"
        );
    }

    /// RECUE-1 (fiche 172 § 8) — **Une copie reçue que plus rien ne désigne se retire** :
    /// « Annuler », la question fermée sans réponse ou remplacée par une autre la retirent tout de
    /// suite ; « À côté » la garde, le document la désigne ; « Dans le document » la retire une
    /// fois scellée, pas avant. Un fichier hors du dossier des copies reçues — celui de
    /// l'utilisateur — ne se touche jamais.
    #[test]
    fn recue_1_une_copie_recue_que_rien_ne_designe_se_retire() {
        use crate::persist::disque::tests::{application, dossier, image_suivante};
        if !crate::renderer::video::presence::present() {
            return;
        }
        let d = dossier("recue-1");
        let recues = d.join("telechargements");
        std::fs::create_dir_all(&recues).expect("le dossier des copies");
        let copie = |dossier: &Path, nom: &str| {
            let c = dossier.join(nom);
            std::fs::write(&c, std::fs::read(ROUGE).expect("la vidéo")).expect("une copie");
            c
        };
        let mut app = application(&d);
        app.save_to(d.join("doc.glucose"));
        app.depot.recues = Some(recues.clone());
        let deposer = |app: &mut GlucoseApp, chemin: &Path, reponse| {
            app.drop_files(&[chemin.to_path_buf()]);
            assert_eq!(app.videos_en_question(), 1);
            app.repondre_a_la_question(reponse);
        };

        let a_lui = copie(&d, "a-lui.mp4");
        deposer(&mut app, &a_lui, Some(Reponse::Annuler));
        assert!(a_lui.exists(), "le sien ne se touche jamais");
        let annulee = copie(&recues, "partage");
        deposer(&mut app, &annulee, Some(Reponse::Annuler));
        assert!(!annulee.exists(), "Annuler la retire");
        let fermee = copie(&recues, "partage (1)");
        deposer(&mut app, &fermee, None);
        assert!(!fermee.exists(), "la question fermée sans réponse aussi");
        let remplacee = copie(&recues, "partage (2)");
        app.drop_files(std::slice::from_ref(&remplacee));
        app.demander(Question::default(), Suite::NouveauDocument);
        assert!(!remplacee.exists(), "la question remplacée aussi");
        app.repondre_a_la_question(None);

        let a_cote = copie(&recues, "partage (3)");
        deposer(&mut app, &a_cote, Some(Reponse::Non));
        let dedans = copie(&recues, "partage (4)");
        deposer(&mut app, &dedans, Some(Reponse::Oui));
        app.retirer_les_copies_scellees();
        assert!(dedans.exists(), "pas avant d'être scellée");
        image_suivante(&mut app);
        app.retirer_les_copies_scellees();
        assert!(!dedans.exists(), "scellée, elle se retire");
        assert!(a_cote.exists(), "à côté, le document la désigne");
        assert_eq!(videos(&app).len(), 2, "les deux vidéos sont posées");
    }
}
