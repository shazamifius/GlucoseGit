//! Ouvrir la fenêtre, et choisir par quoi l'image sera présentée.
//!
//! # Pourquoi c'est un sujet à part
//!
//! Tout ce qui suit n'arrive **qu'une fois**, au démarrage : lire la cadence de l'écran,
//! demander une carte graphique et se rabattre sur le processeur s'il n'y en a pas, dire où
//! la chronique s'écrira. Rien de cela ne se mêle à la boucle d'images, et l'y laisser faisait
//! du fichier de l'application un endroit où deux durées de vie se croisaient.

use super::GlucoseApp;
use crate::error::{DesktopError, DesktopResult};
use crate::ui::fenetre::ModeDeFenetre;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowAttributes;

/// La taille d'une fenêtre qui naît, en unités logiques.
pub(crate) const TAILLE_INITIALE: (f64, f64) = (1440.0, 900.0);

/// **L'icône de Glucose**, dans la barre de titre et la barre des tâches. Elle sort du dessin commun à
/// tous les systèmes (`outils/icone/fabriquer.py`). Une image illisible ne coûte que l'icône.
fn icone() -> Option<winit::window::Icon> {
    let png = image::load_from_memory(include_bytes!("../../assets/icone-128.png")).ok()?;
    let rgba = png.to_rgba8();
    let (l, h) = rgba.dimensions();
    winit::window::Icon::from_rgba(rgba.into_raw(), l, h).ok()
}

impl GlucoseApp {
    /// **La fenêtre a une autre taille**, ou le système redit la sienne. L'image suivante fait naître son tampon s'il le faut.
    pub(super) fn fenetre_retaillee(&mut self, (largeur, hauteur): (u32, u32)) {
        if let (Some(presenter), Some(l), Some(h)) = (
            &mut self.presenter,
            NonZeroU32::new(largeur),
            NonZeroU32::new(hauteur),
        ) {
            if let Err(e) = presenter.resize(l, h) {
                crate::dire_erreur!("[GlucoseDesktop] redimensionnement de la surface : {e}");
            }
        }
        if let Some(pave) = &mut self.toucher.pave {
            pave.cadrer(largeur, hauteur);
        }
        self.replacer_l_accueil((largeur as f32, hauteur as f32));
        // Le clavier du téléphone vient de sortir, peut-être (CLAVIER-3).
        self.garder_la_ligne_en_vue();
        self.sonder();
    }

    /// **Ce que la machine annonce d'elle-meme**, ecrit une fois au demarrage.
    ///
    /// Une fonction a part parce qu'`init_window` cree la fenetre, lit la cadence, accorde
    /// les horloges et ouvre la presentation : ce qui **etablit** et ce qui **annonce** ne
    /// changent pas pour les memes raisons, et le cliquet des quatre-vingts lignes a raison.
    /// **La carte qui dessine, et si c'est elle qui tient l'ecran** (ECRAN-1), pour la
    /// chronique et la banniere. Sa session du 07/10 a gele une heure sur une carte qui
    /// n'affichait rien, et aucune ligne ne le disait.
    pub(super) fn nommer_la_carte(
        &mut self,
        presenter: &dyn crate::present::Presenter,
        window: &winit::window::Window,
    ) {
        let Some((nom, carte)) = self.noter_la_carte(presenter) else {
            return;
        };
        let identite = (carte.fabricant, carte.modele);
        let lien = match crate::plateforme::ecran::carte_de_l_ecran(window) {
            Some((ecran, _)) if ecran == identite => " -- celle qui tient l'ecran",
            Some(_) => " -- PAS celle qui tient l'ecran : chaque image traverse vers l'autre",
            None => "",
        };
        let carte = format!("{nom}{lien}");
        crate::dire!("[Glucose] carte graphique : {carte}");
        self.chronique.rythme.nommer_la_carte(carte);
    }

    /// **Le journal technique note la carte qui présente**, par ses numéros et jamais par son
    /// nom (fiche 60), et la rend à qui la nomme.
    fn noter_la_carte(
        &mut self,
        presenter: &dyn crate::present::Presenter,
    ) -> Option<(String, crate::boite_noire::enregistrement::Carte)> {
        let (nom, carte) = presenter.carte()?;
        self.chronique.noter_la_carte(carte);
        Some((nom, carte))
    }

