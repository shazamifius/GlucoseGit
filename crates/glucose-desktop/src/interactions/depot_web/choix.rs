//! **Une adresse posée, et ce qu'il en choisit** (fiche 523) — collée ou partagée, une seule loi.
//!
//! Le lien se pose tout de suite ; la page prend sa place quand elle vient, sous la forme qu'il a choisie la dernière
//! fois, et la barre paraît sous elle ([`crate::ui::choix_de_page`]). Un choix écrit par-dessus le précédent, sur les
//! mêmes nœuds : les flèches qui les touchent restent. **Tous ces pas n'en font qu'un pour `Ctrl+Z`** : coller est un
//! geste, et le lien seul est un choix, non plus une étape à défaire.
//!
//! S'il a choisi « Lien », coller ne contacte plus aucun site : la page ne se lit que s'il redemande autre chose.

use super::{LienChoisi, Voulu};
use crate::app::GlucoseApp;
use crate::interactions::clipboard::taille_posee;
use crate::interactions::page::{poser_une_page, Mise, Page};
use crate::plateforme::moisson::{lien_markdown, Moisson};
use crate::plateforme::rapatrier;
use crate::ui::choix_de_page::{boite_de, page_choisie, Choix, Lue, Mots, PagePosee, Scellee};
use glucose_core::geometry::Rect;
use glucose_core::store::agents::{Maison, Refus};
use glucose_core::store::journal::Etiquette;
use glucose_core::store::Store;
use glucose_core::types::{BoardImage, DEFAULT_TEXT_CARD_WIDTH};
use std::path::Path;

/// Le fichier du réglage : le nom du dernier choix. Absent ou illisible, l'aperçu.
const FICHIER: &str = "choix-adresse";

/// Le dernier choix, celui de la prochaine adresse.
fn retenu(reglages: &Path) -> Choix {
    let lu = (!reglages.as_os_str().is_empty())
        .then(|| std::fs::read_to_string(reglages.join(FICHIER)).ok())
        .flatten()
        .unwrap_or_default();
    (Choix::TOUS.into_iter())
        .find(|c| c.nom() == lu.trim())
        .unwrap_or(Choix::Page)
}

/// Le retient. Un dossier de réglages vide n'écrit nulle part (🐞 281).
fn retenir(reglages: &Path, choix: Choix) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(reglages)?;
    std::fs::write(reglages.join(FICHIER), choix.nom())
}

impl GlucoseApp {
    /// **`Ctrl+V` d'une adresse** : son lien là où il colle, tout de suite, et sa page dès qu'elle vient.
    pub(crate) fn coller_une_adresse(&mut self, board: &str, ou: (f64, f64), adresse: &str) {
        self.poser_une_adresse(board, (adresse, None), |app| {
            app.poser_au_large(board, ou, |app| app.place_link(board, adresse, ou))
        });
    }

    /// **Une adresse partagée**, et les mots qui l'annonçaient : la même loi, à la place libre la plus proche.
    pub(super) fn recevoir_une_adresse(
        &mut self,
        numero: Option<u64>,
        (adresse, mots): (&str, Option<Mots>),
        ou: Option<(f64, f64)>,
    ) {
        if numero.is_some_and(|n| self.oublier_un_quitte(n, false)) {
            return;
        }
        let annonce = self.ce_qu_attendait(numero);
        let endroit = annonce.unwrap_or_else(|| self.endroit(self.drop_origin(ou)));
        // Personne n'a dit où : au milieu de l'écran, la page centrée — au téléphone, son coin au centre la coupait en deux.
        let a_gauche = ou.map_or(DEFAULT_TEXT_CARD_WIDTH / 2.0, |_| 0.0);
        let texte = (mots.as_ref()).map_or_else(|| lien_markdown(adresse), |m| m.poses.clone());
        self.poser_a(&endroit, |app, board, (x, y)| {
            app.poser_une_adresse(board, (adresse, mots), |app| {
                app.poser_une_carte_au_large(board, texte, (x - a_gauche, y))
            });
        });
    }

