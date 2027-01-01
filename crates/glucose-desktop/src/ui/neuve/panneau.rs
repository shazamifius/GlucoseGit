//! **Le panneau du nom** (fiche 708), et tout ce qui s'ouvrira dans l'interface neuve : une grande ligne par chose — une icône, un
//! mot, une phrase plus pâle dessous —, de l'air, et des groupes qui disent pourquoi ils sont ensemble. Six lignes au plus. Sa
//! demande du 31/12 : *« j'aime pas trop cette interface déroulante avec plein d'infos, trop compact et peu lisible »*.
//!
//! Large, une carte sous le nom ; étroite, une feuille qui monte du bas, sous le pouce. C'est le menu d'avant, dessiné autrement :
//! ses entrées restent des [`MenuAction`], et la même loi retire celles qui ne feraient rien.

use super::super::context_menu::{garde, MenuAction};
use super::super::onglets::MenuDesOnglets;
use super::super::UiState;
use super::{dans, Boite};
use crate::icons::IconType;
use glucose_core::store::Store;

/// La largeur de la carte, et sa place sous la bande, en points.
const LARGE: f32 = 400.0;
const SOUS_LA_BANDE: f32 = 6.0;
/// Son bord est celui du nom qui l'ouvre.
const SOUS_LE_NOM: f32 = super::coins::MARGE_DU_NOM;
/// La marge intérieure ; le titre et sa phrase ; le nom d'un groupe ; une ligne ; le bas.
pub(super) const MARGE: f32 = 22.0;
const TETE: f32 = 72.0;
const GROUPE: f32 = 32.0;
const LIGNE: f32 = 60.0;
const PIED: f32 = 52.0;
/// Quand la hauteur manque (un téléphone couché) : les mots seuls, à la taille du doigt.
const TETE_SERREE: f32 = 44.0;
const LIGNE_SERREE: f32 = crate::theme::CIBLE_DU_DOIGT;
/// Un téléphone couché n'a pas la hauteur : ses lignes, serrées, passent côte à côte, trois au plus.
const COLONNES: usize = 3;

/// Une ligne : ce qu'elle fait, ce qu'elle dit.
#[derive(Debug, Clone, PartialEq)]
pub struct Ligne {
    pub action: MenuAction,
    pub icone: IconType,
    pub mot: String,
    pub phrase: String,
    /// C'est là qu'on est : le tableau ouvert.
    pub ici: bool,
    pub boite: Boite,
}

