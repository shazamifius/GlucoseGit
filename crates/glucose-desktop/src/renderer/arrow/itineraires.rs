//! **Les itinéraires retenus** (FLECHE-5) : le détour d'une flèche se cherche quand ce dont il
//! dépend change, pas à chaque lecture de son tracé.
//!
//! Le dessin, le survol, le clic, les poignées et l'étiquette lisent tous le tracé d'une flèche
//! — plusieurs fois par image. Un itinéraire dépend de ses deux bouts et des obstacles. Une
//! entrée ne vaut que pour les bouts qu'elle a vus : une flèche en cours de tracé, qui suit la
//! souris sans que le document change, se recherche à chaque bout nouveau. Quand le document
//! est publié à neuf — une nouvelle version —, tout est oublié d'un bloc.
//!
//! # Pendant un geste : n'oublier que ce que le geste concerne
//!
//! Pendant un glisser, la version n'avance pas, mais le document change à chaque mouvement. Tout
//! oublier à chaque image ferait chercher toutes les flèches visibles à chaque image — et une
//! flèche qui longe deux cents cartes coûte deux millisecondes. Or un itinéraire tient encore,
//! **exactement**, tant que :
//!
//! * aucun obstacle qu'il a lu en se cherchant n'a bougé — les autres ne le contraignaient pas :
//!   c'est l'argument même de la recherche paresseuse (`glucose_core::arrow::contour`) ;
//! * aucun nœud déplacé ne barre son chemin.
//!
//! Chaque entrée retient donc les rangs de ce qu'elle a lu, et seules celles que le geste
//! touche sont refaites. Une flèche s'écarte de la carte qu'on glisse pendant qu'on la glisse,
//! comme chez Tauri, qui recalculait tout à chaque image — et les autres ne coûtent rien.
//!
//! # ITINERAIRE-2 — le rendu n'attend pas les itinéraires (fiche 102)
//!
//! Une nouvelle version oubliait tout d'un bloc, et l'image suivante cherchait d'un coup toutes
//! les flèches visibles. Sur la carte de Wikipédia et ses 1 128 liens, qui longent chacun des
//! centaines de nœuds : **2,2 s pour une image** au début d'un glisser, 0,9 s en zoomant, 0,66 s
//! au repos (sa session du 10/11 : « clairement 0 fps par moment »). La loi est celle des teintes
//! (TEINTES-1, REPOS-2) : ce qui change rend les itinéraires **périmés** sans les oublier ; une
//! image cherche ce que sa tranche permet — au moins un —, et montre le chemin d'avant pour le
//! reste, une ligne droite pour une flèche qui n'en a jamais eu ; au repos, le réveil paie ces
//! dettes hors de toute image ([`crate::renderer::Renderer::rattraper_les_itineraires`]), et une
//! seule image montre le tout. Sans tranche, tout se cherche : les épreuves restent
//! déterministes.
//!
//! # ITINERAIRE-3 — un itinéraire vaut pour son cadre (🐞 138, fiche 373)
//!
//! Une flèche se cherche dans le cadre qui la lit : le monde, ou le contenu d'une minimisée,
//! chacun dans ses coordonnées. Une seule place par flèche, et un lecteur d'un autre cadre — la
//! souris lue dans une minimisée, le réveil qui payait tout dans le monde — remplaçait le tracé
//! que le dessin venait de chercher : l'image suivante montrait l'autre, ou le chemin droit, et
//! la flèche sautait d'un tracé à l'autre (sa bêta 12). Chaque cadre a donc sa place, et une
//! dette se paie dans le cadre où elle est née.

mod fond;
mod voies;

use glucose_core::arrow::contour;
use glucose_core::arrow::{Bout, Itineraire};
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, Board};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

type Point = (f64, f64);

/// L'état du document qu'une mémoire décrit : sa version, le numéro du geste en cours (zéro
/// hors geste), combien d'écritures ce geste a faites, et les longueurs des trois listes du
/// tableau — qui disent ce qu'un rang désigne.
pub type Epoque = (u64, u64, usize, [usize; 3]);

