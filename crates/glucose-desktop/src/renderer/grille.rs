//! La passe des images **par la grille de tuiles** — TUILE-1, branché au rendu.
//!
//! # Ce que cette passe remplace, et pourquoi
//!
//! La passe des images posait chaque photo à chaque image, depuis sa pyramide ou depuis une
//! vignette à la forme exacte. Sur le terrain : quatre cent vingt-neuf photos, `redessine
//! 100 %`, `report` à trente millisecondes — pour une scène qui, entre deux images, a bougé
//! de quatre pixels. Et le cache de vignettes, indexé par une phase sous-pixel, servait à
//! zéro pour cent.
//!
//! Une tuile est ancrée au **monde**, pas à l'écran : déplacer la vue ne change rien à ses
//! pixels, seulement à sa place. Ce qui coûtait trente millisecondes coûte alors une
//! composition — `bench_grille` mesure 0,18 ms à chaud, cinquante-deux fois moins.
//!
//! **C'est la variance du coût qui tombe, et c'est elle qui faisait le judder.** Une image à
//! six millisecondes suivie d'une à soixante-sept posait le contenu soixante pixels à côté de
//! sa trajectoire ; des images qui coûtent toutes la même chose le posent où il doit être.
//!
//! # Les trois régimes, et ce qui les décide
//!
//! L'échelle de la vue tombe entre deux niveaux dyadiques, et c'est elle qui décide :
//!
//! * **exacte** — l'échelle est une puissance de deux. Les tuiles se composent pixel pour
//!   pixel, au bit près identiques à un rendu direct (`bench_grille`) ;
//! * **au plus proche** — l'échelle est entre deux niveaux, et l'œil tolère qu'on abîme
//!   l'image ([`crate::perception`]). La tuile du niveau inférieur s'agrandit d'un facteur
//!   entre un et deux, au texel le plus proche : 1,7 ms pour un écran, contre dix fois plus
//!   en interpolant. Jamais le filtre lisse ici — il ne tient pas dans le budget ;
//! * **au plus proche, encore** — l'échelle est entre deux niveaux, l'œil ne tolère plus,
//!   mais **la vue bouge encore** : la fin d'un freinage. Repasser ici au rendu direct ferait
//!   sauter le contenu de soixante pixels, ce qui se voit infiniment plus qu'un agrandissement
//!   d'un facteur un virgule trois. C'est un choix de ressenti, écrit dans [`Regard`], et il
//!   se juge à l'écran ;
//! * **direct** — l'échelle est entre deux niveaux et plus rien ne bouge : l'arrêt. L'ancienne
//!   passe reprend la main, avec ses vignettes, et la finesse est intégrale. C'est le seul
//!   régime où le coût reste celui d'hier, et il ne se produit qu'une fois par arrêt si la
//!   salissure tient sa promesse.
//!
//! # Ce que la grille ne contient pas
//!
//! Rien de ce qui n'appartient pas au document : ni le cadre de sélection, ni les poignées,
//! ni la jauge de domaines, ni le carré d'une image encore en chemin. Les trois premiers se
//! dessinent par-dessus, en direct ; le dernier fait que la tuile n'est **pas gardée**, pour
//! qu'elle se repeigne dès que les octets arrivent.

use super::scene::image::{draw_image_ornaments, draw_images, PasseImages};
use super::tuiles::{photo_de_la_tuile, Portee, Tuiles, COTE_TUILE};
#[allow(unused_imports)]
use super::Regard;
use super::{Cadrage, PaintKit};
use crate::params::ViewPass;
use glucose_core::cout::Cout;
use glucose_core::occlusion::Boite;
use glucose_core::quadtree::SpatialHash;
use glucose_core::report::Filtre;
use glucose_core::store::Store;
use glucose_core::tuile::{Adresse, Empreinte};
use glucose_core::types::Viewport;
use tiny_skia::{Pixmap, PixmapMut};

