//! **Le thème comme donnée** (THEME-1, fiche 218) : chaque couleur de la chrome porte un nom, et
//! un thème est un texte — une couleur par ligne, `bg_canvas  #0d0d0d` —, posé en couches comme
//! les raccourcis (P4, fiche 72) : celle de Glucose (`assets/themes/glucose.txt`), puis ce qui se
//! pose dessus — le papier d'une planche claire (`papier.txt`, fiche 205), le thème de
//! l'utilisateur (`theme.txt`, dans le dossier de l'application).
//!
//! # Comment les meilleurs font
//!
//! VS Code pose `workbench.colorCustomizations` sur le thème choisi, couleur par couleur, chacune
//! nommée (`editor.background`) ; Zed fait de même avec `theme_overrides`. Une couche ne dit que
//! ce qu'elle change ; le reste vient du dessous. C'est la loi des couches de nos raccourcis ; le
//! texte, une ligne par valeur, est leur format — lisible et modifiable par un inconnu qui forke,
//! sans dépendance.
//!
//! # Les noms
//!
//! Le nom d'une couleur est celui de son champ dans [`Theme`] — un seul nom, du code au fichier ;
//! ceux d'une famille portent son nom devant (`storyboard.cadre`, `temps.ambre`), ceux des
//! prédicats de flèche, l'identifiant du prédicat (`predicates.contredit`).

use super::Theme;
use tiny_skia::Color;

/// Le chemin d'un nom à son champ.
type Champ = fn(&mut Theme) -> &mut Color;

