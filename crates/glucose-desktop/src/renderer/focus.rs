//! **MEMB-2 — ce que le rendu montre en mode Focus** : la membrane focalisée, son contenu, et
//! rien d'autre, sur un fond à sa couleur.
//!
//! Le masque se calcule une fois par état du document
//! ([`glucose_core::membrane_focus::masque_du_focus`]) et se lit là où le rendu choisit ce
//! qu'il dessine — le culling de [`super::Renderer`] : toutes les passes, sur les deux voies,
//! en héritent sans avoir à le savoir. Le clic et la sélection au rectangle le lisent aussi :
//! ce qu'on ne voit pas ne s'attrape pas.
//!
//! Rien n'est retiré du document : le focus cache, il ne détruit pas.

use glucose_core::membrane_focus::{focus_background, masque_du_focus, MasqueFocus};
use glucose_core::store::Store;
use tiny_skia::Color;

/// Le focus tel que le rendu le tient : le masque de l'image, et l'état qui l'a produit.
#[derive(Debug, Default)]
pub struct FocusDuRendu {
    /// (tableau, membrane, version du document) → masque.
    courant: Option<((String, String, u64), MasqueFocus)>,
    /// Le fond du thème, gardé pendant que le focus le teinte.
    fond_de_base: Option<Color>,
    /// **Le dehors se cache-t-il au dessin ?** (🐞 87, le chef, 10/12 : « retrouver les membranes
    /// visibles ») Non pour la scène : les membranes et les textes du dehors se dessinent, et ne
    /// s'attrapent pas. Oui pour la bande vivante, qui montre « la membrane seule ».
    pub cacher_le_dehors: bool,
}

impl FocusDuRendu {
    pub fn masque(&self) -> Option<&MasqueFocus> {
        self.courant.as_ref().map(|(_, m)| m)
    }

    /// La membrane focalisée, s'il y en a une.
    pub fn membrane(&self) -> Option<&str> {
        self.courant.as_ref().map(|((_, m, _), _)| m.as_str())
    }

    /// Retire des rangs **à dessiner** ce que le focus cache — seulement si le dehors se cache au
    /// dessin ([`Self::cacher_le_dehors`]). Hors focus, ne touche à rien.
    pub fn filtrer(&self, rangs: &mut Vec<u32>) {
        if self.cacher_le_dehors {
            self.filtrer_pour_la_main(rangs);
        }
    }

    /// Retire des rangs **à attraper** ce que le focus met dehors : on ne prend jamais ce qui
    /// n'est pas dans la membrane focalisée, qu'il se dessine ou non.
    pub fn filtrer_pour_la_main(&self, rangs: &mut Vec<u32>) {
        if let Some(m) = self.masque() {
            rangs.retain(|&r| m.permis.get(r as usize).copied().unwrap_or(false));
        }
    }

    /// Cet élément se voit-il ? Toujours vrai hors focus.
    pub fn laisse_voir(&self, id: &str) -> bool {
        self.masque().is_none_or(|m| m.laisse_voir(id))
    }
}

impl super::Renderer {
    /// Règle le focus de l'image à venir : la membrane focalisée, ou aucune. Ne recalcule le
    /// masque que si le tableau, la membrane ou le document ont changé.
    pub fn regler_le_focus(&mut self, store: &Store, membrane: Option<&str>) {
        let cle = membrane.map(|m| {
            (
                self.cible(store).map_or_else(String::new, |b| b.id.clone()),
                m.to_string(),
                store.version,
            )
        });
        if cle.as_ref() == self.focus.courant.as_ref().map(|(c, _)| c) {
            return;
        }
        let masque = membrane.and_then(|m| self.cible(store).and_then(|b| masque_du_focus(b, m)));
        self.focus.courant = cle.zip(masque);
        let base = *self.focus.fond_de_base.get_or_insert(self.theme.bg_canvas);
        self.theme.bg_canvas = match self.focus.masque() {
            Some(m) => {
                // La teinte qu'elle montre : la sienne, ou le gris d'une membrane sans couleur.
                let (r, g, b) = super::scene::membranes::teinte_de_membrane(m.couleur.as_deref());
                teinte(base, &format!("#{r:02x}{g:02x}{b:02x}"))
            }
            None => {
                self.focus.fond_de_base = None;
                base
            }
        };
    }
}

