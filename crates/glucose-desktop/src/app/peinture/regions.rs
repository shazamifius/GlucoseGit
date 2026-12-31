//! **Repeindre des régions, chrome comprise** (A.1 ; 🐞 50, fiche 279).
//!
//! Une région se peint dans le **brouillon à la taille de la fenêtre**, à son origine : les
//! nombres et le découpeur du rendu complet, donc ses pixels au bit près (🐞 54). Rendue décalée
//! dans une image à sa taille, une courbe que son bord coupait s'anticrénelait autrement. Le
//! cadrage la borne à sa zone : seul ce qui la touche se cadre, et le fond, la grille et les
//! lueurs ne se peignent que dans la zone.
//!
//! Longtemps, une région qui touchait la bande retombait sur le rendu complet, et une région
//! qui passait sous la minimap ou un panneau **l'effaçait** : la scène neuve s'y posait sans
//! rien par-dessus (vu au pilote, voie processeur : un nœud glissé sous la minimap y laisse une
//! traînée noire jusqu'au lâcher).
//!
//! Désormais le brouillon porte la scène dans les régions, puis la chrome entière par-dessus —
//! les mêmes fonctions que le rendu complet —, puis les seules régions se recopient dans l'image. Hors des régions, le brouillon
//! porte n'importe quoi, et rien ne s'en recopie. La chrome ne coûte que ses tampons, posés
//! (0,2 ms pour la bande, 1 ms pour les panneaux en médiane) : elle ne fait pas perdre ce
//! qu'une région épargne.
//!
//! # La chrome qui change
//!
//! La chrome dépend aussi du document : la minimap montre les nœuds, un panneau leurs
//! propriétés. Un nœud glissé change la minimap **hors** des régions de la scène. Avant de
//! peindre, on sonde donc la chrome comme la voie graphique la confie à la carte
//! (`ChromeConfiee`, `confier_les_docks`) : chaque morceau tenu à jour, sa clé — neuve quand il
//! se refait — et sa place. La place d'un morceau dont la clé a changé depuis la sonde d'avant,
//! ou qui a disparu, devient une région de plus. Rien ne se compose pendant la sonde.
//!
//! Ce qui attend une décision n'a pas de cache : la sonde le peint à part (`Decision`, dont la
//! clé suit les pixels). Le liseré du passé, lui, refuse les régions tant qu'il se montre.

use super::{passe_des_panneaux, poser_la_chrome, Chrome};
use crate::app::GlucoseApp;
use crate::params::{SceneOverlay, ScreenFrame};
use crate::present::scene_gpu::Cle;
use crate::present::scene_gpu::Pose;
use crate::renderer::{Cadrage, Regard, Renderer};
use crate::salissure::Region;
use crate::ui::chrome::ChromeConfiee;
use crate::ui::decision::Part;
use crate::ui::UiState;
use glucose_core::store::Store;
use tiny_skia::Pixmap;

impl GlucoseApp {
    /// **Ce qui a changé dans la chrome** depuis l'image d'avant, sur la voie processeur. La carte
    /// graphique ne sonde pas : ce qu'elle montre, la sonde ne l'a pas vu, et l'oublie.
    pub(super) fn chrome_sondee(
        &mut self,
        par_la_carte: bool,
        fenetre: (u32, u32),
    ) -> Option<Vec<crate::salissure::Region>> {
        if par_la_carte {
            self.tampons.chrome_posee.oublier();
            return None;
        }
        self.chrome_changee(fenetre)
    }

    /// **Les régions où repeindre cette image** — la scène et la chrome réunies —, ou `None` :
    /// l'image entière.
    pub(super) fn regions_de_l_image(
        &self,
        sale: crate::salissure::Salissure,
        chrome: Option<Vec<crate::salissure::Region>>,
        fenetre: (u32, u32),
    ) -> Option<Vec<crate::salissure::Region>> {
        let regions = self
            .regions_a_repeindre(sale, self.store.viewport(), fenetre)
            .zip(chrome)
            .and_then(|(scene, chrome)| reunir(scene, chrome, fenetre));
        #[cfg(test)]
        DECIDEES.with(|d| *d.borrow_mut() = Some(regions.clone()));
        regions
    }

    /// **Les régions, plus la place de chaque morceau de chrome qui a changé** depuis l'image
    /// d'avant — ou `None`, s'il faut tout repeindre.
    #[cfg(test)]
    pub(super) fn avec_la_chrome_changee(
        &mut self,
        regions: Vec<Region>,
        fenetre: (u32, u32),
    ) -> Option<Vec<Region>> {
        let chrome = self.chrome_changee(fenetre)?;
        reunir(regions, chrome, fenetre)
    }