/// Un itinéraire retenu : les bouts qu'il a vus, ses étapes, et les rangs des obstacles lus en
/// le cherchant (triés).
struct Entree {
    /// Le cadre où il a été cherché : le monde (`None`), ou une minimisée (ITINERAIRE-3).
    cadre: Option<u32>,
    bouts: (Bout, Bout, bool),
    /// Les coudes posés par la main qu'il a vus (COUDE-2).
    coudes: Vec<Point>,
    etapes: Vec<Point>,
    lus: Vec<u32>,
    /// Cherché pour l'état présent du document ; périmé, il se montre en attendant d'être refait.
    frais: bool,
}

/// Une flèche montrée d'un chemin d'avant, et le cadre où la chercher.
pub(crate) type Dette = (Option<u32>, String);

/// La mémoire des itinéraires, flèche par flèche.
#[derive(Default)]
pub struct Itineraires {
    epoque: Cell<Epoque>,
    /// Par flèche, un itinéraire par cadre qui l'a lue — presque toujours un seul.
    table: RefCell<HashMap<String, Vec<Entree>>>,
    /// Les rangs lus par l'itinéraire en train de se chercher.
    lecture: RefCell<Option<Vec<u32>>>,
    /// Combien d'itinéraires ont été réellement cherchés — l'instrument des épreuves.
    recherches: Cell<u64>,
    /// Le temps qu'une image a pour chercher (ITINERAIRE-2) ; sans, tout se cherche.
    tranche: Cell<Option<Duration>>,
    echeance: Cell<Option<Instant>>,
    une_faite: Cell<bool>,
    /// Les flèches que la dernière image a montrées d'un chemin d'avant.
    dettes: RefCell<Vec<Dette>>,
    /// **Les flèches parallèles du tableau, rangées** (fiche 149 § 2) : une fois par version,
    /// oubliées avec les chemins.
    paralleles: RefCell<Option<glucose_core::arrow::Paralleles>>,
    /// **On lit sans chercher** (fiche 281) : la sonde de la scène demande où passe chaque
    /// flèche, avant l'image ; elle doit lire ce que le dessin lirait, sans prendre sa tranche.
    sans_chercher: Cell<bool>,
    /// **Les voies** (🐞 140, fiche 381) : les étapes écartées de leurs voisines, cadre par cadre.
    voies: RefCell<voies::Voies>,
    /// Un itinéraire a changé depuis la dernière répartition.
    voies_a_refaire: Cell<bool>,
    /// L'image en cours a déjà réparti les voies : une fois par image au plus.
    voies_de_l_image: Cell<bool>,
    /// **Le fond** (🐞 149, fiche 384) : où en est la passe qui cherche toutes les flèches du
    /// tableau, hors image.
    fond: Cell<fond::Fond>,
    /// Combien de flèches le tableau porte : la mémoire qui en connaît moins de fraîches doit le
    /// fond.
    fleches: Cell<usize>,
    /// Combien de fois les voies ont été réparties — l'instrument des épreuves.
    repartitions: Cell<u64>,
}

impl Itineraires {
    /// Oublie tout : un autre tableau.
    pub fn oublier(&self) {
        self.table.borrow_mut().clear();
        self.paralleles.take();
        self.voies.borrow_mut().clear();
        self.voies_a_refaire.set(false);
        self.fond_a_refaire();
    }

    /// **Le rang d'une flèche parmi ses parallèles**, et leur nombre (fiche 149 § 2) : le
    /// tableau se range à la première demande qui suit un changement du document.
    pub fn paralleles(
        &self,
        board: &glucose_core::types::Board,
        id: &str,
    ) -> Option<(usize, usize)> {
        self.paralleles
            .borrow_mut()
            .get_or_insert_with(|| glucose_core::arrow::Paralleles::du_board(board))
            .de(id)
    }

