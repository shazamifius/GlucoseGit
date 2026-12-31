//! **Ce qu'une adresse posée peut être** (fiche 523) : l'aperçu de sa page, sa photo, toutes ses photos, ou son lien.
//!
//! La page se pose tout de suite, et cette barre paraît sous elle tant qu'elle est choisie : rien n'attend une réponse,
//! et le choix se change après coup.
//!
//! **Ce qui est posé se lit dans le document**, jamais dans une mémoire à côté ([`PagePosee::etat`]) : un `Ctrl+Z`, un
//! nœud effacé, une légende récrite se voient d'eux-mêmes. Ses mots ne se remplacent pas : un texte qu'il a changé
//! retire la barre.
//!
//! La mise en page est une fonction pure : le dessin et le clic lisent la même liste (loi L4).

use super::action_bar::{bouton, dans, pastille, BTN_PAD_X, BTN_PAD_Y, FONT, GAP, PAD_X, PAD_Y};
use super::UiState;
use crate::interactions::page::legende_d_une_page;
use crate::plateforme::moisson::lien_markdown;
use crate::plateforme::sources::Apercu;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use tiny_skia::PixmapMut;

/// Ce qu'une adresse pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choix {
    Page,
    Photo,
    Toutes,
    Lien,
}

impl Choix {
    pub const TOUS: [Self; 4] = [Self::Page, Self::Photo, Self::Toutes, Self::Lien];

    /// Ce que dit son bouton.
    pub fn mot(self) -> &'static str {
        match self {
            Self::Page => "Aperçu",
            Self::Photo => "Photo",
            Self::Toutes => "Toutes les photos",
            Self::Lien => "Lien",
        }
    }

    /// Son nom dans le fichier du réglage.
    pub fn nom(self) -> &'static str {
        match self {
            Self::Page => "apercu",
            Self::Photo => "photo",
            Self::Toutes => "toutes",
            Self::Lien => "lien",
        }
    }
}

/// Une image confiée au document : sa clé, sa taille.
pub type Scellee = (String, (f64, f64));

/// Ce qu'on a lu de la page.
#[derive(Debug, Clone, PartialEq)]
pub struct Lue {
    pub apercu: Apercu,
    pub image: Option<Scellee>,
    /// Vide tant qu'il ne les a pas demandées.
    pub toutes: Vec<Scellee>,
}

/// **Des mots partagés avec l'adresse** : tels qu'ils se posent, et sans l'adresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mots {
    pub poses: String,
    pub seuls: String,
}

/// **Une adresse posée**, et ce qu'on en sait.
#[derive(Debug, Clone, PartialEq)]
pub struct PagePosee {
    pub board: String,
    pub adresse: String,
    pub mots: Option<Mots>,
    /// Le numéro de son geste : tous ses pas se défont d'un seul `Ctrl+Z`.
    pub geste: u64,
    /// L'identifiant de sa photo et de son texte, les mêmes d'un choix à l'autre : une flèche qui les touche les suit.
    pub photo: String,
    pub texte: String,
    /// La membrane de toutes ses photos, et ce qu'elle porte.
    pub rassemblees: Option<(String, Vec<String>)>,
    pub lue: Option<Lue>,
    /// Ce qu'il a demandé, et qui n'est pas encore venu.
    pub voulu: Option<Choix>,
    pub en_route: bool,
}

impl PagePosee {
    /// Le texte du nœud quand il n'est que le lien.
    pub fn lien(&self) -> String {
        let mots = self.mots.as_ref().map(|m| m.poses.clone());
        mots.unwrap_or_else(|| lien_markdown(&self.adresse))
    }

    /// **Une épingle partagée** : l'application de Pinterest y met toujours les mêmes mots, que personne n'a écrits. Sa demande du
    /// 31/12 : *« supprime les textes »*.
    fn est_une_epingle(&self) -> bool {
        crate::plateforme::sources::est_chez_pinterest(&self.adresse)
    }

    /// Ce que cette page devient quand il n'a rien choisi pour elle : une épingle dont l'image est là n'est que son image.
    pub fn d_origine(&self, retenu: Choix) -> Choix {
        let image = self.lue.as_ref().is_some_and(|l| l.image.is_some());
        match retenu {
            Choix::Page if image && self.est_une_epingle() => Choix::Photo,
            autre => autre,
        }
    }