    fn annoncer_la_machine(
        &self,
        presenter: &dyn crate::present::Presenter,
        (largeur, hauteur): (u32, u32),
        echelle: f64,
    ) {
        crate::dire!(
            "[Glucose] succession des images : {} -- l'ecran bat toutes les {:.2} ms",
            presenter.rythme(),
            self.cadence.periode().as_secs_f64() * 1000.0
        );
        // **Ce que la chaine garde en vol**, et il n'etait ecrit nulle part. Une attente a
        // l'acquisition -- 19,5 ms en mediane sur la session du 21/09 au soir -- ne se
        // comprend pas sans ce nombre : si la chaine n'a pas d'image libre, la demander
        // attend qu'il s'en libere une. Le terrain a depuis tranche : voir
        // `succession::images_demandees`.
        let en_vol = presenter.images_en_vol();
        if en_vol > 0 {
            crate::dire!("[Glucose] images gardees en vol par la chaine : {en_vol}");
        }
        // **La surface et l'echelle de l'interface**, sans lesquelles la chrome ne se relit
        // pas. Les postes `bande`, `minimap`, `ariane` et `ui` couvrent des rectangles dont
        // la taille est proportionnelle au CARRE de cette echelle : a 175 %, la minimap
        // occupe trois fois plus de pixels qu'a 100 %. `bench_texte` la mesure a 0,05 ms et
        // le terrain a 0,86 -- l'ecart ne se comprend pas sans ce nombre, et aucune trace ne
        // le portait. C'est la lecon de la fiche 19 § 6.1 : une mesure qui ne dit pas ou elle
        // a ete prise ne se relit pas.
        crate::dire!(
            "[Glucose] fenetre : {largeur} x {hauteur} pixels, interface a {:.0} % ({:.0} x {:.0} points)",
            echelle * 100.0,
            f64::from(largeur) / echelle,
            f64::from(hauteur) / echelle,
        );
        // Dit des le depart ou la chronique s'ecrira : la chercher apres coup dans un dossier
        // temporaire est decourageant, et une mesure qu'on ne retrouve pas ne sert a personne.
        crate::dire!(
            "[Glucose] chronique de cette session : {}",
            Self::chemin_de_la_chronique().display()
        );
    }

    /// **Ce qui s'accroche a une fenetre une fois qu'elle existe**, et qui n'est pas elle.
    ///
    /// L'arbitre des cartes et le pont de depot du systeme ont en commun de n'avoir de sens
    /// qu'une fois la fenetre ouverte, et de n'avoir rien a voir l'un avec l'autre. Les
    /// laisser dans `init_window` lui a fait passer les quatre-vingts lignes -- le cliquet a
    /// raison, et la coupure tombe la ou la nature du travail change : au-dessus on cree, ici
    /// on accroche.
    fn accrocher_les_mecanismes(
        &mut self,
        window: &Arc<winit::window::Window>,
        presenter: &dyn crate::present::Presenter,
    ) {
        // **L'arbitre ne s'installe que si personne n'a tranche a sa place** (ARBITRE-1). Son
        // echantillon se compte en IMAGES, pas en secondes, et c'est celui du tempo : la
        // premiere version s'en etait invente un autre -- une seconde de l'ecran -- et cette
        // fenetre-la se refermait douze secondes avant le premier gel du terrain.
        //
        // **Il part de la carte que le lancement a ouverte** (ARBITRE-4) : celle qu'il a
        // retenue lors d'une session precedente, s'il en a retenu une.
        //
        // **Et il n'a rien a arbitrer quand la carte de l'ecran est connue** (ECRAN-1) : la
        // quitter ajoute une copie par image sans jamais eviter sa charge. C'est ce qui arrete
        // le balancier d'une session sur deux. **Ni quand il n'y a qu'une carte** (ARBITRE-6).
        use crate::present::gpu::succession;
        let ecran = succession::carte_de_l_ecran(window);
        let depart = succession::carte_de_depart(&self.souvenir_de_la_carte, ecran);
        let deux = presenter.deux_cartes();
        self.arbitre = succession::faut_il_un_arbitre(deux, succession::carte_imposee(), ecran)
            .then(|| crate::present::arbitre::Arbitre::nouveau(depart));
        if !deux && presenter.carte().is_some() {
            crate::dire!("[Glucose] arbitre : une seule carte graphique, rien a arbitrer");
        }
        if crate::present::souvenir::lire(&self.souvenir_de_la_carte).is_some()
            && self.arbitre.is_some()
        {
            crate::dire!(
                "[Glucose] arbitre : la carte {} a ete retenue lors d'une session precedente",
                depart.nom()
            );
        }
        // **Le pont de depot du systeme**, a la place de celui de `winit` (DEPOT-WEB-1). Un
        // echec ne casse rien : `winit` garde la main, et seul le depot depuis un navigateur
        // manque -- c'est-a-dire l'etat d'avant.
        self.depot.pont = crate::plateforme::installer(window);
        if self.depot.pont.is_some() {
            crate::dire!("[Glucose] depot : les images glissees depuis un navigateur sont lues");
        }
        // **Le pavé de précision** (fiche 53) : la ligne dit, dans sa sortie, que le pincement
        // ne passe plus par la molette.
        self.toucher.pave = crate::plateforme::installer_le_pave(window);
        if self.toucher.pave.is_some() {
            crate::dire!(
                "[Glucose] pave : le pincement est pris au systeme (Direct Manipulation sous \
                 Windows, pointer-gestures sous Wayland)"
            );
        }
        // **Les doigts sous Windows** (fiche 212) : la souris simulée écartée, ou ils restent à elle.
        self.toucher.souris_simulee = crate::plateforme::souris_simulee_pour_les_doigts(window);
        // **Ce que l'écran montre vraiment** (PARU-1, fiche 112) : le compositeur le dit.
        let sonde = crate::plateforme::installer_la_sonde(window);
        if sonde.is_some() {
            crate::dire!("[Glucose] ecran : le compositeur dit ce qu'il montre (wp_presentation)");
        }
        self.chronique.ecran.brancher(sonde);
        // **L'extinction de Windows** finit Glucose au lieu de le tuer (FIN-SESSION-1).
        // La barre du système, si elle était choisie (BARRE-3) ; sinon la bande la remplace.
        self.ui.cadre_maison =
            !self.barre_du_systeme_retenue() && crate::plateforme::cadre::habiller(window);
        self.lancement.session = crate::plateforme::fin::veiller_sur_la_fenetre(window);
        if self.lancement.session.is_some() {
            crate::dire!(
                "[Glucose] fin : l'extinction de Windows finit Glucose au lieu de le tuer"
            );
        }
        // La question de la télémétrie, une seule fois : la fenêtre existe, le dialogue s'y
        // accroche (DIAL-1).
        self.demander_la_telemetrie();
    }

