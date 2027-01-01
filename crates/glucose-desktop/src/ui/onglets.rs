//! **Les onglets** : leur mise en page, et ce qu'on est en train d'y faire (BOARDS-1).
//!
//! Un onglet est un tableau racine — le contenu d'un dossier n'en est pas un
//! ([`glucose_core::store::Store::onglets`]). On le choisit d'un clic, on le renomme d'un
//! double-clic, on le range en le glissant, on le supprime par sa croix ; le clic droit ouvre
//! le même menu. C'est ce que faisait `BoardTabs.tsx` dans Glucose Tauri, et ce que font les
//! pages de tldraw ou les feuilles d'un classeur.
//!
//! La géométrie ne se calcule qu'ici (loi L4) : le dessin ([`super::bande`]) et le clic
//! ([`super::handle_ui_click`]) lisent la même liste.

use super::ligne_de_mise_a_jour::Place;
use super::neuve::coins;
use super::{UiState, TABS_HEIGHT};
use crate::interactions::text_entry::TextEntry;
use crate::typography::{Face, Typography};
use glucose_core::store::Store;
use std::hash::{Hash, Hasher};

/// Le corps du nom d'un onglet, en points.
pub(super) const CORPS: f32 = 12.0;
/// La marge de part et d'autre du nom, en points.
const MARGE: f32 = 14.0;
/// L'espace entre deux onglets, en points.
const ESPACE: f32 = 4.0;
/// La croix d'un onglet et l'écart qui la sépare du nom — ceux de Glucose Tauri (14 et 6).
const CROIX: f32 = 14.0;
const ECART: f32 = 6.0;
/// Où la rangée commence, et la place du « + » qui la finit, en points.
const DEBUT: f32 = 8.0;
const PLUS: f32 = 30.0;
/// La largeur du champ de renommage — celle de Glucose Tauri (`width: 100`).
pub(super) const CHAMP: f32 = 100.0;

/// Ce qu'on est en train de faire aux onglets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EtatDesOnglets {
    /// L'onglet qu'on renomme, et ce qu'on y tape.
    pub renomme: Option<(String, TextEntry)>,
    /// L'onglet que la souris tient.
    pub tenu: Option<OngletTenu>,
    /// Le menu ouvert depuis la rangée : celui d'un onglet, ou la liste de tous.
    pub menu: Option<MenuDesOnglets>,
}

/// Ce qu'on veut faire en partageant : écrire à plusieurs, montrer, ou retrouver son document sur un autre de ses appareils.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invitation {
    Ecrire,
    Montrer,
    MonAppareil,
}

/// **Le menu ouvert depuis la rangée des onglets.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuDesOnglets {
    /// Le menu d'un onglet, ouvert sur lui (clic droit, ou deux touchers).
    Sur(String),
    /// La liste de tous les onglets, ouverte par « … N » : ceux que la rangée n'a pas la
    /// place de montrer s'y atteignent.
    Liste,
    /// Le menu du nom du document (fiche 708), avec le tableau ouvert.
    Document(String),
    /// Le panneau de ses tableaux, avec celui qui est ouvert.
    Tableaux(String),
    /// Le panneau « Partager », et l'étape d'avant un code.
    Partager,
    Inviter(Invitation),
    /// Le menu d'un champ qu'on tient au doigt : « Coller » (🐞 445).
    Champ,
}

impl MenuDesOnglets {
    /// L'onglet sur lequel le menu s'est ouvert, s'il y en a un.
    pub fn onglet(&self) -> Option<&str> {
        match self {
            Self::Sur(id) | Self::Document(id) | Self::Tableaux(id) => Some(id),
            Self::Liste | Self::Champ => None,
            Self::Partager | Self::Inviter(_) => None,
        }
    }
}

/// Un onglet pris à la souris : s'il a bougé au-delà d'un tremblement, il glisse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OngletTenu {
    pub id: String,
    /// Où le bouton s'est enfoncé, en pixels.
    pub depuis: (i64, i64),
    pub glisse: bool,
}

