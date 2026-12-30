//! Le panneau TIME MACHINE : l'histoire du document, parcourue geste par geste (fiche 10
//! § 5.7, fiche 33 § 5.4).
//!
//! Il ne sait rien du disque. L'application lui donne ce qu'il montre — l'instant de chaque
//! geste, les jalons, le point regardé — et traduit ce qu'il demande ([`TempsIntent`]) en
//! aperçu, en retour au présent, en restauration ou en jalon (`interactions::temps`).
//!
//! Comme chez Glucose Tauri : une **réglette** des gestes, un **aperçu** du passé bordé
//! d'ambre, « Restaurer cet état », et la liste des **jalons**. La différence est dessous :
//! chaque point de la réglette se relit du fichier, depuis l'instantané le plus proche, et
//! restaurer est un geste comme un autre — annulable, écrit dans l'histoire, qui ne détruit
//! rien de ce qu'il défait.

use super::WidgetRect;
use crate::app::collaborer::reprise::absence::Absence;
use crate::commandes::dire::selon_la_main;
use crate::interactions::text_entry::TextEntry;
use crate::params::{Pointer, ScaledRect};

mod arrivee;
mod noeud;
pub mod paint;
mod perte;
mod rendre;
mod replier;
pub use noeud::{NoeudVu, OngletsDuNoeud};
pub use perte::{BlocSeul, LigneDeLaPerte, PerteVue, Reponse};
pub use rendre::LigneDuNoeud;
pub use replier::Rangee;

/// Un jalon tel que le panneau le montre.
#[derive(Debug, Clone, PartialEq)]
pub struct JalonVu {
    /// Après combien de gestes il a été posé : c'est le point qu'il désigne.
    pub apres: usize,
    pub libelle: String,
    /// Posé et nommé par l'utilisateur, ou par `Ctrl+S`.
    pub nomme: bool,
    pub instant: i64,
    /// Sa date à l'horloge de l'utilisateur, si le système la donne (registre de Tauri, 12).
    pub date: Option<crate::plateforme::heure::HeureLocale>,
}

/// **Un écrit attaché à un geste**, tel que le panneau le montre (NOTE-1, fiche 108).
#[derive(Debug, Clone, PartialEq)]
pub struct EcritVu {
    /// Le rang du geste qu'il commente.
    pub geste: usize,
    /// Qui l'a écrit, en mots : « toi », ou « agent » et son nom.
    pub auteur: String,
    pub texte: String,
    /// Ce qui le désigne dans l'histoire, pour le retirer (RETRAIT-1, fiche 153).
    pub visee: glucose_core::persist::histoire::NoteVisee,
    /// **L'humain l'a retiré** de ce que les IA relisent : il reste ici, éteint, et se remet.
    pub retire: bool,
}

impl EcritVu {
    /// Sa ligne : qui l'a écrit et ce qu'il dit — « retiré » devant, s'il l'est.
    pub fn ligne(&self) -> String {
        let retire = if self.retire { "retiré · " } else { "" };
        format!("{retire}{} : « {} »", self.auteur, self.texte)
    }
}

