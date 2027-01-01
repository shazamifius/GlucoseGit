//! **La vie de l'application sous Android** (VIE-1, fiche 56) : le système reprend la
//! surface quand Glucose passe derrière une autre application, et la rend au retour.
//!
//! C'est le chemin même du partage : on est dans Pinterest, on partage une image vers Glucose,
//! et Glucose revient au premier plan avec une surface neuve. La présentation garde la carte
//! et ses textures, et ne refait que la surface ([`crate::present::Presenter`]) ; entre les
//! deux, Glucose ne dessine rien — il n'y a personne pour voir.
//!
//! « En arrière-plan » n'est pas un état que l'application tient à côté : c'est « la
//! présentation n'a pas de surface ». Une seule vérité, qui ne peut pas diverger.
//!
//! Le document s'écrit déjà geste après geste, et un système qui tue l'application en
//! arrière-plan ne lui fait rien perdre. **Où l'on regardait, lui, ne s'écrivait qu'en fermant**
//! (🐞 266) : un téléphone ne ferme jamais Glucose, il le tue. Cela s'écrit donc en passant
//! derrière.

use super::GlucoseApp;
use std::num::NonZeroU32;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

/// **Ce que Glucose attend du disque en passant derrière**, au plus : Android dit figée une application qui ne lui répond pas en cinq
/// secondes (developer.android.com/topic/performance/vitals/anr). D'ordinaire, quelques millisecondes.
const LE_DISQUE_AVANT_DE_PARTIR: std::time::Duration = std::time::Duration::from_secs(3);

/// Attend ce que le disque répond, et dit ce qui n'y est pas ; rien, si tout y est. Un refus se dit comme un retard (🐞 461).
fn ce_qui_manque(ecrit: &Receiver<Result<(), String>>) -> Option<String> {
    match ecrit.recv_timeout(LE_DISQUE_AVANT_DE_PARTIR) {
        Ok(Ok(())) => None,
        Ok(Err(refus)) => Some(format!("le disque a refusé : {refus}")),
        Err(RecvTimeoutError::Timeout) => Some("le disque n'a pas fini d'écrire".into()),
        Err(RecvTimeoutError::Disconnected) => Some("plus personne n'écrit".into()),
    }
}

impl GlucoseApp {
    /// **Glucose est-il derrière une autre application ?** La présentation le sait : elle n'a
    /// plus de surface.
    pub(crate) fn en_arriere_plan(&self) -> bool {
        self.presenter.as_ref().is_some_and(|p| !p.a_sa_surface())
    }