    /// **Rend tout périmé**, sans rien oublier : le document a changé, chaque chemin se montre
    /// encore en attendant d'être refait (ITINERAIRE-2).
    pub fn perimer(&self) {
        self.paralleles.take();
        self.fond_a_refaire();
        for entree in self.table.borrow_mut().values_mut().flatten() {
            entree.frais = false;
        }
    }

    /// **Le document a changé** : sur le même tableau, une autre version rend tout périmé — les
    /// chemins se montrent en attendant d'être refaits (ITINERAIRE-2) — et oublie les flèches
    /// retirées ; un autre tableau oublie tout.
    pub fn document_change(&self, board: &Board, meme_tableau: bool) {
        self.fleches.set(board.fleches().count());
        if meme_tableau {
            self.perimer();
            self.oublier_les_retirees(board);
        } else {
            self.oublier();
        }
    }

    /// **Une flèche retirée rend sa voie** (🐞 146, fiche 382) : la mémoire ne garde que les
    /// flèches du tableau. Périmé, son chemin restait dans la table, et la répartition lui
    /// gardait une voie entre ses voisines ; oublié, la répartition est due.
    fn oublier_les_retirees(&self, board: &Board) {
        let mut table = self.table.borrow_mut();
        if table.is_empty() {
            return;
        }
        let fleches: HashSet<&str> = board.fleches().map(Annotation::id).collect();
        let avant = table.len();
        table.retain(|id, _| fleches.contains(id.as_str()));
        if table.len() != avant {
            self.voies_a_refaire.set(true);
        }
    }

    /// **Le temps qu'une image a pour chercher** : posé par le vrai lancement.
    pub fn accorder_la_tranche(&self, tranche: Option<Duration>) {
        self.tranche.set(tranche);
    }

    /// **Ouvre la tranche d'une image** : elle refait le compte de ce qu'elle doit.
    pub fn ouvrir_la_tranche(&self) {
        self.dettes.borrow_mut().clear();
        self.voies_de_l_image.set(false);
        self.rouvrir();
    }

    /// Une tranche neuve, sans oublier les dettes : le rattrapage hors d'une image.
    fn rouvrir(&self) {
        self.echeance
            .set(self.tranche.get().map(|t| Instant::now() + t));
        self.une_faite.set(false);
    }

    /// La tranche est-elle épuisée ? Jamais avant le premier itinéraire : la cascade avance.
    fn plus_de_temps(&self) -> bool {
        self.une_faite.get() && self.echeance.get().is_some_and(|e| Instant::now() >= e)
    }

    /// **Reste-t-il des itinéraires à refaire**, ou des voies à répartir (🐞 140) ?
    pub fn en_retard(&self) -> bool {
        !self.dettes.borrow().is_empty() || self.voies_dues() || self.fond_du()
    }

    /// Les flèches dues, prises : le rattrapage les paie, ou les remet.
    pub(crate) fn prendre_les_dettes(&self) -> Vec<Dette> {
        let dettes = std::mem::take(&mut *self.dettes.borrow_mut());
        self.rouvrir();
        dettes
    }

    /// **Se met à l'époque du document.** Une autre version, des listes d'une autre longueur, un
    /// geste qui s'achève sans nouvelle version — annulé, le document revenu à l'état d'avant —
    /// : tout est oublié. Un geste qui commence, ou de nouvelles écritures dans le même geste :
    /// n'est oublié que ce que touchent les nœuds qu'il a touchés, `(rang, boîte d'obstacle)`.
    pub fn suivre(&self, epoque: Epoque, touches: impl FnOnce() -> Vec<(u32, Option<Rect>)>) {
        let (version, numero, ecrits, longueurs) = epoque;
        let (v, n, e, l) = self.epoque.replace(epoque);
        let commence = n == 0 && numero != 0;
        if (v, l) != (version, longueurs) || (n != numero && !commence) {
            self.perimer();
            return;
        }
        if n == numero && e == ecrits {
            return;
        }
        self.oublier_les_touches(&touches());
    }