/// Chaque couleur du thème, par son nom. L'épreuve `chaque_couleur_du_theme_a_un_nom_et_un_seul`
/// prouve que la table atteint chaque champ de [`Theme`], une fois.
pub(super) const COULEURS: &[(&str, Champ)] = &[
    ("bg_canvas", |t| &mut t.bg_canvas),
    ("bg_header", |t| &mut t.bg_header),
    ("bg_panel", |t| &mut t.bg_panel),
    ("bg_card", |t| &mut t.bg_card),
    ("bg_hover", |t| &mut t.bg_hover),
    ("bg_active", |t| &mut t.bg_active),
    ("border_subtle", |t| &mut t.border_subtle),
    ("border_medium", |t| &mut t.border_medium),
    ("border_accent", |t| &mut t.border_accent),
    ("accent_primary", |t| &mut t.accent_primary),
    ("accent_muted", |t| &mut t.accent_muted),
    ("accent_subtle", |t| &mut t.accent_subtle),
    ("text_primary", |t| &mut t.text_primary),
    ("text_secondary", |t| &mut t.text_secondary),
    ("text_muted", |t| &mut t.text_muted),
    ("text_accent", |t| &mut t.text_accent),
    ("snap_guide", |t| &mut t.snap_guide),
    ("selection_frame", |t| &mut t.selection_frame),
    ("alert", |t| &mut t.alert),
    ("alert_bg", |t| &mut t.alert_bg),
    ("alert_border", |t| &mut t.alert_border),
    ("rubberband_stroke", |t| &mut t.rubberband_stroke),
    ("rubberband_fill", |t| &mut t.rubberband_fill),
    ("handle_fill", |t| &mut t.handle_fill),
    ("handle_outline", |t| &mut t.handle_outline),
    ("arrow_label_bg", |t| &mut t.arrow_label_bg),
    ("arrow_label_text", |t| &mut t.arrow_label_text),
    ("arrow_badge_bg", |t| &mut t.arrow_badge_bg),
    ("arrow_bend", |t| &mut t.arrow_bend),
    ("sticky_yellow_bg", |t| &mut t.sticky_yellow_bg),
    ("sticky_yellow_text", |t| &mut t.sticky_yellow_text),
    ("sticky_shadow", |t| &mut t.sticky_shadow),
    ("card_heading", |t| &mut t.card_heading),
    ("card_subheading", |t| &mut t.card_subheading),
    ("card_body", |t| &mut t.card_body),
    ("card_paper", |t| &mut t.card_paper),
    ("text_selection", |t| &mut t.text_selection),
    ("card_marker", |t| &mut t.card_marker),
    ("link", |t| &mut t.link),
    ("code_bg", |t| &mut t.code_bg),
    ("minimap_bg", |t| &mut t.minimap_bg),
    ("minimap_border", |t| &mut t.minimap_border),
    ("minimap_viewport", |t| &mut t.minimap_viewport),
    ("minimap_viewport_fond", |t| &mut t.minimap_viewport_fond),
    ("minimap_element", |t| &mut t.minimap_element),
    ("toast_bg", |t| &mut t.toast_bg),
    ("toast_border", |t| &mut t.toast_border),
    ("toast_text", |t| &mut t.toast_text),
    ("dock_grip_inactive", |t| &mut t.dock_grip_inactive),
    ("dock_grip_active", |t| &mut t.dock_grip_active),
    ("input_bg", |t| &mut t.input_bg),
    ("btn_bg", |t| &mut t.btn_bg),
    ("btn_border", |t| &mut t.btn_border),
    ("badge_bg", |t| &mut t.badge_bg),
    ("badge_text", |t| &mut t.badge_text),
    ("success", |t| &mut t.success),
    ("danger", |t| &mut t.danger),
    ("domain_fallback", |t| &mut t.domain_fallback),
    ("predicates.est_precurseur", |t| &mut t.predicates[0]),
    ("predicates.contredit", |t| &mut t.predicates[1]),
    ("predicates.herite_de", |t| &mut t.predicates[2]),
    ("predicates.inspire", |t| &mut t.predicates[3]),
    ("predicates.depend_de", |t| &mut t.predicates[4]),
    ("predicates.illustre", |t| &mut t.predicates[5]),
    ("code.commentaire", |t| &mut t.code.commentaire),
    ("code.chaine", |t| &mut t.code.chaine),
    ("code.nombre", |t| &mut t.code.nombre),
    ("code.mot", |t| &mut t.code.mot),
    ("temps.ambre", |t| &mut t.temps.ambre),
    ("temps.voile", |t| &mut t.temps.voile),
    ("temps.encre", |t| &mut t.temps.encre),
    ("temps.filet", |t| &mut t.temps.filet),
    ("temps.fond", |t| &mut t.temps.fond),
    ("storyboard.cadre", |t| &mut t.storyboard.cadre),
    ("storyboard.bord", |t| &mut t.storyboard.bord),
    ("storyboard.bande", |t| &mut t.storyboard.bande),
    ("storyboard.badge", |t| &mut t.storyboard.badge),
    ("storyboard.numero", |t| &mut t.storyboard.numero),
    ("storyboard.texte", |t| &mut t.storyboard.texte),
];

const N: Color = Color::TRANSPARENT;

const TEMPS_VIERGE: super::CouleursDuTemps = super::CouleursDuTemps {
    ambre: N,
    voile: N,
    encre: N,
    filet: N,
    fond: N,
};

const STORYBOARD_VIERGE: super::CouleursDuStoryboard = super::CouleursDuStoryboard {
    cadre: N,
    bord: N,
    bande: N,
    badge: N,
    numero: N,
    texte: N,
};

/// Une ligne qu'une couche ne sait pas lire.
#[derive(Debug, Clone, PartialEq)]
pub struct Faute {
    /// Son numéro, à partir de 1, comme dans un éditeur de texte.
    pub ligne: usize,
    pub raison: String,
}

impl Faute {
    /// **Les fautes d'une couche, en une phrase** : la première, avec son numéro, et combien
    /// d'autres — `None` s'il n'y en a pas.
    pub fn dire(fautes: &[Faute]) -> Option<String> {
        let f = fautes.first()?;
        let autres = fautes.len() - 1;
        let et = if autres > 0 {
            format!(" (et {})", glucose_core::compter::compte(autres, "autre"))
        } else {
            String::new()
        };
        Some(format!("ligne {} : {}{et}", f.ligne, f.raison))
    }
}

