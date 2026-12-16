//! Suivre un lien, depuis le canevas.
//!
//! # Pourquoi `Ctrl`, et pas le clic seul
//!
//! Sur un canevas, cliquer une carte la sélectionne — c'est le geste le plus fréquent de
//! tous. Si un clic sur un lien ouvrait un navigateur, on ne pourrait plus attraper une carte
//! qui en contient un sans partir ailleurs. `Ctrl`+clic est la convention des éditeurs de
//! code pour exactement cette raison : le texte reste du texte, et le lien s'ouvre quand on
//! le demande.
//!
//! # Ouvrir sans dépendance
//!
//! Chaque système a sa commande — `start` sur Windows, `open` sur macOS, `xdg-open` ailleurs.
//! Trois lignes, contre une caisse de plus pour le même résultat : c'est le cas que la charte
//! tranche dans l'autre sens, puisqu'on peut très bien faire sans.
//!
//! **Rien n'est lancé sans être vérifié** : seuls `http://` et `https://` partent. Une source
//! `.glucose` est un fichier comme un autre, qu'on peut recevoir de quelqu'un ; un
//! `[innocent](file:///…)` ou un schéma inventé ne doit pas pouvoir faire exécuter quoi que
//! ce soit par un simple `Ctrl`+clic.

use crate::app::GlucoseApp;
use crate::renderer::richtext::TextMode;
use glucose_core::text::{inline_spans, SpanRole};

/// Les seuls schémas d'une page web : ceux d'une photo qui garde son adresse (fiche 75).
const SCHEMES: [&str; 2] = ["http://", "https://"];
/// **Les seuls schémas qu'un lien ouvre** (🐞 153, fiche 390) : une page, ou un courriel à
/// écrire. Tout le reste (`file:`, `javascript:`, un programme du système) se refuse, et se dit.
const SCHEMES_D_UN_LIEN: [&str; 3] = ["http://", "https://", "mailto:"];
/// Ce que Glucose dit d'un lien qu'il refuse d'ouvrir.
pub(crate) const LIEN_REFUSE: &str = "Glucose n'ouvre que les liens http, https et mailto";
/// Ce que Glucose dit d'une adresse ou d'un dossier que le système n'a pas ouvert.
const RATE: &str = "Ça n'a pas pu être ouvert";

impl GlucoseApp {
    /// `Ctrl`+clic sur un lien l'ouvre. Rend `true` si le clic a été pris.
    pub fn click_link_at(&mut self, screen: (f64, f64)) -> bool {
        if !self.modifiers.control_key() {
            return false;
        }
        let Some(adresse) = self.link_under(screen).or_else(|| self.page_sous(screen)) else {
            return false;
        };
        self.ouvrir_et_le_dire(&adresse);
        self.sonder();
        true
    }

    /// **Ouvre une adresse, et dit seulement ce qui n'a pas eu lieu.** Rien à dire quand ça
    /// marche : le navigateur s'ouvre, et cela se voit. Une adresse d'un schéma interdit
    /// (🐞 153 : `file:`, `javascript:`, un programme du système) ne part pas, et le refus se
    /// dit, sans quoi le clic semblerait perdu ; un échec du système, lui, ne se voit pas du
    /// tout — l'utilisateur a besoin qu'on lui parle.
    pub(crate) fn ouvrir_et_le_dire(&mut self, adresse: &str) {
        let echec = if !adresse_d_un_lien(adresse) {
            Some(LIEN_REFUSE)
        } else {
            (!ouvrir_une_page(adresse)).then_some(RATE)
        };
        self.dire_ce_qui_n_a_pas_eu_lieu(echec);
    }

    /// Le message d'un lien ou d'un dossier que le système n'a pas ouvert.
    pub(crate) fn dire_si_rate(&mut self, ouvert: bool) {
        self.dire_ce_qui_n_a_pas_eu_lieu((!ouvert).then_some(RATE));
    }

    /// Le seul endroit où une ouverture parle.
    fn dire_ce_qui_n_a_pas_eu_lieu(&mut self, echec: Option<&str>) {
        if let Some(message) = echec {
            self.ui.show_toast(message);
        }
    }

    /// **La page d'une photo sous le curseur** : une photo qui garde l'adresse web d'où elle
    /// vient — la capture d'une page qu'un agent a lue (fiche 75) — s'ouvre comme un lien.
    fn page_sous(&self, screen: (f64, f64)) -> Option<String> {
        let vp = &self.store.active_board()?.viewport;
        let (wx, wy) = crate::canvas::screen_to_world(screen.0, screen.1, vp);
        let candidate = self.pick_candidate_at(wx, wy)?;
        self.page_d_une_photo(&candidate.id)
    }

    /// L'adresse web d'une photo du tableau, si elle en garde une qu'on peut ouvrir.
    fn page_d_une_photo(&self, id: &str) -> Option<String> {
        let board = &self.store.project.active_board_id;
        self.store
            .image(board, id)?
            .source_url
            .clone()
            .filter(|a| adresse_web(a))
    }

    /// **Le double-clic sur une page** l'ouvre dans le navigateur — comme celui d'un lanceur
    /// ouvre son fichier : une photo n'a rien d'autre à ouvrir. Rend `false` si ce n'est pas
    /// une page.
    pub(crate) fn ouvrir_la_page_d_une_photo(&mut self, id: &str) -> bool {
        let Some(adresse) = self.page_d_une_photo(id) else {
            return false;
        };
        self.ouvrir_et_le_dire(&adresse);
        true
    }

