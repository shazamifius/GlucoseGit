//! **Une page web posée** (fiche 202 ; la note 19, « les mêmes droits » : `relais-parite-19`).
//!
//! Une IA posait une page — son image, et sous elle un texte qui dit son titre et son adresse
//! (`glucose_poser_page`) ; la main, en collant la même adresse, n'avait qu'un texte nu. C'est
//! désormais **une seule loi** pour les deux, [`poser_une_page`] : ce qui diffère est d'où
//! viennent l'image et le titre — la capture et les mots de l'IA ; pour la main, ce que la page
//! déclare d'elle-même ([`crate::plateforme::sources::Apercu`]).
//!
//! # La main : le lien d'abord, la page ensuite
//!
//! `Ctrl+V` d'une adresse seule pose **tout de suite** son lien, cliquable — rien n'attend le
//! réseau, et hors ligne il reste. La page est cherchée sur un fil, le marqueur au coin du lien
//! (le chemin de « Remplacer par l'image », DEPOT-WEB-6) ; ce qu'elle rapporte prend la place
//! du lien **en un geste** : un `Ctrl+Z` rend le lien.
//!
//! # Qui contacte le site
//!
//! Celui qui colle, et lui seul : l'image se scelle dans le document, et ceux qui le partagent
//! ne contactent jamais le site. C'est l'aperçu « côté envoyeur » d'iMessage et de Signal, celui
//! que la recherche de Mysk (25/10/2020) tient pour le plus sûr après « aucun aperçu ».

use crate::app::GlucoseApp;
use crate::plateforme::moisson::Recu;
use crate::plateforme::sources::Apercu;
use crate::renderer::card::text_card_fit_height;
use crate::renderer::math::MathRenderer;
use crate::typography::Typography;
use glucose_core::geometry::Rect;
use glucose_core::store::agents::{Maison, Refus};
use glucose_core::store::zones::MARGE;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, DEFAULT_TEXT_CARD_WIDTH};

/// **Ce qu'une page dit sous son image** : son titre en gras, son adresse en lien (`Ctrl`+clic
/// l'ouvre), puis ce qu'on y a lu.
pub(crate) fn legende_d_une_page(
    titre: Option<&str>,
    adresse: &str,
    texte: Option<&str>,
) -> String {
    let domaine = adresse
        .split("://")
        .nth(1)
        .and_then(|reste| reste.split('/').next())
        .unwrap_or(adresse);
    let mut s = String::new();
    if let Some(t) = titre.filter(|t| !t.trim().is_empty()) {
        s.push_str(&format!("**{}**\n", t.trim()));
    }
    s.push_str(&format!("[{domaine}]({adresse})"));
    if let Some(t) = texte.filter(|t| !t.trim().is_empty()) {
        s.push_str("\n\n");
        s.push_str(t);
    }
    s
}

/// Une page à poser : son adresse, sa légende, son image scellée (sa clé et sa taille).
pub(crate) struct Page<'a> {
    pub adresse: &'a str,
    pub legende: String,
    pub image: Option<(String, (f64, f64))>,
}

/// **Sa mise en page** : l'image à la largeur de la légende, la marge entre elles, la légende
/// mesurée — ce qui donne sa taille avant qu'on lui cherche une place.
pub(crate) struct Mise {
    largeur: f64,
    hauteur_photo: f64,
    ecart: f64,
    hauteur_texte: f64,
}

impl Mise {
    pub(crate) fn de(
        (typographie, math): (&Typography, &MathRenderer),
        page: &Page<'_>,
        largeur: f64,
    ) -> Self {
        let hauteur_texte = text_card_fit_height(typographie, math, &page.legende, largeur);
        let (hauteur_photo, ecart) = page
            .image
            .as_ref()
            .map_or((0.0, 0.0), |(_, (w, h))| (largeur * h / w.max(1.0), MARGE));
        Self {
            largeur,
            hauteur_photo,
            ecart,
            hauteur_texte,
        }
    }

    pub(crate) fn taille(&self) -> (f64, f64) {
        let hauteur = self.hauteur_photo + self.ecart + self.hauteur_texte;
        (self.largeur, hauteur)
    }
}

/// **Pose une page en ce coin**, dans `dans` qui grandit pour elle : son image, qui garde son
/// adresse — le double-clic l'ouvre (`interactions::pick`) —, et sa légende dessous. Les
/// identifiants sont ceux de la photo et de la légende ; une page sans image n'a que la
/// seconde. Rend sa boîte.
pub(crate) fn poser_une_page(
    s: &mut Store,
    board: &str,
    (photo, legende): (&str, &str),
    (page, mise): (Page<'_>, &Mise),
    (x, y): (f64, f64),
    dans: Option<&str>,
) -> Result<Rect, Refus> {
    let (l, h) = mise.taille();
    let boite = Rect::new(x, y, l, h);
    if let Some(m) = dans {
        s.agrandir_la_membrane_pour(board, m, boite)?;
    }
    if let Some((cle, (w, h))) = page.image {
        let hp = mise.hauteur_photo;
        let mut img = BoardImage::new(photo, x + l / 2.0, y + hp / 2.0, l, hp);
        img.src = Some(cle);
        (img.original_width, img.original_height) = (w, h);
        img.source_url = Some(page.adresse.to_string());
        s.poser_une_photo_pour_un_agent(board, img, dans)?;
    }
    let y_texte = y + mise.hauteur_photo + mise.ecart;
    let mut ann = Annotation::text(legende, x, y_texte, page.legende);
    if let Annotation::Text { width, height, .. } = &mut ann {
        (*width, *height) = (Some(l), Some(mise.hauteur_texte));
    }
    s.poser_pour_un_agent(board, ann, dans)?;
    Ok(boite)
}

impl GlucoseApp {
    /// **La page d'un lien collé est venue** : elle prend sa place en un geste, à la place libre
    /// la plus proche de son coin, dans sa membrane. Rend `false` si rien n'a pu se poser — le
    /// lien reste alors, comme il était.
    pub(crate) fn remplacer_le_lien_par_sa_page(
        &mut self,
        (board, lien): (&str, &str),
        apercu: &Apercu,
        recu: Option<Recu>,
    ) -> bool {
        let Some(ann @ Annotation::Text { x, y, .. }) = self.store.project.annotation(board, lien)
        else {
            return false;
        };
        let (coin, dans) = ((*x, *y), ann.membrane_id().map(str::to_string));
        let page = Page {
            adresse: &apercu.adresse,
            legende: legende_d_une_page(
                apercu.titre.as_deref(),
                &apercu.adresse,
                apercu.description.as_deref(),
            ),
            image: recu.and_then(|r| self.sceller_une_image(r, 0).ok()),
        };
        let typo = (&self.renderer.typography, &self.renderer.math);
        let mise = Mise::de(typo, &page, DEFAULT_TEXT_CARD_WIDTH);
        let (photo, legende) = (
            self.store.generate_id("img"),
            self.store.generate_id("text"),
        );
        let pose = self.store.geste_d_agent(|s| {
            s.remove_annotations(board, &[lien]);
            let (l, h) = mise.taille();
            let maison = dans.as_deref().map_or(Maison::OuIlTombe, Maison::Dite);
            let p = s.place_libre(board, Rect::new(coin.0, coin.1, l, h), maison, &[])?;
            let ou = (p.x, p.y);
            poser_une_page(
                s,
                board,
                (&photo, &legende),
                (page, &mise),
                ou,
                dans.as_deref(),
            )
        });
        self.mark_dirty();
        pose.inspect_err(|r| crate::dire!("[page] refusée : {r}"))
            .is_ok()
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
