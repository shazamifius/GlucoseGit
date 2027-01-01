//! **TEXT-FIT-2 — un texte qui grandit pousse sa membrane** (fiche 124).
//!
//! TEXT-FIT-1 fait du texte le plancher de sa carte : quand il demande plus de hauteur — on y écrit,
//! ou une mise en page neuve le coupe autrement —, la carte grandit vers le bas. Sa membrane, elle,
//! restait où elle était. Le 19/11, TABLE-3 a coupé en lignes les tableaux que Claude.ai avait
//! posés dans l'onglet « Textes optimisés » : les textes ont grandi, et sont sortis par le bas de
//! leur membrane — celui du co-working en dépassait déjà de vingt unités.
//!
//! La loi : **le bas d'une membrane suit le bas de ce qui grandit en elle**, avec l'écart du cadre
//! (GROUPER-1) ; et celle qui la contient la suit à son tour, comme MEMB-7 le veut d'une membrane
//! qui grandit. Seul ce qui grandit pousse — un texte qui ne change pas ne touche à rien, même s'il
//! dépasse —, et seul le bas bouge : ni le titre, ni les côtés, ni les voisins (MEMB-7 ne les
//! pousse pas). L'appartenance est celle que le document écrit (`membrane_id`) : un texte qu'on
//! tire hors de sa membrane n'en est plus membre (MEMB-1, au dépôt), il ne l'étire donc jamais.
//!
//! Une loi, deux appelants : le chargement, qui ajuste chaque carte à son texte hors du journal
//! (`ajuster_les_cartes`), et la saisie, dans le geste qu'elle a ouvert ([`Store::pousser_en_ecrivant`], qui pousse aussi les voisins (fiche 145), et à droite ce qu'un texte libre élargi atteint (fiche 198)).

use super::cadre::{cadre_que_demande, encre_de, marge_de, Cotes};
use super::zones::ECART;
use super::Store;
use crate::geometry::Rect;
use crate::types::{Annotation, Board};
use std::collections::HashSet;

/// **Ce que la loi de la fiche 145 lit d'un nœud** : son nom, sa boîte, sa membrane — un nœud, ou un
/// nœud vu à sa place d'origine ([`AOrigine`]), jamais une copie du tableau (une annotation pèse
/// ~512 octets : la cloner pour lire sa boîte coûterait, sur un grand tableau, à chaque saisie).
pub trait Boite {
    fn id(&self) -> &str;
    fn rect(&self) -> Option<Rect>;
    fn membrane_id(&self) -> Option<&str>;
    /// **Un mur** (🐞 78) : un nœud que la loi ne bouge jamais — une photo verrouillée. Il ne se
    /// pousse pas, et ne laisse donc rien passer par lui : ce qui est dessous ne descend pas.
    fn mur(&self) -> bool {
        false
    }
    /// Le titre d'une membrane : il compte dans son encre (🐞 93, 166).
    fn titre(&self) -> Option<&str> {
        None
    }
    /// La marge de son cadre, si c'est une membrane qui en a une (`marge_du_cadre`).
    fn marge(&self) -> Option<f64> {
        None
    }
}

impl Boite for Annotation {
    fn id(&self) -> &str {
        Annotation::id(self)
    }
    fn rect(&self) -> Option<Rect> {
        Annotation::rect(self)
    }
    fn membrane_id(&self) -> Option<&str> {
        Annotation::membrane_id(self)
    }
    fn titre(&self) -> Option<&str> {
        self.titre_de_membrane()
    }
    fn marge(&self) -> Option<f64> {
        marge_de(self)
    }
}

/// **Un nœud à sa place d'origine** (fiche 145, la voie sans copie) : la boîte qu'il avait quand
/// l'écriture l'a touché la première fois ; sa boîte d'aujourd'hui s'il n'a pas été touché — il est
/// alors à sa place de départ, ou là où une autre main l'a mis.
pub struct AOrigine<'a> {
    id: &'a str,
    membrane: Option<&'a str>,
    cadre: Option<Rect>,
    mur: bool,
    noeud: Option<&'a Annotation>,
}

