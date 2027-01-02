//! Peindre une image : ce qu'on redessine, et ce qu'on se garde de redessiner (A.1).
//!
//! # Trois issues, et une seule decision
//!
//! Une image demandee ne veut pas dire une image a peindre. Selon ce que la salissure dit,
//! trois chemins s'ouvrent :
//!
//! * **rien** -- l'image precedente est encore exacte, on se contente de la representer ;
//! * **des regions** -- seules quelques zones ont change : on redessine la scene dans chacune,
//!   on y repose la chrome, puis on les reporte (`regions`, 🐞 50) ;
//! * **tout** -- le cas par defaut, celui d'hier, et celui de tout ce qu'on ne sait pas encore
//!   localiser.
//!
//! La regle de surete ne bouge jamais : **on ne reduit le travail que quand on peut le
//! prouver**. Redessiner tout coute ce que ca coutait ; oublier une zone laisse un morceau
//! d'image perime a l'ecran, et c'est le pire defaut possible -- il se voit, et on ne sait pas
//! d'ou il vient.
//!
//! # La scene et la chrome ne se salissent pas dans le meme repere
//!
//! La scene suit la vue : la salissure la decrit en coordonnees monde. La chrome se place sur
//! la taille de la fenetre -- un bandeau en haut, une minimap en bas : elle se sonde morceau
//! par morceau, en coordonnees ecran, et se repose entiere sur chaque region
//! (`regions`).

use super::GlucoseApp;
use crate::dock::{render_docks, DockCache, DockManager, DockPass};
use crate::interactions::temps::vu;
use crate::params::{Pointer, SceneOverlay, ScreenFrame};
use crate::renderer::Renderer;
use crate::ui::decision::Part;
use crate::ui::UiState;
use glucose_core::store::Store;
use tiny_skia::{Pixmap, PixmapMut};

impl GlucoseApp {
    /// **La carte pose-t-elle les photos ?** -- la question dont dependent trois decisions de
    /// cette boucle, et qui merite un nom plutot que trois copies du meme predicat.
    pub(super) fn la_carte_pose_les_photos(&self) -> bool {
        self.presenter.as_ref().is_some_and(|p| p.pose_les_photos())
            && !self.renderer.carte.debordee
    }

    /// **Ce que la carte laisse aux photos, dit au rendu avant l'image** (ETAGES-3) ; et,
    /// quand elle ne tenait plus l'écran, le rejugement depuis la voie du processeur — c'est
    /// lui qui dira qu'elle peut reprendre.
    pub(super) fn preparer_la_carte(&mut self, fenetre: (u32, u32)) {
        let presentation = self.presenter.as_ref();
        self.renderer.carte.part_des_photos = presentation.and_then(|p| p.part_pour_les_photos());
        self.renderer.carte.plafond_des_textures =
            presentation.and_then(|p| p.plafond_des_textures());
        self.renderer.carte.lot_de_la_carte = presentation.and_then(|p| p.lot_en_place());
        self.renderer.carte.noms_poses = presentation.and_then(|p| p.noms_poses());
        if self.renderer.carte.debordee {
            let header_h = self.ui.header_height();
            let store = vu(&self.store, &self.disque.voyage);
            self.renderer.rejuger_la_carte(store, fenetre, header_h);
        }
    }