/// Ce qu'est un bouton de la rangée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bouton {
    /// Un onglet : un tableau racine.
    Onglet,
    /// « … N » : les N onglets que la rangée n'a pas la place de montrer ; il ouvre la liste de
    /// tous. Il n'existe que s'il en cache.
    Caches(usize),
    /// « + » : un board de plus.
    Plus,
}

/// Un onglet, « … N » ou le bouton « + », une fois posé.
#[derive(Debug, Clone, PartialEq)]
pub struct TabButtonLayout {
    pub board_id: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub is_active: bool,
    pub bouton: Bouton,
    /// La croix qui supprime l'onglet : `(x, y, côté)`. Absente quand il ne reste qu'un
    /// onglet — le dernier ne se supprime pas — et pendant qu'on le renomme.
    pub fermer: Option<(f32, f32, f32)>,
}

/// Ce qu'un point de la barre d'onglets désigne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CibleOnglet {
    Onglet(String),
    Fermer(String),
    Liste,
    Plus,
}

/// **Pose les onglets**, puis « … N » s'il en cache, puis le bouton « + », dans une fenêtre
/// large de `largeur` pixels.
///
/// **La rangée s'arrête avant la ligne de la mise à jour, ou avant le témoin du partage** :
/// au téléphone debout, les onglets d'après passaient dessous ou hors de l'écran, et ne
/// s'atteignaient plus. Ceux qui ne tiennent pas se cachent derrière « … N », qui ouvre la liste
/// de tous ; l'onglet ouvert reste toujours dans la rangée.
pub fn layout_tabs(
    store: &Store,
    ui: &UiState,
    typo: &Typography,
    largeur: f32,
) -> Vec<TabButtonLayout> {
    let s = ui.scale();
    let onglets = mesurer(store, ui, typo);
    if !se_montrent(ui, onglets.len()) {
        return Vec::new();
    }
    let fin = coins::fin(ui, typo, largeur);
    let fin = choisir_le_bout(&onglets, ui, typo, fin).debut(fin);
    let retraits = retraits(&onglets, ui, typo, fin);
    let mut rangee = Rangee {
        s,
        y: ui.topbar_height(),
        hauteur: match ui.neuve_etroite() {
            true => super::neuve::HAUT_ETROIT * s,
            false => TABS_HEIGHT * s,
        },
        x: DEBUT * s + apres_le_nom(ui, typo),
        boutons: Vec::new(),
    };
    for (o, retire) in onglets.iter().zip(&retraits) {
        if let Some(retire) = retire {
            rangee.onglet(o, *retire, typo);
        }
    }
    let caches = retraits.iter().filter(|m| m.is_none()).count();
    if caches > 0 {
        let w = largeur_des_caches(caches, typo, s);
        rangee.bouton(Bouton::Caches(caches), format!("… {caches}"), w);
    }
    rangee.bouton(Bouton::Plus, "+".into(), PLUS * s);
    rangee.boutons
}

/// **Les onglets se montrent-ils ?** Toujours, sauf dans l'interface neuve : un seul tableau n'a pas besoin d'onglet, et une
/// bande étroite n'en a pas la place — le menu du nom les porte. Le nom qu'on tape, lui, se voit toujours.
fn se_montrent(ui: &UiState, combien: usize) -> bool {
    match &ui.neuve {
        Some(n) => ui.onglets.renomme.is_some() || combien > 1 && !n.etroite,
        None => true,
    }
}

/// Ce que le nom du document prend avant eux, dans l'interface neuve : ils commencent à son trait.
fn apres_le_nom(ui: &UiState, typo: &Typography) -> f32 {
    coins::placer(ui, typo, 0.0).map_or(0.0, |c| (c.debut - DEBUT * ui.scale()).max(0.0))
}

