//! Les boutons de la barre supérieure : leur **place**, puis leur dessin.
//!
//! # Une seule liste, lue deux fois (loi L4)
//!
//! [`layout_topbar`] produit la liste des boutons — chacun avec son rectangle, son icône et
//! son action ; le dessin et le test de clic lisent **cette** liste. Il devient impossible
//! qu'un bouton ne clique pas là où il est dessiné.
//!
//! Les largeurs sont **mesurées** sur le libellé, jamais des littéraux calibrés à l'œil :
//! c'est le premier changement de police qui l'a imposé (R-51), quand « Trans-domaines » a
//! débordé de son cadre.

use super::{ActiveTool, UiAction, UiState};
use crate::icons::IconType;
use crate::typography::{Face, Typography};
use glucose_core::store::Ouverture;

/// Corps du libellé d'un bouton d'action de la barre d'outils.
pub(crate) const ACTION_LABEL_FONT: f32 = 12.0;
/// Abscisse du libellé dans un bouton d'action : la marge de l'icône, l'icône, son écart.
pub(crate) const ACTION_LABEL_X: f32 = 26.0;
/// Marge entre la fin du libellé et le bord droit d'un bouton d'action.
pub(crate) const ACTION_LABEL_PAD_RIGHT: f32 = 10.0;

/// Largeur d'un bouton d'action pour `label`, à l'échelle `s`.
///
/// Le libellé est **mesuré**, pas supposé : les largeurs étaient des littéraux calibrés à
/// l'œil sur une police donnée, et le premier changement de police (R-51) a fait déborder
/// « Trans-domaines » de son cadre. Il est mesuré en gras — la graisse du bouton actif, la
/// plus large — pour qu'un bouton ne change pas de taille quand on le bascule.
fn action_button_width(typo: &Typography, label: &str, s: f32) -> f32 {
    let (text_w, _) = typo.measure_text(label, ACTION_LABEL_FONT * s, Face::Bold);
    (ACTION_LABEL_X + ACTION_LABEL_PAD_RIGHT) * s + text_w
}

#[derive(Debug, Clone)]
pub struct TopbarButtonDef {
    pub action: UiAction,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub icon: IconType,
    /// Le libellé montré : vide quand la barre ne garde que les icônes.
    pub label: &'static str,
    /// **Le nom du bouton, toujours**, quelle que soit la densité : le rail l'écrit à côté
    /// de l'icône (fiche 58) — trois icônes de Tauri se ressemblent trop pour se passer de lui.
    pub nom: &'static str,
    pub active: bool,
    pub is_tool: bool,
    /// Ce qu'il ferait est refusé ici ([`eteint`]).
    pub eteint: bool,
    /// Le petit nombre posé sur le bouton : combien de demandes attendent (0 : rien).
    pub attend: usize,
}

impl TopbarButtonDef {
    /// **Ce qu'il vit à l'image** : un bouton éteint ne s'allume pas sous la souris.
    pub(crate) fn etat(&self, survole: bool) -> crate::params::ButtonState {
        crate::params::ButtonState {
            active: self.active,
            hover: survole && !self.eteint,
            eteint: self.eteint,
        }
    }
}

/// **Un libellé mesuré** : la largeur du bouton, ce qu'il montre, et son nom.
#[derive(Clone, Copy)]
struct Libelle {
    largeur: f32,
    montre: &'static str,
    nom: &'static str,
}

pub struct TopbarLayout {
    pub buttons: Vec<TopbarButtonDef>,
    pub separators: Vec<f32>,
    pub img_badge: Option<(f32, String)>,
}