    /// Les regions d'ecran a repeindre, ou `None` quand il faut tout refaire.
    ///
    /// Trois raisons de tout refaire, et chacune est une impossibilite, pas une prudence :
    ///
    /// * la salissure ne sait pas se localiser -- le cas par defaut ;
    /// * la scene se rend **plus petite** : une region se declare en coordonnees d'ecran
    ///   plein, et ces coordonnees ne designent plus rien dans le tampon reduit ;
    /// * **la carte pose les photos** -- et c'est la raison la moins evidente des trois.
    ///
    /// La chrome n'en est plus une (🐞 50) : chaque region la repose, comme le rendu complet.
    ///
    /// # Le defaut que la derniere garde repare, et pourquoi il ne s'etait jamais vu
    ///
    /// Sur la voie graphique, le tampon principal n'est plus l'image : il est la **couche du
    /// dessous**, qui ne porte ni les photos ni la chrome. Y repeindre une region au cadrage
    /// `Tout` y aurait pose un carre d'image complete -- fond opaque, photos, annotations --
    /// au milieu d'une couche transparente, et la presentation l'aurait compose sous les vraies
    /// photos.
    ///
    /// Rien ne l'a montre parce que la salissure ne sait presque jamais se localiser : la
    /// chronique porte « 100 % des images redessinent » a chaque session. Le defaut attendait
    /// le jour ou l'etape 1 du plan 18 aboutirait -- c'est-a-dire le jour ou l'on croirait
    /// avoir gagne. C'est exactement la forme que prend « deplacer une fonctionnalite emporte
    /// ce qui l'entoure ».
    fn regions_a_repeindre(
        &self,
        sale: crate::salissure::Salissure,
        vp: glucose_core::types::Viewport,
        fenetre: (u32, u32),
    ) -> Option<Vec<crate::salissure::Region>> {
        let echelle = crate::renderer::scale::WorldScale::new(vp.scale, self.ui.scale());
        sale.regions(&vp, fenetre, debord_des_passes(echelle))
            .filter(|_| !self.resolution.reduite())
            .filter(|_| !self.la_carte_pose_les_photos())
    }

    /// Redessine ce qui doit l'etre, et rien de plus. Ne presente pas.
    ///
    /// Le tampon est **sorti** de l'application le temps de la peinture : sans cela, peindre
    /// emprunterait `self` en ecriture par le tampon et en lecture par le document, et il
    /// faudrait passer chaque champ un par un pour convaincre le compilateur.
    /// Ce qu'il faut repeindre, ou `None` quand l'image d'avant suffisait.
    ///
    /// La decision vit a part de la peinture : un ordonnanceur qui peint aussi finit par ne
    /// plus laisser voir la decision -- et c'est elle qui dit, dans la trace, qu'une image a
    /// ete EVITEE. Un compteur de plus pour le meme fait n'aurait servi qu'a diverger.
    fn ce_quil_faut_repeindre(&mut self, tampon_neuf: bool) -> Option<crate::salissure::Salissure> {
        let sale = self.salissure.replace(crate::salissure::Salissure::Rien);
        let sonder = self.sonde_demandee.take();
        // Un tampon neuf ne contient rien : il n'y a aucune image precedente a menager. Et la
        // carte graphique ne sonde pas : elle refuse les regions, chaque image s'y peint entiere.
        let sale = if tampon_neuf || (sonder && self.la_carte_pose_les_photos()) {
            crate::salissure::Salissure::Tout
        } else {
            sale
        };
        (sonder || !sale.est_propre()).then_some(sale)
    }

    /// **Le tampon de cette taille**, et s'il vient de naître : neuf, il est noir, et l'image s'y peint entière. Il ne naît qu'ici. Une
    /// fenêtre qui s'ouvre ou change de taille en posait un autre, que la sonde prenait pour l'image d'avant : sans carte
    /// graphique, l'écran restait noir jusqu'au premier geste (🐞 713).
    pub(super) fn faire_naitre_le_tampon(&mut self, (largeur, hauteur): (u32, u32)) -> bool {
        let ne =
            (self.pixmap.as_ref()).is_none_or(|p| (p.width(), p.height()) != (largeur, hauteur));
        if ne {
            self.pixmap = Pixmap::new(largeur, hauteur);
        }
        ne
    }

    /// **Une image de l'application, sans fenêtre** : ce que `redraw` peint, par la voie
    /// processeur, sur un tampon de cette taille. Pour les épreuves qui doivent faire passer
    /// le temps comme l'application le fait — image après image —, et pour les aperçus hors
    /// écran qui doivent montrer les panneaux (`examples/apercu_telephone.rs`).
    pub fn une_image_sans_fenetre(&mut self, (largeur, hauteur): (u32, u32)) {
        self.faire_naitre_le_tampon((largeur, hauteur));
        // Une image entière, par définition.
        self.tout_repeindre();
        self.poursuivre_les_attentes();
        self.peindre_ce_qui_a_change((largeur, hauteur), false);
    }

