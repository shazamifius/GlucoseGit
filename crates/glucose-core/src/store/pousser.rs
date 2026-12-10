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

use super::zones::ECART;
use super::Store;
use crate::geometry::Rect;
use crate::types::{Annotation, Board};

/// **Ce que la poussée a écrit à sa dernière image** (🐞 70) : le geste ouvert (son numéro dans le
/// journal), le tableau, et la boîte écrite de chaque nœud poussé.
#[derive(Debug, Clone, Default)]
pub struct Ecrit {
    geste: Option<u64>,
    board: String,
    rects: std::collections::HashMap<String, Rect>,
}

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
}

/// **Un nœud à sa place d'origine** (fiche 145, la voie sans copie) : la boîte qu'il avait quand
/// l'écriture l'a touché la première fois ; sa boîte d'aujourd'hui s'il n'a pas été touché — il est
/// alors à sa place de départ, ou là où une autre main l'a mis.
pub struct AOrigine<'a> {
    id: &'a str,
    membrane: Option<&'a str>,
    cadre: Option<Rect>,
    mur: bool,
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
}

/// Le tableau vu à son départ : chaque nœud touché ramené à son origine.
fn a_l_origine<'a>(board: &'a Board, origines: &[(String, Rect)]) -> Vec<AOrigine<'a>> {
    // Une table : `origines` compte autant d'entrées que de nœuds poussés (6 000 à la poignée d'une
    // étirée contre un mur), la chercher pour chaque nœud du tableau serait quadratique (🐞 69).
    let table: std::collections::HashMap<&str, Rect> =
        origines.iter().map(|o| (o.0.as_str(), o.1)).collect();
    // Les annotations d'abord, puis les photos (🐞 78) : un rang au-delà des annotations est une photo.
    let annotations =
        (board.annotations.iter()).map(|n| (n.id(), n.membrane_id(), n.rect(), false));
    let photos = (board.images.iter()).map(|i| {
        (
            i.id.as_str(),
            i.membrane_id.as_deref(),
            Some(i.bounds()),
            i.locked,
        )
    });
    annotations
        .chain(photos)
        .map(|(id, membrane, rect, mur)| AOrigine {
            id,
            membrane,
            cadre: table.get(id).copied().or(rect),
            mur,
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
        let Some(cadre) = annotations[rang].rect() else {
            break;
        };
        let voulu = bas + ECART;
        if voulu <= cadre.bottom() {
            break;
        }
        poussees.push((rang, voulu));
        bas = voulu;
        parente = annotations[rang].membrane_id();
    }
    poussees
}

/// **Une boîte vue de travers** : ses x pour ses y. Pousser à droite, c'est pousser vers le bas dans
/// le tableau transposé (fiche 198) : une seule loi de balayage sert les deux axes.
fn transposee(r: Rect) -> Rect {
    Rect::new(r.top, r.left, r.height, r.width)
}

/// **Le balayage vers le bas** (Force Scan, Misue et al. 1995, sur un axe) : `voisins` sont les
/// nœuds du niveau, le pousseur passe de `cadre` à `neuve`. Ce qui était entièrement dessous et
/// que le pousseur neuf atteint descend du strict nécessaire — l'écart d'origine gardé, au plus
/// `ECART` —, et pousse à son tour, par haut croissant : l'ordre est gardé. Rend la boîte neuve de
/// chaque voisin qui descend.
fn balayer(voisins: &[(usize, Rect)], cadre: Rect, neuve: Rect) -> Vec<(usize, Rect)> {
    balayer_compte(voisins, cadre, neuve).0
}

