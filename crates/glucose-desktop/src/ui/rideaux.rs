//! **Les languettes des rideaux** (RIDEAU-2, fiche 277) : en focus sur une membrane, une languette
//! par rideau au bord droit de l'écran, à la couleur de son propriétaire, puis « + » qui en crée
//! un ; dans un rideau, une seule, qui ramène à sa membrane. Le bord droit est celui des rideaux
//! dans Glucose Tauri (languettes de 30 px, fiche 07 § 6) ; le rail tient le bord gauche.
//!
//! L'application dit ce qui se montre ([`Rideaux`]) ; ce module en tire la place des languettes,
//! les dessine dans un tampon tenu par son cache, comme le rail, et répond au clic.

use super::{UiAction, UiState};
use crate::renderer::parse_hex_rgb;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::report::Melange;
use glucose_core::store::Store;
use glucose_core::types::MembraneMode;
use tiny_skia::{Color, Pixmap, PixmapMut, Rect};

/// Une languette : sa largeur, sa hauteur, l'écart entre deux (points d'interface).
pub(super) const LANGUETTE: (f32, f32, f32) = (28.0, 96.0, 8.0);
/// Le liseré à la couleur du propriétaire, du côté de l'écran.
pub(super) const LISERE: f32 = 3.0;
/// La taille du signe dans la languette.
const SIGNE: f32 = 16.0;

/// La couleur du propriétaire d'un rideau, quand elle se lit.
pub type Couleur = Option<(u8, u8, u8)>;

/// **Ce qu'une languette fait** quand on clique dessus.
#[derive(Debug, Clone, PartialEq)]
pub enum Geste {
    /// Ouvrir ce rideau (l'identifiant de son tableau).
    Ouvrir(String),
    /// Créer un rideau à la membrane du focus.
    Creer,
    /// Revenir du rideau à sa membrane.
    Revenir,
    /// **Le mode de la membrane du focus** (fiche 278, Mary) : minimisée ou étirée. L'enfoncée est
    /// celle du mode présent ; on passe de l'une à l'autre, jamais vers classique.
    Mode(MembraneMode),
}

/// **Ce qui se montre**, décidé par l'application à chaque changement de focus ou de tableau.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rideaux {
    /// Chaque languette, de haut en bas : son geste et la couleur de son propriétaire.
    pub languettes: Vec<(Geste, Couleur)>,
    /// La part de la fenêtre que prend la bande (le « 1/10e » de Mary) ; 0 : celle des languettes.
    pub part: f32,
    /// La membrane dont la bande règle la part (la sienne en focus, celle du rideau dedans).
    pub membrane: Option<String>,
    /// **L'autre espace**, que la bande nomme : son titre et la couleur qui le porte (le rideau
    /// de Mary, ou la membrane quand on est dans un rideau).
    pub autre: Option<(String, Couleur)>,
    /// Le mode de la membrane du focus, quand les languettes en portent les boutons.
    pub mode: Option<MembraneMode>,
    /// Le tableau de l'autre espace, et la membrane qu'on y cadre (dans un rideau : la membrane
    /// du tableau qui la porte) : ce que la bande dessine, vivant.
    pub tableau: Option<(String, Option<String>)>,
    /// **Un onglet par rideau** en haut de la bande, quand la membrane en a plusieurs (🐞 88).
    pub onglets: Vec<onglets::Onglet>,
}

impl Rideaux {
    /// En focus sur une membrane : ses rideaux, puis « + ».
    pub fn d_une_membrane(rideaux: Vec<(String, Couleur)>, mode: MembraneMode) -> Self {
        let mut languettes: Vec<_> = (rideaux.into_iter())
            .map(|(tableau, c)| (Geste::Ouvrir(tableau), c))
            .collect();
        languettes.push((Geste::Creer, None));
        // Dans la famille du « + » : le mode de la membrane.
        languettes.push((Geste::Mode(MembraneMode::Minimized), None));
        languettes.push((Geste::Mode(MembraneMode::Stretched), None));
        Self {
            languettes,
            mode: Some(mode),
            ..Self::default()
        }
    }

    /// Dans un rideau : le retour à sa membrane.
    pub fn d_un_rideau() -> Self {
        Self {
            languettes: vec![(Geste::Revenir, None)],
            ..Self::default()
        }
    }