    /// **La voie processeur vient d'écrire ce tampon en entier** : c'est l'image complète,
    /// et il est aussi la couche du dessous de la voie graphique. Si l'arbitre repasse sur la
    /// carte, la première image devra tout effacer — ses bandes d'avant ne disent plus rien.
    fn dessous_entierement_sali(&mut self, hauteur: u32) {
        self.confie.bandes_du_dessous = crate::present::bandes::Bandes::tout(hauteur);
    }

    /// Où la main pointe, en pixels d'écran ; nulle part, une fois le doigt levé.
    fn pointeur(&self) -> Pointer {
        if self.curseur.leve {
            return Pointer::NULLE_PART;
        }
        self.pointer()
    }

    /// Ce qui suit l'état à chaque image, avant de savoir s'il faut repeindre : le panneau
    /// Storyboard suit le document (ses cases, la case choisie, ses champs : STORYBOARD-2, fiche
    /// 67), la palette, la date, et la boîte du texte qu'on écrit, que ses flèches liront
    /// (FLECHE-EDITION).
    fn suivre_avant_l_image(&mut self, fenetre: (u32, u32)) {
        self.oublier_le_geste_perime();
        self.recevoir_les_poussees();
        self.mesurer_la_neuve(fenetre);
        self.suivre_l_interface_neuve();
        self.tenir_le_depart();
        self.faire_glisser_les_revenus();
        self.suivre_la_camera_du_passe();
        self.ui.quitter_le_rangement(self.store.active_board_id());
        self.tenir_la_suppression();
        self.dock_manager
            .storyboard
            .suivre(vu(&self.store, &self.disque.voyage), &self.ui.storyboard);
        self.suivre_la_palette();
        self.suivre_l_allumage();
        self.suivre_la_date();
        self.suivre_les_membranes_cherchees();
        self.renderer
            .poser_la_boite_vivante(&self.store, self.editing_session.as_ref());
        // La main notée au dernier geste ([`GlucoseApp::noter_la_main`]), lue ici : elle prend ce qu'elle voyait.
        self.ui.au_doigt = self.dock_manager.discussion.au_doigt;
        self.suivre_les_plus();
        // L'heure de cette image, la même pour la sonde et pour la peinture (🐞 57).
        let ms = self.vues.heure.take().unwrap_or_else(|| self.horloge_ms());
        self.renderer.horloge_ms = Some(ms);
        // La bande des rideaux dessine avec son propre rendu : elle lui prête les polices et
        // les octets des photos de la scène (fiche 277). Ici, et pas dans la chrome : le
        // processeur et la carte graphique posent la chrome par deux chemins ; celui-ci est
        // commun, et passe avant eux.
        self.ui.bande_vivante.partager(
            self.renderer.magasin.atelier.a_partager(),
            self.renderer.polices_a_partager(),
        );
    }

    /// **L'heure, en millisecondes depuis le lancement** : ce que les glissades comptent.
    pub(crate) fn horloge_ms(&self) -> f64 {
        self.click_epoch.elapsed().as_secs_f64() * 1000.0
    }

    /// **L'interface neuve se mesure avant la sonde** : une image par régions ne repasse pas par les caches de la scène, et gardait
    /// l'ancienne barre sous le premier choix (fiche 744).
    fn mesurer_la_neuve(&mut self, fenetre: (u32, u32)) {
        let ecran = (fenetre.0 as f32, fenetre.1 as f32);
        crate::ui::neuve::decider(&mut self.ui, &self.renderer.typography, &self.store, ecran);
    }