/// Ce que la Time Machine montre, et ce qu'on y est en train de faire.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TempsUi {
    /// L'instant de chaque geste, dans l'ordre (millisecondes Unix).
    pub gestes: Vec<i64>,
    pub jalons: Vec<JalonVu>,
    /// Le point regardé en aperçu — l'état après ce nombre de gestes. `None` : le présent.
    pub regarde: Option<usize>,
    /// **Quand on est arrivé dans le canevas d'un autre** : les gestes d'avant portent cette heure, pas la leur.
    pub arrivee: Option<i64>,
    /// Les gestes faits dans la salle pendant qu'on n'y était pas : ils portent l'heure du retour.
    pub absences: Vec<Absence>,
    /// Ce qui se tape au pied : le nom d'un jalon, ou la note du geste regardé (fiche 204).
    pub nom: Option<TextEntry>,
    /// L'instant de référence des « il y a… », posé quand le panneau se remplit.
    pub maintenant: i64,
    /// La réglette est tenue : tant que le bouton l'est, le passé suit le curseur.
    pub glisse: bool,
    /// **Qui a fait chaque geste**, en mots (MAIN-1), tel que le fichier le dit — relu avec lui.
    pub auteurs: Vec<String>,
    /// **Les écrits attachés aux gestes** (NOTE-1).
    pub ecrits: Vec<EcritVu>,
    /// **La liste montre les écrits des IA** au lieu des jalons (RETRAIT-1) : tous, d'un coup.
    pub liste_des_ecrits: bool,
    /// **Les lignes de la liste cachées au-dessus**, les plus récentes (🐞 108) : la molette la
    /// fait défiler d'une ligne par cran, et le pied reste à l'écran sous elle.
    pub decalage: usize,
    /// Ce que la molette a parcouru sur la liste sans faire une ligne (🐞 111).
    pub molette: super::molette::Molette,
    /// **Les suites d'enregistrements dépliées** ([`Rangee::Suite`]), chacune par l'instant de son premier : elle le garde
    /// quand un `Ctrl+S` de plus l'allonge.
    pub deplies: std::collections::BTreeSet<i64>,
    /// **Le nœud choisi**, et ses gestes : l'onglet « CE NŒUD ».
    pub noeud: Option<NoeudVu>,
    /// **Ce que restaurer l'état regardé retirerait aux autres** (🐞 420), dans un canevas partagé.
    pub perte: Option<PerteVue>,
}

impl TempsUi {
    /// Le point où se tient le curseur : le regardé, ou le présent.
    pub fn point(&self) -> usize {
        self.regarde.unwrap_or(self.gestes.len())
    }

    /// **Le geste qu'une note viserait** (fiche 204) : celui qu'on regarde — le dernier des
    /// gestes de l'état montré. Au présent, ou avant le premier geste, aucun : le pied marque un
    /// jalon, un moment.
    pub fn geste_a_noter(&self) -> Option<usize> {
        self.regarde.and_then(|k| k.checked_sub(1))
    }

    /// **Ce que dit le pied** (fiche 204) : son bouton, puis l'aide sous le champ — une note sur
    /// le geste regardé, ou un jalon au présent.
    pub fn ce_que_dit_le_pied(&self) -> (&'static str, &'static str) {
        match self.geste_a_noter() {
            Some(_) => (
                "+ Noter ce geste",
                selon_la_main(
                    "Entrée pour noter ce geste, Échap pour renoncer",
                    "Valide au clavier pour noter ce geste",
                ),
            ),
            None => (
                "+ Marquer un jalon",
                selon_la_main(
                    "Entrée pour poser le jalon, Échap pour renoncer",
                    "Valide au clavier pour poser le jalon",
                ),
            ),
        }
    }

    /// **Ce que le panneau dit du geste regardé** (MAIN-1, NOTE-1) : qui l'a fait, puis chacun de
    /// ses écrits — une ligne chacun. Rien au présent : on y regarde l'état, pas un geste.
    ///
    /// La première marche, la plus simple : demande du 12/11/2026 demande de revoir l'interface
    /// de la Time Machine pour tout y voir — l'IA, ses écrits —, mais le fonctionnement d'abord.
    pub fn detail(&self) -> Vec<String> {
        let Some(k) = self.regarde.filter(|&k| k > 0) else {
            return Vec::new();
        };
        let rang = k - 1;
        let qui = self.auteurs.get(rang).map_or("toi", String::as_str);
        let avant = match self.arrivee.filter(|_| self.d_avant_l_arrivee(k)) {
            Some(jour) => arrivee::avant_ton_arrivee(jour),
            None => (self.absence_de(rang)).map_or_else(String::new, arrivee::pendant_ton_absence),
        };
        std::iter::once(format!("Geste {k} · par {qui}{avant}"))
            .chain(self.ecrits_du_geste().map(|i| self.ecrits[i].ligne()))
            .collect()
    }