/// La règle graduée sur laquelle les boutons se posent : elle avance, et retient ce qu'elle
/// a posé.
///
/// # Pourquoi ce type existe
///
/// Poser un bouton demandait dix lignes dont six ne disaient rien — `y`, `h`, `is_tool`,
/// `active: false`, `label: ""` — répétées quinze fois, et le curseur avançait à la main
/// entre chacune. C'est la répétition structurelle que la fiche 05 § 1 nomme comme la
/// première cause de laideur : on ne voyait plus la barre, seulement ses champs.
///
/// Ici la règle connaît ce qui ne change pas — l'échelle, les hauteurs, la largeur de la
/// fenêtre — et chaque groupe de la barre tient en quelques lignes qui disent **ce qu'il
/// contient**.
struct Regle<'a> {
    boutons: Vec<TopbarButtonDef>,
    separateurs: Vec<f32>,
    /// Où le prochain bouton se pose.
    x: f32,
    s: f32,
    /// Le côté d'un outil carré et son ordonnée.
    outil: (f32, f32),
    /// La hauteur d'un bouton d'action et son ordonnée.
    action: (f32, f32),
    typo: &'a Typography,
    /// Un lecteur regarde : les boutons qui posent ou rangent sont éteints.
    lecteur: bool,
    /// Dans un rideau ouvert, qui ne contient que des nœuds : le dossier est éteint.
    que_des_noeuds: bool,
    /// Combien de boutons ont cédé leur mot, dans l'ordre de [`CEDENT`].
    muets: usize,
}

/// **Qui cède son mot quand la barre ne tient pas**, du premier au dernier : ce qui n'existe pas encore, les tiroirs de droite,
/// puis ce que son icône dit le mieux. « Ranger » et « Trier » se ressemblent : ils le gardent longtemps.
static CEDENT: [UiAction; 13] = [
    UiAction::TransDomain,
    UiAction::ToggleDomains,
    UiAction::TogglePreset,
    UiAction::TogglePlugins,
    UiAction::ToggleMagnet,
    UiAction::ToggleTimer,
    UiAction::ToggleStoryboard,
    UiAction::ToggleTimeMachine,
    UiAction::AddImages,
    UiAction::ExportMenu,
    UiAction::ToggleCollab,
    UiAction::Organize,
    UiAction::Ranger,
];

impl<'a> Regle<'a> {
    fn nouvelle(ui: &UiState, typo: &'a Typography, muets: usize) -> Self {
        let s = ui.scale();
        // Les boutons se centrent sur la barre sous la barre d'état (BORD-1).
        let marge = ui.marge_du_haut();
        let topbar_h = ui.topbar_height() - marge;
        let cote = 30.0 * s;
        let haut_action = 28.0 * s;
        Self {
            lecteur: regarde(ui),
            que_des_noeuds: que_des_noeuds(ui),
            boutons: Vec::new(),
            separateurs: Vec::new(),
            x: 100.0 * s,
            s,
            outil: (cote, marge + (topbar_h - cote) / 2.0),
            action: (haut_action, marge + (topbar_h - haut_action) / 2.0),
            typo,
            muets,
        }
    }

    /// La largeur d'un bouton d'action et le libellé qu'il gardera : un bouton sans libellé
    /// est carré comme un outil.
    fn mesurer(&self, action: &UiAction, nom: &'static str) -> Libelle {
        let (largeur, montre) = if CEDENT[..self.muets].contains(action) {
            (self.outil.0, "")
        } else {
            (action_button_width(self.typo, nom, self.s), nom)
        };
        Libelle {
            largeur,
            montre,
            nom,
        }
    }

    /// Un outil carré : il n'a qu'une icône, et il est actif ou non.
    fn outil(&mut self, action: UiAction, icon: IconType, nom: &'static str, actif: bool) {
        let eteint = eteint_si(&action, self.lecteur, self.que_des_noeuds);
        let (cote, y) = self.outil;
        self.boutons.push(TopbarButtonDef {
            action,
            x: self.x,
            y,
            w: cote,
            h: cote,
            icon,
            label: "",
            nom,
            active: actif,
            is_tool: true,
            eteint,
            attend: 0,
        });
        self.x += cote + 2.0 * self.s;
    }

    /// Un bouton d'action, avec son libellé tant que la fenêtre le permet.
    fn action(&mut self, action: UiAction, icon: IconType, label: &'static str, actif: bool) {
        let libelle = self.mesurer(&action, label);
        self.poser(action, icon, libelle, actif, 4.0);
    }

