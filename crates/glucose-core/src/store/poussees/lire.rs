//! **Ce qu'un geste a fait aux boîtes** : pour chaque nœud touché, sa boîte d'avant et celle d'après.
//!
//! Un déplacement ne garde que des rangs et un pas ([`Edit::Translation`]) : la boîte d'avant se relit en
//! remontant ses éditions depuis le document d'après, la dernière d'abord.

use super::super::cadre::marge_de;
use super::super::journal::{Edit, Slot};
use crate::geometry::Rect;
use crate::types::{Annotation, Board, BoardImage, Project};
use std::collections::{HashMap, HashSet};

/// Un nœud à un instant : sa boîte et sa membrane.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Etat {
    pub(super) boite: Rect,
    pub(super) membrane: Option<String>,
}

/// **Un nœud qu'un geste a touché.** `avant` manque s'il l'a posé, `apres` s'il l'a retiré.
#[derive(Debug, Clone, Default)]
pub(super) struct Touche {
    pub(super) avant: Option<Etat>,
    pub(super) apres: Option<Etat>,
    /// Son titre et la marge de son cadre, si c'est une membrane.
    pub(super) titre: Option<String>,
    pub(super) marge: Option<f64>,
    /// C'est un texte ou un post-it, et le geste en a changé les mots.
    pub(super) est_un_texte: bool,
    pub(super) recrit: bool,
    /// Sa place dans la liste du tableau, photos après ; rien s'il n'y est plus.
    pub(super) rang: Option<usize>,
}

impl Touche {
    /// Ses deux boîtes, s'il était là avant et l'est encore.
    pub(super) fn boites(&self) -> Option<(Rect, Rect)> {
        Some((self.avant.as_ref()?.boite, self.apres.as_ref()?.boite))
    }
}

/// Les nœuds touchés d'un tableau, par leur nom.
pub(super) type Touches = HashMap<String, Touche>;

/// **Les mêmes, dans l'ordre du tableau** : la loi départage deux voisins par leur rang, et la rejouer dans l'ordre d'une table de
/// noms donnait, d'une fois sur l'autre, une autre réponse (fiche 740).
pub(super) fn dans_l_ordre(touches: &Touches) -> Vec<(&String, &Touche)> {
    let mut tous: Vec<(&String, &Touche)> = touches.iter().collect();
    tous.sort_unstable_by_key(|(id, t)| (t.rang.is_none(), t.rang, *id));
    tous
}

/// Une liste du tableau dont les rangs bougent quand on y pose ou retire.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Liste {
    Photos,
    Annotations,
}

/// Une case posée ou retirée, plus tard dans la file.
struct Decalage<'a> {
    board: &'a str,
    liste: Liste,
    rang: usize,
    /// Qui a été retiré ; rien pour une pose.
    retire: Option<&'a str>,
}

/// La lecture à rebours : ce qu'on sait de l'état juste après l'édition qu'on va lire.
struct Lecture<'a> {
    projet: &'a Project,
    decalages: Vec<Decalage<'a>>,
    /// L'état des nœuds déjà rencontrés, `None` pour un nœud qui n'existe pas encore.
    etats: HashMap<(&'a str, String), Option<Etat>>,
    /// Les tableaux remplacés en entier : avant, on n'en sait rien.
    opaques: HashSet<&'a str>,
}

/// **Lit ces gestes**, du premier au dernier ; `projet` est le document après le dernier. Rend, pour chacun,
/// les nœuds touchés de chaque tableau.
pub(super) fn lire(projet: &Project, gestes: &[&[Edit]]) -> Vec<HashMap<String, Touches>> {
    let mut l = Lecture {
        projet,
        decalages: Vec::new(),
        etats: HashMap::new(),
        opaques: HashSet::new(),
    };
    let mut lus: Vec<_> = (gestes.iter().rev())
        .map(|geste| {
            let mut touches = HashMap::new();
            for e in geste.iter().rev() {
                l.edition(e, &mut touches);
            }
            touches
        })
        .collect();
    lus.reverse();
    lus
}

impl<'a> Lecture<'a> {
    fn edition(&mut self, e: &'a Edit, touches: &mut HashMap<String, Touches>) {
        match e {
            Edit::Board { slot } => {
                let id = slot.after.as_ref().or(slot.before.as_ref());
                self.opaques.extend(id.map(|b| b.id.as_str()));
            }
            Edit::Annotation { board, slot } => {
                let membrane = |a: &Annotation| a.membrane_id().map(str::to_string);
                let etat = |a: &Annotation| Some((a.rect()?, membrane(a)));
                let nom = |a: &'a Annotation| a.id();
                self.case((board, Liste::Annotations), slot, (nom, etat), touches);
                self.mots(board, slot, touches);
            }
            Edit::Image { board, slot } => {
                let etat = |i: &BoardImage| Some((i.bounds(), i.membrane_id.clone()));
                let nom = |i: &'a BoardImage| i.id.as_str();
                self.case((board, Liste::Photos), slot, (nom, etat), touches);
            }
            Edit::Translation {
                board,
                delta,
                images,
                annotations,
                ..
            } => {
                let Some(b) = self.tableau(board) else { return };
                self.deplaces((b, Liste::Photos), *delta, images, touches);
                self.deplaces((b, Liste::Annotations), *delta, annotations, touches);
            }
            _ => {}
        }
    }