    /// **Les mots qui restent sous sa photo** : ceux que quelqu'un a écrits.
    pub fn mots_ecrits(&self) -> Option<String> {
        // L'application de Pinterest joint une phrase courte à elle, que son épingle termine : « Take a look! ».
        let de_pinterest = |mots: &str| {
            mots.trim_end().ends_with('\u{1F4CC}') && mots.split_whitespace().count() <= 6
        };
        let de_personne = |m: &&Mots| {
            !(self.est_une_epingle() && (m.seuls.is_empty() || de_pinterest(&m.seuls)))
        };
        Some(self.mots.as_ref().filter(de_personne)?.poses.clone())
    }

    /// La légende de l'aperçu ; les mots partagés avec elle y entrent, sauf s'ils sont son titre, ou un morceau de lui.
    /// Des mots qui en disent plus que le titre se gardent entiers : quelqu'un les a écrits.
    pub fn legende(&self) -> Option<String> {
        let a = &self.lue.as_ref()?.apercu;
        let titre = a.titre.as_deref().unwrap_or_default().to_lowercase();
        let mots = self
            .mots
            .as_ref()
            .map(|m| m.seuls.as_str())
            .filter(|m| !titre.contains(&m.to_lowercase()));
        let texte: Vec<&str> = mots.into_iter().chain(a.description.as_deref()).collect();
        let texte = texte.join("\n\n");
        Some(legende_d_une_page(
            a.titre.as_deref(),
            &a.adresse,
            Some(&texte),
        ))
    }

    /// **Un choix impossible ne se montre pas** : une page qui n'est pas lue n'offre qu'elle et son lien ; sans image,
    /// pas de photo ; « toutes » demande qu'elle en montre deux.
    pub fn possible(&self, choix: Choix) -> bool {
        match (choix, &self.lue) {
            (Choix::Page | Choix::Lien, _) => true,
            (_, None) => false,
            (Choix::Photo, Some(l)) => l.image.is_some(),
            (Choix::Toutes, Some(l)) => l.apercu.photos.len() > 1,
        }
    }

    /// **Ce qui en est posé maintenant**, et ses nœuds — ou rien, s'il l'a retirée ou y a écrit.
    pub fn etat(&self, store: &Store) -> Option<(Choix, Vec<String>)> {
        let b = &self.board;
        if let Some((membrane, dedans)) = &self.rassemblees {
            if store.project.annotation(b, membrane).is_some() {
                let entiere = dedans.iter().all(|n| {
                    store.image(b, n).is_some() || store.project.annotation(b, n).is_some()
                });
                let noeuds = || std::iter::once(membrane).chain(dedans).cloned().collect();
                return entiere.then(|| (Choix::Toutes, noeuds()));
            }
        }
        let texte = match store.project.annotation(b, &self.texte) {
            Some(Annotation::Text { text, .. }) => Some(text.as_str()),
            _ => None,
        };
        let (photo, ecrit) = (vec![self.photo.clone()], vec![self.texte.clone()]);
        let deux = || [photo.clone(), ecrit.clone()].concat();
        let legende = self.legende();
        match (store.image(b, &self.photo).is_some(), texte) {
            (true, None) => Some((Choix::Photo, photo)),
            (true, t) if t == legende.as_deref() => Some((Choix::Page, deux())),
            (true, t) if t == self.mots.as_ref().map(|m| m.poses.as_str()) => {
                Some((Choix::Photo, deux()))
            }
            (false, Some(t)) if t == self.lien() => Some((Choix::Lien, ecrit)),
            (false, t) if t.is_some() && t == legende.as_deref() => Some((Choix::Page, ecrit)),
            _ => None,
        }
    }
}

/// **La page choisie** : la sélection n'est faite que de ses nœuds. Rend son rang, ce qui en est posé, ses nœuds.
pub fn page_choisie(store: &Store, pages: &[PagePosee]) -> Option<(usize, Choix, Vec<String>)> {
    let combien = store.compte_de_la_selection();
    if combien == 0 || !store.selected_folder_ids.is_empty() {
        return None;
    }
    let ici = &store.project.active_board_id;
    pages.iter().enumerate().rev().find_map(|(rang, page)| {
        let (choix, noeuds) = (page.board == *ici).then(|| page.etat(store)).flatten()?;
        let choisis = store
            .selected_image_ids
            .iter()
            .chain(&store.selected_annotation_ids);
        let siens = combien <= noeuds.len() && choisis.into_iter().all(|i| noeuds.contains(i));
        siens.then_some((rang, choix, noeuds))
    })
}

/// La boîte qui contient ces nœuds.
pub fn boite_de(store: &Store, board: &str, noeuds: &[String]) -> Option<Rect> {
    (noeuds.iter())
        .filter_map(|n| store.boite_d_un_noeud(board, n).ok())
        .reduce(|a, b| {
            let (x, y) = (a.left.min(b.left), a.top.min(b.top));
            let (d, f) = (a.right().max(b.right()), a.bottom().max(b.bottom()));
            Rect::new(x, y, d - x, f - y)
        })
}