    /// Les écrits du geste regardé, par leur rang dans [`Self::ecrits`] : les lignes du détail
    /// qui suivent la première.
    pub fn ecrits_du_geste(&self) -> impl Iterator<Item = usize> + '_ {
        let rang = self.regarde.filter(|&k| k > 0).map(|k| k - 1);
        (0..self.ecrits.len()).filter(move |&i| Some(self.ecrits[i].geste) == rang)
    }

    /// Le nombre de lignes de la liste montrée : les jalons, leurs suites repliées, ou les écrits.
    pub fn longueur_de_la_liste(&self) -> usize {
        if self.liste_des_ecrits {
            self.ecrits.len()
        } else {
            self.rangees_des_jalons().len()
        }
    }

    /// **La molette sur la liste** (🐞 108), quand `montrees` lignes en tiennent à l'écran :
    /// `rangees` vers les plus anciennes (négatif : vers les plus récentes), bornée à ce qui
    /// reste caché.
    pub fn defiler_la_liste(&mut self, montrees: usize, rangees: isize) {
        let dernier = self.longueur_de_la_liste().saturating_sub(montrees);
        let premier = self.decalage.min(dernier) as isize;
        self.decalage = (premier + rangees).clamp(0, dernier as isize) as usize;
    }

    /// Des gestes viennent de s'écrire : la réglette s'allonge sans relire le fichier.
    pub fn noter(&mut self, nombre: usize, instant: i64) {
        self.gestes.extend(std::iter::repeat_n(instant, nombre));
        self.maintenant = instant;
    }
}

/// Ce que l'utilisateur demande au panneau. Aucune variante ne touche au document : elles
/// nomment un geste, l'application le fait (standard § 1.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempsIntent {
    /// Le point de la réglette sous le curseur — appuyé, puis glissé : un point du passé, ou
    /// le présent quand c'est le dernier. La réglette reste tenue jusqu'au relâchement.
    Reglette(usize),
    /// Regarder l'état après ce nombre de gestes.
    Voir(usize),
    /// La réglette ne montre que le nœud choisi (`true`), ou tout le document.
    CeNoeud(bool),
    Maintenant,
    /// Faire de l'état regardé l'état présent.
    Restaurer,
    /// Le nœud de la réglette seul, tel qu'il était dans l'état regardé.
    RestaurerLeNoeud,
    /// Ne plus regarder que le bloc proposé, au même instant.
    UnBlocSeul,
    /// Restaurer l'état d'un jalon, par le nombre de gestes qui le précèdent.
    RestaurerLeJalon(usize),
    /// Ouvrir le champ du pied : le nom d'un jalon au présent, la note du geste regardé dans le
    /// passé (fiche 204).
    CommencerAuPied,
    /// Retirer l'écrit de ce rang dans [`TempsUi::ecrits`] de ce que les IA relisent, ou l'y
    /// remettre s'il l'est (RETRAIT-1).
    Retirer(usize),
    /// Montrer les écrits des IA (`true`) ou les jalons.
    Liste(bool),
    /// Déplier ou replier la suite d'enregistrements qui commence à cet instant.
    Deplier(i64),
    /// **Alléger le fichier** : le récrire au format d'aujourd'hui, sans rien perdre (fiche 331).
    Alleger,
}

/// La géométrie du panneau — la seule, lue par le dessin et par le clic.
#[derive(Debug, Clone, PartialEq)]
pub struct TempsLayout {
    pub badge: WidgetRect,
    pub reglette: WidgetRect,
    /// « 42 GESTES » et « CE NŒUD · 12 », au-dessus d'elle, quand un nœud est à montrer.
    pub noeud: Option<OngletsDuNoeud>,
    /// « ← Maintenant » et « Restaurer cet état », en aperçu seulement.
    pub boutons: Option<(WidgetRect, WidgetRect)>,
    /// Sous eux, quand le second ne rend qu'un nœud : ce qui revient, et « Tout le document ».
    pub du_noeud: Option<LigneDuNoeud>,
    /// Au même endroit, quand il rend tout : ce que les autres y perdraient.
    pub perte: Option<LigneDeLaPerte>,
    /// Le haut du détail du geste regardé.
    pub detail_y: f32,
    /// Le haut de la liste des jalons.
    pub liste_y: f32,
    /// Chaque ligne des jalons montrée : sa place, son bouton, et ce qu'elle montre.
    pub lignes: Vec<(WidgetRect, WidgetRect, Rangee)>,
    /// Chaque écrit montré dans la liste des écrits : sa ligne, « Retirer » ou « Remettre », et
    /// son rang dans [`TempsUi::ecrits`] (RETRAIT-1).
    pub ecrits: Vec<(WidgetRect, WidgetRect, usize)>,
    /// « Retirer » ou « Remettre » au bout de chaque écrit du geste regardé, et son rang.
    pub retraits: Vec<(WidgetRect, usize)>,
    /// Les deux onglets de la liste : « JALONS », « ÉCRITS » (ceux des IA et les siens, fiche 204).
    pub onglets: (WidgetRect, WidgetRect),
    /// « + Marquer un jalon », ou le champ du nom.
    pub pied: WidgetRect,
    /// « Alléger », sur la ligne du titre (fiche 331).
    pub alleger: WidgetRect,
    /// Les lignes de la liste qui ne tiennent pas à l'écran, au-dessus et au-dessous (🐞 108).
    pub cachees: usize,
    /// La hauteur que la liste n'emploie pas, une fois tous ses jalons posés (ou la ligne qui
    /// dit qu'il n'y en a aucun) : ce que le panneau rend à l'écran (TIROIR-2).
    pub reste: f32,
}