/// Ce qu'on retire au pas de chaque onglet, ou rien s'il se cache, quand la rangée s'arrête
/// à `fin`.
fn retraits(onglets: &[Mesure], ui: &UiState, typo: &Typography, fin: f32) -> Vec<Option<f32>> {
    let s = ui.scale();
    // L'onglet qu'on renomme passe avant l'onglet ouvert : ce qu'on tape se voit toujours.
    let renomme = onglets.iter().any(|o| o.renomme);
    let pas: Vec<Pas> = onglets
        .iter()
        .map(|o| Pas {
            plein: o.largeur + ESPACE * s,
            minimum: o.largeur - o.texte + o.texte_minimum + ESPACE * s,
            ouvert: if renomme { o.renomme } else { o.actif },
        })
        .collect();
    // « … N » prend au plus la place de « … » suivi du nombre de tous les onglets.
    let reserve = largeur_des_caches(onglets.len(), typo, s) + ESPACE * s;
    let place = fin - (DEBUT + PLUS) * s - apres_le_nom(ui, typo);
    montres(&pas, place, reserve)
}

/// **Le témoin du partage tel qu'il se pose** : son mot, et où son fond commence.
#[derive(Debug, Clone, PartialEq)]
pub struct Temoin {
    pub mot: String,
    pub bord: f32,
}

/// **Le bout de la rangée** : le témoin du partage contre le bord de la fenêtre, puis la ligne de la mise à jour à sa gauche.
/// Les onglets s'arrêtent là.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bout {
    pub temoin: Option<Temoin>,
    pub ligne: Option<Place>,
}

impl Bout {
    /// Où le témoin commence — le bord de la fenêtre sans lui.
    pub fn bord_du_temoin(&self, largeur: f32) -> f32 {
        self.temoin.as_ref().map_or(largeur, |t| t.bord)
    }

    /// Où les onglets s'arrêtent : ce qui les couvrait ne se touchait plus.
    pub fn debut(&self, largeur: f32) -> f32 {
        let bord = self.bord_du_temoin(largeur);
        self.ligne.as_ref().map_or(bord, |l| l.boite[0])
    }
}

/// **Ce qui se pose au bout de la rangée**, dans une fenêtre large de `largeur`. Le témoin choisit sa forme d'abord : il dit
/// où en est son travail ; la ligne prend ce qui reste, sans rien coûter aux onglets (🐞 490).
pub fn bout(store: &Store, ui: &UiState, typo: &Typography, largeur: f32) -> Bout {
    let fin = coins::fin(ui, typo, largeur);
    choisir_le_bout(&mesurer(store, ui, typo), ui, typo, fin)
}

fn choisir_le_bout(onglets: &[Mesure], ui: &UiState, typo: &Typography, largeur: f32) -> Bout {
    let temoin = choisir_le_temoin(onglets, ui, typo, largeur);
    let bord = temoin.as_ref().map_or(largeur, |t| t.bord);
    let sans_elle = retraits(onglets, ui, typo, bord);
    let coute = |debut| retraits(onglets, ui, typo, debut) != sans_elle;
    let ligne = super::ligne_de_mise_a_jour::placer(ui, typo, bord, coute);
    Bout { temoin, ligne }
}

/// **Le témoin du partage, s'il y en a un** : sa phrase entière tant qu'elle ne coûte
/// rien aux onglets ; dès qu'elle coupe ou cache un onglet que sa forme courte laisserait voir,
/// sa forme courte, qui garde le rond, le signe de la coupure et le nombre. C'est la place qui
/// décide, sans seuil : au téléphone debout, « synchro coupée · 2 en attente » prenait la
/// moitié de la rangée — le nom de l'onglet ouvert coupé, ou l'autre onglet caché derrière
/// « … 1 » ; sur un écran large, rien ne change. La phrase entière se lit en le touchant.
fn choisir_le_temoin(
    onglets: &[Mesure],
    ui: &UiState,
    typo: &Typography,
    largeur: f32,
) -> Option<Temoin> {
    let [long, court] = super::bande::mots_du_temoin(ui.synchro?);
    let poser = |mot: String| Temoin {
        bord: super::bande::bord_du_mot(&mot, ui.scale(), typo, largeur),
        mot,
    };
    let (entier, court) = (poser(long), poser(court));
    if ui.neuve_etroite() {
        return Some(court);
    }
    let coute = retraits(onglets, ui, typo, entier.bord) != retraits(onglets, ui, typo, court.bord);
    Some(if coute { court } else { entier })
}