/// Un groupe : son nom, où il s'écrit, et ses lignes. Sans nom, un filet seul le sépare.
#[derive(Debug, Clone, PartialEq)]
pub struct Groupe {
    pub nom: &'static str,
    pub y: f32,
    pub lignes: Vec<Ligne>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panneau {
    pub boite: Boite,
    pub titre: String,
    pub phrase: String,
    pub groupes: Vec<Groupe>,
    /// Les deux mots du pied, petits.
    pub pied: Vec<(MenuAction, &'static str, Boite)>,
    pub etroit: bool,
    pub serre: bool,
}

/// Ce menu s'ouvre-t-il en panneau ?
pub fn est_un_panneau(menu: Option<&MenuDesOnglets>) -> bool {
    matches!(
        menu,
        Some(
            MenuDesOnglets::Document(_)
                | MenuDesOnglets::Tableaux(_)
                | MenuDesOnglets::Partager
                | MenuDesOnglets::Inviter(_)
        )
    )
}

pub(crate) fn ligne(
    action: MenuAction,
    icone: IconType,
    mot: &str,
    phrase: impl Into<String>,
) -> Ligne {
    Ligne {
        action,
        icone,
        mot: mot.into(),
        phrase: phrase.into(),
        ici: false,
        boite: Default::default(),
    }
}

pub(crate) fn groupe(nom: &'static str, lignes: Vec<Ligne>) -> Groupe {
    Groupe {
        nom,
        y: 0.0,
        lignes,
    }
}

/// Ses tableaux, en une phrase.
fn ses_tableaux(store: &Store) -> String {
    let ouvert = store.onglets().find(|o| o.2).map_or("", |o| o.1);
    match store.onglets().count() {
        0 | 1 => format!("« {ouvert} ». En ajouter un autre."),
        2 => format!("« {ouvert} », et un autre."),
        n => format!("« {ouvert} », et {} autres.", n - 1),
    }
}

/// **Le panneau du nom** : ce document d'abord, puis les autres, puis Glucose.
fn du_document(store: &Store, ui: &UiState) -> Vec<Groupe> {
    let mut glucose = vec![ligne(
        MenuAction::Reglages,
        IconType::Reglages,
        "Réglages",
        "Minicarte, mises à jour, essais.",
    )];
    // Large, la bande la dit déjà.
    if let Some(maj) = (ui.mise_a_jour.as_ref()).filter(|l| l.touchable() && ui.neuve_etroite()) {
        let dite = ligne(
            MenuAction::MiseAJour,
            IconType::Recevoir,
            "Mise à jour",
            maj.texte(),
        );
        glucose.insert(0, dite);
    }
    let mut celui_ci = vec![
        ligne(
            MenuAction::Tableaux,
            IconType::Tableaux,
            "Ses tableaux",
            ses_tableaux(store),
        ),
        ligne(
            MenuAction::Passe,
            IconType::Histoire,
            "Revenir en arrière",
            "Le revoir comme il était avant.",
        ),
    ];
    // Là où la commande s'applique : un tableau vide n'a rien à ranger.
    if store.a_mettre_en_ordre().is_some() {
        let phrase = "Rapproche ce qui est loin. « Annuler » rend tout.";
        let ranger = ligne(MenuAction::Ranger, IconType::Ranger, "Ranger", phrase);
        celui_ci.insert(1, ranger);
    }
    if ui.se_jette {
        let phrase = match ui.documents_ranges {
            true => "Il va parmi les jetés ; on peut le reprendre.",
            false => "À la corbeille de l'ordinateur. Il se reprend.",
        };
        celui_ci.push(ligne(
            MenuAction::JeterLeDocument,
            IconType::Trash,
            "Jeter ce document",
            phrase,
        ));
    }
    vec![
        groupe("Ce document", celui_ci),
        groupe(
            "Les autres",
            vec![
                ligne(
                    MenuAction::OuvrirUnDocument,
                    IconType::Documents,
                    "Mes documents",
                    "En ouvrir un autre, le dernier d'abord.",
                ),
                ligne(
                    MenuAction::NouveauDocument,
                    IconType::NouveauDocument,
                    "Nouveau document",
                    "Une feuille vide.",
                ),
            ],
        ),
        groupe("", glucose),
    ]
}

/// **Ses tableaux** : y aller, en ajouter un, renommer ou supprimer celui qu'on regarde.
fn des_tableaux(store: &Store) -> Vec<Groupe> {
    let tableaux = store
        .onglets()
        .enumerate()
        .map(|(rang, (_, nom, ici))| Ligne {
            ici,
            ..ligne(
                MenuAction::AllerALOnglet(rang),
                IconType::Tableaux,
                nom,
                if ici { "Tu y es." } else { "" },
            )
        });
    let mut celui_ci = vec![
        ligne(
            MenuAction::NouvelOnglet,
            IconType::Plus,
            "Un tableau de plus",
            "Une autre feuille, dans ce document.",
        ),
        ligne(
            MenuAction::RenommerOnglet,
            IconType::Crayon,
            "Renommer celui-ci",
            "",
        ),
    ];
    if store.onglets().nth(1).is_some() {
        celui_ci.push(ligne(
            MenuAction::SupprimerOnglet,
            IconType::Trash,
            "Supprimer celui-ci",
            "« Annuler » le rend.",
        ));
    }
    vec![groupe("", tableaux.collect()), groupe("", celui_ci)]
}

/// **Plus de tableaux que la hauteur n'en tient** : les premiers, celui qu'on regarde, et une ligne qui les ouvre tous. `place` :
/// la hauteur des lignes, en points.
fn abreger(groupes: &mut [Groupe], place: f32) {
    let autres: usize = groupes[1..].iter().map(|g| g.lignes.len()).sum();
    let tient = ((place / LIGNE_SERREE) as usize)
        .saturating_sub(autres)
        .max(2);
    let tableaux = &mut groupes[0].lignes;
    let combien = tableaux.len();
    if combien <= tient {
        return;
    }
    let ouvert = tableaux.iter().position(|l| l.ici).unwrap_or(0);
    if ouvert > tient - 2 {
        tableaux.swap(ouvert, tient - 2);
    }
    tableaux.truncate(tient - 1);
    let tous = format!("Les {combien} tableaux…");
    let action = MenuAction::TousLesTableaux;
    tableaux.push(ligne(action, IconType::Tableaux, &tous, ""));
}

/// **Ce que dit un panneau**, avant d'avoir sa place : son titre, sa phrase, ses groupes, les deux mots de son pied.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dit {
    pub titre: String,
    pub phrase: String,
    pub groupes: Vec<Groupe>,
    pub pied: Vec<(MenuAction, &'static str)>,
}

fn ce_qu_il_dit(
    store: &Store,
    ui: &UiState,
    neuve: &super::Neuve,
    menu: &MenuDesOnglets,
) -> Option<Dit> {
    match menu {
        MenuDesOnglets::Document(_) => Some(Dit {
            titre: neuve.nom.clone(),
            phrase: neuve.lieu.clone(),
            groupes: du_document(store, ui),
            pied: vec![
                (MenuAction::Palette, "Toutes les commandes"),
                (MenuAction::InterfaceNeuve, "L'ancienne interface"),
            ],
        }),
        MenuDesOnglets::Tableaux(_) => Some(Dit {
            titre: "Ses tableaux".to_string(),
            phrase: neuve.nom.clone(),
            groupes: des_tableaux(store),
            pied: Vec::new(),
        }),
        _ => neuve.partager.clone(),
    }
}

/// **Le panneau posé** dans une fenêtre de cette taille.
pub fn placer(
    store: &Store,
    ui: &UiState,
    menu: Option<&MenuDesOnglets>,
    (l, h): (f32, f32),
) -> Option<Panneau> {
    let neuve = ui.neuve.as_ref()?;
    let s = ui.scale();
    let menu = menu.filter(|m| est_un_panneau(Some(*m)))?;
    let Dit {
        titre,
        phrase,
        mut groupes,
        pied,
    } = ce_qu_il_dit(store, ui, neuve, menu)?;
    for g in &mut groupes {
        g.lignes.retain(|l| garde(store, ui, l.action));
    }
    groupes.retain(|g| !g.lignes.is_empty());
    let etroit = neuve.etroite;
    let place = h - ui.marges.sous() - ui.header_height() - 2.0 * SOUS_LA_BANDE * s;
    if matches!(menu, MenuDesOnglets::Tableaux(_)) {
        abreger(
            &mut groupes,
            place / s - TETE_SERREE - 2.0 * 9.0 - MARGE / 2.0,
        );
    }
    let bas = if pied.is_empty() { MARGE / 2.0 } else { PIED };
    let haute = |serre: bool, colonnes| (ce_qu_il_prend(&groupes, serre, colonnes) + bas) * s;
    let serre = haute(false, 1) > place;
    let colonnes = (1..COLONNES).find(|c| haute(serre, *c) <= place);
    let colonnes = colonnes.unwrap_or(COLONNES);
    let hauteur = haute(serre, colonnes);
    let (x, y, large) = if etroit {
        (0.0, h - ui.marges.sous() - hauteur, l)
    } else {
        let large = (LARGE * s).min(l - 2.0 * SOUS_LE_NOM * s);
        // Sous ce qui l'ouvre : le nom, ou « Partager ».
        let a_droite = matches!(menu, MenuDesOnglets::Partager | MenuDesOnglets::Inviter(_));
        let x = match a_droite {
            true => l - ui.marges.droite - SOUS_LE_NOM * s - large,
            false => ui.marges.gauche + SOUS_LE_NOM * s,
        };
        (x, ui.header_height() + SOUS_LA_BANDE * s, large)
    };
    let mut p = Panneau {
        boite: (x, y.max(ui.marges.haut), large, h - y),
        titre,
        phrase,
        groupes,
        pied: Vec::new(),
        etroit,
        serre,
    };
    if !etroit {
        p.boite.3 = hauteur;
    }
    poser_les_lignes(&mut p, colonnes, s);
    let y_du_pied = y + hauteur - PIED * s;
    let demi = (large - 2.0 * MARGE * s) / 2.0;
    let en_pied = pied.into_iter().enumerate();
    let au_pied = |i: usize| (x + MARGE * s + i as f32 * demi, y_du_pied, demi, PIED * s);
    p.pied = en_pied.map(|(i, (a, mot))| (a, mot, au_pied(i))).collect();
    Some(p)
}

/// La tête et une ligne, en points.
fn mesures(serre: bool) -> (f32, f32) {
    match serre {
        true => (TETE_SERREE, LIGNE_SERREE),
        false => (TETE, LIGNE),
    }
}

/// Ce que le dessus d'un groupe prend : son nom, ou un filet.
fn au_dessus(g: &Groupe, serre: bool) -> f32 {
    match g.nom.is_empty() || serre {
        true => 9.0,
        false => GROUPE,
    }
}

/// La hauteur de la tête et des groupes, en points.
fn ce_qu_il_prend(groupes: &[Groupe], serre: bool, colonnes: usize) -> f32 {
    let (tete, ligne) = mesures(serre);
    let rangs = |g: &Groupe| g.lignes.len().div_ceil(colonnes) as f32;
    let groupes = groupes
        .iter()
        .map(|g| au_dessus(g, serre) + rangs(g) * ligne);
    tete + groupes.sum::<f32>()
}

fn poser_les_lignes(p: &mut Panneau, colonnes: usize, s: f32) {
    let (tete, haute) = mesures(p.serre);
    let (x, mut y, l, _) = p.boite;
    y += tete * s;
    for g in &mut p.groupes {
        g.y = y;
        y += s * au_dessus(g, p.serre);
        let (large, haute) = (l / colonnes as f32, haute * s);
        for (i, ligne) in g.lignes.iter_mut().enumerate() {
            let (rang, colonne) = ((i / colonnes) as f32, (i % colonnes) as f32);
            ligne.boite = (x + colonne * large, y + rang * haute, large, haute);
        }
        y += g.lignes.len().div_ceil(colonnes) as f32 * haute;
    }
}

/// Ce qu'un point du panneau désigne ; `None` à côté, `Some(None)` entre deux lignes.
pub fn sous(p: &Panneau, (x, y): (f32, f32)) -> Option<Option<MenuAction>> {
    if !dans(p.boite, x, y) {
        return None;
    }
    let lignes = p.groupes.iter().flat_map(|g| &g.lignes);
    let au_pied = p.pied.iter().find(|b| dans(b.2, x, y)).map(|b| b.0);
    let ligne = lignes.into_iter().find(|l| dans(l.boite, x, y));
    Some(ligne.map(|l| l.action).or(au_pied))
}