    pub(crate) fn peindre_ce_qui_a_change(&mut self, fenetre: (u32, u32), tampon_neuf: bool) {
        self.suivre_avant_l_image(fenetre);
        // La salissure est **consommee** : ce qui est redessine maintenant cesse d'etre sale,
        // et une nouvelle demande arrivee pendant le rendu appartient a l'image suivante.
        let Some(sale) = self.ce_quil_faut_repeindre(tampon_neuf) else {
            return;
        };
        let Some(mut pixmap) = self.pixmap.take() else {
            return;
        };
        let regard = self.regard();
        let mut reduit = self.tampons.reduit.take();
        // Lu AVANT d'emprunter l'interface : un emprunt disjoint ne se prouve qu'a travers
        // des champs, jamais a travers une methode.
        let par_la_carte = self.la_carte_pose_les_photos();
        let chrome = self.chrome_sondee(par_la_carte, fenetre);
        let dessus = self.ce_qui_se_pose_dessus();
        let arrivees = self.marqueurs_d_arrivee();
        let overlay = SceneOverlay {
            // Le rectangle que la main trace sous la grille armée se dessine comme lui (TRACE-1).
            selection_box: self.selection_box.or(self.rectangle_trace_a_l_ecran()),
            editing: self.editing_session.as_ref(),
            arrivages: &arrivees,
            traces: &self.attentes.feuille.traces,
            ..dessus.scene(&self.active_guides)
        };
        let lu = (vu(&self.store, &self.disque.voyage), &self.ui, &overlay);
        let vue = crate::sonde::scene::Vue::de(lu, fenetre, regard);
        let sondes = (&mut self.tampons.scene_sondee, &mut self.renderer);
        let sale = regions::sonder_la_scene(sale, sondes, vue, par_la_carte);
        let chrome = decalage::glisser(&mut self.tampons, &mut pixmap, chrome, fenetre);
        let regions = self.regions_de_l_image(sale, chrome, fenetre);
        let pointer = self.pointeur();
        if regions.is_none() {
            crate::perf::compteur("img_region", f64::from(fenetre.0) * f64::from(fenetre.1));
            self.ui.retenir_la_main_des_liens(&overlay);
        }
        let scene = self.resolution.scene_reduite(reduit.as_mut());
        let chrome = Chrome {
            echelle: self.ui.scale_factor,
            ui: &mut self.ui,
            dock_manager: &self.dock_manager,
            dock_cache: &self.dock_cache,
            pointer,
        };
        match regions {
            Some(regions) => regions::repeindre(
                (&mut pixmap, &mut self.tampons.brouillon),
                &regions,
                (&mut self.renderer, vu(&self.store, &self.disque.voyage)),
                chrome,
                (overlay, regard),
            ),
            // **La voie graphique, quand la presentation sait poser les photos.**
            //
            // On ne reduit alors PAS : la carte filtre en bilineaire sans rien payer,
            // donc abimer l'image n'achete plus rien. C'est tout le but de l'etape 1.
            None if par_la_carte => {
                let habits = self.confie.habits.take();
                self.confie = peindre_par_la_carte(
                    (&mut pixmap, &mut self.tampons),
                    &mut self.renderer,
                    (vu(&self.store, &self.disque.voyage), &self.confie),
                    chrome,
                    (overlay, regard),
                );
                self.confie.habits = Some(self.renderer.habits(habits));
            }
            None => peindre_tout(
                &mut pixmap,
                scene,
                &mut self.renderer,
                vu(&self.store, &self.disque.voyage),
                chrome,
                overlay,
                regard,
            ),
        }
        self.garder_les_tampons(pixmap, reduit, par_la_carte);
    }

    /// L'image peinte : ses tampons repris pour la suivante.
    fn garder_les_tampons(&mut self, pixmap: Pixmap, reduit: Option<Pixmap>, par_la_carte: bool) {
        if !par_la_carte {
            self.dessous_entierement_sali(pixmap.height());
        }
        self.pixmap = Some(pixmap);
        self.tampons.reduit = reduit;
    }
}

/// Ce qui ne suit pas la vue : l'interface et ses panneaux, plus ce qu'il faut pour les poser.
///
/// Regroupees parce qu'elles voyagent toujours ensemble, et qu'une fonction de peinture qui
/// les recevrait une par une aurait dix arguments dont l'ordre serait la seule protection.
struct Chrome<'a> {
    ui: &'a mut UiState,
    dock_manager: &'a DockManager,
    dock_cache: &'a DockCache,
    pointer: Pointer,
    echelle: f32,
}