    /// **Une présentation neuve sur cette fenêtre**, accordée à sa taille et branchée au
    /// réveil — à la naissance, et quand une surface rendue par le système ne s'accorde plus à
    /// l'ancienne (VIE-1).
    pub(super) fn presentation_neuve(
        &self,
        window: &Arc<winit::window::Window>,
        w: NonZeroU32,
        h: NonZeroU32,
    ) -> DesktopResult<Box<dyn crate::present::Presenter>> {
        let mut presenter = ouvrir_la_presentation(window, (w, h), self.lancement.sans_carte)?;
        presenter.resize(w, h)?;
        if let Some(proxy) = self.lancement.reveil.clone() {
            presenter.brancher_le_reveil(Box::new(move || proxy.send_event(()).is_ok()));
        }
        presenter.brancher_les_textes(self.fils_des_textes((w, h)));
        Ok(presenter)
    }

    /// **Un fil pour les textes** (fiche 621), là où la machine a un cœur à lui donner : il travaille pendant que l'image dort. Ce
    /// qu'il garde prêt pèse au plus un écran.
    fn fils_des_textes(
        &self,
        (w, h): (NonZeroU32, NonZeroU32),
    ) -> crate::renderer::composants::fil_des_textes::outils::Textes {
        let coeurs = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        // Sans personne pour réveiller la boucle, un texte rendu après l'heure n'arriverait jamais à l'écran : aucun fil.
        let proxy = self.lancement.reveil.clone().filter(|_| coeurs > 1);
        let reveil = proxy.map(|proxy| -> crate::plateforme::Reveil {
            Arc::new(move || {
                let _ = proxy.send_event(());
            })
        });
        let ecran = w.get() as usize * h.get() as usize * 4;
        (self.renderer).ouvrir_les_textes(usize::from(reveil.is_some()), ecran, reveil)
    }

    /// **La taille de la fenêtre**, ou celle qu'elle a à sa naissance tant qu'elle n'existe pas —
    /// dans une épreuve, par exemple.
    pub(crate) fn taille_de_la_fenetre(&self) -> (f32, f32) {
        self.window
            .as_ref()
            .map_or((TAILLE_INITIALE.0 as f32, TAILLE_INITIALE.1 as f32), |w| {
                let taille = w.inner_size();
                (taille.width as f32, taille.height as f32)
            })
    }