/// Hauteur d'une ligne de jalon, en unités de la fiche — son écart compris.
pub const LIGNE: f32 = 38.0;
/// L'écart sous une ligne de jalon, dans [`LIGNE`].
const ECART: f32 = 6.0;
/// Hauteur d'une ligne du détail du geste regardé.
pub const LIGNE_DU_DETAIL: f32 = 16.0;
/// La largeur de « Retirer » au bout d'une ligne du détail.
pub const RETRAIT: f32 = 64.0;
/// La largeur de « Alléger », sur la ligne du titre.
const ALLEGER: f32 = 64.0;

pub fn layout_temps_panel(frame: ScaledRect, ui: &TempsUi) -> TempsLayout {
    let s = crate::theme::clamp_ui_scale(frame.scale);
    let (px, py, pw, ph) = (frame.x, frame.y, frame.w, frame.h);
    let marge = 14.0 * s;
    let interieur = pw - 2.0 * marge;
    let reglette = WidgetRect::new(px + marge, py + 64.0 * s, interieur, 22.0 * s);
    let boutons = ui.regarde.map(|_| {
        let y = py + 96.0 * s;
        let gauche = WidgetRect::new(px + marge, y, 112.0 * s, 24.0 * s);
        let droite = WidgetRect::new(px + marge + 118.0 * s, y, interieur - 118.0 * s, 24.0 * s);
        (gauche, droite)
    });
    let du_noeud = rendre::ligne(ui, (px + marge, py + 120.0 * s, interieur), s);
    let perte = perte::ligne(ui, (px + marge, py + 120.0 * s, interieur), s);
    let en_plus = du_noeud.map_or(0.0, |_| rendre::HAUTEUR) + ui.hauteur_de_la_perte();
    let detail_y = py + (130.0 + en_plus) * s;
    let liste_y = match boutons {
        Some(_) => detail_y + (10.0 + ui.detail().len() as f32 * LIGNE_DU_DETAIL) * s,
        None => py + 108.0 * s,
    };
    let pied = WidgetRect::new(px + marge, py + ph - marge - 30.0 * s, interieur, 30.0 * s);
    // Les plus récents d'abord, tant qu'ils tiennent au-dessus du pied. `k` lignes n'emploient
    // que `k × LIGNE − ECART` : la dernière n'a pas besoin de l'écart qui la suivrait. La hauteur
    // naturelle, elle, le garde — à elle, le compte tombe à `n + ECART / LIGNE`, loin de
    // l'arrondi : compté sans lui, il valait 1,9999 à 110 % et perdait un jalon (fiche 127).
    let premiere = liste_y + 18.0 * s;
    let libre = pied.y - 8.0 * s - premiere;
    let place = ((libre + ECART * s) / (LIGNE * s)).max(0.0) as usize;
    let des_jalons = match ui.liste_des_ecrits {
        true => Vec::new(),
        false => ui.rangees_des_jalons(),
    };
    let n = match ui.liste_des_ecrits {
        true => ui.ecrits.len(),
        false => des_jalons.len(),
    };
    let reste = libre - n.max(1) as f32 * LIGNE * s;
    let premier = ui.decalage.min(n.saturating_sub(place));
    let rangees = rangees(n, (premier, place), (px + marge, premiere, interieur), s);
    let (lignes, ecrits) = if ui.liste_des_ecrits {
        (Vec::new(), rangees)
    } else {
        // Le rang d'une ligne compte depuis la plus ancienne, les rangées viennent de la plus récente.
        let montree = |(ligne, bouton, rang)| (ligne, bouton, des_jalons[n - 1 - rang]);
        (rangees.into_iter().map(montree).collect(), Vec::new())
    };
    let retraits = ui
        .ecrits_du_geste()
        .enumerate()
        .map(|(j, i)| {
            let y = detail_y + (j + 1) as f32 * LIGNE_DU_DETAIL * s;
            let x = reglette.x + reglette.w - RETRAIT * s;
            (WidgetRect::new(x, y - s, RETRAIT * s, 14.0 * s), i)
        })
        .collect();
    let onglet = |x: f32, w: f32| WidgetRect::new(x, liste_y - 3.0 * s, w * s, 16.0 * s);
    let onglets = (
        onglet(px + marge - 4.0 * s, 62.0),
        onglet(px + marge + 62.0 * s, 132.0),
    );
    let (badge, alleger) = ligne_du_titre(px + pw - marge, py, s);
    TempsLayout {
        badge,
        reglette,
        noeud: noeud::onglets(ui, (px + marge, py), s),
        boutons,
        du_noeud,
        perte,
        detail_y,
        liste_y,
        lignes,
        ecrits,
        retraits,
        onglets,
        pied,
        alleger,
        cachees: n - n.min(place),
        reste,
    }
}

