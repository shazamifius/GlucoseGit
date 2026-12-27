//! **La bande vivante** (fiche 277, chantier B) : l'autre espace de la bande des rideaux,
//! dessiné pour de vrai par un second rendu (`Renderer::tableau_cible`), hors écran, dans un
//! tampon à la taille de la zone ; gardé tant que (tableau, version du document, taille, thème)
//! ne changent pas. Il ne vit que tant que la bande se montre.

use super::rideaux::{bande, Boite, LANGUETTE, LISERE};
use super::UiState;
use crate::renderer::atelier::{Atelier, Partage};
use crate::renderer::{PolicesDuRendu, Renderer};
use crate::theme::Theme;
use glucose_core::membrane_focus::{fit_viewport, ScreenSize};
use glucose_core::store::Store;
use tiny_skia::Pixmap;

type Cle = (String, Option<String>, u64, (u32, u32), u64, u32);

#[derive(Default)]
pub struct BandeVivante {
    rendu: Option<Box<Renderer>>,
    pixmap: Option<std::rc::Rc<Pixmap>>,
    cle: Option<Cle>,
    dessins: u64,
    origine: (f32, f32),
    /// Où le second rendu lit les octets des photos : ceux de la scène (fiche 277, bande
    /// vivante) — sans eux, une photo de l'autre espace restait un cadre « Image […] ».
    partage: Partage,
    /// Les polices de la scène : le second rendu ne les relit pas (46 ms à sa première image).
    polices: Option<PolicesDuRendu>,
}

impl BandeVivante {
    /// Le rendu de la scène prête à la bande ses objets et ses aperçus (appelée à chaque image
    /// par ce qui pose la chrome : deux `Arc` clonés).
    /// Les polices que la scène a prêtées à la bande (pour les épreuves).
    #[cfg(test)]
    pub(crate) fn polices_pretees(&self) -> Option<&PolicesDuRendu> {
        self.polices.as_ref()
    }

    /// Le second rendu, pour les épreuves.
    #[cfg(test)]
    pub(crate) fn rendu_mut(&mut self) -> Option<&mut Renderer> {
        self.rendu.as_deref_mut()
    }

    /// Les fils qui décodent les photos de la bande, quand elle se montre.
    pub(crate) fn atelier(&self) -> Option<&Atelier> {
        self.rendu.as_deref().map(|r| &r.magasin.atelier)
    }

    pub fn partager(&mut self, partage: Partage, polices: PolicesDuRendu) {
        self.partage = partage;
        self.polices = Some(polices);
    }

    fn retirer(&mut self) {
        self.rendu = None;
        self.pixmap = None;
        self.cle = None;
    }
}

/// Là où l'autre espace se montre : la bande, moins son liseré, son titre et la colonne des
/// languettes.
pub fn zone(ui: &UiState, ecran: (f32, f32)) -> Option<Boite> {
    let (x, y, w, h) = bande(ui, ecran)?;
    let s = ui.scale();
    let (dx, dy) = (
        LISERE * s,
        super::rideaux::onglets::en_tete(ui.rideaux.as_ref()?, s),
    );
    let largeur = w - dx - LANGUETTE.0 * s;
    (largeur >= 8.0 && h > dy + 8.0).then_some((x + dx, y + dy, largeur, h - dy))
}

/// Ce que la vue doit tenir : la membrane (et ce qu'elle contient), ou tout le tableau.
fn cadre(
    store: &Store,
    tableau: &str,
    membrane: Option<&str>,
) -> Option<glucose_core::geometry::Rect> {
    match membrane {
        Some(m) => Some(store.board(tableau)?.annotation(m)?.bounds()),
        None => store.content_bounds(tableau),
    }
}

/// **Tient le tampon de l'autre espace à jour**, depuis son cache si rien n'a changé.
pub fn peindre(ui: &mut UiState, store: &Store, theme: &Theme, ecran: (f32, f32)) {
    let cible = zone(ui, ecran).zip(ui.rideaux.as_ref().and_then(|r| r.tableau.clone()));
    let Some((z, (tableau, membrane))) = cible else {
        ui.bande_vivante.retirer();
        return;
    };
    let taille = ((z.2.ceil() as u32).max(1), (z.3.ceil() as u32).max(1));
    let cle = (
        tableau.clone(),
        membrane.clone(),
        store.version,
        taille,
        theme.empreinte(),
        ui.scale().to_bits(),
    );
    if ui.bande_vivante.cle.as_ref() == Some(&cle) {
        return;
    }
    let Some(mut tampon) = Pixmap::new(taille.0, taille.1) else {
        ui.bande_vivante.retirer();
        return;
    };
    // Un rideau neuf est vide : sans rien à tenir, la vue reste celle d'un tableau neuf.
    let ecran_vue = ScreenSize {
        width: f64::from(taille.0),
        height: f64::from(taille.1),
    };
    let vue = cadre(store, &tableau, membrane.as_deref())
        .map_or_else(Default::default, |r| fit_viewport(r, ecran_vue, 0.04));
    // Des marques à elle : sans elles, le temps passé ici (la création du second rendu, 46 ms
    // avant le partage des polices) tombait dans le poste `recolte` du rendu qui suit.
    crate::perf::stage("bande_avant");
    let mut rendu = ui.bande_vivante.rendu.take().unwrap_or_else(|| {
        Box::new(match ui.bande_vivante.polices.clone() {
            Some(p) => Renderer::avec_les_polices(p),
            None => Renderer::new(),
        })
    });
    crate::perf::stage("bande_rendu_pris");
    rendu.tableau_cible = Some(tableau);
    rendu
        .magasin
        .atelier
        .partager_avec(ui.bande_vivante.partage.clone());
    rendu.theme = theme.clone();
    // Seule la membrane, entière : ce qui l'entoure est sous le masque du focus (celui de la
    // scène, pas un rognage de plus). Le fond du thème vient d'être remis : le focus se refait.
    rendu.focus = Default::default();
    rendu.focus.cacher_le_dehors = true;
    rendu.regler_le_focus(store, membrane.as_deref());
    crate::perf::stage("bande_focus");
    let complet = rendu.rendre_la_bande(&mut tampon.as_mut(), store, ui, vue);
    crate::perf::stage("bande_peinte");
    let bv = &mut ui.bande_vivante;
    bv.rendu = Some(rendu);
    bv.pixmap = Some(std::rc::Rc::new(tampon));
    bv.dessins += 1;
    bv.origine = (z.0, z.1);
    // Une image encore attendue : on repeint à la suivante.
    bv.cle = complet.then_some(cle);
}

/// Ce que la bande vivante donne à poser, quand elle est là.
pub(super) fn morceau(ui: &UiState) -> Option<super::chrome::Morceau<'_>> {
    let bv = &ui.bande_vivante;
    Some(super::chrome::Morceau::Tampon {
        nom: "bande-vivante",
        dessins: bv.dessins,
        pixmap: bv.pixmap.as_ref()?,
        origine: bv.origine,
        melange: glucose_core::report::Melange::Composer,
        opacite: 1.0,
    })
}

#[cfg(test)]
mod tests;