/// **Le balayage, et son travail compté** : le nombre de pousseurs que chaque voisin a relus, au
/// total. Un nombre, pas une durée — le même sur toutes les machines : c'est lui qui dit qu'un
/// mur de 6 000 cartes se pousse sans que chacune relise tous les pousseurs (🐞 69, fiche 299).
fn balayer_compte(
    voisins: &[(usize, Rect)],
    cadre: Rect,
    neuve: Rect,
) -> (Vec<(usize, Rect)>, u64) {
    // Un pousseur dont le bas n'avance pas ne pousse rien : le haut qu'il donne à un voisin
    // (`bas + min(ECART, écart)`) ne dépasse jamais le haut de ce voisin. Pousser sur un seul axe ne
    // coûte donc que le balayage de cet axe.
    if neuve.bottom() <= cadre.bottom() {
        return (Vec::new(), 0);
    }
    // Seul ce qui est entièrement sous le bas de départ peut descendre : un pousseur (le nôtre,
    // ou un voisin poussé, lui-même sous ce bas) ne donne à un nœud qu'un haut plus bas que le sien
    // si le nœud est dessous. Le rang dans `voisins` départage les hauts égaux (le tri reste stable).
    let cle = |t: f64| {
        let b = t.to_bits();
        if b >> 63 == 1 {
            !b
        } else {
            b | 1 << 63
        }
    };
    let mut ordre: Vec<(u64, usize)> = (voisins.iter().enumerate())
        .filter(|(_, v)| v.1.top >= cadre.bottom())
        .map(|(i, v)| (cle(v.1.top), i))
        .collect();
    ordre.sort_unstable();
    let dessous = ordre.into_iter().map(|(_, i)| voisins[i]);
    // Chaque pousseur : sa boîte de départ, et sa boîte neuve — rangés par colonnes (leur étendue
    // en x), pour que chaque voisin ne relise que les pousseurs de ses colonnes, pas tous : un mur
    // de 6 000 cartes poussées était quadratique (🐞 69, fiche 299).
    let mut pousseurs = Pousseurs::new(voisins);
    pousseurs.ajouter(cadre, neuve);
    let mut pousses = Vec::new();
    for (rang, c) in dessous {
        let haut = pousseurs.haut_pour(c);
        // Un nœud qui n'a pas bougé ne pousse rien (sa boîte neuve est la sienne : le plus bas que
        // `haut` atteigne est le haut de `c`) : seuls ceux qui descendent deviennent pousseurs, et
        // la passe reste linéaire pour qui ne pousse que quelques voisins (fiche 278).
        if haut > c.top {
            let descendu = Rect { top: haut, ..c };
            pousses.push((rang, descendu));
            pousseurs.ajouter(c, descendu);
        }
    }
    (pousses, pousseurs.lectures.get())
}

/// **Les pousseurs d'un balayage, rangés par colonnes** : la largeur d'une colonne est la largeur
/// moyenne des voisins (elle vient des données, aucune constante) ; une boîte qui couvre plus de
/// huit colonnes vit à part et se lit toujours.
struct Pousseurs {
    colonne: f64,
    par_colonne: std::collections::HashMap<i64, Vec<(Rect, Rect)>>,
    grands: Vec<(Rect, Rect)>,
    /// Les pousseurs relus, tous voisins confondus : le travail du balayage.
    lectures: std::cell::Cell<u64>,
}

impl Pousseurs {
    fn new(voisins: &[(usize, Rect)]) -> Self {
        let somme: f64 = voisins.iter().map(|v| v.1.width).sum();
        let colonne = (somme / voisins.len().max(1) as f64).max(1.0);
        Self {
            colonne,
            par_colonne: std::collections::HashMap::new(),
            grands: Vec::new(),
            lectures: std::cell::Cell::new(0),
        }
    }

    /// Les colonnes que couvre l'étendue en x de `r`.
    fn colonnes(&self, r: Rect) -> std::ops::RangeInclusive<i64> {
        let c = |x: f64| (x / self.colonne).floor() as i64;
        c(r.left)..=c(r.right())
    }

    fn ajouter(&mut self, depart: Rect, neuve: Rect) {
        let cols = self.colonnes(neuve);
        if cols.end() - cols.start() > 8 {
            self.grands.push((depart, neuve));
            return;
        }
        for c in cols {
            self.par_colonne.entry(c).or_default().push((depart, neuve));
        }
    }

    /// Le haut que les pousseurs de ses colonnes donnent à `c` (le sien, s'ils ne l'atteignent pas).
    fn haut_pour(&self, c: Rect) -> f64 {
        let cols = self.colonnes(c);
        let dans_la_largeur = cols.end() - cols.start() <= 8;
        let lus: Box<dyn Iterator<Item = &(Rect, Rect)>> = if dans_la_largeur {
            Box::new(
                cols.filter_map(|k| self.par_colonne.get(&k))
                    .flatten()
                    .chain(self.grands.iter()),
            )
        } else {
            Box::new(
                self.par_colonne
                    .values()
                    .flatten()
                    .chain(self.grands.iter()),
            )
        };
        let compte = &self.lectures;
        lus.inspect(|_| compte.set(compte.get() + 1))
            .filter(|(p, n)| n.left < c.right() && c.left < n.right() && p.bottom() <= c.top)
            .map(|(p, n)| n.bottom() + ECART.min(c.top - p.bottom()))
            .fold(c.top, f64::max)
    }
}

