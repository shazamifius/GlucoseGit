//! **La lecture, dans le panneau** (schéma 4, fiche 67) : « ▶ Lire » et la durée d'une case
//! pour tout le storyboard ; puis, quand une case est choisie, **ce qu'elle dit** — sa durée,
//! son plan, sa description et chacun des champs du storyboard, qu'on touche pour l'écrire, dont
//! on touche le nom pour le renommer ou le retirer, et « + Champ ».
//!
//! Storyboarder montre ainsi la case courante à côté de son image (durée, dialogue, action,
//! notes) ; Krita, chaque case avec ses commentaires. Ici, le canevas montre les cases et le
//! panneau ce que dit celle qu'on a choisie.

use super::{StoryboardIntent, WidgetRect};
use crate::params::{Pointer, ScaledRect};
use glucose_core::store::storyboard::{Plan, Texte};
use glucose_core::store::Store;
use glucose_core::types::{Champ, Numerotation, PlaceDuNumero, Planche, Reglage};

/// **Ce que le storyboard dit pour la lecture**, recopié du document : ses champs, la durée
/// d'une case qui n'a pas la sienne, et la case choisie.
#[derive(Debug, Clone, PartialEq)]
pub struct Lecture {
    /// Le storyboard que le panneau montre — le courant (fiche 68).
    pub storyboard: String,
    /// Ses champs : leur nom, et s'ils s'écrivent sous les cases (fiche 209).
    pub champs: Vec<Champ>,
    pub duree_ms: u32,
    /// Le papier de ses planches (fiche 205).
    pub planche: Planche,
    /// Où s'écrit le numéro d'une case, et comment il se compte (fiche 206) ; son rang dans le
    /// tableau, que « 2.1, 2.2 » dit.
    pub place_du_numero: PlaceDuNumero,
    pub numerotation: Numerotation,
    pub rang: usize,
    pub case: Option<Choisie>,
}

/// La case choisie, telle que le panneau la montre.
#[derive(Debug, Clone, PartialEq)]
pub struct Choisie {
    pub id: String,
    /// Son numéro, par la loi de son storyboard : « 3 », ou « 2.3 ».
    pub numero: String,
    pub description: String,
    pub textes: Vec<String>,
    pub plan: Option<Plan>,
    /// Sa durée à elle, si elle en a une.
    pub duree_ms: Option<u32>,
}

impl Lecture {
    /// Ce que le document dit de ce storyboard du tableau actif, et de la case `choisie` — si
    /// elle est à lui.
    pub fn du(store: &Store, sb: &str, choisie: Option<&str>) -> Option<Self> {
        let board = &store.project.active_board_id;
        let storyboard = store.storyboard(board, sb)?;
        let rang = store.storyboards(board).iter().position(|s| s.id == sb);
        let case = choisie.and_then(|id| {
            let c = store.cases(board, sb).into_iter().find(|c| c.id == id)?;
            Some(Choisie {
                id: c.id.clone(),
                numero: store.numero_de_la_case(board, c),
                description: c.description.clone(),
                textes: (0..storyboard.champs.len())
                    .map(|i| c.texte(i).to_string())
                    .collect(),
                plan: c.plan,
                duree_ms: c.duree_ms,
            })
        });
        Some(Self {
            storyboard: storyboard.id.clone(),
            champs: storyboard.champs.clone(),
            duree_ms: storyboard.duree_ms,
            planche: storyboard.planche,
            place_du_numero: storyboard.place_du_numero,
            numerotation: storyboard.numerotation,
            rang: rang.unwrap_or(0),
            case,
        })
    }
}

/// **Un texte de la case choisie, dans le panneau** : son nom — qu'on touche pour renommer le
/// champ, sauf la description —, ce qu'elle y dit, qu'on touche pour l'écrire, et pour un
/// champ, « Sous la case » : le montrer sous chaque case, ou le cacher (fiche 209). La
/// description, elle, y est toujours.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeeDeTexte {
    pub texte: Texte,
    pub nom: WidgetRect,
    pub ecrit: WidgetRect,
    pub sous: Option<WidgetRect>,
}