    /// **Le système reprend la surface.**
    pub(crate) fn suspendre(&mut self) {
        // Avant d'écrire : un geste coupé en route ne s'enregistre pas (🐞 518).
        self.oublier_les_doigts();
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.lacher_la_surface();
        }
        // Les photos décodées que l'écran ne montrait pas pèseraient tant que Glucose est derrière (MEMOIRE-5, fiche 720).
        self.renderer.magasin.rendre_ce_que_l_ecran_ne_montre_pas();
        // Plus aucune image jusqu'au retour : l'entracte n'en attend aucune. Ouvert, il
        // empilerait une tranche à chaque tour sans jamais se vider — sous Android, où chaque
        // réveil est un tour (fiche 377), jusqu'à des Go (🐞 142, fiche 378).
        self.chronique.entracte.oublier();
        let ecrit = self.garder_la_vue();
        // On est parti de soi-même : le document n'a pas fait tomber Glucose (🐞 590).
        self.lancement.tombes.il_tient();
        // Personne ne dessine plus : l'heure de sa vignette, avant que le système ne tue Glucose.
        let document = self.project_path.as_deref();
        self.disque.recents.vignettes.quitter(document);
        // Le système peut maintenant tuer Glucose sans prévenir : la boîte noire le sait.
        self.chronique.noter_le_plan(true);
        crate::dire!("[Glucose] vie : en arriere-plan, la surface est rendue au systeme");
        // En dernier, la surface déjà rendue : Android n'arrête l'application qu'une fois ceci fini, et ne tue que les arrêtées.
        // Sans l'attendre, ce qui partait vers le disque se perdait avec elle (🐞 461).
        if let Some(manque) = ecrit.and_then(|e| ce_qui_manque(&e)) {
            crate::dire_erreur!("[Glucose] vie : avant l'arriere-plan, {manque}");
        }
    }

    /// **Où l'on regarde s'écrit dans le document** (🐞 266), sans attendre le disque : personne ne
    /// voit plus Glucose, mais le système attend qu'il rende la surface. Un signet posé aussi, et le
    /// bord d'un rideau lâché, sur le moment : ce sont des gestes de la main.
    ///
    /// Rend de quoi l'attendre, à qui doit savoir que tout y est.
    pub(crate) fn garder_la_vue(&mut self) -> Option<Receiver<Result<(), String>>> {
        self.consigner();
        let e = self.disque.ecriture.as_mut()?;
        e.vue_si_elle_a_change(&self.store.project);
        e.largeurs(&self.store.largeurs_des_rideaux);
        Some(e.synchroniser_plus_tard())
    }

    /// **Ce que le retour au premier plan fait avant de repeindre**, sans surface ni fenêtre.
    fn revenir_au_premier_plan(&mut self) {
        // Le lien du canevas partagé a pu mourir pendant le sommeil : l'éprouver tout de suite,
        // pour que le témoin dise vrai dès qu'il écrit (SYNCHRO-2).
        if let Some(cp) = self.lancement.agents.partage.as_ref() {
            cp.lien.eprouver();
        }
        self.chronique.noter_le_plan(false);
        self.lancement.reseau.a_pu_revenir();
        self.redemander_les_images();
        // Un processus qui vivait derrière n'a pas vu les versions parues (🐞 189).
        self.reverifier_la_mise_a_jour();
    }

    /// **Le système rend une surface** : la présentation s'y accorde, ou une neuve s'ouvre ;
    /// puis toute la vue se repeint — la surface neuve ne porte rien.
    pub(super) fn reprendre(&mut self) {
        if !self.en_arriere_plan() {
            return;
        }
        self.revenir_au_premier_plan();
        let Some(window) = self.window.clone() else {
            return;
        };
        let debut = std::time::Instant::now();
        let rendue = match self.presenter.as_mut() {
            Some(presenter) => presenter.retrouver_la_surface(&window),
            None => Err(crate::error::DesktopError::WindowError(
                "aucune presentation".into(),
            )),
        };
        if let Err(e) = rendue {
            crate::dire_erreur!("[Glucose] vie : {e} -- une presentation neuve s'ouvre");
            self.rouvrir_la_presentation(&window);
        }
        self.sonder();
        crate::dire!(
            "[Glucose] vie : au premier plan, la surface revenue en {} ms",
            debut.elapsed().as_millis()
        );
    }
}

impl GlucoseApp {
    /// **Une présentation neuve à la place de l'ancienne**, qui se ferme d'abord : deux moteurs ne tiennent pas une même fenêtre.
    pub(super) fn rouvrir_la_presentation(
        &mut self,
        window: &std::sync::Arc<winit::window::Window>,
    ) {
        self.presenter = None;
        let taille = window.inner_size();
        let w = NonZeroU32::new(taille.width).unwrap_or(NonZeroU32::MIN);
        let h = NonZeroU32::new(taille.height).unwrap_or(NonZeroU32::MIN);
        match self.presentation_neuve(window, w, h) {
            Ok(neuve) => self.presenter = Some(neuve),
            Err(e) => crate::dire_erreur!("[Glucose] vie : aucune presentation possible : {e}"),
        }
    }

    /// **Ce que le système dit** entre deux images : ses marges, puis le clavier du téléphone
    /// (BORD-1, CLAVIER-1), le mouvement qu'il veut (GIF-3), et son geste retour.
    pub(crate) fn suivre_le_systeme(&mut self) {
        self.suivre_les_marges();
        self.suivre_le_clavier();
        self.suivre_le_mouvement();
        self.suivre_le_retour();
    }