impl Boite for AOrigine<'_> {
    fn id(&self) -> &str {
        self.id
    }
    fn rect(&self) -> Option<Rect> {
        self.cadre
    }
    fn membrane_id(&self) -> Option<&str> {
        self.membrane
    }
    fn mur(&self) -> bool {
        self.mur
    }
    fn titre(&self) -> Option<&str> {
        self.noeud.and_then(Annotation::titre_de_membrane)
    }
    fn marge(&self) -> Option<f64> {
        self.noeud.and_then(marge_de)
    }
}

/// Le tableau vu à son départ : chaque nœud touché ramené à son origine.
pub(super) fn a_l_origine<'a>(board: &'a Board, origines: &[(String, Rect)]) -> Vec<AOrigine<'a>> {
    // Une table : `origines` compte autant d'entrées que de nœuds poussés (6 000 à la poignée d'une
    // étirée contre un mur), la chercher pour chaque nœud du tableau serait quadratique (🐞 69).
    let table: std::collections::HashMap<&str, Rect> =
        origines.iter().map(|o| (o.0.as_str(), o.1)).collect();
    // Les annotations d'abord, puis les photos (🐞 78) : un rang au-delà des annotations est une photo.
    let annotations =
        (board.annotations.iter()).map(|n| (n.id(), n.membrane_id(), n.rect(), false, Some(n)));
    let photos = (board.images.iter()).map(|i| {
        (
            i.id.as_str(),
            i.membrane_id.as_deref(),
            Some(i.bounds()),
            i.locked,
            None,
        )
    });
    annotations
        .chain(photos)
        .map(|(id, membrane, rect, mur, noeud)| AOrigine {
            id,
            membrane,
            cadre: table.get(id).copied().or(rect),
            mur,
            noeud,
        })
        .collect()
}

/// **Les membranes que pousse le nœud `id`, son bas descendu à `bas`**, et le bas neuf de chacune :
/// la sienne d'abord, puis chaque membrane qui la contient, jusqu'à la première qui le contient
/// déjà. Le rang est celui de la membrane dans `annotations`.
fn membranes_poussees(annotations: &[Annotation], id: &str, bas: f64) -> Vec<(usize, f64)> {
    let mut poussees: Vec<(usize, f64)> = Vec::new();
    let mut parente = annotations
        .iter()
        .find(|a| a.id() == id)
        .and_then(Annotation::membrane_id);
    let mut bas = bas;
    while let Some(m) = parente {
        let Some(rang) = annotations
            .iter()
            .position(|a| a.id() == m && matches!(a, Annotation::Membrane { .. }))
        else {
            break;
        };
        // Un cycle de membranes ne doit pas exister ; s'il existait, il ne pousserait pas sans fin.
        if poussees.iter().any(|&(r, _)| r == rang) {
            break;
        }
        let (Some(cadre), Some(marge)) = (annotations[rang].rect(), marge_de(&annotations[rang]))
        else {
            break;
        };
        // La loi du cadre (🐞 166) : ce qui descend jusqu'à `bas`, vu par son seul bas.
        let jusqu_a = (
            Rect::new(cadre.left, bas, 0.0, 0.0),
            Cotes {
                bas: true,
                ..Cotes::default()
            },
        );
        let voulu = cadre_que_demande(cadre, marge, [jusqu_a]).bottom();
        if voulu <= cadre.bottom() {
            break;
        }
        poussees.push((rang, voulu));
        bas = voulu;
        parente = annotations[rang].membrane_id();
    }
    poussees
}