/// La géométrie de la case choisie.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseLayout {
    /// Où s'écrit « CASE n ».
    pub titre: (f32, f32),
    /// Le champ de sa durée (CHAMP-1).
    pub duree: WidgetRect,
    /// « ↺ » : rendre la case à la durée du storyboard — quand elle a la sienne.
    pub rendre: Option<WidgetRect>,
    /// Le sélecteur du plan, qui tourne.
    pub plan: WidgetRect,
    pub textes: Vec<RangeeDeTexte>,
    pub ajouter_un_champ: WidgetRect,
}

/// La géométrie de la lecture : « ▶ Lire », la durée par case, et la case choisie.
#[derive(Debug, Clone, PartialEq)]
pub struct LectureLayout {
    pub lire: WidgetRect,
    pub duree: WidgetRect,
    /// « Exporter en planches… » (P2.7, fiche 68).
    pub planches: WidgetRect,
    /// À sa droite, le sélecteur de leur papier, qui tourne : « Claires », « Sombres » (fiche 205).
    pub papier: WidgetRect,
    /// Sous eux, « NUMÉRO » : où il s'écrit, et comment il se compte — deux sélecteurs qui
    /// tournent (fiche 206).
    pub numero: (f32, f32),
    pub place: WidgetRect,
    pub compte: WidgetRect,
    pub case: Option<CaseLayout>,
}

/// La hauteur d'une rangée de texte, écart compris, la largeur de la colonne des noms, et celle
/// du bouton « Sous la case ».
const RANGEE: f32 = 22.0;
const NOMS: f32 = 74.0;
const SOUS: f32 = 70.0;

/// **Pose la lecture à partir de `haut`** ; rend sa géométrie et le bas de ce qu'elle occupe.
pub fn poser(frame: ScaledRect, haut: f32, lecture: &Lecture) -> (LectureLayout, f32) {
    let s = crate::theme::clamp_ui_scale(frame.scale);
    let (x, largeur) = (frame.x + 14.0 * s, frame.w - 28.0 * s);
    // Le libellé du champ s'écrit douze points au-dessus de lui (CHAMP-1).
    let y = haut + 14.0 * s;
    let moitie = (largeur - 6.0 * s) / 2.0;
    let lire = WidgetRect::new(x, y - 2.0 * s, moitie, 24.0 * s);
    let duree = WidgetRect::new(x + moitie + 6.0 * s, y, moitie, 20.0 * s);
    let tiers = (largeur - 6.0 * s) / 3.0;
    let planches = WidgetRect::new(x, y + 28.0 * s, largeur - tiers - 6.0 * s, 24.0 * s);
    let papier = WidgetRect::new(x + largeur - tiers, planches.y, tiers, 24.0 * s);
    // Le libellé du numéro, douze points au-dessus de ses sélecteurs, comme celui du plan.
    let numero = (x, planches.y + planches.h + 8.0 * s);
    let sous = numero.1 + 14.0 * s;
    let place = WidgetRect::new(x, sous, moitie, 22.0 * s);
    let compte = WidgetRect::new(x + moitie + 6.0 * s, sous, moitie, 22.0 * s);
    let mut bas = place.y + place.h;
    let case = lecture.case.as_ref().map(|c| {
        let (layout, sous) = poser_la_case(frame, bas + 10.0 * s, lecture, c);
        bas = sous;
        layout
    });
    let layout = LectureLayout {
        lire,
        duree,
        planches,
        papier,
        numero,
        place,
        compte,
        case,
    };
    (layout, bas)
}