    /// **Le mouvement que le système veut** (GIF-3, fiche 159 § 8) : le magasin fige ou relance
    /// les GIF ; une image le montre.
    pub(crate) fn suivre_le_mouvement(&mut self) {
        self.adopter_le_mouvement(crate::plateforme::mouvement::reduit());
    }

    /// **Le magasin suit ce réglage**, et il est le seul à le tenir pour Glucose : les GIF, le
    /// glissement des rideaux le lisent là. Une épreuve le donne ici, jamais au réglage du
    /// système : il est à tout le processus (🐞 134, fiche 368).
    pub(super) fn adopter_le_mouvement(&mut self, reduit: bool) {
        if self.renderer.magasin.mouvement_reduit() != reduit {
            self.renderer.magasin.reduire_le_mouvement(reduit);
            self.sonder();
        }
    }

    /// **Les marges que le système vient de dire** (BORD-1, fiche 57) — la barre d'état, la
    /// navigation, le clavier qui sort ou rentre : l'interface s'y cale, et la ligne qu'on
    /// écrit reste au-dessus du clavier.
    pub(crate) fn suivre_les_marges(&mut self) {
        if let Some(marges) = crate::plateforme::marges::nouvelles() {
            self.adopter_les_marges(marges);
        }
    }

    /// Ces marges deviennent celles de l'interface.
    pub(crate) fn adopter_les_marges(&mut self, marges: crate::plateforme::marges::Marges) {
        if self.ui.marges == marges {
            return;
        }
        // Le journal le dit : ce que chaque téléphone annonce ne se devine pas ailleurs.
        crate::dire!(
            "[Glucose] marges : haut {}, bas {}, gauche {}, droite {}, clavier {}, gestes {:?}",
            marges.haut,
            marges.bas,
            marges.gauche,
            marges.droite,
            marges.clavier,
            marges.gestes
        );
        self.ui.marges = marges;
        self.sonder();
        self.garder_la_ligne_en_vue();
    }
}