    fn poser_une_adresse(
        &mut self,
        board: &str,
        (adresse, mots): (&str, Option<Mots>),
        poser: impl FnOnce(&mut Self) -> String,
    ) {
        let geste = rapatrier::numero_suivant();
        self.poser_ce_qui_est_ecrit();
        self.store.begin_live_edit();
        let choisis = (
            self.store.selected_image_ids.clone(),
            self.store.selected_annotation_ids.clone(),
        );
        let texte = poser(self);
        self.store.end_live_edit_etiquete(Etiquette::Depot(geste));
        // Au milieu d'une frappe, le texte qu'il écrit reste le sien, et choisi.
        self.store.clear_selection();
        if self.editing_session.is_none() {
            self.store.select_annotation(texte.clone(), false);
        } else {
            (
                self.store.selected_image_ids,
                self.store.selected_annotation_ids,
            ) = choisis;
        }
        self.ui.pages.push(PagePosee {
            board: board.to_string(),
            adresse: adresse.to_string(),
            mots,
            geste,
            photo: self.store.generate_id("img"),
            texte,
            rassemblees: None,
            lue: None,
            voulu: None,
            en_route: false,
        });
        if retenu(&self.lancement.reglages) != Choix::Lien {
            let rang = self.ui.pages.len() - 1;
            self.attendre_l_image(rang);
            self.chercher_pour_la_page(rang, Voulu::Page);
        }
        self.sonder();
    }

    /// **Il choisit** : le choix se retient pour la prochaine adresse, et se pose — tout de suite si l'on a de quoi,
    /// sinon quand ce qui manque sera venu.
    pub(crate) fn choisir_pour_la_page(&mut self, rang: usize, choix: Choix) {
        if let Err(e) = retenir(&self.lancement.reglages, choix) {
            crate::dire_erreur!("[Glucose] le choix d'une adresse n'a pas pu être retenu : {e}");
        }
        // Choisir finit la frappe : ce qui est écrit dans la page se garde, et rien ne s'y pose plus.
        self.commit_editing();
        if choix == Choix::Lien {
            let texte = self.ui.pages[rang].texte.clone();
            self.ne_plus_attendre(&texte);
        }
        let page = &mut self.ui.pages[rang];
        page.voulu = Some(choix);
        match (choix, &page.lue) {
            (Choix::Page, None) => self.chercher_pour_la_page(rang, Voulu::Page),
            (Choix::Toutes, Some(l)) if l.toutes.is_empty() => {
                self.chercher_pour_la_page(rang, Voulu::Toutes);
            }
            _ => {
                self.poser_le_choix(rang, choix);
            }
        }
        self.sonder();
    }

    /// Ce qui manque part se chercher, une fois à la fois.
    pub(super) fn chercher_pour_la_page(&mut self, rang: usize, voulu: Voulu) {
        let page = &self.ui.pages[rang];
        let boite = (page.etat(&self.store))
            .and_then(|(_, noeuds)| boite_de(&self.store, &page.board, &noeuds));
        let (Some(boite), false) = (boite, page.en_route) else {
            return;
        };
        let lien = LienChoisi {
            board: page.board.clone(),
            id: page.texte.clone(),
            adresse: page.adresse.clone(),
            boite,
        };
        let photos = match (voulu, &page.lue) {
            (Voulu::Toutes, Some(l)) => l.apercu.photos.clone(),
            _ => Vec::new(),
        };
        self.ui.pages[rang].en_route = true;
        self.chercher_pour_le_lien(lien, photos, voulu);
    }