/// **Les voisins que pousse le nœud `id` pendant qu'on l'écrit** (fiche 145 ; sa réponse sur
/// `relais-rep-327`) : `depart` est son tableau au début de l'écriture, `neuve` sa boîte courante.
/// À son niveau (même membrane), ce qui était dessous s'écarte vers le bas ([`balayer`]) ; ce qui
/// était à sa droite, à sa hauteur, s'écarte vers la droite quand un texte libre s'élargit (fiche
/// 198) — le même balayage, sur le tableau transposé, le pousseur réduit à la hauteur qu'il avait
/// et qu'il a encore : ce qui était en bas à droite descend, jamais les deux. Bouger sur un axe garde la séparation
/// sur l'autre : les deux balayages ne se gênent pas. Une fonction de l'état de départ, jamais
/// une suite de poussées : effacer fait revenir, sans dérive. Rend le rang de chaque voisin qui
/// bouge et sa boîte neuve.
pub fn voisins_pousses<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<(usize, Rect)> {
    let Some((cadre, niveau)) =
        (depart.iter().find(|a| a.id() == id)).and_then(|a| Some((a.rect()?, a.membrane_id())))
    else {
        return Vec::new();
    };
    let voisins: Vec<(usize, Rect)> = (depart.iter().enumerate())
        .filter(|(_, a)| a.id() != id && a.membrane_id() == niveau && !a.mur())
        .filter_map(|(rang, a)| Some((rang, a.rect()?)))
        .collect();
    let large = Rect {
        height: cadre.height.min(neuve.height),
        ..neuve
    };
    let transposes: Vec<(usize, Rect)> = voisins.iter().map(|&(r, c)| (r, transposee(c))).collect();
    let mut pousses = balayer(&voisins, cadre, neuve);
    for (rang, t) in balayer(&transposes, transposee(cadre), transposee(large)) {
        let a_droite = transposee(t);
        match pousses.iter_mut().find(|p| p.0 == rang) {
            Some(p) => p.1.left = a_droite.left,
            None => pousses.push((rang, a_droite)),
        }
    }
    pousses
}