/// **Les voisins que pousse le nœud `id` pendant qu'on l'écrit** (fiche 145) :
/// `depart` est son tableau au début de l'écriture, `neuve` sa boîte courante.
/// À son niveau (même membrane), ce qui était dessous s'écarte vers le bas ; ce qui était à sa
/// droite, à sa hauteur, s'écarte vers la droite quand un texte libre s'élargit (fiche 198) ; vers
/// le haut et la gauche quand une poignée l'y tire — la loi des quatre côtés, et sa garantie
/// ([`pousser_les_voisins`], fiche 397). Une fonction de l'état de départ, jamais
/// une suite de poussées : effacer fait revenir, sans dérive. Rend le rang de chaque voisin qui
/// bouge et sa boîte neuve.
pub fn voisins_pousses<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<(usize, Rect)> {
    Rangement::new(depart).voisins_pousses(id, neuve)
}

/// **Le tableau rangé pour un geste** (🐞 194, fiche 427 § 4) : où est chaque nœud, et le niveau
/// de chaque pousseur, rangé à sa première poussée et gardé pour les suivantes — les pas des
/// dichotomies du mur poussent le même tableau vingt-huit fois par ligne. Rien n'y change pendant
/// le geste : `depart` est son état de départ.
pub(super) struct Rangement<'a, B> {
    pub(super) depart: &'a [B],
    rangs: std::cell::RefCell<std::collections::HashMap<String, Option<usize>>>,
    niveaux: std::cell::RefCell<std::collections::HashMap<usize, std::rc::Rc<niveau::Niveau>>>,
}

impl<'a, B: Boite> Rangement<'a, B> {
    pub(super) fn new(depart: &'a [B]) -> Self {
        Self {
            depart,
            rangs: Default::default(),
            niveaux: Default::default(),
        }
    }

    /// Le rang du premier nœud `id`, cherché une fois par nœud et par geste.
    pub(super) fn rang(&self, id: &str) -> Option<usize> {
        let connu = self.rangs.borrow().get(id).copied();
        connu.unwrap_or_else(|| {
            let rang = self.depart.iter().position(|a| a.id() == id);
            self.rangs.borrow_mut().insert(id.to_string(), rang);
            rang
        })
    }

    /// **Un voisin, vu du pousseur de rang `i`** : son encre — sans la part de son titre qui mordait déjà sur lui. Vu entier,
    /// il passait pour déjà recouvert et ne bougeait pas : la boîte du pousseur montait sur la sienne (fiche 488). Poussé, son
    /// titre mord d'autant qu'avant.
    fn voisin_vu(&self, i: usize, voisin: &B) -> Option<Rect> {
        let (boite, d_ici) = (voisin.rect()?, &self.depart[i]);
        let vu = encre_de(boite, voisin.titre());
        let pousseur = encre_de(d_ici.rect()?, d_ici.titre());
        let bas = pousseur.bottom();
        Some(match boite.top >= bas && vu.overlaps(pousseur) {
            true => Rect::new(vu.left, bas, vu.width, vu.bottom() - bas),
            false => vu,
        })
    }

    /// Le niveau du nœud de rang `i` : ce qui partage sa membrane, sans lui ni les murs, en encre.
    fn niveau(&self, i: usize) -> std::rc::Rc<niveau::Niveau> {
        let fait = self.niveaux.borrow().get(&i).cloned();
        fait.unwrap_or_else(|| {
            let (id, niveau) = (self.depart[i].id(), self.depart[i].membrane_id());
            let voisins: Vec<(usize, Rect)> = (self.depart.iter().enumerate())
                .filter(|(_, a)| a.id() != id && a.membrane_id() == niveau && !a.mur())
                .filter_map(|(rang, a)| Some((rang, self.voisin_vu(i, a)?)))
                .collect();
            let n = std::rc::Rc::new(niveau::Niveau::new(voisins));
            self.niveaux.borrow_mut().insert(i, n.clone());
            n
        })
    }