    /// L'adresse du lien sous le curseur, s'il y en a un.
    ///
    /// La carte est lue **au repos** : c'est la vue où l'adresse est effacée, donc celle que
    /// l'utilisateur a sous les yeux quand il vise le texte du lien.
    pub(crate) fn link_under(&self, screen: (f64, f64)) -> Option<String> {
        let (wx, wy) = crate::canvas::screen_to_world(
            screen.0,
            screen.1,
            &self.store.active_board()?.viewport,
        );
        let candidate = self.pick_candidate_at(wx, wy)?;
        let texte = self.editable_text_of(&candidate.id)?;
        let offset = self.offset_in_card(&candidate.id, &texte, screen, TextMode::Rendered)?;
        url_at(&texte, offset)
    }
}

/// L'adresse du lien qui couvre l'octet `at`, s'il y en a un.
///
/// Le texte d'un lien porte `LINK` ; son adresse est le signe qui le suit — `](url)`. On
/// cherche donc la tranche visée, puis le premier signe après elle. L'adresse est rendue telle
/// qu'écrite : ce qu'un lien a le droit d'ouvrir, [`adresse_d_un_lien`] le dit.
pub fn url_at(source: &str, at: usize) -> Option<String> {
    let spans = inline_spans(source);
    let vise = spans.iter().position(|s| {
        at >= s.start && at < s.end && s.role == SpanRole::Text && s.emphasis.link()
    })?;
    let ferme = spans[vise..]
        .iter()
        .find(|s| s.role == SpanRole::Marker && s.slice(source).starts_with(']'))?;
    let brut = ferme.slice(source);
    let dedans = brut.strip_prefix("](")?.strip_suffix(')')?;
    Some(dedans.to_string())
}

/// **Une adresse qu'un lien a le droit d'ouvrir** : `http://`, `https://` ou `mailto:`.
pub(crate) fn adresse_d_un_lien(adresse: &str) -> bool {
    SCHEMES_D_UN_LIEN.iter().any(|s| adresse.starts_with(s))
}

/// **Une page web** : `http://` ou `https://`, rien d'autre — l'adresse qu'une photo garde.
pub(crate) fn adresse_web(adresse: &str) -> bool {
    SCHEMES.iter().any(|s| adresse.starts_with(s))
}

/// Ouvre une adresse dans le programme du système, l'adresse en argument, jamais dans une ligne
/// de commande (🐞 153). Une épreuve n'ouvre rien sur son écran (comme DIAL-3) : elle note
/// l'adresse, que [`tests::pages_ouvertes`] rend.
fn ouvrir_une_page(adresse: &str) -> bool {
    #[cfg(test)]
    {
        tests::OUVERTES.with(|o| o.borrow_mut().push(adresse.to_string()));
        true
    }
    #[cfg(not(test))]
    {
        open_url(adresse)
    }
}

/// **Ouvre un dossier** dans l'explorateur du système.
///
/// Une épreuve n'ouvre jamais rien sur son écran (comme DIAL-3) : elle rend `false`.
pub(crate) fn ouvrir_un_dossier(chemin: &std::path::Path) -> bool {
    #[cfg(test)]
    {
        let _ = chemin;
        false
    }
    #[cfg(all(not(test), target_os = "windows"))]
    {
        // Un dossier, rien d'autre : `ShellExecuteExW` lancerait un programme qu'on lui
        // donnerait, et sa documentation ne dit pas que le verbe `explore` le refuse.
        chemin.is_dir() && confier_a_windows(&chemin.to_string_lossy(), "explore")
    }
    #[cfg(all(not(test), not(target_os = "windows")))]
    {
        open_url(&chemin.to_string_lossy())
    }
}

/// Ouvre `url` avec le navigateur du système. Rend `false` si rien n'a pu être lancé.
#[cfg(target_os = "windows")]
#[cfg_attr(test, allow(dead_code))]
fn open_url(url: &str) -> bool {
    confier_a_windows(url, "open")
}

/// **🐞 153 — confier une adresse à Windows sans interprète de commandes** (fiche 390).
///
/// La version précédente passait par `cmd /C start "" <adresse>` : `cmd` lit sa ligne de
/// commande, et un `&` dans l'adresse d'un lien (`https://a.fr/?x=1&calc`) y commençait une
/// seconde commande — un `Ctrl`+clic dans un document reçu lançait ce qu'il voulait. Une
/// adresse n'est pas une ligne de commande : `ShellExecuteExW` la donne telle quelle au
/// programme que le système associe à son schéma, comme un double-clic.
///
/// `verbe` : `open` pour une page ; `explore` pour un dossier (l'appelant a vérifié que c'en
/// est un). `SEE_MASK_FLAG_NO_UI` :
/// aucune boîte d'erreur du système, l'échec revient à l'appelant, qui le dit lui-même ; et
/// `SEE_MASK_NOASYNC` : l'appel finit avant de rendre.
#[cfg(target_os = "windows")]
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn confier_a_windows(cible: &str, verbe: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let cible = HSTRING::from(cible);
    let verbe = HSTRING::from(verbe);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpVerb: windows::core::PCWSTR(verbe.as_ptr()),
        lpFile: windows::core::PCWSTR(cible.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY : `info` est entièrement initialisée, sa taille dite ; les deux chaînes vivent
    // jusqu'à la fin de l'appel, qui ne les garde pas (`SEE_MASK_NOASYNC`).
    unsafe { ShellExecuteExW(&mut info) }.is_ok()
}

/// Ouvre `url` avec le navigateur du système. Rend `false` si rien n'a pu être lancé.
#[cfg(not(target_os = "windows"))]
#[cfg_attr(test, allow(dead_code))]
fn open_url(url: &str) -> bool {
    let programme = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(programme)
        .arg(url)
        .spawn()
        .is_ok()
}

#[cfg(test)]
pub(crate) mod tests;