    /// **La place de chaque morceau de chrome qui a changé** depuis l'image d'avant, par la même
    /// liste que la scène (`sonde::Liste`, fiche 281) — `None` quand la sonde ne sait pas le
    /// dire (le liseré du passé) : elle oublie alors ce qu'elle a vu, et l'image suivante aussi
    /// se peindra en entier.
    pub(super) fn chrome_changee(&mut self, fenetre: (u32, u32)) -> Option<Vec<Region>> {
        let Some(sonde) = self.sonder_la_chrome(fenetre) else {
            self.tampons.chrome_posee.oublier();
            return None;
        };
        let liste = &mut self.tampons.chrome_posee;
        let mut changees = Vec::new();
        liste.commencer();
        for (cle, region) in sonde {
            let k = (cle, region);
            let rien = (|_: &()| true, || (k.clone(), ()));
            liste.noter(&k, region, rien, &mut |r| changees.push(r));
        }
        liste.finir(&mut |r| changees.push(r));
        Some(changees)
    }

    /// Chaque morceau de la chrome, tenu à jour, avec sa clé et sa place à l'écran.
    fn sonder_la_chrome(&mut self, (l, h): (u32, u32)) -> Option<Vec<(Cle, Region)>> {
        let pointer = self.pointeur();
        let r = &self.renderer;
        let kit = (&r.typo_ecran, &r.theme, &r.sens_des_textes);
        let ecran = ((l as f32, h as f32), pointer);
        let confiee = ChromeConfiee::de(&self.store, &mut self.ui, kit, ecran);
        let morceaux = confiee.sous_le_cadre().iter().chain(confiee.sur_le_cadre());
        // Ce qui s'efface garde ses pixels : c'est son opacité qui change, et sa place se repeint.
        let cle = |a: &crate::renderer::voies::APoser| match a.pose.opacite {
            1.0 => a.cle.clone(),
            o => Cle::from(format!("{:?}~{o}", a.cle)),
        };
        let mut poses: Vec<(Cle, Pose)> = morceaux.map(|a| (cle(a), a.pose)).collect();
        // Le mode référence et la lecture n'ont pas de panneaux (fiche 51 § 5, fiche 67).
        if !self.ui.sans_interface() {
            // Un panneau que son tampon refuse s'y dessine, comme sur la voie graphique : le
            // brouillon le recevra encore par-dessus la scène.
            let brouillon = accorde(&mut self.tampons.brouillon, (l, h))?;
            let ecran = ScreenFrame {
                width: l as f32,
                height: h as f32,
                header_h: self.ui.header_height(),
                scale: self.ui.scale_factor,
            };
            let pass = passe_des_panneaux(&self.renderer, ecran, pointer, &self.dock_cache);
            let (dock, store) = (&self.dock_manager, &self.store);
            let panneaux =
                crate::dock::confier_les_docks(&mut brouillon.as_mut(), dock, store, &pass);
            poses.extend(panneaux.into_iter().map(|a| (a.cle, a.pose)));
        }
        // Ce qui attend une décision n'a pas de cache : il se peint à part, et sa clé suit ses
        // pixels (DECISION-1). Le liseré du passé ne suit que la Time Machine, qui salit tout :
        // la sonde ne le voit pas, et refuse donc les régions tant qu'il se montre.
        if self.dock_manager.temps.regarde.is_some() {
            return None;
        }
        if self.ui.attend_une_decision(&self.store) {
            let (renderer, store, ui) = (&mut self.renderer, &self.store, &self.ui);
            let montre = renderer.image_des_barres(store, ui, ((l, h), Part::Tout));
            let decision = self.tampons.decision_sondee.peindre((l, h), montre, |vue| {
                renderer.poser_ce_qui_attend_une_decision(vue, store, ui, pointer);
            });
            poses.extend(decision.map(|a| (a.cle, a.pose)));
        }
        let place = |p: Pose| Region::couvrant((p.x, p.y, p.largeur, p.hauteur), (l, h));
        Some(
            poses
                .into_iter()
                .filter_map(|(c, p)| Some((c, place(p)?)))
                .collect(),
        )
    }
}

#[cfg(test)]
thread_local! {
    /// Ce que la dernière image a décidé : ses régions, ou `None` pour tout — ce que les
    /// épreuves exigent, pour ne pas prouver par une image complète ce qu'elles disent des régions.
    pub(crate) static DECIDEES: std::cell::RefCell<Option<Option<Vec<Region>>>> =
        const { std::cell::RefCell::new(None) };
}

/// **Les régions de la scène et celles de la chrome**, fondues — ou `None` quand le tout dépasse
/// la moitié de la fenêtre, comme pour la scène (`Salissure::regions`).
pub(super) fn reunir(
    scene: Vec<Region>,
    chrome: Vec<Region>,
    fenetre: (u32, u32),
) -> Option<Vec<Region>> {
    let toutes = crate::salissure::fondues(scene.into_iter().chain(chrome));
    let aire: u64 = toutes.iter().map(|r| r.aire()).sum();
    (aire * 2 < u64::from(fenetre.0) * u64::from(fenetre.1)).then_some(toutes)
}