type Boite = (f32, f32, f32, f32);

/// La barre, une fois placée.
#[derive(Debug, Clone, PartialEq)]
pub struct Barre {
    pub rang: usize,
    pub rect: Boite,
    /// Chaque bouton : sa boîte, son choix, et si c'est celui qui est posé.
    pub boutons: Vec<(Boite, Choix, bool)>,
}

/// **Place la barre** sous la page choisie, centrée sur elle ; ramenée dans l'écran, au-dessus des barres de la
/// sélection. Rien si la page est hors de vue, ni sous le clavier du
/// téléphone ([`super::visible`]).
pub fn placer(store: &Store, ui: &UiState, typo: &Typography, (w, h): (f32, f32)) -> Option<Barre> {
    let (rang, pose, noeuds) = page_choisie(store, &ui.pages)?;
    let vue = store.active_board()?.viewport;
    let monde = boite_de(store, &ui.pages[rang].board, &noeuds)?;
    let (x0, y0) = vue.vers_l_ecran((monde.left, monde.top));
    let (x1, y1) = vue.vers_l_ecran((monde.right(), monde.bottom()));
    let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    let (visible, haut) = (ui.ecran_visible((w, h)), ui.header_height());
    if visible.clavier || x1 < 0.0 || y1 < haut || x0 > visible.w || y0 > visible.h {
        return None;
    }
    let s = ui.scale();
    let ecart = super::bas::AU_DESSUS * s;
    let choix: Vec<Choix> = (Choix::TOUS.into_iter())
        .filter(|c| ui.pages[rang].possible(*c))
        .collect();
    let cote = (FONT + BTN_PAD_Y * 2.0) * s;
    let largeur_de =
        |c: &Choix| typo.measure_text(c.mot(), FONT * s, Face::Regular).0 + BTN_PAD_X * s * 2.0;
    let elements: Vec<(f32, f32)> = choix.iter().map(|c| (GAP * s, largeur_de(c))).collect();
    let interieur = super::bas::largeur_utile(visible, s) - PAD_X * s * 2.0;
    let (places, plus_longue) = super::bas::ranger(&elements, interieur);
    let rangees = places.last().map_or(1, |&(r, _)| r + 1) as f32;
    let largeur = plus_longue + PAD_X * s * 2.0;
    let hauteur = rangees * (cote + GAP * s) - GAP * s + PAD_Y * s * 2.0;
    let sol = super::couleurs::sommet_des_barres(store, typo, (visible, ui.scale_factor))
        .unwrap_or(visible.h);
    let x = ((x0 + x1 - largeur) / 2.0)
        .min(visible.w - largeur - ecart)
        .max(ecart);
    let y = (y1 + ecart).min(sol - ecart - hauteur).max(haut + ecart);
    let boutons = (choix.into_iter().zip(places))
        .map(|(c, (rangee, dx))| {
            let ou = (
                x + PAD_X * s + dx,
                y + PAD_Y * s + rangee as f32 * (cote + GAP * s),
            );
            ((ou.0, ou.1, largeur_de(&c), cote), c, c == pose)
        })
        .collect();
    Some(Barre {
        rang,
        rect: (x, y, largeur, hauteur),
        boutons,
    })
}

/// **Un clic sur elle** : `None` à côté ; sinon la page, et le choix si c'est un bouton. Elle prend tout ce qui tombe
/// sur elle, comme ses voisines : filer au canevas désélectionnerait la page.
pub fn clic(barre: &Barre, (px, py): (f32, f32)) -> Option<(usize, Option<Choix>)> {
    dans(barre.rect, px, py).then(|| {
        let touche = barre.boutons.iter().find(|(r, ..)| dans(*r, px, py));
        (barre.rang, touche.map(|&(_, c, _)| c))
    })
}

/// La dessine, placée.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    barre: &Barre,
    (typo, theme): (&Typography, &Theme),
    scale: f32,
) {
    let s = crate::theme::clamp_ui_scale(scale);
    pastille(pixmap, barre.rect, s, theme);
    for (rect, choix, pose) in &barre.boutons {
        bouton(pixmap, *rect, (s, *pose), theme);
        let color = match pose {
            true => theme.text_accent,
            false => theme.text_secondary,
        };
        let style = TextStyle {
            size: FONT * s,
            color,
            face: Face::Regular,
        };
        let (x, y) = (rect.0 + BTN_PAD_X * s, rect.1 + (rect.3 - FONT * s) / 2.0);
        typo.draw_text(pixmap, choix.mot(), x, y, style);
    }
}