impl Theme {
    /// **Un thème sans couleur** : chaque champ transparent, avant que la couche de Glucose ne
    /// les dise tous (l'épreuve `la_couche_de_glucose_dit_chaque_couleur`).
    pub(super) fn vierge() -> Self {
        Self {
            bg_canvas: N,
            bg_header: N,
            bg_panel: N,
            bg_card: N,
            bg_hover: N,
            bg_active: N,
            border_subtle: N,
            border_medium: N,
            border_accent: N,
            accent_primary: N,
            accent_muted: N,
            accent_subtle: N,
            text_primary: N,
            text_secondary: N,
            text_muted: N,
            text_accent: N,
            snap_guide: N,
            selection_frame: N,
            alert: N,
            alert_bg: N,
            alert_border: N,
            rubberband_stroke: N,
            rubberband_fill: N,
            handle_fill: N,
            handle_outline: N,
            arrow_label_bg: N,
            arrow_label_text: N,
            arrow_badge_bg: N,
            arrow_bend: N,
            sticky_yellow_bg: N,
            sticky_yellow_text: N,
            sticky_shadow: N,
            card_heading: N,
            card_subheading: N,
            card_body: N,
            card_paper: N,
            texte_nu: false,
            feuille_entiere: false,
            lumiere_de_loin: false,
            text_selection: N,
            card_marker: N,
            link: N,
            code_bg: N,
            code: super::EncresDuCode::unies(N),
            minimap_bg: N,
            minimap_border: N,
            minimap_viewport: N,
            minimap_viewport_fond: N,
            minimap_element: N,
            toast_bg: N,
            toast_border: N,
            toast_text: N,
            dock_grip_inactive: N,
            dock_grip_active: N,
            input_bg: N,
            btn_bg: N,
            btn_border: N,
            badge_bg: N,
            badge_text: N,
            success: N,
            danger: N,
            domain_fallback: N,
            predicates: [N; 6],
            temps: TEMPS_VIERGE,
            storyboard: STORYBOARD_VIERGE,
        }
    }

    /// **Pose une couche sur ce thème** : chaque ligne `nom  #rrggbb` (ou `#rrggbbaa`, l'opacité
    /// en dernier, comme en CSS) remplace cette couleur ; une ligne vide ou qui commence par `#`
    /// ne dit rien. Une ligne fausse ne change rien et se rend, avec son numéro : le reste de la
    /// couche s'applique quand même.
    pub fn poser(&mut self, couche: &str) -> Vec<Faute> {
        let mut fautes = Vec::new();
        for (rang, ligne) in couche.lines().enumerate() {
            let ligne = ligne.trim();
            if ligne.is_empty() || ligne.starts_with('#') {
                continue;
            }
            if let Err(raison) = self.poser_une_ligne(ligne) {
                fautes.push(Faute {
                    ligne: rang + 1,
                    raison,
                });
            }
        }
        fautes
    }

    fn poser_une_ligne(&mut self, ligne: &str) -> Result<(), String> {
        let mut mots = ligne.split_whitespace();
        let (nom, valeur) = (mots.next().unwrap_or(""), mots.next());
        let Some(valeur) = valeur else {
            return Err(format!("« {nom} » sans couleur"));
        };
        if let Some(reste) = mots.next() {
            return Err(format!("« {reste} » de trop après la couleur"));
        }
        let Some((_, champ)) = COULEURS.iter().find(|(n, _)| *n == nom) else {
            return Err(format!("aucune couleur ne s'appelle « {nom} »"));
        };
        *champ(self) = couleur(valeur)
            .ok_or_else(|| format!("« {valeur} » n'est pas une couleur (#rrggbb ou #rrggbbaa)"))?;
        Ok(())
    }

    /// **Le thème entier, écrit comme une couche** : chaque couleur, dans l'ordre de la table.
    /// Relu par [`Theme::poser`], il redonne le même thème.
    pub fn ecrire(&self) -> String {
        let mut copie = self.clone();
        COULEURS
            .iter()
            .map(|(nom, champ)| format!("{nom:<25} {}\n", hexadecimal(*champ(&mut copie))))
            .collect()
    }

