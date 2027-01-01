//! **Ce qui separe les deux voies** : ce que le processeur dessine autour des photos, et ce
//! que la carte a besoin de savoir pour les poser.
//!
//! # Pourquoi ces deux fonctions vivent ensemble
//!
//! Elles sont les deux moities d'une meme frontiere (fiche 21). L'une produit ce qui entoure
//! les photos quand la carte les pose ; l'autre traduit ce que le MODELE dit en ce que la
//! carte attend. Aucune des deux n'existe pour la voie processeur seule, et les separer
//! ferait perdre de vue qu'elles doivent rester d'accord.

use super::reduites::SousVue;
use super::{essais, folder, grille, halo, pass, scene, Couche, PaintKit, Regard, Renderer};
use crate::params::ViewPass;
use crate::params::{Pointer, SceneOverlay};
use crate::renderer::{Cadrage, TextEditSession};
use crate::ui::UiState;
use glucose_core::quadtree::Visibles;
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use tiny_skia::PixmapMut;

mod confie;
pub mod cran;
mod fond;
mod lot;
mod lumiere;
mod minimisees;
pub(in crate::renderer) mod recolte;
mod tenue;
use super::composants::Retard;
pub use confie::{APoser, Confie};
pub(crate) use fond::fond_a_peindre;
use glucose_core::quadtree::Vu;
pub use lot::{Lot, LotEnPlace, Similitude};
use recolte::{composants_de_texte, poses_des_photos, Recolte};

