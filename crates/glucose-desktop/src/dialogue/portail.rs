//! **Le sélecteur de Linux, par le portail du bureau** et notre client D-Bus (decisions/23) ;
//! sans portail, celui de `zenity` ou de `kdialog` ([`super::zenity_kdialog`]) ; sans eux, le
//! chemin s'écrit dans Glucose ([`super::au_clavier`]). `rfd` n'existe plus sous
//! Linux (étape 3) : avec lui partaient `ashpd`, `zbus` et l'asynchrone de près de la moitié de
//! l'arbre.
//!
//! DIAL-1 sous Linux : le portail s'accroche à la fenêtre qu'on lui nomme — sous X11 par son
//! numéro, sous Wayland par une poignée `xdg-foreign` ([`crate::plateforme::parent_wayland`]),
//! gardée vivante tant que le sélecteur est ouvert.

use super::{zenity_kdialog, Choisir, Fichier, Mode};
use crate::plateforme::dbus::{selecteur, Bus};
use crate::plateforme::parent_wayland;
use winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};

/// La fenêtre parente, telle qu'on peut la lire sur le fil de la fenêtre.
enum Parent {
    /// `x11:<numéro en hexadécimal>`.
    X11(String),
    /// À exporter, sur le fil du sélecteur.
    Wayland(parent_wayland::Fenetre),
    Aucun,
}

/// **Ce qui ouvrira le sélecteur**, préparé sur le fil de la fenêtre.
pub(super) fn preparer(
    fenetre: Option<&winit::window::Window>,
    fichier: Fichier,
    mode: Mode,
) -> Choisir {
    let parent = fenetre.map_or(Parent::Aucun, parent);
    Box::new(move || {
        // La poignée vit jusqu'à la fin de ce fil : le sélecteur reste accroché tant qu'il est ouvert.
        let (texte, _exportee) = match parent {
            Parent::X11(t) => (t, None),
            Parent::Wayland(f) => match f.exporter() {
                Ok(e) => (format!("wayland:{}", e.poignee), Some(e)),
                Err(e) => {
                    crate::dire!("[Glucose] sélecteur : sans parent ({e})");
                    (String::new(), None)
                }
            },
            Parent::Aucun => (String::new(), None),
        };
        let demande = selecteur::Demande {
            mode,
            filtres: &fichier.filtres,
            nom: fichier.nom.as_deref(),
            parent: &texte,
        };
        // Sans portail de sélecteur, `zenity` ou `kdialog`, comme `rfd` le faisait ; sans eux,
        // l'erreur dit les trois, et le chemin s'écrira.
        Bus::session()
            .and_then(|mut bus| selecteur::choisir(&mut bus, &demande))
            .or_else(|portail| {
                crate::dire!(
                    "[Glucose] sélecteur : pas de portail ({portail}) ; zenity, sinon kdialog"
                );
                zenity_kdialog::choisir(&fichier, mode).map_err(|e| format!("{portail} ; {e}"))
            })
    })
}

/// **Une question oui / non sans fenêtre de Glucose** (DIAL-5), par `zenity` — ce que `rfd`
/// faisait déjà sous Linux, sans rien de plus : aucun portail ne pose de question. Sans `zenity`,
/// ou s'il échoue, la réponse est « non » : la mise à jour se proposera dans la fenêtre.
pub(super) fn oui_ou_non(titre: &str, question: &str) -> bool {
    std::process::Command::new("zenity")
        .args([
            "--question",
            "--no-markup",
            "--title",
            titre,
            "--text",
            question,
        ])
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Le nom de la fenêtre pour le portail : son numéro sous X11 ; sous Wayland, de quoi l'exporter.
fn parent(fenetre: &winit::window::Window) -> Parent {
    let (Ok(f), Ok(a)) = (fenetre.window_handle(), fenetre.display_handle()) else {
        return Parent::Aucun;
    };
    match (f.as_raw(), a.as_raw()) {
        (RawWindowHandle::Xlib(w), _) => Parent::X11(format!("x11:{:x}", w.window)),
        (RawWindowHandle::Xcb(w), _) => Parent::X11(format!("x11:{:x}", w.window.get())),
        (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
            match parent_wayland::fenetre(d.display, w.surface) {
                Ok(f) => Parent::Wayland(f),
                Err(e) => {
                    crate::dire!("[Glucose] sélecteur : sans parent ({e})");
                    Parent::Aucun
                }
            }
        }
        _ => Parent::Aucun,
    }
}