/// Un onglet mesuré : sa largeur entière (nom ou champ de renommage, marges, croix), celle de
/// son texte, et celle de son texte coupé au plus court (sa première lettre et « … »).
struct Mesure<'a> {
    id: &'a str,
    nom: &'a str,
    actif: bool,
    renomme: bool,
    largeur: f32,
    texte: f32,
    texte_minimum: f32,
    croix: bool,
}

fn mesurer<'a>(store: &'a Store, ui: &UiState, typo: &Typography) -> Vec<Mesure<'a>> {
    let s = ui.scale();
    let plusieurs = store.onglets().nth(1).is_some();
    store
        .onglets()
        .map(|(id, nom, actif)| {
            let renomme = ui.onglets.renomme.as_ref().filter(|(r, _)| r == id);
            let en_renommage = renomme.is_some();
            let mesure = |t: &str| typo.measure_text(t, CORPS * s, face(actif)).0;
            let (texte, texte_minimum) = if let Some((_, tape)) = renomme {
                (mesure(tape.text()).max(CHAMP * s), CHAMP * s)
            } else {
                let court = nom.chars().next().map(|c| format!("{c}…"));
                let texte = mesure(nom);
                (texte, court.map_or(texte, |c| mesure(&c).min(texte)))
            };
            let croix = plusieurs && !en_renommage;
            let croix_w = if croix { (ECART + CROIX) * s } else { 0.0 };
            Mesure {
                id,
                // Ce qu'on tape est à la place du nom, jamais par-dessus.
                nom: if en_renommage { "" } else { nom },
                actif,
                renomme: en_renommage,
                largeur: texte + 2.0 * MARGE * s + croix_w,
                texte,
                texte_minimum,
                croix,
            }
        })
        .collect()
}

/// La largeur de « … N ».
fn largeur_des_caches(n: usize, typo: &Typography, s: f32) -> f32 {
    let (w, _) = typo.measure_text(&format!("… {n}"), CORPS * s, Face::Regular);
    w + 2.0 * MARGE * s
}

/// Ce qu'un onglet demande à la rangée : son pas entier (sa largeur et l'espace qui le suit), le
/// plus petit où son nom se lit encore coupé, et s'il est ouvert.
struct Pas {
    plein: f32,
    minimum: f32,
    ouvert: bool,
}

/// **Ce qu'on retire au pas de chaque onglet, ou rien s'il se cache** : à ceux du début qui
/// tiennent dans `place`, rien, et à l'onglet ouvert — au bout, à la place des derniers s'il le
/// faut — ce qui manque, son nom coupé. S'il ne lui reste même pas sa première lettre, il se
/// cache aussi : la liste le marque. Dès qu'un onglet se cache, « … N » prend `reserve` sur la
/// place ; tant qu'aucun ne se cache, il n'existe pas et ne prend rien.
fn montres(pas: &[Pas], place: f32, reserve: f32) -> Vec<Option<f32>> {
    let tous = ranger(pas, place);
    if tous.iter().all(Option::is_some) {
        return tous;
    }
    ranger(pas, place - reserve)
}

fn ranger(pas: &[Pas], place: f32) -> Vec<Option<f32>> {
    let (mut n, mut pris) = (0, 0.0);
    while n < pas.len() && pris + pas[n].plein <= place {
        pris += pas[n].plein;
        n += 1;
    }
    let mut retraits = vec![None; pas.len()];
    if let Some(a) = pas.iter().position(|p| p.ouvert).filter(|a| *a >= n) {
        while n > 0 && pris + pas[a].plein > place {
            n -= 1;
            pris -= pas[n].plein;
        }
        let reste = place - pris;
        retraits[a] = (reste >= pas[a].minimum).then_some((pas[a].plein - reste).max(0.0));
    }
    retraits[..n].fill(Some(0.0));
    retraits
}