/// Le fond de la scène teint de la couleur de la membrane — la règle du noyau, en couleur.
fn teinte(base: Color, couleur: &str) -> Color {
    let c = base.to_color_u8();
    let hex = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
    let melange = focus_background(Some(couleur), Some(&hex), None);
    let canal = |i: usize| {
        melange
            .get(i..i + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
    };
    match (canal(1), canal(3), canal(5)) {
        (Some(r), Some(g), Some(b)) => Color::from_rgba8(r, g, b, 255),
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le fond part vers la couleur de la membrane, sans l'atteindre : le contenu reste lisible.
    #[test]
    fn test_la_teinte_part_vers_la_membrane_sans_l_atteindre() {
        let base = Color::from_rgba8(13, 13, 13, 255);
        let t = teinte(base, "#ff0000").to_color_u8();
        // Chaque canal fait 16 % du chemin vers la membrane (la règle du noyau) : le rouge
        // monte de 13 vers 255, le vert et le bleu descendent de 13 vers 0.
        assert_eq!((t.red(), t.green(), t.blue()), (52, 11, 11), "{t:?}");
        assert_eq!(
            teinte(base, "pas une couleur"),
            base,
            "une couleur illisible laisse le fond"
        );
    }

    /// **🐞 87 — en focus, le dehors se dessine, et ne s'attrape pas** (le chef, 10/12 : les
    /// textes du dehors se voyaient, les membranes non — « retrouver les membranes visibles ») ;
    /// la bande vivante, elle, garde « la membrane seule ».
    #[test]
    fn test_87_en_focus_le_dehors_se_dessine_et_ne_s_attrape_pas() {
        use glucose_core::types::{Annotation, Viewport};
        let mut store = Store::new("P");
        let t = store.project.active_board_id.clone();
        store.add_annotation(&t, Annotation::membrane("A", 0.0, 0.0, 400.0, 300.0));
        store.add_annotation(&t, Annotation::membrane("B", 600.0, 0.0, 400.0, 300.0));
        store.add_annotation(&t, Annotation::text("tA", 40.0, 60.0, "dans A"));
        store.add_annotation(&t, Annotation::text("tB", 640.0, 60.0, "dans B"));
        store.add_annotation(&t, Annotation::text("tC", 200.0, 380.0, "libre dehors"));
        let rendre = |cacher: bool| {
            let mut rendu = crate::renderer::Renderer::new();
            rendu.tableau_cible = Some(t.clone());
            rendu.focus.cacher_le_dehors = cacher;
            rendu.regler_le_focus(&store, Some("A"));
            let mut pm = tiny_skia::Pixmap::new(1000, 450).unwrap();
            let ui = crate::ui::UiState::default();
            let vue = Viewport {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
            };
            rendu.rendre_la_bande(&mut pm.as_mut(), &store, &ui, vue);
            let fond = pm.pixel(990, 440).unwrap();
            let encre = move |x0: u32, y0: u32, x1: u32, y1: u32| {
                (y0..y1).any(|y| (x0..x1).any(|x| pm.pixel(x, y).unwrap() != fond))
            };
            (
                encre(10, 10, 390, 290),
                encre(610, 10, 990, 290),
                encre(200, 380, 440, 430),
                rendu,
            )
        };
        let (a, b, c, rendu) = rendre(false);
        assert!(a, "la membrane focalisée se dessine");
        assert!(b, "la membrane du dehors se dessine, comme les textes");
        assert!(c, "le texte du dehors se dessine");
        let mut rangs: Vec<u32> = (0..5).collect();
        rendu.focus.filtrer_pour_la_main(&mut rangs);
        assert_eq!(rangs.len(), 2, "mais la main n'attrape que A et son texte");
        let (a, b, c, _) = rendre(true);
        assert!(
            (a, b, c) == (true, false, false),
            "la bande garde la membrane seule"
        );
    }
}