/// Par quel chemin les images se posent sous cette vue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Regime {
    /// L'échelle est dyadique : les tuiles se composent pixel pour pixel.
    Exact,
    /// Entre deux niveaux, et l'œil tolère : la tuile s'agrandit, interpolée.
    Entre,
    /// Entre deux niveaux, et l'œil ne tolère rien : la passe directe.
    Direct,
}

impl Regime {
    /// Le régime que cette vue commande, sous ce cadrage.
    ///
    /// Une tuile ne se rend jamais par la grille — ce serait se rendre soi-même.
    ///
    /// # Une scène réduite passe par la grille, et c'est un changement
    ///
    /// Elle en était exclue, au motif qu'elle est « déjà une pixelisation pilotée par la
    /// perception ». Le raisonnement confondait deux choses : la grille n'est pas un moyen de
    /// dégrader, c'est un **cache**. En priver la scène réduite, c'est la faire repeindre
    /// entièrement à chaque image, précisément quand on cherchait à la rendre moins chère.
    ///
    /// Le coût de cette confusion se lit dans trois chroniques de terrain d'affilée :
    /// `agrandir` premier poste réel du zoom à 2,90 ms, `grille` absente de son profil, et
    /// **80 % des images rendues plus petites** — pendant que le cache existait, chaud, et ne
    /// servait pas. Pire, elle bouclait : réduire perdait les tuiles, la scène réduite coûtait
    /// donc presque autant qu'entière, le modèle en concluait qu'il fallait réduire encore.
    ///
    /// Rien ne s'y opposait techniquement. La réduction est déjà une **vue** : `cadrer`
    /// divise l'échelle et la translation par `f`, donc le niveau dyadique suit de lui-même
    /// et les tuiles se posent dans ce repère comme dans tout autre.
    pub(super) fn pour(cadrage: Cadrage, vp: Viewport) -> Self {
        if cadrage.vue.is_some() {
            return Self::Direct;
        }
        let niveau = Adresse::niveau_pour(vp.scale);
        let facteur = vp.scale / Adresse::echelle(niveau);
        if facteur == 1.0 {
            return Self::Exact;
        }
        // **Le mouvement, et non la tolerance de l'oeil.** La perception refuse de degrader
        // des que la vitesse passe sous celle de la poursuite -- donc sur toute la fin d'un
        // freinage, qui est precisement l'endroit ou repasser a trente millisecondes par
        // image ferait sauter le contenu de soixante pixels. Un agrandissement d'un facteur
        // un virgule trois se voit moins qu'un tel saut ; la finesse revient a l'arret.
        if cadrage.en_mouvement || cadrage.degradation_permise {
            return Self::Entre;
        }
        Self::Direct
    }
}

/// Ce que la passe par la grille a besoin d'emprunter au moteur, champ par champ.
///
/// Séparés parce que le moteur ne peut pas se prêter entier : rendre une tuile emprunte le
/// magasin et le modèle de coût en écriture pendant que le kit emprunte la typographie en
/// lecture. Le compilateur l'autorise sur des champs distincts, jamais à travers `&mut self`.
pub(super) struct Atelier<'a> {
    /// Le document : une tuile se rend depuis lui, comme n'importe quelle passe.
    pub store: &'a Store,
    pub magasin: &'a mut super::magasin::Magasin,
    pub cout: &'a mut Cout,
    pub tuiles: &'a mut Tuiles,
    pub index: &'a SpatialHash,
    pub kit: PaintKit<'a>,
}

/// Ce que la pose du fond a besoin d'emprunter, champ par champ.
///
/// Séparés parce que le moteur ne peut pas se prêter entier : la passe tient déjà son index
/// spatial en lecture, et `&mut self` serait refusé. C'est la même raison qui a fait naître
/// l'atelier de la grille.
pub(super) struct Fond<'a> {
    pub couverture: &'a Couverture,
    pub theme: &'a super::Theme,
}