/// La case choisie : son titre, sa durée, « ↺ », son plan, puis une rangée par texte.
fn poser_la_case(
    frame: ScaledRect,
    haut: f32,
    lecture: &Lecture,
    c: &Choisie,
) -> (CaseLayout, f32) {
    let s = crate::theme::clamp_ui_scale(frame.scale);
    let (x, largeur) = (frame.x + 14.0 * s, frame.w - 28.0 * s);
    let titre = (x, haut);
    let y = haut + 14.0 * s + 14.0 * s;
    let tiers = (largeur - 12.0 * s) / 3.0;
    let duree = WidgetRect::new(x, y, tiers, 20.0 * s);
    let rendre = c
        .duree_ms
        .is_some()
        .then(|| WidgetRect::new(x + tiers + 4.0 * s, y, 20.0 * s, 20.0 * s));
    let plan_x = x + tiers + 28.0 * s;
    let plan = WidgetRect::new(plan_x, y, x + largeur - plan_x, 20.0 * s);
    let mut haut_rangee = y + 28.0 * s;
    let tous =
        std::iter::once(Texte::Description).chain((0..lecture.champs.len()).map(Texte::Champ));
    let textes = tous
        .map(|texte| {
            let h = (RANGEE - 4.0) * s;
            let nom = WidgetRect::new(x, haut_rangee, NOMS * s, h);
            let sous = matches!(texte, Texte::Champ(_))
                .then(|| WidgetRect::new(x + largeur - SOUS * s, haut_rangee, SOUS * s, h));
            let droite = sous.map_or(x + largeur, |r| r.x - 4.0 * s);
            let gauche = x + (NOMS + 4.0) * s;
            let ecrit = WidgetRect::new(gauche, haut_rangee, droite - gauche, h);
            haut_rangee += RANGEE * s;
            RangeeDeTexte {
                texte,
                nom,
                ecrit,
                sous,
            }
        })
        .collect();
    let ajouter_un_champ = WidgetRect::new(x, haut_rangee + 2.0 * s, 72.0 * s, 18.0 * s);
    let bas = ajouter_un_champ.y + ajouter_un_champ.h;
    let layout = CaseLayout {
        titre,
        duree,
        rendre,
        plan,
        textes,
        ajouter_un_champ,
    };
    (layout, bas)
}

/// **Le clic dans la lecture** — ce qu'il demande, s'il touche quelque chose. Les champs de
/// durée se prennent ailleurs, comme tout champ de nombre (CHAMP-1).
pub fn cliquer(
    layout: &LectureLayout,
    lecture: &Lecture,
    pointer: Pointer,
) -> Option<StoryboardIntent> {
    let hit = |r: WidgetRect| r.contains(pointer.x, pointer.y);
    if hit(layout.lire) {
        let depuis = lecture.case.as_ref().map(|c| c.id.clone());
        return Some(StoryboardIntent::Lire(depuis));
    }
    if hit(layout.planches) {
        return Some(StoryboardIntent::Planches);
    }
    let reglage = if hit(layout.papier) {
        Some(Reglage::Planche(lecture.planche.suivante()))
    } else if hit(layout.place) {
        Some(Reglage::Place(lecture.place_du_numero.suivante()))
    } else if hit(layout.compte) {
        Some(Reglage::Numerotation(lecture.numerotation.suivante()))
    } else {
        None
    };
    if let Some(reglage) = reglage {
        return Some(StoryboardIntent::Regler(reglage));
    }
    let (case, c) = (layout.case.as_ref()?, lecture.case.as_ref()?);
    if case.rendre.is_some_and(hit) {
        return Some(StoryboardIntent::RendreLaDuree(c.id.clone()));
    }
    if hit(case.plan) {
        return Some(StoryboardIntent::Plan(c.id.clone(), Plan::suivant(c.plan)));
    }
    if hit(case.ajouter_un_champ) {
        return Some(StoryboardIntent::NommerLeChamp(None));
    }
    let sous = case.textes.iter().find(|r| r.sous.is_some_and(hit));
    if let Some(Texte::Champ(champ)) = sous.map(|r| r.texte) {
        let montre = !lecture.champs.get(champ)?.sous_les_cases;
        let reglage = Reglage::SousLesCases { champ, montre };
        return Some(StoryboardIntent::Regler(reglage));
    }
    let rangee = case.textes.iter().find(|r| hit(r.nom) || hit(r.ecrit))?;
    match rangee.texte {
        Texte::Champ(rang) if hit(rangee.nom) => Some(StoryboardIntent::NommerLeChamp(Some(rang))),
        texte => Some(StoryboardIntent::Ecrire(c.id.clone(), texte)),
    }
}

#[cfg(test)]
mod tests;