    /// **Son empreinte** : chaque couleur de la table, au bit près, et « Texte nu » (THEME-2) — ce qu'une texture
    /// garde dans sa clé pour se refaire quand le thème change.
    pub fn empreinte(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut copie = self.clone();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (_, champ) in COULEURS {
            let c = *champ(&mut copie);
            [c.red(), c.green(), c.blue(), c.alpha()]
                .map(f32::to_bits)
                .hash(&mut h);
        }
        self.texte_nu.hash(&mut h);
        self.feuille_entiere.hash(&mut h);
        self.lumiere_de_loin.hash(&mut h);
        h.finish()
    }

    /// **Les textes éclairent-ils de loin ?** (fiche 675) Nus seulement : un papier couvrirait leur lumière.
    pub fn eclaire(&self) -> bool {
        self.texte_nu && self.lumiere_de_loin
    }

    /// **La couleur de ce nom** dans la table (THEME-2), ou rien.
    pub fn couleur_nommee(&self, nom: &str) -> Option<Color> {
        let mut copie = self.clone();
        COULEURS
            .iter()
            .find(|(n, _)| *n == nom)
            .map(|(_, champ)| *champ(&mut copie))
    }

    /// **Ce qui le distingue de `dessous`, écrit comme une couche** (PRESET-3) : relu sur
    /// `dessous` par [`Theme::poser`], il redonne le même thème — comme
    /// [`crate::dock::Disposition::ecrire`].
    pub fn ecrire_sur(&self, dessous: &Theme) -> String {
        let sous = dessous.ecrire();
        self.ecrire()
            .lines()
            .zip(sous.lines())
            .filter(|(ligne, sienne)| ligne != sienne)
            .map(|(ligne, _)| format!("{ligne}\n"))
            .collect()
    }
}

/// **Les couleurs de l'interface, dites en français** (THEME-2, fiche 221) : chaque nom de la
/// table, dans son ordre, et ce qu'il peint (`assets/themes/noms.txt`).
pub fn les_couleurs_dites() -> Vec<(&'static str, &'static str)> {
    include_str!("../../assets/themes/noms.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(' '))
        .map(|(nom, dit)| (nom, dit.trim()))
        .collect()
}

/// **Cette couche, une couleur changée** (THEME-2, fiche 221) : la ligne de ce nom devient
/// `nom  #rrggbb`, à sa place — ses doublons partent —, ou s'ajoute à la fin ; `None` la retire, et
/// la couleur du dessous revient. Le reste, commentaires et lignes fausses compris, ne bouge pas :
/// c'est son texte.
pub fn avec_la_couleur(couche: &str, nom: &str, couleur: Option<Color>) -> String {
    let neuve = couleur.map(|c| format!("{nom:<25} {}", hexadecimal(c)));
    let mut posee = false;
    let mut lignes = Vec::new();
    for ligne in couche.lines() {
        if ligne.split_whitespace().next() != Some(nom) {
            lignes.push(ligne.to_string());
            continue;
        }
        if let (false, Some(neuve)) = (posee, &neuve) {
            lignes.push(neuve.clone());
        }
        posee = true;
    }
    if let (false, Some(neuve)) = (posee, neuve) {
        lignes.push(neuve);
    }
    lignes.iter().map(|l| format!("{l}\n")).collect()
}

/// La couleur écrite, opacité comprise, par la lecture commune
/// ([`glucose_core::couleur::ecrite::lire`]).
fn couleur(texte: &str) -> Option<Color> {
    let [r, g, b, a] = glucose_core::couleur::ecrite::lire(texte)?;
    Some(Color::from_rgba8(r, g, b, a))
}

/// La couleur en `#rrggbb`, ou `#rrggbbaa` si elle n'est pas opaque.
pub fn hexadecimal(c: Color) -> String {
    let c = c.to_color_u8();
    let rvb = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
    if c.alpha() == 255 {
        rvb
    } else {
        format!("{rvb}{:02x}", c.alpha())
    }
}

#[cfg(test)]
#[path = "couche_tests.rs"]
mod tests;