/// Le fond du canevas — **sauf si les tuiles vont tout recouvrir**, auquel cas il écrit des pixels
/// que personne ne lira jamais : un cinquième d'une image sur 2560 × 1600. Rend vrai s'il se voit :
/// la grille de points, qui se pose après le sol des régions (REGION-1), ne se pose que là.
///
/// Le relevé des tuiles répond : il est fait avant toute passe ([`releve`]).
pub(super) fn poser_le_fond(fond: Fond<'_>, pixmap: &mut PixmapMut, cadrage: Cadrage) -> bool {
    let recouvert = fond.couverture.recouvre_tout();
    crate::perf::compteur("fond_saute", f64::from(u8::from(recouvert)));
    if recouvert {
        return false;
    }
    match cadrage.zone {
        None => pixmap.fill(fond.theme.bg_canvas),
        Some(zone) => remplir_la_zone(pixmap, zone, fond.theme.bg_canvas),
    }
    crate::perf::stage("clear");
    true
}

/// Le fond d'une région seule : les mêmes octets que `fill`, dans la zone, et rien au-delà —
/// le tampon a la taille de la fenêtre, et la remplir entière coûtait un demi-milliseconde
/// par région (🐞 54).
fn remplir_la_zone(
    pixmap: &mut PixmapMut,
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    couleur: tiny_skia::Color,
) {
    let (largeur, hauteur) = (pixmap.width() as usize, pixmap.height() as usize);
    let borne = |v: f32, max: usize| (v.max(0.0) as usize).min(max);
    let (x0, x1) = (borne(x0, largeur), borne(x1, largeur));
    let (y0, y1) = (borne(y0, hauteur), borne(y1, hauteur));
    let octet = couleur.premultiply().to_color_u8();
    let pixels = pixmap.pixels_mut();
    for y in y0..y1 {
        pixels[y * largeur + x0..y * largeur + x1].fill(octet);
    }
}

/// Pose les images : par la grille quand la vue le permet, en direct sinon.
pub(super) fn poser_les_images(
    atelier: &mut Atelier<'_>,
    pixmap: &mut PixmapMut,
    store: &Store,
    pass: ViewPass<'_>,
    cadrage: Cadrage,
    releve: &Couverture,
) {
    if !releve.par_la_grille {
        draw_images(
            atelier.magasin,
            atelier.cout,
            atelier.kit,
            pixmap,
            store,
            pass,
            PasseImages {
                degradation_permise: cadrage.degradation_permise,
                en_tuile: false,
            },
        );
        crate::perf::compteur("tuiles_peintes", 0.0);
        crate::perf::compteur("tuiles_reprises", 0.0);
        return;
    }
    let (peintes, reprises) = poser_par_la_grille(atelier, pixmap, (pass, cadrage), releve);
    crate::perf::compteur("tuiles_peintes", peintes as f64);
    crate::perf::compteur("tuiles_reprises", reprises as f64);
}