    /// [`voisins_pousses`], le tableau rangé une fois.
    pub(super) fn voisins_pousses(&self, id: &str, neuve: Rect) -> Vec<(usize, Rect)> {
        let depart = self.depart;
        let Some((i, cadre)) = self.rang(id).and_then(|i| Some((i, depart[i].rect()?))) else {
            return Vec::new();
        };
        // **Le balayage lit l'encre** (🐞 167, la mesure du 🐞 93) : une membrane titrée est sa
        // boîte et la bande de son titre — sinon le titre d'une grande membrane poussée recouvrait
        // le pousseur.
        let encre = |a: &B, r: Rect| encre_de(r, a.titre());
        let pousses = self
            .niveau(i)
            .pousser(encre(&depart[i], cadre), encre(&depart[i], neuve));
        // L'encre poussée, rendue à la boîte : le même pas (la poussée ne change aucune taille).
        (pousses.into_iter())
            .filter_map(|(rang, e)| {
                let r = depart[rang].rect()?;
                let avant = self.voisin_vu(i, &depart[rang])?;
                Some((
                    rang,
                    if avant == r {
                        e
                    } else {
                        Rect {
                            left: r.left + (e.left - avant.left),
                            top: r.top + (e.top - avant.top),
                            ..r
                        }
                    },
                ))
            })
            .collect()
    }
}

/// **Ce que pousse le nœud `id` pendant qu'on l'écrit, à chaque étage** (fiches 145 et 198) : ses
/// voisins ([`voisins_pousses`]), puis sa membrane, qui grandit — de chaque côté (fiche 397) —
/// jusqu'à ce qui a grandi ou bougé dans ce sens en elle (+ `ECART`), et pousse à son tour les
/// siens, jusqu'à la première qui le contient déjà. Seul ce qui avance pousse : un texte qui
/// dépassait déjà sur un bord sans avancer de ce côté ne la touche pas. Rend la boîte neuve de
/// chaque voisin poussé et de chaque membrane qui grandit, par rang.
pub fn pousser_en_ecrivant<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<(usize, Rect)> {
    pousser_en_ecrivant_range(&Rangement::new(depart), id, neuve)
}

/// [`pousser_en_ecrivant`], le tableau rangé une fois pour tout le geste ([`Rangement`]).
pub(super) fn pousser_en_ecrivant_range<B: Boite>(
    rangement: &Rangement<'_, B>,
    id: &str,
    neuve: Rect,
) -> Vec<(usize, Rect)> {
    let depart = rangement.depart;
    let mut faits: Vec<(usize, Rect)> = Vec::new();
    let (mut qui, mut neuve) = (id.to_string(), neuve);
    while faits.len() <= depart.len() {
        let Some(i) = rangement.rang(&qui) else {
            break;
        };
        let pousses = rangement.voisins_pousses(&qui, neuve);
        // Ce qui a avancé en elle : son encre (le titre d'une membrane compris, 🐞 93), et les côtés
        // où il a avancé — seul ce qui avance pousse (fiche 124).
        let portes: Vec<(Rect, Cotes)> = (pousses.iter().copied())
            .chain(std::iter::once((i, neuve)))
            .filter_map(|(r, n)| {
                Some((
                    encre_de(n, depart[r].titre()),
                    Cotes::avances(depart[r].rect()?, n),
                ))
            })
            .collect();
        faits.extend(pousses);
        // Sa membrane grandit par la loi du cadre (🐞 166) ; une minimisée, sans marge, ne grandit pas.
        let Some((rang, membrane, marge)) = (depart[i].membrane_id())
            .and_then(|m| rangement.rang(m))
            .and_then(|r| Some((r, depart[r].rect()?, depart[r].marge()?)))
        else {
            break;
        };
        let grandie = cadre_que_demande(membrane, marge, portes);
        if grandie == membrane {
            break;
        }
        faits.push((rang, grandie));
        (qui, neuve) = (depart[rang].id().to_string(), grandie);
    }
    faits
}

/// Le bas d'une membrane posé à `bas`, son haut gardé.
fn poser_le_bas(membrane: &mut Annotation, bas: f64) {
    if let Annotation::Membrane { y, height, .. } = membrane {
        *height = bas - *y;
    }
}