    /// Y a-t-il un autre espace à montrer ? Sans rideau (le seul « + »), pas de bande.
    pub fn a_un_autre_espace(&self) -> bool {
        self.languettes
            .iter()
            .any(|(g, _)| !matches!(g, Geste::Creer | Geste::Mode(_)))
    }

    /// Avec le tableau de l'autre espace.
    pub fn avec_le_tableau(mut self, tableau: Option<(String, Option<String>)>) -> Self {
        self.tableau = tableau;
        self
    }

    /// Avec le nom et la couleur de l'autre espace.
    pub fn avec_l_autre(mut self, autre: Option<(String, Couleur)>) -> Self {
        self.autre = autre;
        self
    }

    /// Avec la part que la membrane a retenue.
    pub fn avec_la_part(mut self, membrane: &str, part: f64) -> Self {
        self.part = part as f32;
        self.membrane = Some(membrane.to_string());
        self
    }
}

/// Ce qui a décidé les languettes : le tableau actif, la membrane du focus, la version du document.
pub(super) type Vu = (Option<String>, Option<String>, u64);

/// **Décide les languettes** — seulement quand le tableau, le focus ou le document changent : dans
/// un rideau, le retour ; en focus sur une membrane, ses rideaux et « + » ; sinon rien.
pub fn decider(ui: &mut UiState, store: &Store, membrane: Option<&str>) {
    let actif = store.active_board().map(|b| b.id.clone());
    let vu = (actif, membrane.map(str::to_string), store.version);
    if ui.rideaux_vus.as_ref() == Some(&vu) {
        return;
    }
    let dans_un_rideau = vu.0.as_deref().and_then(|t| store.membrane_du_rideau(t));
    let montre = match (dans_un_rideau, membrane) {
        (Some((porteur, m)), _) => Some(
            Rideaux::d_un_rideau()
                .avec_la_part(m, store.part_des_rideaux(m))
                .avec_l_autre(la_membrane_nommee(store, m))
                .avec_le_tableau(Some((porteur.to_string(), Some(m.to_string())))),
        ),
        (_, Some(m)) => Some(d_une_membrane(
            store,
            m,
            ui.rideaux_choisis.get(m).map(String::as_str),
        )),
        _ => None,
    };
    ui.rideaux_vus = Some(vu);
    // **La main tient la bande** (🐞 86) : un changement du document en cours de tirage ne rend
    // pas la part du noyau — la bande sautait en arrière par paliers. La part tirée reste, et le
    // noyau ne la reçoit qu'au relâchement.
    let tiree = if ui.bande_tenue {
        ui.rideaux.as_ref().map(|r| (r.membrane.clone(), r.part))
    } else {
        None
    };
    ui.rideaux = montre;
    if let (Some((membrane, part)), Some(r)) = (tiree, ui.rideaux.as_mut()) {
        if r.membrane == membrane {
            r.part = part;
        }
    }
}

/// **En focus sur la membrane `m`** : ses languettes, et dans la bande le rideau choisi par un
/// onglet (🐞 88) — le premier si aucun ne l'a été, ou si le choisi a disparu.
fn d_une_membrane(store: &Store, m: &str, choisi: Option<&str>) -> Rideaux {
    let rideaux = store.rideaux_montrables(m);
    let montre = (rideaux.iter())
        .find(|c| choisi.is_some() && c.board_id.as_deref() == choisi)
        .or(rideaux.first());
    let tableaux = (rideaux.iter())
        .filter_map(|c| Some((c.board_id.clone()?, parse_hex_rgb(&c.owner_color))))
        .collect();
    let onglets = onglets::nommer(
        (rideaux.iter())
            .filter_map(|c| {
                let couleur = parse_hex_rgb(&c.owner_color);
                Some((c.board_id.clone()?, c.owner_name.clone(), couleur))
            })
            .collect(),
    );
    Rideaux {
        onglets,
        ..Rideaux::d_une_membrane(tableaux, store.mode_de(m).unwrap_or_default())
            .avec_la_part(m, store.part_des_rideaux(m))
            .avec_l_autre(montre.map(|c| {
                let nom = format!("rideau de {}", c.owner_name);
                (nom, parse_hex_rgb(&c.owner_color))
            }))
            .avec_le_tableau(montre.and_then(|c| c.board_id.clone()).map(|t| (t, None)))
    }
}