/// Ce qu'une passe peut dessiner **au-delà** du rectangle d'un nœud, en pixels.
///
/// Le plus large des deux débords : celui des lueurs — leur dilatation, puis la portée mesurée de
/// leur flou, pour la plus large d'entre elles (une carte désignée) —, et celui des ornements
/// (`debord_des_ornements` : le halo d'une membrane, une poignée en pixels d'écran, qui de très
/// loin dépasse la lueur). Il ne se choisit donc pas : il se lit sur ce que les passes peignent.
///
/// Il valait « deux dilatations », 60 unités, quand la lueur d'un texte en couvre plus de
/// cent : glisser un texte laissait la queue de son flou d'avant hors de la région (fiche 280,
/// vu au pilote, et `test_bug_50_la_lueur_d_un_texte_glisse_s_efface_jusqu_au_bout`).
fn debord_des_passes(echelle: crate::renderer::scale::WorldScale) -> f32 {
    let lueurs = crate::renderer::halo::debord_maximal(echelle.world(1.0));
    lueurs.max(crate::renderer::pass::debord_des_ornements(echelle))
}

/// **Peint les deux couches du processeur**, celles qui entourent les photos, et dit ce que
/// la carte doit poser entre les deux -- le fond, les lueurs, les photos.
///
/// Le dessus part transparent : tout ce qui n'y est pas dessine laisse voir les photos, et
/// c'est ce qui rend la composition juste sans qu'aucune region ne soit calculee.
///
/// Une fonction libre et non une methode, pour la meme raison que `peindre_tout` : `overlay`
/// emprunte deja l'application, et un `&mut self` par-dessus ne compilerait pas.
fn peindre_par_la_carte(
    (pixmap, tampons): (&mut Pixmap, &mut super::Tampons),
    renderer: &mut Renderer,
    (store, precedente): (&Store, &crate::renderer::Confie),
    chrome: Chrome<'_>,
    (overlay, regard): (SceneOverlay<'_>, crate::renderer::Regard),
) -> crate::renderer::Confie {
    let (largeur, hauteur) = (pixmap.width(), pixmap.height());
    let Some((dessus, decision)) = tampons.pour_la_carte((largeur, hauteur)) else {
        return crate::renderer::Confie::default();
    };
    let Chrome {
        ui,
        dock_manager,
        dock_cache,
        pointer,
        echelle,
    } = chrome;
    // **On n'efface que ce que l'image précédente avait écrit.**
    //
    // Remplir seize mébioctets de transparent coûtait 2,05 ms par image sur le terrain, pour
    // une couche qui n'en porte qu'un huitième. Les bandes de l'image d'avant suffisent :
    // partout ailleurs, le tampon est transparent depuis qu'il existe et le rester.
    //
    // La première image, elle, hérite d'un tampon dont on ne sait rien -- il vient d'être
    // alloué, ou la fenêtre a changé de taille : ses bandes d'avant valent alors toute la
    // hauteur, et c'est l'appelant qui le sait.
    precedente.bandes_du_dessus.effacer(dessus);
    // **Le dessous de même : seulement là où il avait écrit** (BANDE-2).
    //
    // Ce qui y reste -- titres, poignées et réglettes des membranes, dossiers -- se compose
    // PAR-DESSUS ce que la carte a peint : sans effacement, l'image d'avant resterait. Mais
    // il n'occupe que quelques bandes, et un document sans membrane ni dossier n'en a aucune :
    // effacer l'écran entier écrivait seize mébioctets de zéros sur des zéros.
    precedente.bandes_du_dessous.effacer(pixmap);
    crate::perf::stage("effacer");
    let mut confie = renderer.rendre_les_couches(
        &mut pixmap.as_mut(),
        &mut dessus.as_mut(),
        store,
        (ui, pointer),
        overlay,
        regard,
    );
    confie.panneaux = confier_les_docks(
        dessus,
        (dock_manager, dock_cache),
        store,
        (renderer, ui, pointer),
        (largeur, hauteur, echelle),
    );
    poser_la_decision(
        (dessus, decision),
        &mut confie.panneaux,
        (renderer, store, ui, pointer),
    );
    // **Ce que cette image a écrit dans la couche du dessus**, relevé une fois que tout y
    // est : la chrome se dessine après le renderer, donc un relevé pris plus tôt manquerait
    // les docks -- et une bande manquée est un pixel qui ne s'efface jamais.
    // Le liseré du passé se confie à la carte : peint ici, il touchait toutes les lignes.
    confie.lisere = dock_manager
        .temps
        .regarde
        .map(|_| crate::dock::lisere(&renderer.theme, crate::theme::clamp_ui_scale(echelle)));
    // La décision posée, relue et confiée : « relever » ne compte plus que la relecture des couches (🐞 443).
    crate::perf::stage("ui");
    confie.bandes_du_dessus = crate::present::bandes::Bandes::relever(dessus);
    crate::perf::compteur("dessus_lignes", f64::from(confie.bandes_du_dessus.lignes()));
    // Le dessous ne se relève que s'il a reçu de l'encre : le socle sait ce qu'il y a dessiné,
    // et un balayage de l'écran pour découvrir qu'il est vide ne coûterait que du temps.
    if confie.dessous_porte_quelque_chose {
        confie.bandes_du_dessous = crate::present::bandes::Bandes::relever(pixmap);
    }
    crate::perf::stage("relever");
    confie
}

/// **Confie les panneaux déroulants à la carte** (PANNEAUX-1) : leurs tampons tenus à jour, et
/// ce qu'elle doit en poser après la couche du dessus — qui ne les porte plus.
///
/// Une fonction à part parce que la peinture par la carte a un relevé à faire après elle, et
/// que le cliquet des quatre-vingts lignes a raison : ce qui **dessine** et ce qui **mesure**
/// ne sont pas la même chose.
fn confier_les_docks(
    dessus: &mut Pixmap,
    (dock_manager, dock_cache): (&DockManager, &DockCache),
    store: &Store,
    (renderer, ui, pointer): (&Renderer, &UiState, Pointer),
    (largeur, hauteur, echelle): (u32, u32, f32),
) -> Vec<crate::renderer::voies::APoser> {
    // **Combien de panneaux ont ete REELLEMENT redessines**, et non combien sont ouverts.
    //
    // Le cache du dock garde un tampon par panneau ; sa propre documentation dit que le gain
    // est de 1,1x seulement, parce que composer un tampon coute presque ce que coute le
    // dessin qu'il remplace. La question que ce compteur tranche est donc la suivante : le
    // poste `docks`, qui vaut 1,02 ms en median et jusqu'a 7,70 au pire sur une image de
    // zoom, paie-t-il des panneaux qui se REFONT, ou seulement leur composition ? Les deux
    // n'appellent pas la meme reponse -- une cle trop large d'un cote, une couche a part de
    // l'autre -- et aucune duree ne les distingue.
    // **Le mode référence n'a pas de panneaux** (fiche 51 § 5), sur cette voie comme sur celle
    // du processeur. Elle les posait quand même : visibles, et morts, puisque leurs clics, eux,
    // partaient avec le mode — essai du 07/10, Ordonner et la Time Machine par-dessus sa
    // référence. Ils reviennent tels quels quand le mode se défait.
    if ui.sans_interface() {
        return Vec::new();
    }
    let avant = dock_cache.rendus();
    let ecran = ScreenFrame {
        width: largeur as f32,
        height: hauteur as f32,
        header_h: ui.header_height(),
        scale: echelle,
    };
    let panneaux = crate::dock::confier_les_docks(
        &mut dessus.as_mut(),
        dock_manager,
        store,
        &passe_des_panneaux(renderer, ecran, pointer, dock_cache),
    );
    crate::perf::compteur(
        "dock_rendus",
        dock_cache.rendus().saturating_sub(avant) as f64,
    );
    crate::perf::compteur("dock_pourquoi", f64::from(dock_cache.prendre_les_raisons()));
    crate::perf::stage("docks");
    panneaux
}

/// **Ce qui attend une décision, par-dessus la chrome et les panneaux** (DECISION-1) : dans son
/// propre tampon, que la carte pose après eux.
///
/// Il allait dans la couche du dessus quand aucun panneau n'était ouvert. Depuis que la carte
/// pose la chrome **après** cette couche (CHROME-1), un menu ouvert près du haut y passerait
/// sous la bande : il a toujours son tampon. Et quand rien n'attend de décision — le cas
/// ordinaire, pendant qu'on navigue —, rien ne se peint ni ne se relève. Sous un voile, en deux tampons : ce qu'il assombrit, puis
/// ce qui passe devant.
pub(super) fn poser_la_decision(
    (dessus, decision): (&mut Pixmap, &mut super::decision::Decision),
    panneaux: &mut Vec<crate::renderer::voies::APoser>,
    (renderer, store, ui, pointer): (&mut Renderer, &Store, &UiState, Pointer),
) {
    if !ui.attend_une_decision(store) {
        decision.retirer();
        return;
    }
    let taille = (dessus.width(), dessus.height());
    let Some(voile) = ui.voile() else {
        decision.derriere().retirer();
        let montre = renderer.image_des_barres(store, ui, (taille, Part::Tout));
        panneaux.extend(decision.peindre(taille, montre, |tampon| {
            renderer.poser_ce_qui_attend_une_decision(tampon, store, ui, pointer);
        }));
        panneaux.extend(decision.le_fond());
        return;
    };
    if ui.attend_derriere_le_voile(store) {
        let montre = renderer.image_des_barres(store, ui, (taille, Part::Derriere));
        let derriere = decision.derriere().peindre(taille, montre, |tampon| {
            renderer.poser_une_part(tampon, (store, ui), pointer, Part::Derriere);
        });
        panneaux.extend(derriere);
        panneaux.extend(decision.derriere().le_fond());
    } else {
        decision.derriere().retirer();
    }
    panneaux.push(super::decision::voile(taille, voile));
    panneaux.extend(decision.peindre(taille, None, |tampon| {
        renderer.poser_une_part(tampon, (store, ui), pointer, Part::Devant);
    }));
    panneaux.extend(decision.le_fond());
}

/// Peint la scène et la chrome dans le tampon.
///
/// Extraite de `redraw` parce que celle-ci a désormais une décision à prendre avant de
/// peindre -- y a-t-il seulement quelque chose à redessiner -- et qu'un ordonnanceur qui
/// peint aussi finit par ne plus laisser voir la décision.
///
/// `scene` est le tampon réduit, quand la scène ne se rend pas à la taille de la fenêtre. La
/// chrome, elle, se pose toujours à pleine résolution par-dessus : elle ne suit pas la vue,
/// elle ne coûte pas la surface de l'écran, et une barre d'outils floue se remarque bien plus
/// qu'un canevas grossier pendant un geste.
fn peindre_tout(
    pixmap: &mut Pixmap,
    scene: Option<crate::renderer::SceneReduite<'_>>,
    renderer: &mut Renderer,
    store: &Store,
    chrome: Chrome<'_>,
    overlay: SceneOverlay<'_>,
    regard: crate::renderer::Regard,
) {
    let mut vue = pixmap.as_mut();
    let (ui, pointer) = (&mut *chrome.ui, chrome.pointer);
    match scene {
        Some(reduite) => renderer.rendre_reduit(&mut vue, reduite, store, ui, overlay, pointer),
        None => renderer.render(&mut vue, store, ui, overlay, pointer, regard),
    }

    poser_la_chrome(&mut vue, renderer, store, chrome);
}

/// **Ce qui se pose par-dessus la scène et sa bande**, en coordonnées d'écran : les panneaux,
/// ce qui attend une décision, le liseré du passé. Le rendu complet et la repeinte par régions
/// l'appellent tous deux : une chose posée ici ne peut manquer à aucun des deux (🐞 50 — la
/// repeinte par régions effaçait la minimap sous un nœud glissé).
fn poser_la_chrome(
    vue: &mut PixmapMut,
    renderer: &mut Renderer,
    store: &Store,
    chrome: Chrome<'_>,
) {
    let Chrome {
        ui,
        dock_manager,
        dock_cache,
        pointer,
        echelle,
    } = chrome;
    let ecran = ScreenFrame {
        width: vue.width() as f32,
        height: vue.height() as f32,
        header_h: ui.header_height(),
        scale: echelle,
    };
    // Le mode référence et la lecture n'ont pas de panneaux (fiche 51 § 5, fiche 67).
    if !ui.sans_interface() {
        let pass = passe_des_panneaux(renderer, ecran, pointer, dock_cache);
        render_docks(vue, dock_manager, store, &pass);
    }
    crate::perf::stage("docks");
    // Ce qui attend une décision passe par-dessus les panneaux (DECISION-1).
    renderer.poser_ce_qui_attend_une_decision(vue, store, ui, pointer);
    // Le liseré du passé : sur cette voie, c'est le processeur qui le peint.
    if dock_manager.temps.regarde.is_some() {
        let pass = passe_des_panneaux(renderer, ecran, pointer, dock_cache);
        crate::dock::lisere_du_passe(vue, &pass, crate::theme::clamp_ui_scale(echelle));
    }
    crate::perf::stage("docks");
}

/// Ce que le dessin des panneaux a besoin de savoir de cette image. `scale` et les coordonnées
/// de la souris sont portés par deux types distincts : les intervertir ne compile plus (R-44).
fn passe_des_panneaux<'a>(
    renderer: &'a Renderer,
    screen: ScreenFrame,
    pointer: Pointer,
    cache: &'a DockCache,
) -> DockPass<'a> {
    DockPass {
        typo: &renderer.typo_ecran,
        theme: &renderer.theme,
        screen,
        pointer,
        cache: Some(cache),
    }
}

