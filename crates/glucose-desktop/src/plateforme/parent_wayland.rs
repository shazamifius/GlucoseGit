//! **La fenêtre de Glucose, nommée pour un autre programme** (`xdg-foreign`) : sous Wayland, une
//! fenêtre n'a pas de numéro que tout le monde voit, comme sous X11. Pour que la fenêtre de fichier
//! du portail s'accroche à la nôtre (DIAL-1), Glucose demande au compositeur une **poignée** — une
//! chaîne que le portail lui rend pour retrouver la fenêtre —, valable tant que l'objet exporté
//! vit. La version 2 du protocole d'abord, la 1 sinon ; un compositeur sans aucune des deux : pas
//! de parent, le portail ouvre sa fenêtre seule.
//!
//! Se branche, comme le pavé et le presse-papiers, sur **la connexion même de la fenêtre**
//! (`Backend::from_foreign_display`), sur une file à lui.

use std::ffi::c_void;
use std::ptr::NonNull;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::foreign::zv1::client::{
    zxdg_exported_v1::{self, ZxdgExportedV1},
    zxdg_exporter_v1::ZxdgExporterV1,
};
use wayland_protocols::xdg::foreign::zv2::client::{
    zxdg_exported_v2::{self, ZxdgExportedV2},
    zxdg_exporter_v2::ZxdgExporterV2,
};

/// La fenêtre, prête à être exportée — sur un autre fil : l'exporter attend le compositeur.
pub struct Fenetre {
    connexion: Connection,
    surface: WlSurface,
}

/// **La fenêtre dont `surface` est la surface**, sur l'affichage `affichage` de `winit`.
///
/// # Sûreté
///
/// `affichage` et `surface` sont ceux, vivants, de la fenêtre de `winit`, qui vit autant que
/// Glucose : la fenêtre de fichier qu'on lui accroche ne lui survit pas.
pub fn fenetre(affichage: NonNull<c_void>, surface: NonNull<c_void>) -> Result<Fenetre, String> {
    // SAFETY : voir ci-dessus.
    let backend = unsafe {
        wayland_client::backend::Backend::from_foreign_display(affichage.as_ptr().cast())
    };
    let connexion = Connection::from_backend(backend);
    // SAFETY : la surface de `winit` vit autant que sa fenêtre.
    let id = unsafe {
        wayland_client::backend::ObjectId::from_ptr(WlSurface::interface(), surface.as_ptr().cast())
    }
    .map_err(|_| "la surface de la fenêtre ne se lit pas".to_string())?;
    let surface = WlSurface::from_id(&connexion, id).map_err(|e| e.to_string())?;
    Ok(Fenetre { connexion, surface })
}

/// **Une fenêtre exportée** : sa poignée, valable tant que ceci vit.
pub struct Exportee {
    pub poignee: String,
    objet: Objet,
    connexion: Connection,
}

enum Objet {
    V2(ZxdgExportedV2),
    V1(ZxdgExportedV1),
}

impl Fenetre {
    /// **Demande sa poignée au compositeur.**
    pub fn exporter(self) -> Result<Exportee, String> {
        let (globaux, mut file) = registry_queue_init::<Etat>(&self.connexion)
            .map_err(|e| format!("la liste du compositeur ne se lit pas ({e})"))?;
        let qh = file.handle();
        let objet = if let Ok(e) = globaux.bind::<ZxdgExporterV2, _, _>(&qh, 1..=1, ()) {
            let o = Objet::V2(e.export_toplevel(&self.surface, &qh, ()));
            e.destroy();
            o
        } else {
            let e: ZxdgExporterV1 = globaux
                .bind(&qh, 1..=1, ())
                .map_err(|_| "le compositeur ne connaît pas xdg-foreign".to_string())?;
            let o = Objet::V1(e.export(&self.surface, &qh, ()));
            e.destroy();
            o
        };
        let mut etat = Etat::default();
        file.roundtrip(&mut etat).map_err(|e| e.to_string())?;
        let poignee = etat
            .poignee
            .ok_or("le compositeur n'a pas donné de poignée")?;
        Ok(Exportee {
            poignee,
            objet,
            connexion: self.connexion,
        })
    }
}

impl Drop for Exportee {
    fn drop(&mut self) {
        match &self.objet {
            Objet::V2(o) => o.destroy(),
            Objet::V1(o) => o.destroy(),
        }
        let _ = self.connexion.flush();
    }
}

#[derive(Default)]
struct Etat {
    poignee: Option<String>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Etat {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgExporterV2, ()> for Etat {
    fn event(
        _: &mut Self,
        _: &ZxdgExporterV2,
        _: <ZxdgExporterV2 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgExporterV1, ()> for Etat {
    fn event(
        _: &mut Self,
        _: &ZxdgExporterV1,
        _: <ZxdgExporterV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgExportedV2, ()> for Etat {
    fn event(
        etat: &mut Self,
        _: &ZxdgExportedV2,
        evenement: zxdg_exported_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = evenement {
            etat.poignee = Some(handle);
        }
    }
}

impl Dispatch<ZxdgExportedV1, ()> for Etat {
    fn event(
        etat: &mut Self,
        _: &ZxdgExportedV1,
        evenement: zxdg_exported_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v1::Event::Handle { handle } = evenement {
            etat.poignee = Some(handle);
        }
    }
}