/// **Montre ce rideau dans la bande** (un clic sur son onglet, 🐞 88) : retenu pour la membrane de
/// la bande, et les languettes redécidées à l'image suivante.
pub fn choisir(ui: &mut UiState, tableau: String) {
    let Some(membrane) = ui.rideaux.as_ref().and_then(|r| r.membrane.clone()) else {
        return;
    };
    ui.rideaux_choisis.insert(membrane, tableau);
    ui.rideaux_vus = None;
}

/// **La membrane que la bande nomme** quand on est dans son rideau : son titre, sa couleur.
fn la_membrane_nommee(store: &Store, membrane: &str) -> Option<(String, Couleur)> {
    use glucose_core::types::Annotation;
    let porteur = store.membrane_du_rideau(&store.active_board()?.id)?.0;
    match store.project.annotation(porteur, membrane)? {
        Annotation::Membrane { text, color, .. } => Some((
            text.clone()
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Membrane".into()),
            color.as_deref().and_then(parse_hex_rgb),
        )),
        _ => None,
    }
}

/// Le titre qui tient dans `largeur` : coupé, il finit par « … ».
fn tronquer(typo: &Typography, titre: &str, largeur: f32, style: TextStyle) -> String {
    let mut t: Vec<char> = titre.chars().collect();
    while !t.is_empty()
        && typo
            .measure_text(&t.iter().collect::<String>(), style.size, style.face)
            .0
            > largeur
    {
        t.pop();
        if let Some(d) = t.last_mut() {
            *d = '…';
        }
    }
    t.into_iter().collect()
}

pub type Boite = (f32, f32, f32, f32);

/// **La place de chaque languette** : collées au bord droit, centrées dans la hauteur du canevas.
pub fn places(ui: &UiState, (largeur, hauteur): (f32, f32)) -> Vec<Boite> {
    let Some(r) = ui.rideaux.as_ref() else {
        return Vec::new();
    };
    let s = ui.scale();
    let (w, h, ecart) = (LANGUETTE.0 * s, LANGUETTE.1 * s, LANGUETTE.2 * s);
    let n = r.languettes.len() as f32;
    let haut = ui.header_height();
    let total = n * h + (n - 1.0).max(0.0) * ecart;
    let y0 = haut + ((hauteur - haut - total) / 2.0).max(0.0);
    let x = largeur - w;
    (0..r.languettes.len())
        .map(|i| (x, y0 + i as f32 * (h + ecart), w, h))
        .collect()
}

/// **Où est chaque languette, dit à la trace** (`GLUCOSE_PERF=1`) : son centre, par [`places`],
/// le calcul même que le clic lit. Le pilote la vise par son nom (`piloter.sh languette
/// minimiser`), jamais par une coordonnée posée à la main (🐞 139, fiche 389).
pub fn dire_les_places(ui: &UiState, ecran: (f32, f32)) {
    let Some(r) = ui.rideaux.as_ref().filter(|_| crate::perf::enabled()) else {
        return;
    };
    for ((geste, _), (x, y, w, h)) in r.languettes.iter().zip(places(ui, ecran)) {
        let (nx, ny) = match geste {
            Geste::Ouvrir(_) => ("languette_ouvrir_x", "languette_ouvrir_y"),
            Geste::Creer => ("languette_creer_x", "languette_creer_y"),
            Geste::Revenir => ("languette_revenir_x", "languette_revenir_y"),
            Geste::Mode(MembraneMode::Minimized) => {
                ("languette_minimiser_x", "languette_minimiser_y")
            }
            Geste::Mode(MembraneMode::Stretched) => ("languette_etirer_x", "languette_etirer_y"),
            Geste::Mode(MembraneMode::Classic) => {
                ("languette_classique_x", "languette_classique_y")
            }
        };
        crate::perf::compteur(nx, f64::from(x + w / 2.0));
        crate::perf::compteur(ny, f64::from(y + h / 2.0));
    }
}

/// **La bande** : pleine hauteur sous l'en-tête, au bord droit, large de la part de la fenêtre
/// (au moins une languette).
pub fn bande(ui: &UiState, (largeur, hauteur): (f32, f32)) -> Option<Boite> {
    let r = ui.rideaux.as_ref().filter(|r| r.a_un_autre_espace())?;
    let w = (r.part * largeur).max(LANGUETTE.0 * ui.scale());
    let haut = ui.header_height();
    Some((largeur - w, haut, w, (hauteur - haut).max(1.0)))
}