/// La rangée qu'on pose, de gauche à droite.
struct Rangee {
    s: f32,
    y: f32,
    hauteur: f32,
    x: f32,
    boutons: Vec<TabButtonLayout>,
}

impl Rangee {
    /// Pose un onglet, plus étroit que sa mesure de `retire` : son nom se coupe alors en « … ».
    fn onglet(&mut self, o: &Mesure, retire: f32, typo: &Typography) {
        let (s, x, y, hauteur) = (self.s, self.x, self.y, self.hauteur);
        let cote = CROIX * s;
        let largeur = o.largeur - retire;
        let name = if retire > 0.0 {
            let avance = |c| typo.advance(c, CORPS * s, face(o.actif));
            crate::renderer::wrap::tronquer(o.nom, o.texte - retire, avance)
        } else {
            o.nom.to_string()
        };
        self.boutons.push(TabButtonLayout {
            board_id: o.id.to_string(),
            name,
            x,
            y,
            width: largeur,
            height: hauteur,
            is_active: o.actif,
            bouton: Bouton::Onglet,
            fermer: o.croix.then_some((
                x + largeur - MARGE * s - cote,
                y + (hauteur - cote) / 2.0,
                cote,
            )),
        });
        self.x += largeur + ESPACE * s;
    }

    fn bouton(&mut self, bouton: Bouton, nom: String, largeur: f32) {
        self.boutons.push(TabButtonLayout {
            board_id: String::new(),
            name: nom,
            x: self.x,
            y: self.y,
            width: largeur,
            height: self.hauteur,
            is_active: false,
            bouton,
            fermer: None,
        });
        self.x += largeur + ESPACE * self.s;
    }
}

/// Le style du nom : gras pour l'onglet actif.
pub(super) fn face(actif: bool) -> Face {
    if actif {
        Face::Bold
    } else {
        Face::Regular
    }
}

/// Ce que ce point désigne parmi ces onglets. La croix passe avant l'onglet qui la porte.
pub fn cible(onglets: &[TabButtonLayout], x: f32, y: f32) -> Option<CibleOnglet> {
    let t = onglets
        .iter()
        .find(|t| x >= t.x && x < t.x + t.width && y >= t.y && y < t.y + t.height)?;
    match t.bouton {
        Bouton::Plus => return Some(CibleOnglet::Plus),
        Bouton::Caches(_) => return Some(CibleOnglet::Liste),
        Bouton::Onglet => {}
    }
    let sur_la_croix = t
        .fermer
        .is_some_and(|(cx, cy, c)| x >= cx && x < cx + c && y >= cy && y < cy + c);
    Some(if sur_la_croix {
        CibleOnglet::Fermer(t.board_id.clone())
    } else {
        CibleOnglet::Onglet(t.board_id.clone())
    })
}

/// **Tout ce dont l'aspect des onglets dépend**, réduit à une empreinte : les tableaux — nom,
/// ordre, actif —, le nom qu'on tape et son curseur, l'onglet qui glisse.
pub(super) fn empreinte(onglets: &[TabButtonLayout], etat: &EtatDesOnglets) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for t in onglets {
        t.board_id.hash(&mut h);
        t.name.hash(&mut h);
        t.is_active.hash(&mut h);
        t.bouton.hash(&mut h);
        t.fermer.is_some().hash(&mut h);
    }
    if let Some((id, entree)) = &etat.renomme {
        id.hash(&mut h);
        entree.text().hash(&mut h);
        entree.selection.range().hash(&mut h);
        entree.selection.head.hash(&mut h);
    }
    etat.tenu
        .as_ref()
        .filter(|t| t.glisse)
        .map(|t| &t.id)
        .hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests;