    /// **Ce qu'une recherche rapporte à une adresse posée.** Rend `false` si ce n'en est pas une, ou si l'adresse s'est
    /// révélée être autre chose qu'une page — une image, un tableau de Pinterest : l'appelant la remplace.
    pub(super) fn livrer_a_la_page(
        &mut self,
        (board, texte): (&str, &str),
        voulu: Voulu,
        moisson: &Moisson,
    ) -> bool {
        let sienne = |p: &PagePosee| p.board == board && p.texte == texte;
        let Some(rang) = self.ui.pages.iter().position(sienne) else {
            return false;
        };
        self.ui.pages[rang].en_route = false;
        if self.ui.pages[rang].etat(&self.store).is_none() {
            return true;
        }
        if voulu == Voulu::Toutes {
            self.recevoir_toutes_les_photos(rang, moisson);
            return true;
        }
        let Some(apercu) = moisson.page.clone() else {
            if !moisson.recus.is_empty() {
                self.ne_plus_attendre(texte);
                return false;
            }
            let raison = moisson.echec.as_deref().unwrap_or("rien n'est venu");
            self.dire_l_image_qui_manque(rang, raison);
            return true;
        };
        let manque = moisson.echec.clone();
        let recu = moisson.recus.first().cloned();
        let image = recu.and_then(|r| self.sceller_une_image(r, 0).ok());
        self.relire_la_page_posee(rang);
        let page = &mut self.ui.pages[rang];
        page.lue = Some(Lue {
            apercu,
            image,
            toutes: Vec::new(),
        });
        let voulu =
            (page.voulu).unwrap_or_else(|| page.d_origine(retenu(&self.lancement.reglages)));
        let voulu = Some(voulu).filter(|c| page.possible(*c));
        match voulu.unwrap_or(Choix::Page) {
            Choix::Toutes => {
                if self.poser_le_choix(rang, Choix::Page) {
                    self.chercher_pour_la_page(rang, Voulu::Toutes);
                }
            }
            choix => {
                self.poser_le_choix(rang, choix);
            }
        }
        match manque {
            Some(raison) => self.dire_l_image_qui_manque(rang, &raison),
            None => self.ne_plus_attendre(texte),
        }
        true
    }

    /// **Rien n'est venu, ou pas l'image** : elle se redemandera (🐞 545). Cela se dit la première fois, et quand on y renonce.
    fn dire_l_image_qui_manque(&mut self, rang: usize, raison: &str) {
        match self.attendre_encore(rang) {
            Some(1) => self.dire_le_depot(format!(
                "Pas encore venue ({raison}) : Glucose la redemandera"
            )),
            Some(_) => {}
            None => self.dire_le_depot(format!("Page introuvable ({raison}) : le lien reste")),
        }
    }

    /// **Une page déjà posée revient, mieux lue** : ce qu'elle dit de son texte a pu changer (un compte de « j'aime »), et ce
    /// texte est toujours le sien. C'est lui qu'elle remplace, comme elle remplace un lien.
    fn relire_la_page_posee(&mut self, rang: usize) {
        let page = &self.ui.pages[rang];
        let photo = self.store.image(&page.board, &page.photo).is_some();
        if page.lue.is_none() || photo {
            return;
        }
        if let Some(poses) = self.texte_pose(&page.board, &page.texte) {
            let page = &mut self.ui.pages[rang];
            let seuls = page.mots.take().map(|m| m.seuls).unwrap_or_default();
            page.mots = Some(Mots { poses, seuls });
            page.lue = None;
        }
    }

    /// Toutes les photos sont là. Il a pu changer d'avis pendant ce temps : elles restent à portée.
    fn recevoir_toutes_les_photos(&mut self, rang: usize, moisson: &Moisson) {
        let toutes: Vec<Scellee> = (moisson.recus.iter().cloned().enumerate())
            .filter_map(|(i, r)| self.sceller_une_image(r, i).ok())
            .collect();
        let voulu = self.ui.pages[rang].voulu;
        let Some(lue) = &mut self.ui.pages[rang].lue else {
            return;
        };
        if toutes.len() < 2 {
            match &moisson.echec {
                Some(raison) => self.dire_le_depot(format!("Photos introuvables ({raison})")),
                None => {
                    lue.apercu.photos.clear();
                    self.dire_le_depot("Cette page n'a pas d'autre photo".to_string());
                }
            }
            return;
        }
        let n = toutes.len();
        lue.toutes = toutes;
        if voulu.is_none_or(|v| v == Choix::Toutes) && self.poser_le_choix(rang, Choix::Toutes) {
            let manquent = match moisson.illisibles {
                0 => String::new(),
                m => format!(", {}", glucose_core::compter::compte(m, "introuvable")),
            };
            self.dire_le_depot(format!("{n} photos posées{manquent}"));
        }
    }