/// **Le bord intérieur de la bande**, que la main attrape pour la tirer : une poignée étroite,
/// sur toute sa hauteur.
pub fn bord(ui: &UiState, ecran: (f32, f32)) -> Option<Boite> {
    let (x, y, _, h) = bande(ui, ecran)?;
    let moitie = 4.0 * ui.scale();
    Some((x - moitie, y, 2.0 * moitie, h))
}

/// **La part que dit le curseur** en `x` : la fenêtre à sa droite, bornée comme le noyau.
pub fn part_au_curseur(x: f32, largeur: f32) -> f32 {
    use glucose_core::store::{PART_MAX, PART_MIN};
    ((largeur - x) / largeur.max(1.0)).clamp(PART_MIN as f32, PART_MAX as f32)
}

fn dans(&(bx, by, bw, bh): &Boite, (x, y): (f32, f32)) -> bool {
    x >= bx && x < bx + bw && y >= by && y < by + bh
}

/// **Un clic sur une languette** : `None` s'il n'y est pas — le clic continue sa descente.
pub fn clic((x, y): (f32, f32), ecran: (f32, f32), ui: &UiState) -> Option<UiAction> {
    let r = ui.rideaux.as_ref()?;
    let Some(i) = (places(ui, ecran).iter()).position(|b| dans(b, (x, y))) else {
        return clic_dans_la_bande((x, y), ecran, ui);
    };
    Some(match &r.languettes[i].0 {
        Geste::Ouvrir(tableau) => UiAction::OuvrirLeRideau(tableau.clone()),
        Geste::Creer => UiAction::CreerUnRideau,
        Geste::Revenir => UiAction::RevenirALaMembrane,
        Geste::Mode(mode) => UiAction::ChangerLeMode(*mode),
    })
}

/// **Hors des languettes** : le bord se prend pour le tirer ; un onglet montre son rideau (🐞 88) ;
/// la bande, d'un clic, fait glisser l'écran vers l'autre espace qu'elle montre (le rideau, ou la
/// membrane).
fn clic_dans_la_bande(p: (f32, f32), ecran: (f32, f32), ui: &UiState) -> Option<UiAction> {
    if bord(ui, ecran).is_some_and(|b| dans(&b, p)) {
        return Some(UiAction::PrendreLaBande);
    }
    if !bande(ui, ecran).is_some_and(|b| dans(&b, p)) {
        return None;
    }
    if let Some(tableau) = onglets::sous(p, ecran, ui) {
        return Some(UiAction::MontrerLeRideau(tableau));
    }
    let r = ui.rideaux.as_ref()?;
    match &r.languettes.first()?.0 {
        Geste::Ouvrir(t) => Some(UiAction::OuvrirLeRideau(
            (r.tableau.as_ref()).map_or_else(|| t.clone(), |(montre, _)| montre.clone()),
        )),
        Geste::Revenir => Some(UiAction::RevenirALaMembrane),
        Geste::Creer | Geste::Mode(_) => None,
    }
}

/// Ce dont le dessin dépend : les languettes, leurs places, l'échelle et le thème.
type Cle = (Rideaux, Vec<[u32; 4]>, u32, u64, [u32; 4]);

/// Les languettes déjà dessinées, et ce qui l'a décidé.
pub struct RideauxCache {
    /// Partagé avec la carte, qui le lit sans copie quand il change (CHROME-1).
    pub(super) pixmap: std::rc::Rc<Pixmap>,
    cle: Cle,
    origine: (f32, f32),
    pub(super) dessins: u64,
}