    /// **Une fenêtre qui n'a pas encore de surface** : Android la rend sans taille, le temps de revenir au premier plan.
    /// Ce qui se poserait « au centre » tomberait dans son coin.
    pub(crate) fn sans_surface(&self) -> bool {
        self.window.is_some() && self.taille_de_la_fenetre().0 < 1.0
    }

    /// **Le centre du canevas**, en pixels de la fenêtre : sous la bande, au milieu de ce qui
    /// reste — la bande vaut zéro en mode référence (SIGNET-2).
    pub(crate) fn centre_du_canevas(&self) -> (f64, f64) {
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let bande = f64::from(self.ui.header_height());
        (
            f64::from(largeur) / 2.0,
            bande + (f64::from(hauteur) - bande) / 2.0,
        )
    }

    /// **Ce que la fenêtre est à sa naissance** : son titre, son icône, sa taille, sa classe sous
    /// Linux — et le mode référence s'il était retenu.
    fn attributs_de_la_fenetre(&mut self) -> WindowAttributes {
        let title = self.window_title();
        let attrs = WindowAttributes::default()
            .with_title(&title)
            .with_window_icon(icone())
            .with_inner_size(LogicalSize::new(TAILLE_INITIALE.0, TAILLE_INITIALE.1));
        // Sous Linux, **la classe de la fenêtre** (X11) et son `app_id` (Wayland) la rattachent
        // à son fichier de bureau — son nom, son icône, son épingle : `glucose`, comme le
        // `StartupWMClass` du paquet de Tauri et du nôtre (`outils/paquets/Glucose.desktop`).
        #[cfg(target_os = "linux")]
        let attrs =
            winit::platform::x11::WindowAttributesExtX11::with_name(attrs, "glucose", "glucose");
        // Le mode de la fenêtre retenu naît tel quel (FENETRE-1) : la référence sans cadre et au
        // premier plan, sans qu'une fenêtre ordinaire paraisse d'abord (fiche 51 § 5) ; le plein
        // écran, plein. Sous Wayland, la référence se pose devant au premier focus (DEVANT-1).
        self.ui.fenetre = self.mode_de_fenetre_retenu();
        self.ui.echelle_choisie = self.echelle_retenue();
        self.fenetre_de_reference.devant_au_focus = self.ui.en_reference();
        let attrs = match self.ui.fenetre {
            ModeDeFenetre::Reference => attrs
                .with_decorations(false)
                .with_window_level(winit::window::WindowLevel::AlwaysOnTop),
            ModeDeFenetre::PleinEcran => {
                attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
            }
            ModeDeFenetre::Normale => attrs,
        };

        // Le titre posé est celui que le cache retient : le prochain changement se comparera à lui.
        self.titre.dit = title;
        attrs
    }

    /// Crée la fenêtre et son framebuffer softbuffer ; toute erreur est propagée
    /// au lieu d'être avalée silencieusement (une fenêtre blanche sinon).
    pub(super) fn init_window(&mut self, event_loop: &ActiveEventLoop) -> DesktopResult<()> {
        let attrs = self.attributs_de_la_fenetre();
        let window = event_loop
            .create_window(attrs)
            .map(Arc::new)
            .map_err(|e| DesktopError::WindowError(format!("create_window : {e}")))?;
        self.preparer_le_curseur_tourner(event_loop);

        // La frequence se LIT sur l'ecran -- s'il y en a deja un : sous Wayland, la fenetre n'est encore sur aucun, et la
        // premiere image le dira (🐞 459). D'ici la, le plancher de la charte : viser trop bas et tenir.
        self.tempo.accorder(self.cadence.periode());
        self.relire_l_ecran(&window);

        let scale_factor = window.scale_factor();
        self.scale_factor = scale_factor;
        self.poser_l_echelle();
        let size = window.inner_size();
        if std::mem::take(&mut self.lancement.accueil_a_montrer) {
            self.montrer_l_accueil((size.width as f32, size.height as f32));
        }

        let width = size.width.max(1);
        let height = size.height.max(1);
        let (w, h) = (
            NonZeroU32::new(width).unwrap_or(NonZeroU32::MIN),
            NonZeroU32::new(height).unwrap_or(NonZeroU32::MIN),
        );

        let presenter = self.presentation_neuve(&window, w, h)?;
        // La chronique doit porter les deux faits de la machine : ce que l'ecran annonce de
        // lui-meme, et comment la carte a accepte de faire succeder les images. Sans eux, ses
        // durees ne se relisent pas -- une image de dix millisecondes ne dit pas la meme chose
        // selon qu'elle attendait un balayage ou non.
        self.chronique
            .rythme
            .observer_la_machine(self.cadence.periode(), presenter.rythme());
        self.nommer_la_carte(presenter.as_ref(), &window);
        self.accrocher_les_mecanismes(&window, presenter.as_ref());
        self.annoncer_la_machine(presenter.as_ref(), (width, height), scale_factor);

        window.set_cursor(winit::window::CursorIcon::Grab);
        self.window = Some(window);
        self.presenter = Some(presenter);
        self.sonder();
        Ok(())
    }
}