/// **La ligne du titre**, à droite (`droite`, le bord intérieur) : le badge « EN DIRECT », et
/// « Alléger » à sa gauche — toujours à l'écran, quel que soit le nombre de jalons ; le pied,
/// lui, vient après eux tous.
fn ligne_du_titre(droite: f32, py: f32, s: f32) -> (WidgetRect, WidgetRect) {
    let badge = WidgetRect::new(droite - 72.0 * s, py + 22.0 * s, 72.0 * s, 16.0 * s);
    let alleger = WidgetRect::new(
        badge.x - (ALLEGER + 8.0) * s,
        py + 19.0 * s,
        ALLEGER * s,
        22.0 * s,
    );
    (badge, alleger)
}

/// Les lignes d'une liste — jalons ou écrits — les plus récents d'abord, `place` au plus, à
/// partir du rang `premier` (🐞 108) : la ligne, son bouton à droite, et le rang de ce qu'elle
/// montre.
fn rangees(
    n: usize,
    (premier, place): (usize, usize),
    (x, premiere, largeur): (f32, f32, f32),
    s: f32,
) -> Vec<(WidgetRect, WidgetRect, usize)> {
    (0..n)
        .rev()
        .skip(premier)
        .take(place)
        .enumerate()
        .map(|(i, rang)| {
            let y = premiere + i as f32 * LIGNE * s;
            let ligne = WidgetRect::new(x, y, largeur, (LIGNE - ECART) * s);
            let bouton = WidgetRect::new(x + largeur - 78.0 * s, y + 6.0 * s, 78.0 * s, 20.0 * s);
            (ligne, bouton, rang)
        })
        .collect()
}

/// **La hauteur du panneau quand tous ses jalons s'y lisent** (TIROIR-2) : celle de sa mise en
/// page, moins ce qu'elle laisse vide. Il était « toute la hauteur » de l'écran, vide sous un
/// seul jalon (sa capture du 17/11 : des tiroirs « souvent trop gros »).
///
/// **Mesurée dans un cadre de hauteur nulle** : la mise en page est affine en la hauteur du
/// cadre, et ce qui manque à un cadre vide est la hauteur cherchée. Mesurée dans un cadre d'un
/// million de pixels, puis soustraite, elle perdait jusqu'à un dixième de pixel (fiche 127).
pub fn hauteur_naturelle(ui: &TempsUi, largeur: f32, s: f32) -> f32 {
    let cadre = ScaledRect {
        x: 0.0,
        y: 0.0,
        w: largeur,
        h: 0.0,
        scale: s,
    };
    -layout_temps_panel(cadre, ui).reste
}