    /// **N'oublie que les itinéraires que ces nœuds concernent**, `(rang, boîte d'obstacle)` :
    /// un geste qui les a touchés, une glissade qui les déplace (🐞 57).
    pub fn oublier_les_touches(&self, touches: &[(u32, Option<Rect>)]) {
        for entree in self.table.borrow_mut().values_mut().flatten() {
            if entree.frais && entree.touchee(touches) {
                entree.frais = false;
                self.fond_a_refaire();
            }
        }
    }

    /// **Lit les tracés sans en chercher aucun**, le temps de `lire` (fiche 281).
    pub(crate) fn sans_chercher<R>(&self, lire: impl FnOnce() -> R) -> R {
        let avant = self.sans_chercher.replace(true);
        let lu = lire();
        self.sans_chercher.set(avant);
        lu
    }

    /// Combien de fois les voies ont été réparties depuis la création.
    pub fn repartitions(&self) -> u64 {
        self.repartitions.get()
    }

    /// Combien d'itinéraires ont été cherchés depuis la création.
    pub fn recherches(&self) -> u64 {
        self.recherches.get()
    }

    /// Note qu'un obstacle a été lu par l'itinéraire en train de se chercher.
    pub(crate) fn noter(&self, rang: u32) {
        if let Some(lus) = self.lecture.borrow_mut().as_mut() {
            lus.push(rang);
        }
    }

    /// **Le chemin d'avant, ou droit** : ce qui se montre d'une flèche qu'on ne cherche pas.
    /// Un coude qu'on glisse se montre sous la main, jamais à sa place d'avant : un chemin
    /// d'autres coudes cède à ses coudes, tout droit entre eux.
    fn chemin_d_avant(&self, cadre: Option<u32>, cle: &Itineraire<'_>) -> Vec<Point> {
        (self.table.borrow().get(cle.fleche))
            .and_then(|v| v.iter().find(|e| e.cadre == cadre))
            .filter(|e| e.coudes == cle.coudes)
            .map_or_else(|| cle.coudes.to_vec(), |e| e.etapes.clone())
    }

    /// L'itinéraire retenu pour cette clé dans ce cadre, ou celui que `calcul` trouve — alors
    /// retenu, avec ce qu'il a lu ; montré sur sa voie (🐞 140).
    pub(crate) fn retenu(
        &self,
        cadre: Option<u32>,
        cle: &Itineraire<'_>,
        calcul: &mut dyn FnMut() -> Vec<Point>,
    ) -> Vec<Point> {
        let etapes = self.cherche(cadre, cle, calcul);
        self.sur_sa_voie(cadre, cle.fleche, etapes)
    }