    /// **Il écrit dans l'un de ces nœuds** : le remplacer lui prendrait le texte sous les doigts.
    pub(super) fn on_ecrit_dans(&self, noeuds: &[&str]) -> bool {
        (self.editing_session.as_ref()).is_some_and(|s| noeuds.contains(&s.ann_id.as_str()))
    }

    /// **Pose ce choix à la place de ce qui est posé**, dans le même geste pour `Ctrl+Z`. Rend `false` si rien ne se
    /// pose : la page n'est plus là, ou il y écrit — ce qui est venu reste alors à portée de la barre.
    fn poser_le_choix(&mut self, rang: usize, choix: Choix) -> bool {
        let page = self.ui.pages[rang].clone();
        let Some((pose, noeuds)) = page.etat(&self.store) else {
            return false;
        };
        if self.on_ecrit_dans(&noeuds.iter().map(String::as_str).collect::<Vec<_>>()) {
            return false;
        }
        if pose == choix {
            return true;
        }
        let suivie = page_choisie(&self.store, std::slice::from_ref(&page)).is_some();
        let selection = (
            self.store.selected_image_ids.clone(),
            self.store.selected_annotation_ids.clone(),
        );
        let ecrit = match choix {
            Choix::Page => page.legende(),
            Choix::Lien => Some(page.lien()),
            Choix::Photo | Choix::Toutes => page.mots_ecrits(),
        };
        let proportion = self.proportion_de_l_ecran();
        self.store.begin_live_edit();
        let kit = (&self.renderer.typography, &self.renderer.math);
        let ecriture = Ecriture {
            page: &page,
            noeuds: &noeuds,
            ecrit,
            proportion,
        };
        let fait = ecriture.ecrire(&mut self.store, kit, choix);
        let (neufs, membrane) = match fait {
            Ok(neufs) => neufs,
            Err(refus) => {
                self.store.cancel_live_edit();
                crate::dire_erreur!("[Glucose] page : ce choix ne se pose pas : {refus}");
                self.dire_le_depot("Ce choix ne se pose pas ici : rien n'a changé".to_string());
                return false;
            }
        };
        self.store
            .end_live_edit_etiquete(Etiquette::Depot(page.geste));
        self.store.clear_selection();
        if suivie {
            let a_choisir = membrane.as_ref().map_or(&neufs[..], std::slice::from_ref);
            for id in a_choisir {
                match self.store.image(&page.board, id).is_some() {
                    true => self.store.select_image(id.clone(), true),
                    false => self.store.select_annotation(id.clone(), true),
                }
            }
        } else {
            self.store.selected_image_ids = selection.0;
            self.store.selected_annotation_ids = selection.1;
        }
        if let Some(m) = membrane {
            // Elle a pris la place libre, peut-être hors de l'écran : la vue y va, comme pour un tableau de Pinterest.
            if suivie {
                self.voler_vers_le_noeud(&m);
            }
            self.ui.pages[rang].rassemblees = Some((m, neufs));
        }
        self.sonder();
        true
    }

    /// Le clic sur la barre du choix.
    pub(crate) fn click_choix_de_page(
        &mut self,
        pointer: crate::params::Pointer,
        screen: crate::params::ScreenFrame,
    ) -> bool {
        use crate::ui::choix_de_page::{clic, placer};
        if self.ui.ancrage.is_some() {
            return false;
        }
        let ecran = (screen.width, screen.height);
        let barre = placer(&self.store, &self.ui, &self.renderer.typography, ecran);
        let Some((rang, touche)) = barre.and_then(|b| clic(&b, (pointer.x, pointer.y))) else {
            return false;
        };
        if let Some(choix) = touche {
            self.choisir_pour_la_page(rang, choix);
        }
        true
    }
}