#[cfg(test)]
mod vignette_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::present::{Issue, Presenter};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;
    use winit::platform::pump_events::PumpStatus;

    /// Une présentation qui compte les surfaces qu'on lui fait lâcher, et dit si elle en tient.
    pub(crate) struct Temoin(pub Arc<AtomicUsize>, pub bool);

    impl Presenter for Temoin {
        fn resize(&mut self, _: NonZeroU32, _: NonZeroU32) -> crate::error::DesktopResult<()> {
            Ok(())
        }
        fn present(&mut self, _: &tiny_skia::Pixmap) -> crate::error::DesktopResult<Issue> {
            Ok(Issue::Presentee)
        }
        fn lacher_la_surface(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
            self.1 = false;
        }
        fn a_sa_surface(&self) -> bool {
            self.1
        }
        fn nom(&self) -> &'static str {
            "temoin"
        }
        fn rythme(&self) -> &'static str {
            "aucun"
        }
    }

    /// **VIE-1** : quand le système reprend la surface, la présentation la lâche — et
    /// l'application se sait en arrière-plan, et cesse de dessiner jusqu'au retour.
    #[test]
    fn test_suspended_releases_the_surface_and_stops_drawing() {
        let lachees = Arc::new(AtomicUsize::new(0));
        let mut app = GlucoseApp::new();
        app.presenter = Some(Box::new(Temoin(lachees.clone(), true)));
        assert!(!app.en_arriere_plan());
        app.suspendre();
        assert_eq!(
            lachees.load(Ordering::Relaxed),
            1,
            "la surface doit être lâchée"
        );
        assert!(
            app.en_arriere_plan(),
            "plus rien ne se dessine en arrière-plan"
        );
    }

    /// **🐞 266** : tué derrière une autre application, Glucose rouvre le document là où on le
    /// regardait. Repasser derrière sans avoir bougé n'allonge pas le fichier.
    #[test]
    fn vue_266_tue_en_arriere_plan_il_se_rouvre_la_ou_l_on_regardait() {
        use crate::persist::disque::tests::{application, dossier, image_suivante, noter};
        let d = dossier("vie-vue");
        let chemin = d.join("vu.glucose");
        let mut app = application(&d);
        noter(&mut app, "c1", "un document");
        app.save_to(chemin.clone());
        let t = app.store.project.active_board_id.clone();
        let ici = glucose_core::types::Viewport {
            x: -340.0,
            y: 1250.0,
            scale: 0.31,
        };
        app.store.set_viewport(&t, ici);
        app.suspendre();
        image_suivante(&mut app);
        let taille = || std::fs::metadata(&chemin).unwrap().len();
        let ecrit = taille();
        app.suspendre();
        image_suivante(&mut app);
        assert_eq!(taille(), ecrit, "rien n'a bougé : rien de plus ne s'écrit");
        // Tué : aucune fermeture.
        drop(app);
        let mut relance = application(&d);
        relance.retrouver_le_travail(None);
        assert_eq!(relance.project_path.as_deref(), Some(chemin.as_path()));
        assert_eq!(relance.store.viewport(), ici);
    }

    /// **🐞 461 : ce que le disque refuse laisse sa ligne**, comme ce qu'il n'a pas fini ; ce qu'il a écrit n'en laisse pas.
    #[test]
    fn bug_461_un_refus_du_disque_se_dit() {
        let dit = |reponse: Option<Result<(), String>>| {
            let (r, attente) = std::sync::mpsc::channel();
            if let Some(reponse) = reponse {
                r.send(reponse).expect("reçue");
            }
            drop(r);
            ce_qui_manque(&attente)
        };
        assert_eq!(dit(Some(Ok(()))), None);
        assert!(dit(Some(Err("disque plein".into()))).is_some_and(|m| m.contains("disque plein")));
        assert!(dit(None).is_some());
    }

    /// **🐞 461 : Android ne tue Glucose qu'une fois le dernier geste sur le disque** : passer derrière attend un disque lent, et ne
    /// l'attend pas sans fin.
    #[test]
    fn bug_461_passer_derriere_attend_le_disque() {
        use crate::persist::disque::tests::{application, dossier, noter};
        let d = dossier("vie-disque-lent");
        let chemin = d.join("lent.glucose");
        let mut app = application(&d);
        noter(&mut app, "c1", "un document");
        app.save_to(chemin.clone());
        let gestes = || {
            let mut f = std::fs::File::open(&chemin).expect("le fichier");
            glucose_core::persist::histoire::ouvrir(&mut f).map_or(0, |o| o.gestes.len())
        };
        let avant = gestes();
        let ecriture = app.disque.ecriture.as_ref().expect("il s'écrit");
        let lent = ecriture.retenir();
        noter(&mut app, "c2", "le dernier geste");
        let disque = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            drop(lent);
        });
        app.suspendre();
        // Tué ici : ce que le fichier porte à cet instant est tout ce qui reste.
        assert_eq!(gestes(), avant + 1);
        disque.join().expect("le disque");

        let ecriture = app.disque.ecriture.as_ref().expect("il s'écrit");
        let bloque = ecriture.retenir();
        let debut = std::time::Instant::now();
        app.suspendre();
        assert!(debut.elapsed() < LE_DISQUE_AVANT_DE_PARTIR * 3 / 2);
        drop(bloque);
    }

    /// **Un signet est un geste** (fiche 530) : posé, puis Glucose tué aussitôt, sans jamais passer
    /// derrière une autre application, il est là.
    #[test]
    fn vue_530_un_signet_pose_puis_tue_devant_est_la() {
        use crate::persist::disque::tests::{application, dossier, image_suivante, noter};
        let d = dossier("vie-signet");
        let chemin = d.join("signet.glucose");
        let mut app = application(&d);
        noter(&mut app, "c1", "un document");
        app.save_to(chemin.clone());
        image_suivante(&mut app);
        app.poser_le_signet('4');
        let t = app.store.project.active_board_id.clone();
        let pose = app.store.bookmark(&t, "4");
        assert!(pose.is_some());
        drop(app);
        let mut relance = application(&d);
        relance.retrouver_le_travail(Some(chemin));
        assert_eq!(relance.store.bookmark(&t, "4"), pose);
    }

    /// **BOITE-ANDROID** (fiche 65) : passer derrière s'écrit dans la boîte noire, sur le disque
    /// au retour de l'appel — le système peut tuer Glucose l'instant d'après, et la session doit
    /// alors se lire fermée en arrière-plan, pas interrompue.
    #[test]
    fn test_boite_android_passer_derriere_s_ecrit_dans_la_boite_noire() {
        use crate::boite_noire::bilan::{bilan, Fin};
        let d = crate::epreuve::Dossier::nouveau("vie-boite-noire");
        let mut app = GlucoseApp::new();
        app.chronique.ouvrir_la_boite_noire(&d);
        app.presenter = Some(Box::new(Temoin(Arc::new(AtomicUsize::new(0)), true)));
        app.suspendre();
        let chemin = app
            .chronique
            .boite_noire()
            .expect("la boîte noire ouverte")
            .chemin()
            .to_path_buf();
        let texte = std::fs::read_to_string(chemin).expect("la session");
        let session = bilan(&texte, None).expect("une session");
        assert_eq!(session.fin, Fin::ArrierePlan, "{texte}");
    }

    /// **🐞 142** (fiche 378) : en arrière-plan, les tours qui passent n'empilent rien. Avant,
    /// l'entracte restait ouvert : une tranche par tour, vidée au seul rendu — qui n'avait plus
    /// lieu ; au téléphone virtuel, 3 Go puis Glucose tué par le système.
    #[test]
    fn test_142_l_arriere_plan_n_empile_rien() {
        use crate::chronique::entracte::Poste;
        let mut app = GlucoseApp::new();
        app.presenter = Some(Box::new(Temoin(Arc::new(AtomicUsize::new(0)), true)));
        let debut = std::time::Instant::now();
        app.chronique.entracte.ouvrir(debut);
        app.suspendre();
        for i in 1..=1000u64 {
            let t = debut + std::time::Duration::from_micros(i);
            app.chronique.entracte.imputer(t, Poste::Main);
        }
        assert_eq!(app.chronique.entracte.tranches_en_cours(), 0);
    }

    /// Une présentation dont la scène n'est jamais finie : la netteté demande une image à chaque
    /// tour, tant qu'aucune ne se dessine.
    struct Inachevee(bool);

    impl Presenter for Inachevee {
        fn resize(&mut self, _: NonZeroU32, _: NonZeroU32) -> crate::error::DesktopResult<()> {
            Ok(())
        }
        fn present(&mut self, _: &tiny_skia::Pixmap) -> crate::error::DesktopResult<Issue> {
            Ok(Issue::Presentee)
        }
        fn lacher_la_surface(&mut self) {
            self.0 = false;
        }
        fn a_sa_surface(&self) -> bool {
            self.0
        }
        fn scene_inachevee(&self) -> bool {
            true
        }
        fn nom(&self) -> &'static str {
            "inachevee"
        }
        fn rythme(&self) -> &'static str {
            "aucun"
        }
    }

    /// **🐞 142** (fiche 378) : sans surface, aucune image ne se demande — ni par l'attente qui
    /// la redemandait à chaque tour (la boucle à vide), ni par un geste.
    #[test]
    fn test_142_sans_surface_aucune_image_ne_se_demande() {
        let mut app = GlucoseApp::new();
        app.presenter = Some(Box::new(Inachevee(true)));
        let avant = app.provenance.demandes();
        assert!(
            app.prochain_reveil().is_some(),
            "devant, la netteté demande"
        );
        assert_ne!(
            app.provenance.demandes(),
            avant,
            "devant, l'image est demandée"
        );
        app.suspendre();
        let avant = app.provenance.demandes();
        assert_eq!(app.prochain_reveil(), None, "derrière, rien à attendre");
        app.tout_repeindre();
        app.salir(glucose_core::geometry::Rect::new(0.0, 0.0, 10.0, 10.0));
        assert_eq!(
            app.provenance.demandes(),
            avant,
            "derrière, rien ne se demande"
        );
    }

    /// **🐞 458 : derrière, « à la prochaine image » n'attend rien**, quelle que soit la raison — une vignette au chantier, un
    /// message qui s'efface. Un délai compté tient, et le retour reprend tout.
    #[test]
    fn bug_458_derriere_ce_qui_attend_une_image_ne_reveille_pas() {
        let mut app = GlucoseApp::new();
        app.presenter = Some(Box::new(Inachevee(true)));
        let forme = crate::renderer::photo::Forme::posee(0.0, 0.0, 32.0, 32.0);
        for _ in 0..2 {
            let vignettes = &mut app.renderer.magasin.vignettes;
            vignettes.ouvrir();
            vignettes.pour("n", "photo.png", forme, 1024.0);
            vignettes.fermer();
        }
        assert_eq!(app.prochain_reveil(), Some(0), "devant, la suite");
        app.suspendre();
        assert_eq!(app.renderer.magasin.vignettes.en_chantier(), 1, "due");
        assert_eq!(app.prochain_reveil(), None, "derrière, rien");
        app.dock_manager.pomodoro.running = true;
        let compte = app.prochain_reveil();
        assert!(compte.is_some_and(|ms| ms > 0), "{compte:?}");
    }

    /// **winit sous Android en pause**, tel que ses sources le disent (fiche 377) : une attente
    /// finit sur un réveil — une image demandée, un délai échu, ou ce qui vient de dehors — et
    /// le réveil est jeté ; un délai échu fait un tour, une attente nulle aussi. Un tour, c'est
    /// ce qu'`AboutToWait` décide : `prochain_reveil`. Plus de réveil de dehors, rien qui en
    /// attende : la boucle dormirait, l'épreuve finit.
    struct EnPause {
        du_dehors: u32,
        tours: u32,
        delai: bool,
        demandee: bool,
    }

    impl EnPause {
        fn tour(&mut self, app: &mut GlucoseApp) -> PumpStatus {
            self.tours += 1;
            if self.tours > 1000 {
                return PumpStatus::Exit(9); // la boucle à vide
            }
            let avant = app.provenance.demandes();
            self.delai = app.prochain_reveil().is_some();
            self.demandee = app.provenance.demandes() != avant;
            PumpStatus::Continue
        }
    }

    impl crate::demarrage::boucle::Pompe<GlucoseApp> for EnPause {
        fn pomper(&mut self, attente: Option<Duration>, app: &mut GlucoseApp) -> PumpStatus {
            if attente == Some(Duration::ZERO) {
                return self.tour(app);
            }
            if std::mem::take(&mut self.demandee) {
                return PumpStatus::Continue; // le réveil de `request_redraw`, jeté
            }
            if std::mem::take(&mut self.delai) {
                return self.tour(app);
            }
            if self.du_dehors == 0 {
                return PumpStatus::Exit(0);
            }
            self.du_dehors -= 1;
            PumpStatus::Continue // un réveil de dehors, jeté
        }
    }

    /// **🐞 142, la boucle à vide** (fiche 378) : derrière l'accueil, une netteté en attente, trois
    /// réveils venus de dehors — trois tours, pas un de plus. Avant, chaque tour redemandait une
    /// image, qui réveillait la boucle, qui faisait un tour : sans fin.
    #[test]
    fn test_142_en_arriere_plan_un_tour_par_reveil_recu() {
        let mut app = GlucoseApp::new();
        app.presenter = Some(Box::new(Inachevee(true)));
        app.suspendre();
        let mut pompe = EnPause {
            du_dehors: 3,
            tours: 0,
            delai: false,
            demandee: false,
        };
        let issue =
            crate::demarrage::boucle::tourner(&mut pompe, &mut app, GlucoseApp::en_arriere_plan);
        assert!(issue.is_ok(), "la boucle tournait à vide");
        assert_eq!(pompe.tours, 3);
    }

    /// **GIF-3** : le système change d'avis sur le mouvement, le magasin le suit.
    #[test]
    fn gif_3_le_mouvement_du_systeme_va_au_magasin() {
        let mut app = GlucoseApp::new();
        app.adopter_le_mouvement(true);
        let fige = app.renderer.magasin.mouvement_reduit();
        app.adopter_le_mouvement(false);
        assert!(fige, "moins de mouvement demandé : le magasin fige les GIF");
        assert!(!app.renderer.magasin.mouvement_reduit(), "puis les relance");
    }
}