    /// Le même, avec l'écart qui le suit : les groupes ne respirent pas tous pareil.
    fn poser(
        &mut self,
        action: UiAction,
        icon: IconType,
        libelle: Libelle,
        actif: bool,
        ecart: f32,
    ) {
        let Libelle {
            largeur,
            montre: label,
            nom,
        } = libelle;
        let eteint = eteint_si(&action, self.lecteur, self.que_des_noeuds);
        let (hauteur, y) = self.action;
        self.boutons.push(TopbarButtonDef {
            action,
            x: self.x,
            y,
            w: largeur,
            h: hauteur,
            icon,
            label,
            nom,
            active: actif,
            is_tool: false,
            eteint,
            attend: 0,
        });
        self.x += largeur + ecart * self.s;
    }

    /// Un filet vertical entre deux groupes : où il tombe, et ce qu'il laisse après lui.
    fn separateur(&mut self, avant: f32, apres: f32) {
        self.separateurs.push(self.x + avant * self.s);
        self.x += apres * self.s;
    }
}

/// # La densité se mesure, elle ne se choisit pas
///
/// La barre cédait ses libellés à des largeurs de fenêtre écrites en dur (1 320, puis 1 050
/// pixels) : un bouton de plus — la Time Machine — et le groupe de droite sortait de l'écran
/// avant que le seuil ne tombe. Puis elle en cédait beaucoup d'un coup, et un pixel de trop
/// éteignait tous les mots. **Ils cèdent maintenant un par un**, dans l'ordre de [`CEDENT`],
/// jusqu'à ce que la barre tienne : chacun qui se tait la raccourcit, la moitié des essais suffit.
pub fn layout_topbar(
    width: f32,
    ui: &UiState,
    typo: &Typography,
    board_img_count: usize,
) -> TopbarLayout {
    let essai = |muets| poser_la_barre(width, ui, typo, board_img_count, muets);
    let (barre, tient) = essai(0);
    if tient {
        return barre;
    }
    // `peu` de silences ne suffisent pas ; `assez` suffisent, ou tous se taisent.
    let (mut peu, mut assez) = (0, CEDENT.len());
    while assez - peu > 1 {
        let milieu = (peu + assez) / 2;
        match essai(milieu).1 {
            true => assez = milieu,
            false => peu = milieu,
        }
    }
    essai(assez).0
}

/// **La barre tient-elle en icônes seules** dans `width` ? Sinon, elle part sur le côté
/// ([`super::rail`]) : la dernière marche de la même mesure.
pub(crate) fn tient_en_icones(
    width: f32,
    ui: &UiState,
    typo: &Typography,
    board_img_count: usize,
) -> bool {
    poser_la_barre(width, ui, typo, board_img_count, CEDENT.len()).1
}

/// **Les boutons de la barre, dans leur ordre** — ce que le rail repose en grille. La même
/// liste, produite par la même fonction : aucun bouton n'existe dans l'un sans l'autre.
pub(crate) fn les_boutons(ui: &UiState, typo: &Typography) -> Vec<TopbarButtonDef> {
    poser_la_barre(f32::MAX, ui, typo, 0, CEDENT.len())
        .0
        .buttons
}

/// **Les boutons qui posent ou rangent** : ce qu'un lecteur ne fait pas (LECTEUR-1, fiche 193).
fn ecrit(action: &UiAction) -> bool {
    matches!(
        action,
        UiAction::SelectTool(
            ActiveTool::Text
                | ActiveTool::Sticky
                | ActiveTool::Arrow
                | ActiveTool::Folder
                | ActiveTool::Membrane
        ) | UiAction::AddImages
            | UiAction::Ranger
            | UiAction::Organize
    )
}

/// **Ce bouton est-il éteint ?** Pour un lecteur, ceux qui écrivent : il les voit, pâles, et un
/// clic lui dit pourquoi au lieu de choisir un outil dont chaque geste serait refusé. Dans un rideau ouvert, le dossier.
pub(crate) fn eteint(ui: &UiState, action: &UiAction) -> bool {
    eteint_si(action, regarde(ui), que_des_noeuds(ui))
}

fn eteint_si(action: &UiAction, lecteur: bool, que_des_noeuds: bool) -> bool {
    lecteur && ecrit(action)
        || que_des_noeuds && *action == UiAction::SelectTool(ActiveTool::Folder)
}

/// Est-on dans son rideau, ouvert aux autres ?
fn que_des_noeuds(ui: &UiState) -> bool {
    (ui.rideaux.as_ref()).is_some_and(|r| r.ouvert == Some(Ouverture::Montre))
}