/// La carte graphique d'abord, le processeur s'il n'y en a pas.
///
/// Ce n'est pas un secours honteux : une machine virtuelle, un bureau distant ou un pilote
/// absent sont des cas de tous les jours, et l'application doit s'ouvrir quand même. C'est
/// aussi ce chemin-là que les tests et les bancs empruntent, faute de fenêtre — un repli qui
/// ne s'exécute jamais n'est pas un repli.
fn ouvrir_la_presentation(
    window: &Arc<winit::window::Window>,
    (w, h): (NonZeroU32, NonZeroU32),
    sans_carte: bool,
) -> DesktopResult<Box<dyn crate::present::Presenter>> {
    if sans_carte {
        crate::dire!("[Glucose] carte perdue : présentation par le processeur");
        return Ok(Box::new(crate::present::CpuPresenter::new(window.clone())?));
    }
    match crate::present::GpuPresenter::new(window.clone(), w, h) {
        Ok(gpu) => {
            crate::dire!(
                "[Glucose] présentation par la carte graphique : {}",
                gpu.adaptateur()
            );
            Ok(Box::new(gpu))
        }
        Err(e) => {
            crate::dire_erreur!(
                "[Glucose] pas de carte graphique disponible ({e}) — présentation par le processeur"
            );
            Ok(Box::new(crate::present::CpuPresenter::new(window.clone())?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boite_noire::enregistrement::Carte;
    use tiny_skia::Pixmap;

    /// Une présentation qui ne présente rien, et dit sa carte.
    struct Factice;

    impl crate::present::Presenter for Factice {
        fn resize(&mut self, _: NonZeroU32, _: NonZeroU32) -> DesktopResult<()> {
            Ok(())
        }
        fn present(&mut self, _: &Pixmap) -> DesktopResult<crate::present::Issue> {
            Ok(crate::present::Issue::Presentee)
        }
        fn nom(&self) -> &'static str {
            "factice"
        }
        fn carte(&self) -> Option<(String, Carte)> {
            let carte = Carte {
                moteur: "vulkan",
                genre: "integree",
                fabricant: 0x13B5,
                modele: 0x7402_1000,
                plafond: 8192,
                presentation: Some("fifo"),
                pilote: None,
            };
            Some(("Mali-G52 du pilote".into(), carte))
        }
    }

    /// **La carte qui s'ouvre arrive au journal technique, sans son nom** (fiche 60) : le
    /// fil entre la présentation et la boîte noire, que l'épreuve de la boîte seule ne voit pas.
    #[test]
    fn test_la_carte_ouverte_arrive_au_journal_sans_son_nom() {
        // Déclaré avant l'application : il part après elle — sa boîte noire tient un fichier
        // ouvert dedans, que Windows ne laisse pas retirer.
        let dossier = crate::epreuve::Dossier::nouveau("carte");
        let mut app = GlucoseApp::new();
        let _ = app.chronique.ouvrir_la_boite_noire(&dossier);
        let rendue = app.noter_la_carte(&Factice).map(|(nom, _)| nom);
        assert_eq!(
            rendue.as_deref(),
            Some("Mali-G52 du pilote"),
            "le nom reste à l'écran"
        );
        let boite = app.chronique.boite_noire().expect("ouverte");
        boite.synchroniser();
        let texte = std::fs::read_to_string(boite.chemin()).expect("la session");
        let ligne = texte
            .lines()
            .find(|l| l.contains("\"type\":\"carte\""))
            .expect("la ligne de la carte");
        assert!(ligne.contains("\"fabricant\":5045"), "{ligne}");
        assert!(
            !ligne.contains("Mali"),
            "aucun nom du pilote ne part : {ligne}"
        );
    }
}