/// **Les photos des membranes minimisées** (fiche 278), chacune dans sa vue, en direct : une
/// tuile se clé sur sa région du monde, et celle d'une réduction montrerait d'autres photos que
/// celle de la scène à la même adresse.
pub(super) fn poser_les_images_des_reduites(
    atelier: &mut Atelier<'_>,
    pixmap: &mut PixmapMut,
    (store, pass): (&Store, ViewPass<'_>),
    cadrage: Cadrage,
    sous_vues: &[super::reduites::SousVue],
) {
    for sv in sous_vues {
        let pass = super::reduites::passe_de(pass, sv);
        let passe = PasseImages {
            degradation_permise: cadrage.degradation_permise,
            en_tuile: false,
        };
        let (magasin, cout) = (&mut *atelier.magasin, &mut *atelier.cout);
        draw_images(magasin, cout, atelier.kit, pixmap, store, pass, passe);
    }
}

/// Pose les images de l'écran depuis la grille, et rend combien de tuiles ont été peintes et
/// reprises pendant cette image.
///
/// Le pixmap porte déjà le fond, la grille et les halos : les tuiles se **composent** dessus,
/// jamais ne le remplacent — une tuile est transparente partout où aucune photo ne passe.
fn poser_par_la_grille(
    atelier: &mut Atelier<'_>,
    pixmap: &mut PixmapMut,
    (pass, cadrage): (ViewPass<'_>, Cadrage),
    releve: &Couverture,
) -> (u64, u64) {
    let (largeur, hauteur) = (pixmap.width(), pixmap.height());
    let ecran = (largeur as f32, hauteur as f32);
    // Une région ne pose que ce qu'elle montre.
    let (x0, y0, x1, y1) = cadrage.zone.unwrap_or((0.0, 0.0, ecran.0, ecran.1));
    let y0 = y0.max(pass.header_h);
    let clip = Boite::nouvelle(x0, y0, x1 - x0, (y1 - y0).max(0.0));
    let facteur = pass.vp.scale / Adresse::echelle(releve.niveau);
    let cote_ecran = f64::from(COTE_TUILE) * facteur;
    // **La grille interpole, toujours — et c'est ce qui retire a la pixelisation sa raison
    // d'etre.**
    //
    // Elle posait les tuiles au texel le plus proche des qu'on sortait d'une echelle
    // dyadique, parce que `bench_tuiles` mesurait 20,68 ms pour interpoler un ecran de
    // 2560 x 1600 contre 3,19 au plus proche. Ces vingt millisecondes n'etaient la limite de
    // rien : c'etait celle d'**un coeur sur seize**. Depuis que la composition se decoupe en
    // bandes, le meme ecran interpole coute 2,75 ms la ou le PIXELISE en coutait 8,25 avant
    // cette session -- plus beau ET plus rapide, ce qui ne laisse rien a arbitrer.
    //
    // Sur une machine qui n'a pas de coeurs a donner, le mecanisme reste entier : la finesse
    // repond au budget par `Cadrage::degradation_permise`, en amont, et c'est la qu'une
    // machine lente se fera entendre -- par ce qu'elle MESURE, pas par un materiel suppose.
    let filtre = Filtre::Lisse;

    retenir_ce_qui_est_a_l_ecran(atelier, pass);

    let (peintes_avant, reprises_avant) = (atelier.tuiles.peintes(), atelier.tuiles.reprises());
    atelier.tuiles.ouvrir();
    for adresse in &releve.ailleurs {
        atelier.tuiles.garder(*adresse);
    }
    let mut pixels: u64 = 0;
    // **Les postes se ferment l'un l'autre, et chacun porte le nom de ce qu'il mesure.** La
    // première version marquait « empreintes » avant la boucle et « grille » après : le
    // premier mesurait la réclamation des photos, le second absorbait les empreintes ET la
    // composition de toutes les tuiles -- 3,5 ms sur 429 photos, sans dire lesquelles.
    crate::perf::stage("reclamer");

    // **Peindre, puis composer — et non peindre-et-composer tuile par tuile.**
    //
    // Les deux travaux ne demandent pas la même chose du cache : peindre l'ÉCRIT, composer
    // le LIT. Tant qu'ils étaient entrelacés, la boucle entière tenait le cache en écriture,
    // et un seul fil pouvait y toucher. Séparés, la seconde moitié ne lit plus que des
    // pixels déjà là — et seize fils peuvent la faire ensemble (voir `composer_en_bandes`).
    //
    // Les empreintes viennent du relevé : elles ont déjà été lues avant le fond, et les
    // recalculer serait la géométrie calculée deux fois que la charte interdit.
    let provisoires = peindre_ce_qui_manque(atelier, releve);
    crate::perf::stage("tuile");

    let modele = Place {
        adresse: Adresse::contenant(releve.niveau, 0.0, 0.0),
        vp: pass.vp,
        cote_ecran,
        clip,
        filtre,
    };
    pixels += composer_en_bandes(pixmap, atelier.tuiles, releve, &provisoires, modele);
    atelier.tuiles.fermer();
    crate::perf::stage("grille");
    // Les ornements ne se dessinent plus ici : ils passent au-dessus de TOUT, apres les
    // annotations, sur les deux voies (ORNEMENTS-1). Les laisser ici aussi les composait deux
    // fois -- un trait de selection a 197 au lieu de 137, et c'est l'epreuve des deux voies
    // qui l'a vu.
    noter_ce_que_l_ecran_a_recu(pixmap, pass, pixels);
    (
        atelier.tuiles.peintes() - peintes_avant,
        atelier.tuiles.reprises() - reprises_avant,
    )
}

/// Peint les tuiles que le cache n'a pas encore, et rend celles qu'il ne faut **pas** garder.
///
/// Un seul fil : c'est la moitié du travail qui écrit dans le cache. Elle marque aussi, par
/// [`Tuiles::deja_peinte`], que chaque tuile a servi à cette image — ce qui borne le cache à
/// ce que l'écran demande, et doit donc se faire une fois, ici, et pas dans chaque bande.
fn peindre_ce_qui_manque(
    atelier: &mut Atelier<'_>,
    releve: &Couverture,
) -> Vec<(Adresse, Pixmap, Portee)> {
    let mut provisoires = Vec::new();
    for (adresse, empreinte) in &releve.tuiles {
        // Une tuile vide n'a rien à peindre : c'est le cas le plus fréquent d'un canevas
        // infini, et c'est lui qui rend le déplacement sur du vide gratuit.
        if *empreinte == Empreinte::vide() {
            continue;
        }
        atelier.tuiles.noter(*adresse, *empreinte);
        if atelier.tuiles.deja_peinte(*empreinte).is_some() {
            continue;
        }
        let Some((peinte, complete)) = rendre_une_tuile(atelier, *adresse, &releve.rangs) else {
            continue;
        };
        // Une tuile dont une photo manquait encore ne se garde pas : elle se repeindra à
        // l'image où les octets seront là, et le cadre « en chemin » n'aura pas survécu.
        if complete {
            atelier.tuiles.ranger(*empreinte, peinte);
        } else {
            let portee = Portee::de(&peinte);
            provisoires.push((*adresse, peinte, portee));
        }
    }
    provisoires
}

/// Rend une tuile dans son propre repère : les photos qui la traversent, et rien d'autre.
///
/// Rend aussi si **toutes** ces photos étaient décodées. Sinon, la tuile montre un cadre
/// en chemin, et l'appelant ne doit pas la garder.
fn rendre_une_tuile(
    atelier: &mut Atelier<'_>,
    adresse: Adresse,
    rangs: &[u32],
) -> Option<(Pixmap, bool)> {
    let store = atelier.store;
    let cote = COTE_TUILE;
    let mut pixmap = Pixmap::new(cote, cote)?;
    let couverte = adresse.couvre();
    let cadrage = Cadrage::tuile(adresse.niveau, (couverte.left, couverte.top));
    let vp = cadrage.vue?;
    let board = store.active_board();
    // Les photos de son empreinte, et aucune autre : ce que le focus ou une membrane minimisée
    // cache n'y entre pas (🐞 401).
    let rangs: Vec<u32> = (rangs.iter().copied())
        .filter(|r| photo_de_la_tuile(board, *r, couverte).is_some())
        .collect();
    let pass = ViewPass {
        board,
        vp,
        visibles: &rangs,
        vues: &[],
        index: atelier.index,
        // Une tuile ne porte que des photos : aucune flèche ne s'y cherche de chemin.
        contournement: None,
        header_h: 0.0,
        // Une tuile ne porte que des photos, ancrées au monde : aucune affordance n'y a de
        // taille d'écran, donc aucune densité à y appliquer.
        densite: 1.0,
    };
    let complete = draw_images(
        atelier.magasin,
        atelier.cout,
        atelier.kit,
        &mut pixmap.as_mut(),
        store,
        pass,
        PasseImages {
            degradation_permise: false,
            en_tuile: true,
        },
    );
    Some((pixmap, complete))
}

/// Où et comment une tuile se pose à l'écran.
#[derive(Clone, Copy)]
struct Place {
    adresse: Adresse,
    vp: Viewport,
    cote_ecran: f64,
    clip: Boite,
    filtre: Filtre,
}

/// Ce qui n'appartient pas au document, par-dessus les tuiles : cadre de sélection,
/// poignées, jauge de domaines.
///
/// # Pourquoi la couche du DESSUS doit l'appeler elle-meme
///
/// Ils vivaient au bout de `poser_par_la_grille`, donc ils disparaissaient avec elle des que
/// la carte posait les photos : l'utilisateur voyait ses photos, mais plus une seule poignee
/// pour les redimensionner. Ils n'appartiennent pas a la pose des photos -- ils appartiennent
/// a ce qui se dessine PAR-DESSUS, et c'est la couche du dessus qui les porte.
pub(super) fn dessiner_les_ornements(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    store: &Store,
    pass: ViewPass<'_>,
) {
    let Some(board) = pass.board else {
        return;
    };
    let images: Vec<_> = pass
        .visibles_de(board)
        .images()
        .map(|img| {
            let (wx, wy) = pass
                .vp
                .vers_l_ecran((img.x - img.width / 2.0, img.y - img.height / 2.0));
            let sw = (img.width * pass.vp.scale) as f32;
            let sh = (img.height * pass.vp.scale) as f32;
            (img, (wx as f32, wy as f32, sw, sh))
        })
        .collect();
    draw_image_ornaments(kit, pixmap, store, pass.echelle(), &images);
}

/// Les compteurs de la chronique, tels que l'**écran** les vit — et non la dernière tuile.
///
/// Chaque tuile rendue passe par la passe directe, qui déclare ses propres compteurs : sans
/// cette reprise, la trace dirait que l'image a posé deux photos alors que l'écran en montre
/// quatre cents.
fn noter_ce_que_l_ecran_a_recu(pixmap: &PixmapMut, pass: ViewPass<'_>, pixels: u64) {
    let fenetre = f64::from(pixmap.width()) * f64::from(pixmap.height());
    let posees = pass
        .board
        .map_or(0, |b| pass.visibles_de(b).images().count());
    crate::perf::compteur("img_n", posees as f64);
    crate::perf::compteur("img_ecrans", pixels as f64 / fenetre.max(1.0));
    crate::perf::compteur("img_par_vignette", 0.0);
    crate::perf::compteur("img_pixelise", 0.0);
}

mod bandes;
mod releve;

use bandes::composer_en_bandes;
pub(super) use releve::Couverture;

#[cfg(test)]
mod tests;

/// **Ce qui est à l'écran reste hors d'atteinte de l'éviction**, même quand aucune photo n'est
/// posée par la passe directe : sans cela, le magasin rendrait à la machine des images qu'il
/// faudrait redécoder à la première tuile invalidée.
fn retenir_ce_qui_est_a_l_ecran(atelier: &mut Atelier<'_>, pass: ViewPass<'_>) {
    let Some(board) = pass.board else {
        return;
    };
    for img in pass.visibles_de(board).images() {
        atelier.magasin.reclamer_le_noeud(img);
    }
}

/// Pose les photos sur la voie **processeur** : par la grille de tuiles quand la vue le
/// permet, en direct sinon.
///
/// Une fonction **libre**, et ce n'est pas un choix de style : l'atelier emprunte quatre
/// champs du moteur à la fois, dont trois en écriture, et le compilateur autorise des
/// emprunts disjoints sur des champs distincts, jamais à travers `&mut self`. Le rendu se
/// prête en pièces — plusieurs méthodes ont déjà dû descendre ici pour cette seule raison.
pub(super) fn poser_les_photos(
    atelier: Atelier<'_>,
    pixmap: &mut PixmapMut,
    (store, pass): (&Store, ViewPass<'_>),
    (cadrage, couverture, sous_vues): (Cadrage, &Couverture, &[super::reduites::SousVue]),
) {
    let mut atelier = atelier;
    poser_les_images(&mut atelier, pixmap, store, pass, cadrage, couverture);
    poser_les_images_des_reduites(&mut atelier, pixmap, (store, pass), cadrage, sous_vues);
    crate::perf::stage("images");
}