/// **Tient les languettes à jour**, depuis leur cache si rien n'a changé.
pub(super) fn tenir(ui: &mut UiState, typo: &Typography, theme: &Theme, ecran: (f32, f32)) {
    let Some(r) = ui.rideaux.clone() else {
        return;
    };
    let boites = places(ui, ecran);
    // Sans autre espace, la colonne des languettes seule ; sinon, toute la bande.
    let Some(zone) = bande(ui, ecran).or_else(|| {
        let (a, b) = (boites.first()?, boites.last()?);
        Some((a.0, a.1, a.2, b.1 + b.3 - a.1))
    }) else {
        return;
    };
    let s = ui.scale();
    let cle = (
        r.clone(),
        boites
            .iter()
            .map(|b| [b.0, b.1, b.2, b.3].map(f32::to_bits))
            .collect(),
        s.to_bits(),
        theme.empreinte(),
        [zone.0, zone.1, zone.2, zone.3].map(f32::to_bits),
    );
    if ui.rideaux_cache.as_ref().is_some_and(|c| c.cle == cle) {
        return;
    }
    let origine = (zone.0, zone.1);
    let Some(mut tampon) =
        Pixmap::new((zone.2.ceil() as u32).max(1), (zone.3.ceil() as u32).max(1))
    else {
        return;
    };
    if let Some(r) = Rect::from_xywh(0.0, 0.0, zone.2, zone.3) {
        fill_crisp(&mut tampon.as_mut(), r, theme.bg_header);
    }
    if let Some(r) = Rect::from_xywh(0.0, 0.0, s.max(1.0), zone.3) {
        fill_crisp(&mut tampon.as_mut(), r, theme.border_subtle);
    }
    if let Some((nom, couleur)) = r.autre.as_ref().filter(|_| bande(ui, ecran).is_some()) {
        let nom = (r.onglets.len() < 2).then_some(nom.as_str());
        nommer_l_autre(
            &mut tampon.as_mut(),
            (nom, *couleur),
            (typo, theme),
            (zone.2, s),
        );
        onglets::dessiner(&mut tampon.as_mut(), (ui, ecran, origine), (typo, theme));
    }
    for ((geste, couleur), b) in r.languettes.iter().zip(&boites) {
        let boite = (b.0 - origine.0, b.1 - origine.1, b.2, b.3);
        let enfoncee = matches!(geste, Geste::Mode(m) if Some(*m) == r.mode);
        dessiner(
            &mut tampon.as_mut(),
            boite,
            (geste, *couleur, enfoncee),
            (typo, theme),
            s,
        );
    }
    let dessins = ui.rideaux_cache.as_ref().map_or(0, |c| c.dessins) + 1;
    ui.rideaux_cache = Some(RideauxCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        origine,
        dessins,
    });
}

/// **Ce que les languettes donnent à poser**, quand elles sont là.
pub(super) fn morceau(ui: &UiState) -> Option<super::chrome::Morceau<'_>> {
    ui.rideaux.as_ref()?;
    let cache = ui.rideaux_cache.as_ref()?;
    Some(super::chrome::Morceau::Tampon {
        nom: "rideaux",
        dessins: cache.dessins,
        pixmap: &cache.pixmap,
        origine: cache.origine,
        echelle: 1.0,
        melange: Melange::Composer,
    })
}

/// **Le nom de l'autre espace**, en haut de la bande, après un liseré à sa couleur sur toute la
/// hauteur de son bord intérieur ; le liseré seul quand les onglets le nomment (`nom` vide).
fn nommer_l_autre(
    tampon: &mut PixmapMut,
    (nom, couleur): (Option<&str>, Couleur),
    (typo, theme): (&Typography, &Theme),
    (largeur, s): (f32, f32),
) {
    let hauteur = tampon.height() as f32;
    if let (Some((cr, cg, cb)), Some(r)) = (couleur, Rect::from_xywh(0.0, 0.0, LISERE * s, hauteur))
    {
        fill_crisp(tampon, r, Color::from_rgba8(cr, cg, cb, 255));
    }
    let Some(nom) = nom else {
        return;
    };
    let style = TextStyle {
        size: 13.0 * s,
        color: theme.text_primary,
        face: Face::Regular,
    };
    let marge = (LISERE + 8.0) * s;
    let titre = tronquer(
        typo,
        nom,
        (largeur - marge - LANGUETTE.0 * s).max(0.0),
        style,
    );
    typo.draw_text(tampon, &titre, marge, 12.0 * s, style);
}

/// Une languette : le fond de la bande, un filet, le liseré du propriétaire côté écran, et son
/// signe — « ‹ » tire le rideau, « + » en crée un, « › » le rend.
fn dessiner(
    tampon: &mut PixmapMut,
    (x, y, w, h): Boite,
    (geste, couleur, enfoncee): (&Geste, Couleur, bool),
    (typo, theme): (&Typography, &Theme),
    s: f32,
) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        fill_crisp(tampon, r, theme.bg_header);
    }
    if let (true, Some(r)) = (enfoncee, Rect::from_xywh(x, y, w, h)) {
        fill_crisp(tampon, r, theme.border_subtle);
    }
    if let Geste::Mode(mode) = geste {
        signe_du_mode(tampon, (x, y, w, h), (*mode, enfoncee, theme), s);
        return;
    }
    if let Some(r) = Rect::from_xywh(x, y, s.max(1.0), h) {
        fill_crisp(tampon, r, theme.border_subtle);
    }
    if let (Some((cr, cg, cb)), Some(r)) = (couleur, Rect::from_xywh(x, y, LISERE * s, h)) {
        fill_crisp(tampon, r, Color::from_rgba8(cr, cg, cb, 255));
    }
    if *geste == Geste::Creer {
        croix(tampon, (x, y, w, h), theme, s);
        return;
    }
    let signe = match geste {
        Geste::Ouvrir(_) => "‹",
        Geste::Creer => return,
        Geste::Revenir => "›",
        Geste::Mode(_) => return,
    };
    let style = TextStyle {
        size: SIGNE * s,
        color: theme.text_primary,
        face: Face::Regular,
    };
    let (lw, lh) = typo.measure_text(signe, style.size, style.face);
    typo.draw_text(tampon, signe, x + (w - lw) / 2.0, y + (h - lh) / 2.0, style);
}