mod decalage;
mod dessus;
mod regions;
#[cfg(test)]
mod tests;

#[cfg(test)]
impl GlucoseApp {
    /// **Une image de la voie de la carte graphique, en pixels** : le dessous, le dessus, puis
    /// chaque texture que la carte poserait — la chrome, les panneaux, les cartes —, son identité,
    /// sa clé et ses pixels tels qu'elle les recevrait. Deux images se comparent ainsi
    /// texture par texture ; l'image processeur ne lit ni le rail, ni la minimap, ni les
    /// tiroirs que la carte reçoit (PRESET-2).
    pub(crate) fn une_image_par_la_carte(
        &mut self,
        (l, h): (u32, u32),
    ) -> Vec<(String, String, Vec<u8>)> {
        use crate::renderer::{Confie, Regard};
        let guides = self.active_guides.clone();
        let chrome = Chrome {
            ui: &mut self.ui,
            dock_manager: &self.dock_manager,
            dock_cache: &self.dock_cache,
            pointer: Pointer { x: 0.0, y: 0.0 },
            echelle: 1.0,
        };
        let mut dessous = Pixmap::new(l, h).expect("un pixmap");
        self.tampons.dessus = None;
        let confie = peindre_par_la_carte(
            (&mut dessous, &mut self.tampons),
            &mut self.renderer,
            (&self.store, &Confie::default()),
            chrome,
            // La saisie ouverte, comme la vraie image : la carte en saisie se rend comme à
            // l'écran, depuis sa dernière texture (🐞 185, fiche 422).
            (
                SceneOverlay {
                    editing: self.editing_session.as_ref(),
                    ..SceneOverlay::sans_rien(&guides)
                },
                Regard::immobile(),
            ),
        );
        let dessus = self.tampons.dessus.take().map(|p| p.data().to_vec());
        let mut image = vec![
            ("dessous".into(), String::new(), dessous.data().to_vec()),
            ("dessus".into(), String::new(), dessus.unwrap_or_default()),
        ];
        for t in confie.textures() {
            let decision = &self.tampons.decision;
            let pixels = confie
                .pixels(&self.renderer, &t.cle)
                .or_else(|| {
                    super::presentation::hors_de_la_scene(&self.dock_cache, decision, &t.cle)
                })
                .unwrap_or_else(|| panic!("les pixels de {:?}", t.cle))
                .vue()
                .data()
                .to_vec();
            image.push((format!("{:?}", t.identite), format!("{:?}", t.cle), pixels));
        }
        image
    }
}