/// **Ce que pousse le nœud `id` pendant qu'on l'écrit, à chaque étage** (fiches 145 et 198) : ses
/// voisins ([`voisins_pousses`]), puis sa membrane, qui grandit — vers le bas, vers la droite —
/// jusqu'à ce qui a grandi ou bougé dans ce sens en elle (+ `ECART`), et pousse à son tour les
/// siens, jusqu'à la première qui le contient déjà. Seul ce qui avance pousse : un texte qui
/// dépassait déjà sur un bord sans avancer de ce côté ne la touche pas. Rend la boîte neuve de
/// chaque voisin poussé et de chaque membrane qui grandit, par rang.
pub fn pousser_en_ecrivant<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<(usize, Rect)> {
    let mut faits: Vec<(usize, Rect)> = Vec::new();
    let (mut qui, mut neuve) = (id.to_string(), neuve);
    while faits.len() <= depart.len() {
        let Some(cadre) = depart.iter().find(|a| a.id() == qui).and_then(|a| a.rect()) else {
            break;
        };
        let pousses = voisins_pousses(depart, &qui, neuve);
        let avances = (pousses.iter())
            .filter_map(|&(r, n)| Some((depart[r].rect()?, n)))
            .chain(std::iter::once((cadre, neuve)));
        let (mut droite, mut bas) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (avant, apres) in avances {
            if apres.right() > avant.right() {
                droite = droite.max(apres.right() + ECART);
            }
            if apres.bottom() > avant.bottom() {
                bas = bas.max(apres.bottom() + ECART);
            }
        }
        faits.extend(pousses);
        let Some((rang, membrane)) = (depart.iter().find(|a| a.id() == qui))
            .and_then(|a| a.membrane_id())
            .and_then(|m| depart.iter().position(|a| a.id() == m))
            .and_then(|r| Some((r, depart[r].rect()?)))
        else {
            break;
        };
        if droite <= membrane.right() && bas <= membrane.bottom() {
            break;
        }
        let grandie = Rect {
            width: droite.max(membrane.right()) - membrane.left,
            height: bas.max(membrane.bottom()) - membrane.top,
            ..membrane
        };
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
/// geste — le nœud `id` de ce tableau a descendu son bas à `bas`, ses membranes le suivent.
pub fn pousser_dans_le_tableau(board: &mut Board, id: &str, bas: f64) {
    for (rang, bas) in membranes_poussees(&board.annotations, id, bas) {
        poser_le_bas(&mut board.annotations[rang], bas);
    }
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
    pub fn pousser_en_ecrivant(
        &mut self,
        board_id: &str,
        origines: &mut Vec<(String, Rect)>,
        id: &str,
    ) {
        self.oublier_les_deplaces(board_id, origines, id);
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return;
        };
        let Some(neuve) = (b.annotations.iter().find(|a| a.id() == id))
            .and_then(Annotation::rect)
            .or_else(|| (b.images.iter().find(|i| i.id == id)).map(|i| i.bounds()))
        else {
            return;
        };
        let depart = a_l_origine(b, origines);
        let faits = pousser_en_ecrivant(&depart, id, neuve);
        let par_rang: std::collections::HashMap<usize, Rect> =
            faits.iter().rev().copied().collect();
        let anciens: std::collections::HashSet<&str> =
            origines.iter().map(|o| o.0.as_str()).collect();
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
        self.poussee_ecrite = Ecrit {
            geste: self.journal.en_cours().map(|(n, _)| n),
            board: board_id.to_string(),
            rects: touches.iter().cloned().collect(),
        };
        self.ecrire_les_poussees(board_id, touches);
    }

    /// **Un voisin que quelqu'un d'autre a déplacé n'est plus à la loi de ce geste** (🐞 70) : ses
    /// origines gardées l'auraient ramené d'où la loi le pousse, effaçant le déplacement d'un agent,
    /// d'un participant ou d'un `Ctrl+Z`. Ce que la dernière image a écrit est retenu ; ce qui n'a
    /// plus cette boîte a été touché ailleurs : son origine est oubliée, sa place d'aujourd'hui
    /// devient son départ. Rien ne se compare hors de ce geste (le numéro du geste fait foi).
    fn oublier_les_deplaces(&self, board_id: &str, origines: &mut Vec<(String, Rect)>, id: &str) {
        let ecrit = &self.poussee_ecrite;
        let Some((geste, _)) = self.journal.en_cours() else {
            return;
        };
        if ecrit.geste != Some(geste) || ecrit.board != board_id || origines.len() < 2 {
            return;
        }
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return;
        };
        let deplaces: std::collections::HashSet<&str> = (b.annotations.iter())
            .filter_map(|a| Some((a.id(), a.rect()?)))
            .chain(b.images.iter().map(|i| (i.id.as_str(), i.bounds())))
            .filter(|(nom, r)| {
                ecrit.rects.get(*nom).is_some_and(|w| {
                    [
                        r.left - w.left,
                        r.top - w.top,
                        r.width - w.width,
                        r.height - w.height,
                    ]
                    .iter()
                    .any(|d| d.abs() > 1e-6)
                })
            })
            .map(|(nom, _)| nom)
            .collect();
        origines.retain(|o| o.0 == id || !deplaces.contains(o.0.as_str()));
    }

    /// **Écrire ce que la loi a poussé**, en peu de gestes : les nœuds qui vont du même pas
    /// (`dx`, `dy`) se translatent ensemble — un mur de 6 000 cartes poussées de 12 n'est qu'une
    /// translation, pas 6 000 qui relisent chacune le tableau (🐞 69, fiche 299). Les membranes
    /// (qui emportent leur contenu, et changent parfois de taille) gardent le chemin d'un nœud à
    /// la fois, relu à chaque pas.
    fn ecrire_les_poussees(&mut self, board_id: &str, touches: Vec<(String, Rect)>) {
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
            if (cible.width - actuel.width).abs() > 1e-9
                || (cible.height - actuel.height).abs() > 1e-9
            {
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
            let delta = (cible.left - actuel.left, cible.top - actuel.top);
            if delta.0 != 0.0 || delta.1 != 0.0 {
                self.translater_ensemble(board_id, std::slice::from_ref(&qui), delta);
            }
            if (cible.width - actuel.width).abs() > 1e-9
                || (cible.height - actuel.height).abs() > 1e-9
            {
                self.set_annotation_rect(board_id, &qui, cible);
            }
        }
    }

    /// Une translation de ces nœuds (et de ce qu'ils emportent), un seul pas dans le geste ouvert.
    fn translater_ensemble(&mut self, board_id: &str, ids: &[String], delta: (f64, f64)) {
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

    /// **La photo des places** : le coin haut-gauche de chaque annotation du tableau, dans l'ordre
    /// du tableau (`None` pour ce qui n'a pas de boîte). Prise avant un geste qui déplace des
    /// nœuds, elle dit ensuite ce qui a bougé ([`Store::deplaces_depuis`]) — de quoi les faire
    /// glisser (🐞 57, fiche 292) sans qu'aucun écrivain n'ait à dire ce qu'il a poussé.
    pub fn places_des_annotations(&self, board_id: &str) -> Vec<Option<(f64, f64)>> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        let place = |a: &Annotation| a.rect().map(|r| (r.left, r.top));
        b.annotations.iter().map(place).collect()
    }

    /// **Ce qui a changé de place depuis cette photo** : `(id, ancienne place, nouvelle place)`.
    /// Rien si le tableau a changé de forme (un nœud posé ou retiré entre-temps).
    pub fn deplaces_depuis(&self, board_id: &str, avant: &[Option<(f64, f64)>]) -> Vec<Deplace> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        if b.annotations.len() != avant.len() {
            return Vec::new();
        }
        (b.annotations.iter().zip(avant))
            .filter_map(|(a, de)| {
                let r = a.rect()?;
                let (de, vers) = ((*de)?, (r.left, r.top));
                (de != vers).then(|| (a.id().to_string(), de, vers))
            })
            .collect()
    }
}

mod mur;
pub use mur::jusqu_au_mur;
#[cfg(test)]
mod photos;
#[cfg(test)]
mod tests;