/// Ne fait-on que regarder ce qui est à l'écran ? Tout le canevas, ou le rideau qu'un autre montre.
fn regarde(ui: &UiState) -> bool {
    ui.synchro == Some(super::Synchro::Regarde) || ui.montre_par.is_some() || ui.reprise_attendue
}

/// **Ce qu'un bouton de la barre fait lui-même**, avant que l'application n'en reçoive
/// l'action : l'aimant bascule et le dit, Trans-domaines dit qu'il n'existe pas encore.
/// Une seule fois, pour la barre et pour le rail.
pub(crate) fn effet_du_bouton(ui: &mut UiState, action: UiAction) -> Option<UiAction> {
    // Un bouton éteint dit pourquoi, et ne fait rien.
    if eteint(ui, &action) {
        ui.show_toast(match &ui.montre_par {
            Some(qui) => format!("Seul le propriétaire de ce rideau y écrit : {qui}"),
            None if ui.reprise_attendue => {
                "Ton rideau attend d'être repris : tu ne peux pas y écrire d'ici là".into()
            }
            None if !regarde(ui) => {
                "Un rideau ouvert ne contient que des blocs : reprends-le pour y poser un dossier"
                    .into()
            }
            None => "Tu regardes seulement : ce document ne se modifie pas d'ici".into(),
        });
        return None;
    }
    match action {
        // Le bouton s'allume ou s'éteint : ce qui se voit se tait (fiche 203).
        UiAction::ToggleMagnet => ui.smart_align = !ui.smart_align,
        UiAction::TransDomain => ui.show_toast(super::NOT_YET_TRANS_DOMAINES),
        _ => {}
    }
    Some(action)
}

/// La barre avec ce nombre de boutons muets, et si elle tient dans une fenêtre large de `width`.
///
/// **BARRE-2 — la place des boutons de la fenêtre se retire ici, et seulement ici.** Sous
/// Windows, réduire, agrandir et fermer occupent le bout de la bande (BARRE-1). Le dessin, le
/// survol et les zones données à Windows retiraient leur place ; le clic ne la retirait pas : il
/// cherchait chaque bouton de droite 138 pixels plus loin (207 à 150 %), et la densité choisie
/// pouvait même différer — toute la barre décalée. Un clic sur « Domaines » ouvrait
/// « Collaborer », ou tombait dans le vide (sa capture du 17/11 : « AUCUN bouton n'est
/// accessible sur Windows »). Retirée dans la seule fonction qui pose la barre, aucun appelant ne
/// peut plus l'oublier.
fn poser_la_barre(
    width: f32,
    ui: &UiState,
    typo: &Typography,
    board_img_count: usize,
    muets: usize,
) -> (TopbarLayout, bool) {
    let width = width - super::cadre::largeur_reservee(ui);
    let mut regle = Regle::nouvelle(ui, typo, muets);
    groupe_des_outils(&mut regle, ui);
    groupe_des_images(&mut regle);
    groupe_des_panneaux(&mut regle, ui);
    let (img_badge, tient) = groupe_de_droite(
        &mut regle,
        width,
        board_img_count,
        ui.porte_ouverte,
        ui.agent_attend,
    );
    let barre = TopbarLayout {
        buttons: regle.boutons,
        separators: regle.separateurs,
        img_badge,
    };
    (barre, tient)
}

/// Les outils : la sélection et la main, puis les cinq qui posent quelque chose.
fn groupe_des_outils(regle: &mut Regle<'_>, ui: &UiState) {
    for outil in [ActiveTool::Select, ActiveTool::Pan] {
        regle.outil(
            UiAction::SelectTool(outil),
            outil.icone(),
            outil.nom(),
            ui.active_tool == outil,
        );
    }
    regle.separateur(3.0, 9.0);
    for outil in [
        ActiveTool::Text,
        ActiveTool::Sticky,
        ActiveTool::Arrow,
        ActiveTool::Folder,
        ActiveTool::Membrane,
    ] {
        regle.outil(
            UiAction::SelectTool(outil),
            outil.icone(),
            outil.nom(),
            ui.active_tool == outil,
        );
    }
    regle.separateur(3.0, 9.0);
}