/// **TEXT-FIT-2, hors du journal** : ce que fait un document qu'on lit, avant qu'il ne devienne un
/// geste — le nœud `id` de ce tableau a descendu son bas à `bas`, ses membranes le suivent. Le texte qui les pousse a grandi : qui
/// l'appelle sait déjà que le tableau a changé.
pub fn pousser_dans_le_tableau(board: &mut Board, id: &str, bas: f64) {
    for (rang, bas) in membranes_poussees(&board.annotations, id, bas) {
        poser_le_bas(&mut board.annotations[rang], bas);
    }
}

/// **Ce que la loi a poussé, retenu dans `origines`** (POUSSER-145) : ce qui revient à son origine
/// est oublié, ce qu'elle touche la première fois retenu ; rend la boîte voulue de chaque nœud
/// touché, à écrire (`ecrire_les_poussees`).
pub(super) fn retenir_les_poussees(
    depart: &[AOrigine<'_>],
    faits: &[(usize, Rect)],
    origines: &mut Vec<(String, Rect)>,
    id: &str,
) -> Vec<(String, Rect)> {
    let par_rang: std::collections::HashMap<usize, Rect> = faits.iter().rev().copied().collect();
    let anciens: std::collections::HashSet<&str> = origines.iter().map(|o| o.0.as_str()).collect();
    let voulu = |rang: usize, cadre: Rect| par_rang.get(&rang).copied().unwrap_or(cadre);
    let touches: Vec<(String, Rect)> = (depart.iter().enumerate())
        .filter(|(_, a)| a.id() != id)
        .filter(|(r, a)| par_rang.contains_key(r) || anciens.contains(a.id()))
        .filter_map(|(r, a)| Some((a.id().to_string(), voulu(r, a.rect()?))))
        .collect();
    // Ce qui revient à son origine est oublié ; ce que la loi touche la première fois, retenu.
    let poussees: Vec<(String, Option<Rect>)> = (faits.iter())
        .map(|f| (depart[f.0].id().to_string(), depart[f.0].rect()))
        .collect();
    {
        let en_poussees: std::collections::HashSet<&str> =
            poussees.iter().map(|p| p.0.as_str()).collect();
        origines.retain(|o| o.0 == id || en_poussees.contains(o.0.as_str()));
    }
    let mut presents: std::collections::HashSet<String> =
        origines.iter().map(|o| o.0.clone()).collect();
    for (qui, cadre) in poussees {
        if let Some(c) = cadre.filter(|_| presents.insert(qui.clone())) {
            origines.push((qui, c));
        }
    }
    touches
}

/// Les nœuds qui vont du même pas : la clé de ce pas (ses bits), le pas, leurs identifiants.
type Groupe = ((u64, u64), (f64, f64), Vec<String>);

/// Un nœud qui a changé de place : son identifiant, sa place d'avant, sa place d'après.
pub type Deplace = (String, (f64, f64), (f64, f64));

impl Store {
    /// **POUSSER-145, par le journal** : le nœud `id` qu'on écrit a sa boîte neuve ; `origines`
    /// garde la boîte d'origine de ce que cette écriture a touché — le nœud écrit dès l'ouverture de
    /// la saisie, chaque voisin et chaque membrane à leur premier déplacement. Chaque voisin prend le
    /// haut que la loi lui donne, en emportant son contenu — ou revient à son origine (effacer fait
    /// remonter), puis est oublié : une autre main peut le bouger. Chaque membrane, son bas. Dans le
    /// geste ouvert : le même `Ctrl+Z` défait la saisie et tout ce qu'elle a poussé.
    ///
    /// Ce qu'une autre main a pris entre deux appels, l'appelant l'a déjà retiré d'`origines` : la
    /// saisie (`laissees`, au bureau), dont chaque pas est un geste ; un tirage de poignée tient un
    /// seul geste, où aucune autre main n'entre (🐞 70, fiche 385).
    pub fn pousser_en_ecrivant(
        &mut self,
        board_id: &str,
        origines: &mut Vec<(String, Rect)>,
        id: &str,
    ) {
        self.pousser_autour(board_id, origines, id, &HashSet::new());
    }

    /// [`pousser_en_ecrivant`](Self::pousser_en_ecrivant), sans bouger `tenus` : chacun d'eux est un mur.
    pub(in crate::store) fn pousser_autour(
        &mut self,
        board_id: &str,
        origines: &mut Vec<(String, Rect)>,
        id: &str,
        tenus: &HashSet<String>,
    ) {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return;
        };
        let Some(neuve) = (b.annotations.iter().find(|a| a.id() == id))
            .and_then(Annotation::rect)
            .or_else(|| (b.images.iter().find(|i| i.id == id)).map(|i| i.bounds()))
        else {
            return;
        };
        let mut depart = a_l_origine(b, origines);
        for n in depart.iter_mut().filter(|n| tenus.contains(n.id)) {
            n.mur = true;
        }
        let faits = pousser_en_ecrivant(&depart, id, neuve);
        let touches = retenir_les_poussees(&depart, &faits, origines, id);
        self.ecrire_les_poussees(board_id, touches);
    }

    /// **Écrire ce que la loi a poussé**, en peu de gestes : les nœuds qui vont du même pas
    /// (`dx`, `dy`) se translatent ensemble — un mur de 6 000 cartes poussées de 12 n'est qu'une
    /// translation, pas 6 000 qui relisent chacune le tableau (🐞 69, fiche 299). Les membranes
    /// (qui emportent leur contenu, et changent parfois de taille) gardent le chemin d'un nœud à
    /// la fois, relu à chaque pas.
    pub(super) fn ecrire_les_poussees(&mut self, board_id: &str, touches: Vec<(String, Rect)>) {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return;
        };
        let actuels: std::collections::HashMap<&str, (Rect, bool)> = (b.annotations.iter())
            .filter_map(|a| {
                Some((
                    a.id(),
                    (a.rect()?, matches!(a, Annotation::Membrane { .. })),
                ))
            })
            .chain(
                b.images
                    .iter()
                    .map(|i| (i.id.as_str(), (i.bounds(), false))),
            )
            .collect();
        let mut groupes: Vec<Groupe> = Vec::new();
        let mut a_part: Vec<(String, Rect)> = Vec::new();
        let mut tailles: Vec<(String, Rect)> = Vec::new();
        for (qui, cible) in touches {
            let Some(&(actuel, membrane)) = actuels.get(qui.as_str()) else {
                continue;
            };
            if membrane {
                a_part.push((qui, cible));
                continue;
            }
            let delta = (cible.left - actuel.left, cible.top - actuel.top);
            if delta.0 != 0.0 || delta.1 != 0.0 {
                let cle = (delta.0.to_bits(), delta.1.to_bits());
                match groupes.iter_mut().find(|g| g.0 == cle) {
                    Some(g) => g.2.push(qui.clone()),
                    None => groupes.push((cle, delta, vec![qui.clone()])),
                }
            }
            if !crate::monde::meme_taille(cible, actuel) {
                tailles.push((qui, cible));
            }
        }
        for (qui, cible) in tailles {
            self.set_annotation_rect(board_id, &qui, cible);
        }
        for (_, delta, ids) in groupes {
            self.translater_ensemble(board_id, &ids, delta);
        }
        for (qui, cible) in a_part {
            let Some(actuel) = (self.project.boards.iter().find(|b| b.id == board_id))
                .and_then(|b| b.annotations.iter().find(|a| a.id() == qui))
                .and_then(Annotation::rect)
            else {
                continue;
            };
            // Une membrane qui grandit (de n'importe quel côté, fiche 397) change de taille et
            // laisse son contenu en place ; une membrane poussée garde sa taille et l'emporte. Au grain
            // du monde, comme `poussees` : sinon, un milliardième d'écart la remonte sans lui (🐞 438).
            if !crate::monde::meme_taille(cible, actuel) {
                self.set_annotation_rect(board_id, &qui, cible);
                continue;
            }
            let delta = (cible.left - actuel.left, cible.top - actuel.top);
            if delta.0 != 0.0 || delta.1 != 0.0 {
                self.translater_ensemble(board_id, std::slice::from_ref(&qui), delta);
            }
        }
    }

    /// Une translation de ces nœuds (et de ce qu'ils emportent), un seul pas dans le geste ouvert.
    pub(super) fn translater_ensemble(
        &mut self,
        board_id: &str,
        ids: &[String],
        delta: (f64, f64),
    ) {
        // Les photos (🐞 78) et les annotations se disent à part : une photo verrouillée ne bouge pas
        // (`translation_de` la saute).
        let emport = (self.project.boards.iter().find(|b| b.id == board_id)).map(|b| {
            let (photos, autres): (Vec<String>, Vec<String>) = ids
                .iter()
                .cloned()
                .partition(|i| b.images.iter().any(|p| &p.id == i));
            super::membranes::Emport::de(b, &photos, &autres)
        });
        let t = emport.and_then(|e| {
            self.translation_de(board_id, &e, &super::choix::Choix::default(), delta)
        });
        if let Some(t) = t.filter(|t| t.apply(&mut self.project)) {
            self.record_as_one_gesture(vec![t]);
        }
    }

    /// **La photo des places** : le coin haut-gauche de chaque photo puis de chaque annotation du
    /// tableau, dans l'ordre de ses rangs (`None` pour ce qui n'a pas de boîte). Prise avant un
    /// geste qui déplace des nœuds, elle dit ensuite ce qui a bougé ([`Store::deplaces_depuis`]) —
    /// de quoi les faire glisser (🐞 57 ; les photos, 🐞 80 ; fiche 292) sans qu'aucun écrivain
    /// n'ait à dire ce qu'il a poussé.
    pub fn places_des_noeuds(&self, board_id: &str) -> Vec<Option<(f64, f64)>> {
        self.coins_des_noeuds(board_id)
            .map(|coins| coins.map(|(_, place)| place).collect())
            .unwrap_or_default()
    }

    /// **Ce qui a changé de place depuis cette photo** : `(id, ancienne place, nouvelle place)`.
    /// Rien si le tableau a changé de forme (un nœud posé ou retiré entre-temps).
    pub fn deplaces_depuis(&self, board_id: &str, avant: &[Option<(f64, f64)>]) -> Vec<Deplace> {
        let Some(coins) = self.coins_des_noeuds(board_id) else {
            return Vec::new();
        };
        let coins: Vec<_> = coins.collect();
        if coins.len() != avant.len() {
            return Vec::new();
        }
        (coins.into_iter().zip(avant))
            .filter_map(|((id, vers), de)| {
                let (de, vers) = ((*de)?, vers?);
                (de != vers).then(|| (id.to_string(), de, vers))
            })
            .collect()
    }

    /// Chaque photo puis chaque annotation du tableau, et son coin haut-gauche.
    fn coins_des_noeuds(
        &self,
        board_id: &str,
    ) -> Option<impl Iterator<Item = (&str, Option<(f64, f64)>)>> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let photos = b.images.iter().map(|i| (i.id.as_str(), Some((i.x, i.y))));
        let notes = (b.annotations.iter()).map(|a| (a.id(), a.rect().map(|r| (r.left, r.top))));
        Some(photos.chain(notes))
    }
}

mod colonnes;
mod cotes;
#[cfg(test)]
use cotes::balayer_compte;
pub(super) use cotes::pousser_les_voisins;
mod montrees;
mod mur;
mod niveau;
pub use mur::{
    hauteur_de_page, hauteur_montree, jusqu_au_mur, murs_du_tableau, murs_qui_arretent,
    plafond_au_mur, plafond_de_page, LARGEUR_DE_LECTURE,
};
#[cfg(test)]
mod ecarter;
#[cfg(test)]
mod garantie;
#[cfg(test)]
mod mesure_192;
#[cfg(test)]
mod photos;
#[cfg(test)]
mod portee_tests;
#[cfg(test)]
mod tests;