/// Ce qu'il faut pour écrire un choix dans le document.
struct Ecriture<'a> {
    page: &'a PagePosee,
    /// Ce qui est posé, et que le choix remplace.
    noeuds: &'a [String],
    /// Le texte du choix, s'il en a un.
    ecrit: Option<String>,
    proportion: f64,
}

type Kit<'a> = (
    &'a crate::typography::Typography,
    &'a crate::renderer::math::MathRenderer,
);

/// Où écrire : le coin de ce qui était posé, et sa membrane.
#[derive(Clone, Copy)]
struct Ou<'a> {
    coin: (f64, f64),
    dans: Option<&'a str>,
}

/// Les nœuds d'un choix, et la membrane de toutes les photos.
type Ecrits = (Vec<String>, Option<String>);

impl Ecriture<'_> {
    /// **Écrit ce choix**, dans le geste ouvert. Rend ses nœuds, et la membrane de toutes les photos.
    fn ecrire(self, s: &mut Store, kit: Kit<'_>, choix: Choix) -> Result<Ecrits, Refus> {
        let (page, board) = (self.page, self.page.board.as_str());
        let premier = self.noeuds.first().map(String::as_str).unwrap_or_default();
        let boite = boite_de(s, board, self.noeuds)
            .ok_or_else(|| Refus::NoeudInconnu(premier.to_string()))?;
        let dans = membrane_de(s, board, premier);
        let ou = Ou {
            coin: (boite.left, boite.top),
            dans: dans.as_deref(),
        };
        if let (Choix::Toutes, Some(lue)) = (choix, &page.lue) {
            return self.rassembler_les_photos(s, kit, (lue, ou));
        }
        let image = (page.lue.as_ref())
            .filter(|_| choix != Choix::Lien)
            .and_then(|l| l.image.clone());
        let photo = image.is_some().then(|| page.photo.clone());
        let texte = self.ecrit.is_some().then(|| page.texte.clone());
        let neufs: Vec<String> = photo.into_iter().chain(texte).collect();
        self.retirer_le_reste(s, &neufs);
        match (image, &self.ecrit) {
            (Some(i), None) => {
                self.poser_la_photo(s, photo_de(page, &page.photo, i, ou.coin), ou)?
            }
            (image, _) => self.poser_l_apercu(s, kit, (image, choix), ou)?,
        }
        Ok((neufs, None))
    }

    /// **Toutes les photos**, dans une membrane au nom de la page.
    fn rassembler_les_photos(
        &self,
        s: &mut Store,
        kit: Kit<'_>,
        (lue, ou): (&Lue, Ou<'_>),
    ) -> Result<Ecrits, Refus> {
        let (page, board) = (self.page, self.page.board.as_str());
        let photos: Vec<BoardImage> = (lue.toutes.iter())
            .map(|p| photo_de(page, &s.generate_id("img"), p.clone(), ou.coin))
            .collect();
        let texte = self.ecrit.is_some().then(|| page.texte.clone());
        let neufs: Vec<String> = (photos.iter().map(|p| p.id.clone())).chain(texte).collect();
        self.retirer_le_reste(s, &neufs);
        for photo in photos {
            // Leur coin est celui du dedans de cette membrane, comme pour une photo seule (🐞 341).
            s.poser_une_photo_pour_un_agent(board, photo, ou.dans)?;
        }
        if let Some(t) = &self.ecrit {
            let ((x, y), id) = (ou.coin, page.texte.clone());
            let carte = crate::interactions::tools::text_card(kit.0, kit.1, id, x, y, t);
            s.poser_pour_un_agent(board, carte, ou.dans)?;
        }
        let titre = lue.apercu.titre.as_ref().unwrap_or(&page.adresse);
        let membrane = s
            .rassembler(board, &neufs, titre, self.proportion)
            .ok_or_else(|| Refus::NoeudInconnu(page.adresse.clone()))?;
        // Ce qui tenait la page tient ses photos ensemble, pas la première d'entre elles.
        s.rebrancher_les_fleches(board, &neufs[..1], &membrane);
        Ok((neufs, Some(membrane)))
    }

    /// La place libre la plus proche de son coin, ses propres nœuds ne comptant pas.
    fn place(&self, s: &Store, (l, h): (f64, f64), ou: Ou<'_>) -> Result<(f64, f64), Refus> {
        let siens = [self.page.photo.as_str(), self.page.texte.as_str()];
        let maison = ou.dans.map_or(Maison::OuIlTombe, Maison::Dite);
        let voulue = Rect::new(ou.coin.0, ou.coin.1, l, h);
        let place = s.place_libre(&self.page.board, voulue, maison, &siens)?;
        Ok((place.x, place.y))
    }

    fn poser_la_photo(
        &self,
        s: &mut Store,
        mut photo: BoardImage,
        ou: Ou<'_>,
    ) -> Result<(), Refus> {
        let board = self.page.board.as_str();
        let (x, y) = self.place(s, (photo.width, photo.height), ou)?;
        photo.x += x - ou.coin.0;
        photo.y += y - ou.coin.1;
        if let Some(m) = ou.dans {
            s.agrandir_la_membrane_pour(board, m, photo.rect())?;
        }
        s.poser_une_photo_pour_un_agent(board, photo, ou.dans)
    }

    /// Un texte, et sa photo au-dessus s'il y en a une.
    fn poser_l_apercu(
        &self,
        s: &mut Store,
        kit: Kit<'_>,
        (image, choix): (Option<Scellee>, Choix),
        ou: Ou<'_>,
    ) -> Result<(), Refus> {
        let page = self.page;
        // Une photo seule garde sa taille, même avec les mots qui l'annonçaient dessous.
        let sienne = (image.as_ref()).filter(|_| choix == Choix::Photo);
        let largeur = sienne.map_or(DEFAULT_TEXT_CARD_WIDTH, |(_, taille)| {
            taille_posee(*taille).0.max(DEFAULT_TEXT_CARD_WIDTH)
        });
        let en_page = Page {
            adresse: &page.adresse,
            legende: self.ecrit.clone().unwrap_or_default(),
            image,
        };
        let mise = Mise::de(kit, &en_page, largeur);
        let coin = self.place(s, mise.taille(), ou)?;
        let ids = (page.photo.as_str(), page.texte.as_str());
        poser_une_page(s, &page.board, ids, (en_page, &mise), coin, ou.dans).map(|_| ())
    }

    /// **Ce qui n'est pas du nouveau choix s'en va** ; ses flèches passent au premier nœud qui vient.
    fn retirer_le_reste(&self, s: &mut Store, neufs: &[String]) {
        let board = self.page.board.as_str();
        let partent: Vec<String> = (self.noeuds.iter())
            .filter(|n| !neufs.contains(n))
            .cloned()
            .collect();
        if let Some(premier) = neufs.first() {
            s.rebrancher_les_fleches(board, &partent, premier);
        }
        let (images, textes): (Vec<&str>, Vec<&str>) = (partent.iter())
            .map(String::as_str)
            .partition(|n| s.image(board, n).is_some());
        s.remove_images(board, &images);
        s.remove_annotations(board, &textes);
    }
}

/// Une photo de cette page, à son coin, qui garde son adresse.
fn photo_de(page: &PagePosee, id: &str, (cle, taille): Scellee, (x, y): (f64, f64)) -> BoardImage {
    let (l, h) = taille_posee(taille);
    let mut img = BoardImage::new(id, x + l / 2.0, y + h / 2.0, l, h);
    img.src = Some(cle);
    (img.original_width, img.original_height) = taille;
    img.source_url = Some(page.adresse.clone());
    img
}

fn membrane_de(s: &Store, board: &str, id: &str) -> Option<String> {
    match s.image(board, id) {
        Some(i) => i.membrane_id.clone(),
        None => (s.project.annotation(board, id)?.membrane_id()).map(str::to_string),
    }
}

#[cfg(test)]
mod tests;