/// Le bouton qui ajoute des photos, seul de son groupe.
fn groupe_des_images(regle: &mut Regle<'_>) {
    let libelle = regle.mesurer(&UiAction::AddImages, "Images");
    regle.poser(UiAction::AddImages, IconType::Plus, libelle, false, 6.0);
    regle.separateur(1.0, 7.0);
}

/// Les panneaux, l'aimant, et Trans-domaines.
fn groupe_des_panneaux(regle: &mut Regle<'_>, ui: &UiState) {
    regle.action(UiAction::Ranger, IconType::Ranger, "Ranger", false);
    regle.action(UiAction::Organize, IconType::Organize, "Trier", false);
    regle.action(UiAction::ToggleTimer, IconType::Timer, "Timer", false);
    regle.action(
        UiAction::ToggleTimeMachine,
        IconType::Histoire,
        "Time Machine",
        false,
    );
    regle.action(
        UiAction::ToggleStoryboard,
        IconType::Storyboard,
        "Storyboard",
        false,
    );
    regle.separateur(2.0, 8.0);
    regle.action(
        UiAction::ToggleMagnet,
        IconType::Magnet,
        "Aimant",
        ui.smart_align,
    );
    // Trans-domaines est posé, et sa fonction n'est pas encore définie : il n'a donc pas d'état
    // à montrer, et ne s'allume jamais (fiche 29 § 3.1).
    regle.action(
        UiAction::TransDomain,
        IconType::TransDomain,
        "Trans-domaines",
        false,
    );
}

/// Le groupe de droite, **posé depuis le bord droit** : sa largeur se calcule avant de
/// commencer, sinon il ne saurait pas où démarrer.
///
/// Rend le badge du nombre d'images, qui se pose après le dernier bouton, et si le groupe
/// tient sans chevaucher celui de gauche.
fn groupe_de_droite(
    regle: &mut Regle<'_>,
    width: f32,
    board_img_count: usize,
    porte_ouverte: bool,
    attend: usize,
) -> (Option<(f32, String)>, bool) {
    let fin_de_gauche = regle.x;
    let s = regle.s;
    let collab = regle.mesurer(&UiAction::ToggleCollab, "Collaborer");
    let export = regle.mesurer(&UiAction::ExportMenu, "Exporter");
    let droite = [
        (
            UiAction::TogglePlugins,
            IconType::Plugins,
            regle.mesurer(&UiAction::TogglePlugins, "Plugins"),
        ),
        (
            UiAction::TogglePreset,
            IconType::Preset,
            regle.mesurer(&UiAction::TogglePreset, "Planche d'images"),
        ),
        (
            UiAction::ToggleDomains,
            IconType::Domains,
            regle.mesurer(&UiAction::ToggleDomains, "Domaines"),
        ),
    ];

    let badge_w = if board_img_count > 0 { 42.0 * s } else { 0.0 };
    let total = collab.largeur
        + 8.0 * s
        + export.largeur
        + 8.0 * s
        + droite.iter().map(|(_, _, l)| l.largeur).sum::<f32>()
        + 8.0 * s
        + badge_w
        + 16.0 * s;
    let depart = width - total - 12.0 * s;
    let tient = depart >= fin_de_gauche + 16.0 * s;
    regle.x = depart.max(fin_de_gauche + 16.0 * s);

    // Collaborer s'allume quand la porte aux IA publiques est ouverte (fiche 116).
    regle.poser(
        UiAction::ToggleCollab,
        IconType::Collab,
        collab,
        porte_ouverte,
        5.0,
    );
    if let Some(b) = regle.boutons.last_mut() {
        b.attend = attend;
    }
    regle.separateur(1.0, 7.0);
    regle.poser(UiAction::ExportMenu, IconType::Export, export, false, 5.0);
    regle.separateur(1.0, 7.0);
    for (action, icone, libelle) in droite {
        regle.poser(action, icone, libelle, false, 4.0);
    }

    let badge = (board_img_count > 0).then(|| (regle.x + 4.0 * s, format!("{board_img_count}img")));
    (badge, tient)
}

mod dessin;
pub use dessin::{draw_action_button, draw_pastille, draw_tool_button};