    /// L'itinéraire retenu, ou cherché et retenu : ses étapes telles que la recherche les rend.
    fn cherche(
        &self,
        cadre: Option<u32>,
        cle: &Itineraire<'_>,
        calcul: &mut dyn FnMut() -> Vec<Point>,
    ) -> Vec<Point> {
        let bouts = (cle.depart, cle.arrivee, cle.courbe);
        let table = self.table.borrow();
        let ici = (table.get(cle.fleche)).and_then(|v| v.iter().find(|e| e.cadre == cadre));
        if let Some(entree) = ici {
            if entree.frais && entree.bouts == bouts && entree.coudes == cle.coudes {
                return entree.etapes.clone();
            }
        }
        drop(table);
        // La sonde lit : le chemin d'avant, ou droit — ni recherche, ni dette.
        if self.sans_chercher.get() {
            return self.chemin_d_avant(cadre, cle);
        }
        // Plus de temps dans cette image : le chemin d'avant, ou droit, et une dette.
        if self.plus_de_temps() {
            let mut dettes = self.dettes.borrow_mut();
            if !dettes.iter().any(|(c, d)| *c == cadre && d == cle.fleche) {
                dettes.push((cadre, cle.fleche.to_string()));
            }
            return self.chemin_d_avant(cadre, cle);
        }
        self.une_faite.set(true);
        *self.lecture.borrow_mut() = Some(Vec::new());
        let etapes = calcul();
        let mut lus = self.lecture.borrow_mut().take().unwrap_or_default();
        lus.sort_unstable();
        lus.dedup();
        self.recherches.set(self.recherches.get() + 1);
        let neuve = Entree {
            cadre,
            bouts,
            coudes: cle.coudes.to_vec(),
            etapes: etapes.clone(),
            lus,
            frais: true,
        };
        let mut table = self.table.borrow_mut();
        let cadres = table.entry(cle.fleche.to_string()).or_default();
        // Les voies ne dépendent que du chemin : retrouvé tel quel, il ne les rend pas dues.
        let meme = |e: &Entree| (e.bouts, &e.coudes, &e.etapes) == (bouts, &neuve.coudes, &etapes);
        match cadres.iter_mut().find(|e| e.cadre == cadre) {
            Some(e) => {
                self.voies_a_refaire
                    .set(self.voies_a_refaire.get() || !meme(e));
                *e = neuve;
            }
            None => {
                self.voies_a_refaire.set(true);
                cadres.push(neuve);
            }
        }
        etapes
    }
}

impl Entree {
    /// Un nœud touché par le geste compte-t-il pour cet itinéraire ? S'il a été lu en le
    /// cherchant, ou s'il barre maintenant son chemin.
    fn touchee(&self, touches: &[(u32, Option<Rect>)]) -> bool {
        let (a, b) = (self.bouts.0.point, self.bouts.1.point);
        touches.iter().any(|(rang, boite)| {
            self.lus.binary_search(rang).is_ok()
                || boite.is_some_and(|r| contour::barre(a, &self.etapes, b, r))
        })
    }
}

impl crate::renderer::Renderer {
    /// **ITINERAIRE-2 — payer hors d'une image ce que la dernière a dû** (REPOS-2, pour les
    /// flèches). `None` : rien n'est dû. `Some(false)` : la tranche est épuisée, revenir sans
    /// image. `Some(true)` : une image est due, une seule — tout est refait, ou le document a
    /// changé depuis l'image et c'est à la suivante de refaire le compte.
    pub(crate) fn rattraper_les_itineraires(
        &mut self,
        store: &glucose_core::store::Store,
    ) -> Option<bool> {
        if !self.itineraires.en_retard() {
            return None;
        }
        let board = self.cible(store)?;
        if self.spatial_version != store.version || self.active_board_id != board.id {
            self.itineraires.prendre_les_dettes();
            return Some(true);
        }
        let noeuds = super::NoeudsDuRendu {
            board,
            index: Some(&self.spatial_hash),
            typographie: &self.typography,
            math: &self.math,
            contournement: Some(super::Contournement::de(
                &self.itineraires,
                &self.suivi_du_geste,
                (self.boite_vivante.as_ref(), self.reduites.carte()),
            )),

            vues: &[],
        };
        for (cadre, id) in self.itineraires.prendre_les_dettes() {
            let rang = self.spatial_hash.rang_de(&id);
            let fleche = rang.and_then(|r| glucose_core::quadtree::noeud_au_rang(board, r));
            if let Some(glucose_core::quadtree::Noeud::Annotation(a)) = fleche {
                fond::chercher_dans_son_cadre(noeuds, cadre, a);
            }
        }
        // Ce qui est à l'écran d'abord (les dettes de l'image), le reste du tableau ensuite.
        if !self.itineraires.dettes_dues() {
            let carte = self.reduites.carte();
            fond::payer_le_fond(noeuds, carte);
        }
        // Les voies se répartissent une fois le fond payé, pas à chaque itinéraire qu'il cherche.
        if self.itineraires.voies_dues() && !self.itineraires.fond_du() {
            self.itineraires.refaire_les_voies();
        }
        Some(!self.itineraires.en_retard())
    }
}