/// **Ce qui passe sous les photos** : le fond, les membranes, les dossiers.
///
/// Tous des CONTENANTS, et c'est ce qui fait la frontière : quand la voie graphique pose
/// les photos, cette part se rend à part et lui sert de fond (voir [`Couche`]). Les
/// mélanger mettrait une membrane par-dessus la photo qu'elle contient.
///
/// # La frontière se déplace, et elle se lit ici
///
/// Le fond ne se peint ici que sur la voie **processeur**. Sur la voie graphique, la carte le
/// produit elle-même ([`crate::present::fond_gpu`]) et cette couche ne porte plus que les
/// membranes et les dossiers — donc, sur un document qui n'en a pas, **rien du tout**.
///
/// Les lueurs des cartes n'y sont plus (LUEUR-3) : elles passent devant les photos, comme
/// l'ombre d'un bloc de Tauri passait devant la toile ([`dessiner_sur_les_photos`]).
///
/// Une fonction libre et non une methode : `pass` tient deja `&self.spatial_hash`, donc un
/// `&mut self` par-dessus ne compilerait pas. Le moteur se prete en pieces, comme pour
/// l'atelier -- le compilateur autorise des emprunts disjoints sur des champs distincts,
/// jamais a travers `&mut self`.
pub(super) fn dessiner_sous_les_photos(
    fond: grille::Fond<'_>,
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
    (cadrage, overlay, sous_vues): (Cadrage, &SceneOverlay<'_>, &[SousVue]),
    header_h: f32,
) -> bool {
    let saisie = overlay.editing;
    // 4. Membranes. Leur FORME se peint ici quand le processeur porte le fond, et sur la
    // carte sinon (MEMB-FORME-1) ; leurs titres, poignées et réglettes, ici sur les deux voies.
    let membranes = if cadrage.couche.porte_le_fond() {
        let fond_visible = grille::poser_le_fond(fond, pixmap, cadrage);
        // Les traces sont dans la feuille : sous les membranes, et sous tout le reste (fiche 723).
        essais::poser(pixmap, overlay, (store, kit), (pass, cadrage.zone, true));
        // Le sol des régions, puis ce qui doit rester visible dans une membrane — la grille, le
        // corps des zones d'un gabarit et des cases (PRESET-1) —, puis les frontières (REGION-1).
        // La carte graphique pose les mêmes listes dans le même ordre.
        let entre = |p: &mut PixmapMut| {
            if fond_visible && cadrage.reperes {
                let haut = fond::haut_de_la_grille(kit.theme, header_h);
                let ecran = (p.width(), p.height(), haut);
                let taille = (p.width(), p.height());
                let effaces =
                    fond::points_effaces((store, kit), (pass, sous_vues), (saisie, taille));
                scene::grid::draw_grid(p, &pass.vp, ecran, (cadrage.zone, &effaces));
            }
            crate::perf::stage("grid");
            let ecran = (p.width() as f32, p.height() as f32);
            super::zone::remplir(p, &premier_rang((store, kit), pass, ecran));
            for sv in sous_vues {
                let pass = super::reduites::passe_de(pass, sv);
                super::zone::remplir(p, &premier_rang((store, kit), pass, ecran));
            }
            crate::perf::stage("zones");
        };
        let passes = (pass, sous_vues);
        scene::membranes::draw_membranes((kit, pixmap), (store, saisie), passes, entre)
    } else {
        // Sur la voie graphique, la carte pose les titres qu'elle peut (TITRE-3).
        scene::membranes::draw_membrane_ornaments(kit, pixmap, (store, saisie), (pass, true))
    };
    crate::perf::stage("membranes");
    // 4 ter. Le nom et la phrase des zones, le numéro et la description des cases du
    // storyboard, sur les deux voies — comme les titres des membranes.
    let zones = super::zone::ecrire_les_textes(kit, pixmap, store, pass)
        | super::storyboard::ecrire_les_textes(kit, pixmap, store, pass);
    // 4 bis. Dossiers — des portails vers un autre tableau, donc dessinés AVEC les autres
    // conteneurs et sous leur contenu.
    let dossiers = folder::draw_folders(kit, pixmap, store, pass);
    crate::perf::stage("folders");
    // Le contenu des minimisées, chacune dans sa vue, par-dessus ses voisins du même rang.
    let reduites = (sous_vues.iter()).fold(false, |encre, sv| {
        let pass = super::reduites::passe_de(pass, sv);
        encre | dessous_d_une_reduite(pixmap, (store, pass, kit), (cadrage, saisie))
    });
    // Le fond couvre tout : quand il est là, la couche porte forcément de l'encre.
    cadrage.couche.porte_le_fond() || zones || membranes || dossiers || reduites
}

/// **Le dessous d'une membrane minimisée** (fiche 278), hors des formes des membranes et du
/// corps des zones, que [`scene::membranes::draw_membranes`] pose avec ceux de la scène : les
/// ornements des membranes sur la voie graphique, et le texte des zones.
fn dessous_d_une_reduite(
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
    (cadrage, saisie): (Cadrage, Option<&crate::renderer::TextEditSession>),
) -> bool {
    let membranes = !cadrage.couche.porte_le_fond()
        && scene::membranes::draw_membrane_ornaments(kit, pixmap, (store, saisie), (pass, true));
    let zones = super::zone::ecrire_les_textes(kit, pixmap, store, pass);
    let cases = super::storyboard::ecrire_les_textes(kit, pixmap, store, pass);
    membranes || zones || cases
}

/// **Le premier rang du monde** : le corps des zones d'un gabarit, puis les cases du storyboard
/// — des rectangles unis, que le processeur remplit et que la carte pose juste après le fond
/// (PRESET-1, STORYBOARD-1). Une seule liste pour les deux voies.
pub(super) fn premier_rang(
    (store, kit): (&Store, PaintKit<'_>),
    pass: ViewPass<'_>,
    ecran: (f32, f32),
) -> Vec<super::zone::Rectangle> {
    let mut rang = super::zone::rectangles(store, pass, ecran);
    let cases = (store, &kit.theme.storyboard, kit.typography);
    rang.extend(super::storyboard::rectangles(cases, pass, ecran));
    rang
}

/// **Ce qui passe sur les photos** : les ornements, les annotations, les repères du geste.
///
/// La jumelle de [`dessiner_sous_les_photos`] : les deux bords d'une même frontière s'écrivent au même endroit.
///
/// Une fonction libre, comme sa jumelle : `pass` tient déjà `&self.spatial_hash`, donc un
/// `&mut self` par-dessus ne compilerait pas.
pub(super) fn dessiner_sur_les_photos(
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
    (ui, overlay): (&UiState, SceneOverlay<'_>),
    (cadrage, sous_vues): (Cadrage, &[SousVue]),
) {
    dessiner_le_monde_sur_les_photos(pixmap, (store, pass, kit), (ui, overlay), cadrage);
    // Le contenu des minimisées, chacune dans sa vue (fiche 278) — sous le voile d'une lecture
    // et sous les repères du geste, comme le reste du monde.
    for sv in sous_vues {
        let pass = super::reduites::passe_de(pass, sv);
        dessiner_le_monde_sur_les_photos(pixmap, (store, pass, kit), (ui, overlay), cadrage);
    }
    dessiner_les_choix(pixmap, (store, pass, kit), ui);
    super::lecture::voiler(kit, pixmap, store, (ui, pass));
    crate::perf::stage("ornements");
    let taille = (pixmap.width(), pixmap.height());
    dessiner_les_reperes_du_geste(kit.theme, pixmap, overlay, pass);
    dessiner_ce_qui_vient_d_ailleurs(kit, pixmap, overlay, (&pass.vp, ui.scale_factor));
    // Les guides de l'aimant, en dernier : sur la voie graphique, la carte les pose juste après
    // cette couche (`Confie::guides`) ; ici, le processeur remplit les mêmes au même rang.
    if cadrage.couche.porte_les_photos() {
        let guides = guides_a_poser(kit.theme, (ui, overlay), &pass.vp, taille, pass.header_h);
        super::zone::remplir(pixmap, &guides);
    }
    // **Une marque ici, et c'est la cinquieme du genre.** Sans elle, tout ce qui suit
    // `ornements` -- les guides, la boite de selection, les marqueurs de telechargement, puis
    // le debut de l'interface -- se facturait a `bande`, qui a monte a 14,95, 32,28 et
    // 20,66 ms sur le terrain alors que `bench_bande` la chiffre a 0,49 ms refaite.
    crate::perf::stage("reperes");
}

/// **Ce que le monde pose sur les photos**, dans une vue : les lueurs, les cartes, les flèches,
/// les dates et les ornements de ce qu'elle porte.
fn dessiner_le_monde_sur_les_photos(
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
    (ui, overlay): (&UiState, SceneOverlay<'_>),
    cadrage: Cadrage,
) {
    // 5 bis. Les lueurs des cartes, devant les photos et sous les cartes (LUEUR-3). Sur la
    // voie graphique, la carte les pose au meme rang, entre ses photos et ses cartes.
    if cadrage.couche.porte_le_fond() {
        halo::draw_halos(
            pixmap,
            (store, kit),
            (pass, overlay.designees, overlay.editing),
            (cadrage.zone, essais::lampe(&overlay, (store, kit), pass)),
        );
        essais::poser(pixmap, &overlay, (store, kit), (pass, cadrage.zone, false));
        crate::perf::stage("halos");
    }
    // 6. Annotations (cartes de texte, pense-betes, fleches + edition in-place). Sur la voie
    // graphique, les cartes de texte sont des textures que la carte pose : seuls leurs
    // ornements se dessinent ici (COMPOSANT-1).
    let cartes_par_la_carte = !cadrage.couche.porte_les_photos();
    pass::draw_annotations(
        kit,
        pixmap,
        store,
        (
            overlay.editing,
            cartes_par_la_carte,
            pass::Survols::de(&overlay),
        ),
        pass,
    );
    // Ce qu'une flèche survolée désigne : son fond, son liseré et ses lettres sont dans la
    // carte ; sa lueur passe par-dessus (FLECHE-4, PASSAGE-2).
    super::passages::eclairer(
        kit.sens,
        (kit.typography, kit.math, kit.mises_en_page),
        pixmap,
        (store, overlay.eclairages, pass),
    );
    crate::perf::stage("annotations");
    // 6 ter. La date des nœuds, au-dessus de ce qu'elle date (DATE-1, fiche 113), même pendant une lecture.
    super::date::poser_les_dates(pixmap, (store, pass, kit));
    // Le numéro d'une case dans son coin, au même rang, par-dessus son image (fiche 206).
    super::storyboard::poser_les_numeros_au_coin(pixmap, (store, pass, kit));
    // 6 bis. Les ornements des photos -- cadre de selection, poignees, reglette -- passent
    // au-dessus de TOUT, sur les deux voies (ORNEMENTS-1) : une poignee cachee par une carte ne
    // s'attrape pas. Pendant une lecture, aucune prise : la case se regarde (fiche 67).
    if ui.lecture.is_none() {
        grille::dessiner_les_ornements(kit, pixmap, store, pass);
    }
}

/// **Le cadre du groupe, la zone et la case choisies**, dans la vue du monde seule (🐞 368) : redessinés dans celle de chaque
/// minimisée visible, ils laissaient une copie réduite à côté des nœuds choisis.
fn dessiner_les_choix(
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
    ui: &UiState,
) {
    if ui.lecture.is_some() {
        return;
    }
    super::handles::dessiner_le_cadre_du_groupe(kit, pixmap, store, pass);
    super::plus::dessiner((kit, pass), pixmap, &ui.plus);
    // La zone de gabarit choisie : ses prises, comme celles d'un nœud choisi (PRESET-1).
    let choisie = ui.zones.choisie.as_deref();
    super::zone::orner_la_zone_choisie(pixmap, kit.theme, (store, pass), choisie);
    let case = ui.storyboard.choisie.as_deref();
    super::storyboard::orner_la_case_choisie(pixmap, kit.theme, (store, pass), case);
}

/// **Les guides de l'aimant à poser**, s'il est armé : des rectangles d'un pixel
/// ([`scene::traits_des_guides`]), que le processeur remplit et que la carte pose.
pub(super) fn guides_a_poser(
    theme: &super::Theme,
    (ui, overlay): (&UiState, SceneOverlay<'_>),
    vp: &Viewport,
    taille: (u32, u32),
    header_h: f32,
) -> Vec<super::zone::Rectangle> {
    if !ui.smart_align {
        return Vec::new();
    }
    scene::traits_des_guides(theme, overlay.guides, vp, taille, header_h)
}

/// **Ce qui vient d'ailleurs**, au-dessus de tout, à sa place dans le monde : les images qui
/// arrivent d'un dépôt web (comme un toast, mais là où elles se poseront), les IA d'une membrane, puis les curseurs des
/// autres participants d'un canevas partagé (fiche 117).
fn dessiner_ce_qui_vient_d_ailleurs(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    overlay: SceneOverlay<'_>,
    vue: (&Viewport, f32),
) {
    super::arrivage::dessiner_les_arrivages(kit, pixmap, overlay.arrivages, vue);
    super::acces::dessiner(kit, pixmap, overlay.acces, vue.1);
    super::acces::dessiner_les_points(kit, pixmap, overlay.non_lus);
    super::curseurs::dessiner_les_curseurs(kit, pixmap, overlay.curseurs, vue);
}

/// Les reperes du geste en cours : les guides d'alignement et la boite de selection.
///
/// Ils appartiennent a la scene parce qu'ils suivent la vue, mais pas au contenu : ils
/// n'existent que pendant un geste, ne sont dans aucun document, et disparaitront sans
/// laisser de trace. C'est aussi ce qui les distingue pour A.1 -- ils salissent l'ecran a
/// chaque mouvement de la main, et rien d'autre ne le fait pour eux.
fn dessiner_les_reperes_du_geste(
    theme: &super::Theme,
    pixmap: &mut PixmapMut,
    overlay: SceneOverlay<'_>,
    pass: ViewPass<'_>,
) {
    // 7. Les guides de l'aimant ne sont plus ici : ils passent au-dessus de toute la scène,
    // sur les deux voies (`guides_a_poser`).

    // 7 bis. L'élément à naître sous un outil de création armé (PLACEMENT-1), ou la place que
    // l'aimant propose à ce que la main tient.
    if let Some(place) = overlay.fantome {
        scene::fantome::dessiner(pixmap, theme, (place, overlay.tenu), &pass.vp);
    }
    // Et le gabarit qui suit le curseur, une boîte par zone (PRESET-1).
    for &zone in overlay.gabarit {
        scene::dessiner_le_fantome(pixmap, theme, zone, &pass.vp);
    }
    // Le dossier où lâcher range ce qu'on glisse : « ça arrivera ici » (RANGER-2).
    if let Some(dossier) = overlay.depot {
        scene::dessiner_le_fantome(pixmap, theme, dossier, &pass.vp);
    }

    // 8. Boite de selection elastique (Marquee)
    if let Some((x1, y1, x2, y2)) = overlay.selection_box {
        scene::draw_selection_box(pixmap, theme, (x1, y1), (x2, y2));
    }
}

/// **Les lueurs que l'écran montre**, et où chacune se pose : la couleur et la sûreté que l'IA a
/// données à chaque texte (PARENTE-2), lues comme la voie processeur les lit ([`halo::draw_halos`]).
///
/// Chaque lueur épouse sa carte telle qu'elle se montre ([`super::card::boite_montree`]) — celle
/// qu'on édite comprise, qui a grandi avant que le document ne l'apprenne (fiche 100).
pub(super) fn lueurs_a_poser(
    (store, kit): (&Store, PaintKit<'_>),
    (pass, designees, edition): (ViewPass<'_>, &[(String, f32)], Option<&TextEditSession>),
    (ecran, retard): ((f32, f32), Option<&Retard>),
) -> Vec<crate::present::lueurs_gpu::Lueur> {
    let Some(board) = pass.board else {
        return Vec::new();
    };
    let mut lueurs = Vec::new();
    // À toute échelle, les tuiles du monde portent les lueurs : il ne reste que ce qui n'est pas à sa place
    // du document — un nœud en glissade, un nœud qu'on édite.
    for ann in recolte::a_dessiner(board, pass, (edition, retard)) {
        let papier = super::card::papier_du(kit).de(ann, edition);
        let eclat = halo::Eclat::de(ann, designees).sur(papier);
        let eclat = eclat.allume(store.est_allume(ann.id()));
        let cadre = (ecran.0, ecran.1, pass.header_h);
        let mesure = (kit.typography, kit.math, kit.mises_en_page);
        let Some(montree) = super::card::boite_montree(mesure, ann, edition, kit.defilement.murs())
        else {
            continue;
        };
        let (teinte, surete) = halo::lueur_montree(store, kit, ann);
        let alpha = halo::alpha_montre(eclat, surete, store.presence(ann.regard()));
        if alpha == 0 {
            continue;
        }
        let Some(boite) = halo::halo_geometry(montree, (&pass.vp, pass.echelle()), cadre, eclat)
        else {
            continue;
        };
        lueurs.push(crate::present::lueurs_gpu::Lueur::de(boite, teinte, alpha));
    }
    lueurs
}

/// **Les photos de cette image** : celles que la carte tient déjà si rien ne change (LOT-1) — aucune
/// ne se réclame, ne se juge ni ne se pose —, sinon toutes, et elles se proposent comme lot si aucune
/// n'est encore en chemin.
///
/// Une fonction libre, comme ses voisines : `pass` tient déjà `&self.spatial_hash`.
fn photos_de_l_image(
    (regime, kit): (&super::composants::Regime, PaintKit<'_>),
    (lot, magasin, carte): (
        Option<&mut Lot>,
        &mut super::magasin::Magasin,
        &mut cran::EtatDeLaCarte,
    ),
    (store, vp, (rangs, vues), board): (
        &Store,
        &Viewport,
        recolte::Vus<'_>,
        Option<&glucose_core::types::Board>,
    ),
) -> (Recolte, Option<LotEnPlace>, Option<u64>) {
    // Sans lot quand une minimisée prête sa vue : le lot tient les photos d'une seule vue.
    let Some(lot) = lot else {
        let photos = poses_des_photos(
            (regime, kit),
            (magasin, carte),
            (vp, (rangs, vues), store, board),
        );
        return (photos, None, None);
    };
    // Les photos seules : une carte de texte qui entre à l'écran ne change rien à leurs poses.
    let rangs_des_photos = board.map_or(&rangs[..0], |board| {
        Visibles::nouvelles(rangs, board).rangs_des_images()
    });
    let changements = magasin.changements();
    let vue = (vp, rangs_des_photos);
    if let Some(en_place) = lot.reconduire(store, vue, changements, carte) {
        magasin.reconduire();
        return (Recolte::default(), Some(en_place), None);
    }
    let photos = poses_des_photos(
        (regime, kit),
        (magasin, carte),
        (vp, (rangs, vues), store, board),
    );
    let lot_propose = photos.composants.is_empty().then(|| {
        let a_retenir = (changements, photos.echelles, photos.posees.len());
        lot.proposer(store, vue, a_retenir, carte)
    });
    (photos, None, lot_propose.flatten())
}

/// Les deux entrees de la voie graphique, posees ici pour que le moteur reste lisible.
impl Renderer {
    /// **Rend la scene en deux couches, et dit ou les photos se posent.**
    ///
    /// C'est l'entree de la voie graphique, la ou [`Renderer::render`] est celle de la voie
    /// processeur. Elle produit ce qui entoure les photos -- dessous et dessus -- et laisse
    /// la carte les poser entre les deux.
    ///
    /// Le dessus part **transparent** : tout ce qui n'y est pas dessine laisse voir les
    /// photos, et c'est ce qui fait que la composition est juste sans qu'aucune region ne
    /// soit calculee.
    pub fn rendre_les_couches(
        &mut self,
        dessous: &mut PixmapMut,
        dessus: &mut PixmapMut,
        store: &Store,
        chrome: (&mut UiState, Pointer),
        overlay: SceneOverlay<'_>,
        regard: Regard,
    ) -> Confie {
        let (ui, pointer) = chrome;
        let taille = (dessous.width(), dessous.height());
        self.magasin.ouvrir();
        self.synchroniser_les_caches(store, ui, taille);
        let header_h = ui.header_height();
        let debut = std::time::Instant::now();
        // Une seule vue, un seul document, jusqu'à la fin de cette fonction (PHOTO-1).
        self.garder_le_cadrage = true;
        self.cadrage_de_l_image = None;

        let plein = Cadrage::plein().sous_le_regard(regard);
        let sous = Cadrage {
            couche: Couche::Dessous,
            ..plein
        };
        let encre = self.rendre_la_region(dessous, store, ui, overlay, header_h, sous);
        let mut confie = self.confier_a_la_carte(store, taille, header_h, (sous, overlay, regard));
        confie.dessous_porte_quelque_chose = encre;

        let sur = Cadrage {
            couche: Couche::Dessus,
            ..plein
        };
        self.rendre_la_region(dessus, store, ui, overlay, header_h, sur);
        confie.formes.choisir(self.prises.take());
        let vue = store.viewport();
        confie.guides = guides_a_poser(&self.theme, (ui, overlay), &vue, taille, header_h);
        self.garder_le_cadrage = false;
        self.cadrage_de_l_image = None;
        crate::perf::cout_de_la_scene(debut);
        // **La chrome ne passe plus par la couche du dessus** (CHROME-1) : la carte la pose
        // d'après ses caches, et la couche ne porte plus que ce qui suit la vue.
        let ecran = (taille.0 as f32, taille.1 as f32);
        let kit = (&self.typo_ecran, &self.theme, &self.sens_des_textes);
        confie.chrome = crate::ui::chrome::ChromeConfiee::de(store, ui, kit, (ecran, pointer));
        self.magasin.fermer();
        confie
    }

    /// **La scène de cette image** : les lueurs, les membranes, les zones du premier rang et les
    /// flèches — ce que le monde en tuiles ne porte pas.
    fn la_scene(
        &self,
        (store, kit, pass): (&Store, PaintKit<'_>, ViewPass<'_>),
        (overlay, retard): (&SceneOverlay<'_>, Option<&Retard>),
        (taille, ecran): ((u32, u32), (f32, f32)),
    ) -> Confie {
        let edition = self.reduites.saisie_du_monde(overlay.editing);
        let lueurs = lueurs_a_poser(
            (store, kit),
            (pass, overlay.designees, edition),
            (ecran, retard),
        );
        let lumieres = essais::lumieres(overlay, (store, kit), (pass, edition, ecran));
        let lumiere = lumiere::lumiere_a_poser(
            &self.pavage,
            (store, kit, pass),
            (overlay.designees, edition),
            (ecran, retard),
        );
        crate::perf::stage("lueurs");
        let membranes = scene::membranes::formes_des_membranes((store, &self.theme), pass, taille);
        let zones = premier_rang((store, kit), pass, ecran);
        crate::perf::stage("membranes");
        let fleches = super::arrow::fleches_a_poser(
            &self.sens_des_textes,
            (store, pass, super::arrow::Main::de(overlay)),
            (&self.typography, &self.math),
            ecran,
        );
        crate::perf::stage("fleches");
        Confie {
            lueurs,
            lumieres,
            lumiere,
            zones,
            membranes,
            fleches,
            ..Confie::default()
        }
    }

    /// **Tout ce que la carte a besoin de savoir** pour cette image : le fond, les lueurs,
    /// les photos, les composants.
    ///
    /// Tous viennent du **même** cadrage, donc du même culling : les calculer ensemble
    /// n'est pas un regroupement de confort, c'est ce qui interdit qu'une passe voie une vue
    /// et une autre passe une autre.
    fn confier_a_la_carte(
        &mut self,
        store: &Store,
        taille: (u32, u32),
        header_h: f32,
        (cadrage, overlay, regard): (Cadrage, SceneOverlay<'_>, Regard),
    ) -> Confie {
        (self.frappe).oublier_hors(overlay.editing.map(|e| e.ann_id.as_str()));
        let (vp, rangs, densite) = self.cadrer(store, taille, header_h, cadrage);
        let edition = self.reduites.saisie_du_monde(overlay.editing);
        // La carte graphique peint ce qui glisse là où on le voit, comme la voie processeur.
        let vues = self.vues_en_glissade(store, Some(&rangs));
        let pass = ViewPass {
            board: self.cible(store),
            vp,
            visibles: &rangs,
            vues: &vues,
            index: &self.spatial_hash,
            contournement: Some(contour_par_champs!(self)),
            header_h,
            densite,
        };
        let ecran = (taille.0 as f32, taille.1 as f32);
        let kit = kit_par_champs!(self);
        // Le regime des composants -- echelle de rendu, phase -- se decide une fois pour
        // tous : deux composants voisins se rendent au meme palier.
        let regime = super::composants::Regime::de((vp, densite), regard, taille, header_h)
            .avec_le_theme(kit.theme.empreinte());
        // **Sous le seuil de détail, le gris et les lueurs des nœuds vivent dans les tuiles du monde**
        // (fiche 301) : les boucles ne gardent que ce qui n'est pas à sa place du document
        // (glissade, saisie) et ce dont la tuile n'est pas encore prête (`retard`).
        let gris = regime.est_au_gris();
        // Le focus aussi : le contenu d'une minimisée où l'on est entré revient à sa place vraie (🐞 84).
        let en_geste = self.suivi_du_geste.annotations_touchees();
        let en_geste = (en_geste, self.focus.membrane());
        let lecture = (overlay.eclairages, overlay.designees, edition, en_geste);
        let (monde, monde_lueurs, retard) =
            self.pavage
                .pour_l_image((&regime, gris), (kit, store, pass), lecture);
        self.pavage.compter_l_image();
        let mut confie = self.la_scene(
            (store, kit, pass),
            (&overlay, retard.as_ref()),
            (taille, ecran),
        );
        // Une photo qui glisse change de place sans que le document change : pas de lot (🐞 80).
        let glisse = pass.vues.iter().any(|(_, v)| matches!(v, Vu::Image(_)));
        let lot = (self.reduites.sous_vues.is_empty() && !glisse).then_some(&mut self.lot);
        let (des_photos, lot, lot_propose) = photos_de_l_image(
            (&regime, kit),
            (lot, &mut self.magasin, &mut self.carte),
            (store, &vp, (&rangs, pass.vues), pass.board),
        );
        let de_texte = composants_de_texte(
            (&regime, overlay.eclairages),
            kit,
            (store, pass, edition),
            (
                retard.as_ref().filter(|_| gris),
                self.carte.noms_poses.as_ref(),
            ),
        );
        let titres =
            scene::membranes::titres_par_la_carte((kit, &regime), (store, edition), pass, taille);
        crate::perf::stage("composants");
        confie.fond = Some(fond_a_peindre(&self.theme, &vp, header_h));
        let vues = (pass, &self.reduites.sous_vues[..]);
        confie.points_effaces = fond::points_effaces((store, kit), vues, (edition, taille));
        (confie.lot, confie.lot_propose) = (lot, lot_propose);
        // Les panneaux, le releve des bandes et le lisere appartiennent a la peinture : la chrome
        // se dessine APRES le renderer, donc rien de juste ne peut en etre dit ici.
        confie.dessous_porte_quelque_chose = true;
        let mut confie = des_photos.puis_les_cartes(de_texte, confie);
        confie.monde = monde;
        confie.monde_lueurs = monde_lueurs;
        confie.confier_les_titres(titres);
        let vue = (taille, header_h, densite);
        self.confier_les_minimisees(&mut confie, store, vue, (overlay, regard));
        confie
    }
}