/// **« + », tracé** (🐞 85) : à la police, il sortait mince et gris à côté des signes des modes ;
/// tracé, il a leur trait et leur blanc.
fn croix(tampon: &mut PixmapMut, (x, y, w, h): Boite, theme: &Theme, s: f32) {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (bras, filet) = (12.0 * s, (1.5 * s).max(1.0));
    for (rx, ry, rw, rh) in [
        (cx - bras / 2.0, cy - filet / 2.0, bras, filet),
        (cx - filet / 2.0, cy - bras / 2.0, filet, bras),
    ] {
        if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
            fill_crisp(tampon, r, theme.text_primary);
        }
    }
}

/// **Le signe d'un mode**, dessiné (aucune police ne le porte), d'un seul trait (🐞 85) :
/// « minimiser » est une petite boîte dans un cadre qui garde sa taille — le contenu rapetisse
/// dans le sien ; « étirer » est une boîte entre quatre coins tirés vers le dehors — elle grandit
/// pour contenir, le signe connu de « s'agrandir ».
fn signe_du_mode(
    tampon: &mut PixmapMut,
    (x, y, w, h): Boite,
    (mode, allumee, theme): (MembraneMode, bool, &Theme),
    s: f32,
) {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let filet = (1.5 * s).max(1.0);
    let cadre = |tampon: &mut PixmapMut, (lw, lh): (f32, f32)| {
        for (rx, ry, rw, rh) in [
            (cx - lw / 2.0, cy - lh / 2.0, lw, filet),
            (cx - lw / 2.0, cy + lh / 2.0 - filet, lw, filet),
            (cx - lw / 2.0, cy - lh / 2.0, filet, lh),
            (cx + lw / 2.0 - filet, cy - lh / 2.0, filet, lh),
        ] {
            if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
                fill_crisp(tampon, r, theme.text_primary);
            }
        }
    };
    // **L'état se dit à la forme** (ordre du chef, 09/12) : le mode présent a son signe plein ;
    // l'autre n'est qu'un contour. La couleur du fond n'est qu'un renfort.
    let plein = |tampon: &mut PixmapMut, (lw, lh): (f32, f32)| {
        if let Some(r) = Rect::from_xywh(cx - lw / 2.0, cy - lh / 2.0, lw, lh) {
            fill_crisp(tampon, r, theme.text_primary);
        }
    };
    // Les quatre coins d'un carré de côté `c`, chacun deux bras de longueur `b`.
    let coins = |tampon: &mut PixmapMut, c: f32, b: f32| {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (cx + sx * c / 2.0, cy + sy * c / 2.0);
            let gauche = if sx < 0.0 { px } else { px - b };
            let haut = if sy < 0.0 { py } else { py - b };
            let (fx, fy) = (
                if sx < 0.0 { px } else { px - filet },
                if sy < 0.0 { py } else { py - filet },
            );
            for (rx, ry, rw, rh) in [(gauche, fy, b, filet), (fx, haut, filet, b)] {
                if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
                    fill_crisp(tampon, r, theme.text_primary);
                }
            }
        }
    };
    let dedans = if mode == MembraneMode::Minimized {
        cadre(tampon, (20.0 * s, 20.0 * s));
        (10.0 * s, 10.0 * s)
    } else {
        coins(tampon, 22.0 * s, 6.0 * s);
        (12.0 * s, 12.0 * s)
    };
    if allumee {
        plein(tampon, dedans);
    } else {
        cadre(tampon, dedans);
    }
}

pub mod infobulle;
pub mod onglets;

#[cfg(test)]
mod tests;