/// Le brouillon, à la taille de la fenêtre.
fn accorde(brouillon: &mut Option<Pixmap>, (l, h): (u32, u32)) -> Option<&mut Pixmap> {
    if !brouillon
        .as_ref()
        .is_some_and(|b| b.width() == l && b.height() == h)
    {
        *brouillon = Pixmap::new(l, h);
    }
    brouillon.as_mut()
}

/// Repeint ces régions de `pixmap`, et rien d'autre ; `brouillon` se garde d'une image à
/// l'autre, à la taille de la fenêtre.
pub(super) fn repeindre(
    (pixmap, brouillon): (&mut Pixmap, &mut Option<Pixmap>),
    regions: &[Region],
    (renderer, store): (&mut Renderer, &Store),
    chrome: Chrome<'_>,
    (overlay, regard): (SceneOverlay<'_>, Regard),
) {
    // Les régions se mesurent ici, vides ou non : elles disent à la chronique combien l'image
    // a évité de repeindre.
    let aire: u64 = regions.iter().map(|r| r.aire()).sum();
    crate::perf::compteur("img_region", aire as f64);
    if regions.is_empty() {
        return;
    }
    // La taille est celle d'une image qui existe : le brouillon ne peut pas manquer.
    let Some(brouillon) = accorde(brouillon, (pixmap.width(), pixmap.height())) else {
        return;
    };
    let rect = |r: &Region| (r.x as f32, r.y as f32, r.largeur as f32, r.hauteur as f32);
    // Chaque région se peint, puis se met de côté dans l'image aussitôt : ce qu'une suivante
    // peint hors d'elle tombe sur le brouillon, et pourrait la recouvrir. La dernière, aucune ne
    // la suit — et une région seule, le cas d'un glisser ou d'une frappe, ne se recopie pas.
    let (avant, _) = regions.split_at(regions.len() - 1);
    for (i, region) in regions.iter().enumerate() {
        let ui = &*chrome.ui;
        scene_de_la_region(brouillon, *region, (renderer, store, ui), (overlay, regard));
        if i < avant.len() {
            crate::composition::recopier(&mut pixmap.as_mut(), brouillon, rect(region));
        }
    }
    // Celles qu'on a mises de côté reviennent au brouillon, sous la chrome.
    for r in avant {
        crate::composition::recopier(&mut brouillon.as_mut(), pixmap, rect(r));
    }
    let mut vue = brouillon.as_mut();
    let kit = (
        &renderer.typo_ecran,
        &renderer.theme,
        &renderer.sens_des_textes,
    );
    crate::ui::render_ui(&mut vue, store, chrome.ui, kit, chrome.pointer);
    poser_la_chrome(&mut vue, renderer, store, chrome);
    for r in regions {
        crate::composition::recopier(&mut pixmap.as_mut(), brouillon, rect(r));
    }
    crate::perf::stage("region");
}

/// La scène d'une région, rendue **dans le brouillon entier**, à l'origine de la fenêtre : les
/// mêmes nombres et le même découpeur que le rendu complet (🐞 54). Rendue dans une image à sa
/// taille, une courbe coupée par le bord de la région s'y anticrénelait autrement (tiny-skia
/// découpe ce qui dépasse du tampon, et sa subdivision change) — jusqu'à 12 niveaux sur les
/// contours. Le cadrage borne le travail à la zone : seul ce qui la touche se peint.
fn scene_de_la_region(
    brouillon: &mut Pixmap,
    region: Region,
    (renderer, store, ui): (&mut Renderer, &Store, &UiState),
    (overlay, regard): (SceneOverlay<'_>, Regard),
) {
    let (x0, y0) = (region.x as f32, region.y as f32);
    let zone = (
        x0,
        y0,
        x0 + region.largeur as f32,
        y0 + region.hauteur as f32,
    );
    let cadrage = Cadrage::region(zone).sous_le_regard(regard);
    let header_h = ui.header_height();
    renderer.rendre_la_region(
        &mut brouillon.as_mut(),
        store,
        ui,
        overlay,
        header_h,
        cadrage,
    );
}

#[cfg(test)]
mod couture_tests;
#[cfg(test)]
mod tests;

/// **Ce que la sonde de la scène ajoute à ce qui est sale** (fiche 281). La carte graphique ne
/// sonde pas : chaque image s'y peint entière, et ce qu'elle montre, la sonde l'oublie.
pub(super) fn sonder_la_scene(
    sale: crate::salissure::Salissure,
    (sonde, renderer): (
        &mut crate::sonde::scene::SondeDeLaScene,
        &mut crate::renderer::Renderer,
    ),
    vue: crate::sonde::scene::Vue<'_>,
    par_la_carte: bool,
) -> crate::salissure::Salissure {
    let sale = if par_la_carte {
        sonde.oublier();
        sale
    } else {
        sale.union(sonde.comparer(renderer, vue))
    };
    // Le poste des deux sondes (et de ce qui prépare l'image) : son prix doit rester loin
    // d'une repeinte (fiche 281).
    crate::perf::stage("sonde");
    sale
}