/// Le point de la réglette sous l'abscisse `x` : du premier de ses crans au présent.
pub fn point_sous(reglette: WidgetRect, ui: &TempsUi, x: f32) -> usize {
    let n = ui.crans();
    if n == 0 || reglette.w <= 0.0 {
        return ui.point_du_cran(0);
    }
    let t = ((x - reglette.x) / reglette.w).clamp(0.0, 1.0);
    ui.point_du_cran((t * n as f32).round() as usize)
}

pub fn click_temps_panel(
    ui: &TempsUi,
    layout: &TempsLayout,
    pointer: Pointer,
) -> Option<TempsIntent> {
    let (x, y) = (pointer.x, pointer.y);
    if layout.alleger.contains(x, y) {
        return Some(TempsIntent::Alleger);
    }
    if layout.reglette.contains(x, y) {
        return Some(TempsIntent::Reglette(point_sous(layout.reglette, ui, x)));
    }
    if let Some(o) = layout.noeud {
        if o.tout.contains(x, y) || o.lui.contains(x, y) {
            return Some(TempsIntent::CeNoeud(o.lui.contains(x, y)));
        }
    }
    if let Some((maintenant, restaurer)) = layout.boutons {
        if maintenant.contains(x, y) {
            return Some(TempsIntent::Maintenant);
        }
        if restaurer.contains(x, y) && ui.bouton_ambre() {
            return Some(match layout.du_noeud {
                Some(_) => TempsIntent::RestaurerLeNoeud,
                None => TempsIntent::Restaurer,
            });
        }
    }
    if (layout.perte.and_then(|l| l.bloc)).is_some_and(|r| r.contains(x, y)) {
        return Some(TempsIntent::UnBlocSeul);
    }
    if layout.du_noeud.is_some_and(|l| l.tout.contains(x, y)) {
        return Some(TempsIntent::Restaurer);
    }
    for (bouton, i) in &layout.retraits {
        if bouton.contains(x, y) {
            return Some(TempsIntent::Retirer(*i));
        }
    }
    let (jalons, ecrits) = layout.onglets;
    if jalons.contains(x, y) || ecrits.contains(x, y) {
        return Some(TempsIntent::Liste(ecrits.contains(x, y)));
    }
    for (ligne, bouton, i) in &layout.ecrits {
        if bouton.contains(x, y) {
            return Some(TempsIntent::Retirer(*i));
        }
        if ligne.contains(x, y) {
            return Some(TempsIntent::Voir(ui.ecrits[*i].geste + 1));
        }
    }
    for (ligne, bouton, rangee) in &layout.lignes {
        match rangee {
            // Toute la ligne d'une suite l'ouvre, son bouton compris : elle n'a rien d'autre à faire.
            Rangee::Suite { premier, .. } if ligne.contains(x, y) => {
                return Some(TempsIntent::Deplier(ui.jalons[*premier].instant));
            }
            Rangee::Jalon(rang) if bouton.contains(x, y) => {
                return Some(TempsIntent::RestaurerLeJalon(ui.jalons[*rang].apres));
            }
            Rangee::Jalon(rang) if ligne.contains(x, y) => {
                return Some(TempsIntent::Voir(ui.jalons[*rang].apres));
            }
            _ => {}
        }
    }
    (ui.nom.is_none() && layout.pied.contains(x, y)).then_some(TempsIntent::CommencerAuPied)
}

/// « il y a … » : l'écart entre deux instants, dit comme on le dit.
pub fn il_y_a(maintenant: i64, instant: i64) -> String {
    let s = (maintenant - instant).max(0) / 1000;
    match s {
        0..=4 => "à l'instant".to_string(),
        5..=59 => format!("il y a {s} s"),
        60..=3599 => format!("il y a {} min", s / 60),
        3600..=86_399 => format!("il y a {} h", s / 3600),
        _ => format!("il y a {} j", s / 86_400),
    }
}

#[cfg(test)]
mod tests;