    /// Un texte, et ses mots ont-ils changé ?
    fn mots(&self, board: &str, slot: &Slot<Annotation>, touches: &mut HashMap<String, Touches>) {
        let (Some(a @ (Annotation::Text { .. } | Annotation::Sticky { .. })), Some(b)) =
            (slot.before.as_deref(), slot.after.as_deref())
        else {
            return;
        };
        if let Some(t) = touches.get_mut(board).and_then(|t| t.get_mut(b.id())) {
            t.est_un_texte = true;
            t.recrit |= a.own_text() != b.own_text();
        }
    }

    fn tableau(&self, id: &str) -> Option<&'a Board> {
        if self.opaques.contains(id) {
            return None;
        }
        self.projet.boards.iter().find(|b| b.id == id)
    }

    /// Une case changée, posée ou retirée.
    fn case<T>(
        &mut self,
        (board, liste): (&'a str, Liste),
        slot: &'a Slot<T>,
        (nom, etat): (
            impl Fn(&'a T) -> &'a str,
            impl Fn(&T) -> Option<(Rect, Option<String>)>,
        ),
        touches: &mut HashMap<String, Touches>,
    ) {
        if self.opaques.contains(board) {
            return;
        }
        let (avant, apres) = (slot.before.as_deref(), slot.after.as_deref());
        let Some(id) = apres.or(avant).map(&nom) else {
            return;
        };
        if avant.is_none() != apres.is_none() {
            self.decalages.push(Decalage {
                board,
                liste,
                rang: slot.index,
                retire: apres.is_none().then_some(id),
            });
        }
        let lu = |n: Option<&T>| {
            let (boite, membrane) = etat(n?)?;
            Some(Etat { boite, membrane })
        };
        let (avant, apres) = (lu(avant), lu(apres));
        if avant.is_some() || apres.is_some() {
            self.noter((board, id), avant, apres, touches);
        }
    }

    /// Les nœuds d'une translation : leur boîte d'avant est celle d'après, moins le pas.
    fn deplaces(
        &mut self,
        (b, liste): (&'a Board, Liste),
        (dx, dy): (f64, f64),
        rangs: &[u32],
        touches: &mut HashMap<String, Touches>,
    ) {
        for &rang in rangs {
            let Some((id, du_document)) = self.au_rang(b, liste, rang as usize) else {
                continue;
            };
            let cle = (b.id.as_str(), id);
            let apres = match self.etats.get(&cle) {
                Some(connu) => connu.clone(),
                None => du_document,
            };
            let avant = apres.clone().map(|e| Etat {
                boite: Rect {
                    left: e.boite.left - dx,
                    top: e.boite.top - dy,
                    ..e.boite
                },
                ..e
            });
            if avant.is_some() {
                self.noter((cle.0, &cle.1), avant, apres, touches);
            }
        }
    }

    /// Qui est à ce rang au moment de l'édition lue, et son état dans le document s'il y est encore.
    fn au_rang(&self, b: &Board, liste: Liste, rang: usize) -> Option<(String, Option<Etat>)> {
        let mut rang = rang;
        for d in (self.decalages.iter().rev()).filter(|d| d.liste == liste && d.board == b.id) {
            match d.retire {
                Some(id) if d.rang == rang => return Some((id.to_string(), None)),
                Some(_) if d.rang < rang => rang -= 1,
                None if d.rang <= rang => rang += 1,
                _ => {}
            }
        }
        match liste {
            Liste::Photos => b.images.get(rang).map(|i| {
                let etat = Etat {
                    boite: i.bounds(),
                    membrane: i.membrane_id.clone(),
                };
                (i.id.clone(), Some(etat))
            }),
            Liste::Annotations => b.annotations.get(rang).map(|a| {
                let etat = a.rect().map(|boite| Etat {
                    boite,
                    membrane: a.membrane_id().map(str::to_string),
                });
                (a.id().to_string(), etat)
            }),
        }
    }

    /// Une édition a mené ce nœud d'`avant` à `apres`. Le geste se lit à rebours : la première
    /// rencontre dit son arrivée, la dernière son départ.
    fn noter(
        &mut self,
        (board, id): (&'a str, &str),
        avant: Option<Etat>,
        apres: Option<Etat>,
        touches: &mut HashMap<String, Touches>,
    ) {
        if !touches.contains_key(board) {
            touches.insert(board.to_string(), Touches::new());
        }
        let du_tableau = touches.get_mut(board).expect("posé juste au-dessus");
        match du_tableau.get_mut(id) {
            Some(t) => t.avant = avant.clone(),
            None => {
                let touche = Touche {
                    avant: avant.clone(),
                    apres,
                    ..Touche::default()
                };
                du_tableau.insert(id.to_string(), touche);
            }
        }
        self.etats.insert((board, id.to_string()), avant);
    }
}

/// **Le rang de chaque nœud touché, le titre et la marge des membranes**, lus une fois dans le document : la loi de la poussée
/// les demande.
pub(super) fn habiller(b: &Board, touches: &mut Touches) {
    for (rang, a) in b.annotations.iter().enumerate() {
        if let Some(t) = touches.get_mut(a.id()) {
            t.rang = Some(rang);
            t.titre = a.titre_de_membrane().map(str::to_string);
            t.marge = marge_de(a);
        }
    }
    for (rang, i) in b.images.iter().enumerate() {
        if let Some(t) = touches.get_mut(&i.id) {
            t.rang = Some(b.annotations.len() + rang);
        }
    }
}
