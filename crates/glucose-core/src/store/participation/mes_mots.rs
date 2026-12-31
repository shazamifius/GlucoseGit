//! **Mes mots dans un nœud qu'un autre retire** (🐞 410, fiche 611). Il ne les avait pas lus : le nœud et eux disparaissaient chez
//! tous, sans que personne ne l'apprenne.
//!
//! Son retrait porte le nœud **tel qu'il le voyait**. Si le texte n'est pas celui que ma main y a écrit, il a retiré autre chose : je
//! repose le nœud, sous son nom, avec mes mots. C'est ce que fait `Ctrl+Z` d'une suppression, et toutes les versions le lisent
//! pareil. Sous un nom neuf, le sien en ferait un double. Retiré en connaissance de cause, ou seulement déplacé, il ne revient pas.
//!
//! **Un seul le fait** : la dernière main à en avoir écrit le texte.

use super::onglets_perdus::en_supprime;
use super::{Arrivee, Participation};
use crate::store::choix::Choix;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Main, Slot, Transaction};
use crate::store::storyboard::rejouer::{reposer_la_case, reposer_le_storyboard};
use crate::store::Store;
use crate::types::{Annotation, Board, Project, Storyboard, StoryboardPanel};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub(super) struct MesMots {
    /// Les nœuds où ma main, ou celle de mon IA, a écrit en dernier, et lesquels de leurs textes.
    miens: HashMap<String, (Main, HashSet<usize>)>,
    /// Ceux que j'ai reposés, et le texte que l'autre y lisait : son `Ctrl+Z` le remettrait par-dessus mes mots.
    rendus: HashMap<String, Option<String>>,
}

/// Ce qu'un autre a retiré sans l'avoir lu.
#[derive(Debug, Clone)]
pub(super) struct NonLu {
    /// Son tableau, et lui, tel que je le voyais.
    tableau: String,
    quoi: Quoi,
    /// Le texte que l'autre y lisait.
    lu: Option<String>,
    /// La main qui l'avait écrit, et celle qui l'a retiré.
    main: Main,
    par: Main,
}

/// Un nœud et son rang sur le tableau, une case de storyboard, ou un storyboard entier.
#[derive(Debug, Clone)]
enum Quoi {
    Noeud(usize, Box<Annotation>),
    Case(StoryboardPanel),
    /// Le storyboard d'une de ces cases, parti avec elle, et toutes les siennes.
    Storyboard(usize, Storyboard, Vec<StoryboardPanel>),
}

impl Quoi {
    fn chercher(projet: &Project, id: &str) -> Option<(String, Self)> {
        if let Some((tableau, rang)) = chercher(projet, id) {
            let noeud = projet.annotation(tableau, id)?.clone();
            return Some((tableau.to_string(), Self::Noeud(rang, Box::new(noeud))));
        }
        projet.boards.iter().find_map(|b| {
            let case = b.panels.iter().find(|c| c.id == id)?;
            Some((b.id.clone(), Self::Case(case.clone())))
        })
    }

    /// Ce storyboard et ses cases, sur ce tableau.
    fn storyboard(projet: &Project, tableau: &str, id: &str) -> Option<Self> {
        let b = projet.boards.iter().find(|b| b.id == tableau)?;
        let rang = b.storyboards.iter().position(|s| s.id == id)?;
        let siennes = b.panels.iter().filter(|c| c.storyboard == id);
        let siennes = siennes.cloned().collect();
        Some(Self::Storyboard(rang, b.storyboards[rang].clone(), siennes))
    }

    /// Il est quelque part dans ce document.
    fn y_est(&self, projet: &Project) -> bool {
        match self {
            Self::Storyboard(_, s, _) => {
                (projet.boards.iter()).any(|b| b.storyboards.iter().any(|x| x.id == s.id))
            }
            Self::Noeud(..) | Self::Case(_) => Self::chercher(projet, self.id()).is_some(),
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Noeud(_, a) => a.id(),
            Self::Case(c) => &c.id,
            Self::Storyboard(_, s, _) => &s.id,
        }
    }

    fn mots(&self) -> Option<String> {
        match self {
            Self::Noeud(_, a) => mots(a),
            Self::Case(c) => Some(mots_de_la_case(c)),
            Self::Storyboard(..) => None,
        }
    }

    /// Ce qui se repose d'abord : une membrane ou un storyboard avant ce qu'il porte, une flèche après les nœuds qu'elle relie.
    fn tour(&self) -> u8 {
        match self {
            Self::Storyboard(..) => 0,
            Self::Case(_) => 1,
            Self::Noeud(_, a) => match **a {
                Annotation::Membrane { .. } => 0,
                Annotation::Text { .. } | Annotation::Sticky { .. } => 1,
                Annotation::Arrow { .. } => 2,
            },
        }
    }
}

/// Tout ce qui est écrit dans une case, sa description et ses champs.
pub(in crate::store) fn mots_de_la_case(c: &StoryboardPanel) -> String {
    let mut lignes = vec![c.description.as_str()];
    lignes.extend(c.textes.iter().map(String::as_str));
    lignes.join("\n")
}

/// **Seuls des mots neufs font revenir ce qui est retiré** (🐞 411, 429) : écrits là, et pas ceux que lisait qui a retiré. Déplacé,
/// recoloré ou agrandi, un nœud reste parti. La loi du direct, du retour d'une absence, et de ce que la Time Machine montre.
pub(in crate::store) fn sont_neufs(mots: &Option<String>, lus: &Option<String>) -> bool {
    mots.as_ref().is_some_and(|m| !m.trim().is_empty()) && mots != lus
}

/// Les mots que cette édition trouve dans un nœud, et ceux qu'elle y laisse.
pub(super) fn lus_et_ecrits(e: &Edit) -> (Option<String>, Option<String>) {
    texte_change(e).map_or((None, None), |c| (c.lu, c.ecrit))
}

/// Les mots de ce nœud : un texte, un pense-bête, le titre d'une membrane, ou le mot d'une flèche.
pub(in crate::store) fn mots(a: &Annotation) -> Option<String> {
    match a {
        Annotation::Arrow { text, .. } => text.clone(),
        autre => autre.own_text(),
    }
}

/// Écrit ces mots dans ce nœud.
fn dire(a: &mut Annotation, mots: Option<String>) {
    let avant = a.clone();
    match a {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => {
            *text = mots.unwrap_or_default();
        }
        Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } => *text = mots,
    }
    changer_sans_elle(a, &avant);
}

/// **Ce nœud se change ici hors d'un geste** : s'il n'est plus celui d'avant, ce qu'une autre version y avait écrit et qui en
/// dépendait s'en va (RESERVE-1).
fn changer_sans_elle(a: &mut Annotation, avant: &Annotation) {
    if a != avant {
        *a.reserve_mut() = a.reserve().sans(|c| !c.est_perissable());
    }
}

/// Ce qu'une édition fait des mots d'un nœud ou d'une case.
struct Change<'a> {
    id: &'a str,
    /// Ce qu'elle y lisait, et ce qu'elle y écrit.
    lu: Option<String>,
    ecrit: Option<String>,
    /// Lesquels de ses textes : un nœud n'en a qu'un, une case sa description, puis ses champs. Ils se fondent chacun à part.
    textes: HashSet<usize>,
    /// Elle le pose, elle le retire, ou ni l'un ni l'autre.
    pose: bool,
    retire: bool,
}

/// Rien si elle ne change aucun mot.
fn change_de_texte(e: &EditionPartagee) -> Option<Change<'_>> {
    let EditionPartagee::Telle(e) = e else {
        return None;
    };
    texte_change(e)
}

fn texte_change(e: &Edit) -> Option<Change<'_>> {
    let (id, lu, ecrit, textes, pose, retire) = match e {
        Edit::Annotation { slot, .. } => {
            let (avant, apres) = (slot.before.as_deref(), slot.after.as_deref());
            let id = apres.or(avant)?.id();
            (
                id,
                avant.and_then(mots),
                apres.and_then(mots),
                HashSet::from([0]),
                avant.is_none(),
                apres.is_none(),
            )
        }
        Edit::Panel { slot, .. } => {
            let (avant, apres) = (slot.before.as_deref(), slot.after.as_deref());
            let dit = |c: Option<&StoryboardPanel>| c.map(mots_de_la_case);
            let id = &apres.or(avant)?.id;
            let textes = textes_changes(avant, apres);
            let (pose, retire) = (avant.is_none(), apres.is_none());
            (id.as_str(), dit(avant), dit(apres), textes, pose, retire)
        }
        _ => return None,
    };
    (pose || retire || ecrit != lu).then_some(Change {
        id,
        lu,
        ecrit,
        textes,
        pose,
        retire,
    })
}

/// Les textes qui diffèrent d'une case à l'autre : zéro pour la description, puis un par champ.
fn textes_changes(
    avant: Option<&StoryboardPanel>,
    apres: Option<&StoryboardPanel>,
) -> HashSet<usize> {
    let texte = |c: Option<&StoryboardPanel>, k: usize| {
        let c = c?;
        let dit = match k.checked_sub(1) {
            Some(champ) => c.textes.get(champ)?,
            None => &c.description,
        };
        (!dit.is_empty()).then(|| dit.clone())
    };
    let nombre = |c: Option<&StoryboardPanel>| c.map_or(0, |c| c.textes.len() + 1);
    let tous = 0..nombre(avant).max(nombre(apres));
    tous.filter(|k| texte(avant, *k) != texte(apres, *k))
        .collect()
}

/// Où est ce nœud : son tableau, et son rang.
fn chercher<'a>(projet: &'a Project, id: &str) -> Option<(&'a str, usize)> {
    projet.boards.iter().find_map(|b| {
        let rang = b.annotations.iter().position(|a| a.id() == id)?;
        Some((b.id.as_str(), rang))
    })
}

/// **Un pas de ma pile ne remet pas de vieux mots** : ce qu'il repose et qui est déjà revenu garde les mots d'aujourd'hui. Le reste
/// revient comme il était, les rideaux d'une membrane compris.
pub(super) fn avec_les_mots_d_ici(mut geste: GestePartage, projet: &Project) -> GestePartage {
    for e in &mut geste.editions {
        let EditionPartagee::Telle(e) = e else {
            continue;
        };
        match e {
            Edit::Annotation { slot, .. } if slot.before.is_none() => {
                let Some(pose) = slot.after.as_deref_mut() else {
                    continue;
                };
                if let Some(Quoi::Noeud(_, ici)) = Quoi::chercher(projet, pose.id()).map(|q| q.1) {
                    dire(pose, mots(&ici));
                }
            }
            Edit::Panel { slot, .. } if slot.before.is_none() => {
                let Some(pose) = slot.after.as_deref_mut() else {
                    continue;
                };
                if let Some(Quoi::Case(ici)) = Quoi::chercher(projet, &pose.id).map(|q| q.1) {
                    (pose.description, pose.textes) = (ici.description, ici.textes);
                }
            }
            _ => {}
        }
    }
    geste
}

impl MesMots {
    /// Ma lettre part : ce qu'elle écrit est de cette main.
    pub(super) fn partir(&mut self, main: &Main, geste: &GestePartage) {
        for c in geste.editions.iter().filter_map(change_de_texte) {
            self.rendus.remove(c.id);
            if c.retire {
                self.miens.remove(c.id);
                continue;
            }
            let neuf = || (main.clone(), HashSet::new());
            let (de, textes) = self.miens.entry(c.id.to_string()).or_insert_with(neuf);
            de.clone_from(main);
            textes.extend(c.textes);
        }
    }

    /// Ce geste retire un nœud où j'ai écrit, ou le repose : ce que j'y rendrais se lit juste avant lui, lettres d'avant comprises.
    pub(super) fn en_retire_ou_repose_un(&self, geste: &GestePartage) -> bool {
        !self.miens.is_empty()
            && ((geste.editions.iter().filter_map(change_de_texte))
                .any(|c| (c.retire || c.pose) && self.miens.contains_key(c.id))
                || en_supprime(geste))
    }

    /// Ma main y a écrit en dernier.
    pub(super) fn sont_dans(&self, id: &str) -> bool {
        self.miens.contains_key(id)
    }
}

impl Participation {
    /// **Ce que ces lettres d'un autre retirent sans avoir lu mes mots**, avant qu'elles ne s'appliquent.
    pub(super) fn retires_sans_lire(
        &mut self,
        serie: &[Arrivee],
        projet: &Project,
        non_lus: &mut Vec<NonLu>,
    ) {
        if !self.ecrivain || self.mes_mots.miens.is_empty() {
            return;
        }
        for a in serie {
            self.perdre_des_onglets(&a.geste, &a.main, projet);
            let deja = non_lus.len();
            for c in a.geste.editions.iter().filter_map(change_de_texte) {
                let Some((main, _)) = self.mes_mots.miens.get(c.id).cloned() else {
                    continue;
                };
                if c.retire {
                    non_lus.extend(non_lu(projet, (c.id, c.lu), main, &a.main));
                } else if !self.j_y_ecris_encore(c.id) {
                    self.un_autre_y_ecrit(c, (main, &a.main), projet, non_lus);
                }
            }
            let entiers = storyboards_partis(&a.geste, projet, non_lus.get(deja..));
            non_lus.extend(entiers);
        }
    }

    /// Une de mes lettres en route y écrit : la salle la mettra après.
    fn j_y_ecris_encore(&self, id: &str) -> bool {
        let attendent = self.en_attente.iter().filter_map(|l| l.2.as_ref());
        (attendent.flat_map(|g| &g.editions))
            .filter_map(change_de_texte)
            .any(|c| c.id == id && !c.retire)
    }

    /// **Le texte qu'il écrit après moi devient le sien**, et je n'ai plus rien à y rendre. Sauf s'il ne fait que remettre ce
    /// qu'il lisait en le retirant — `Ctrl+Z`, ou un changement d'ordre : il n'a toujours pas lu mes mots.
    fn un_autre_y_ecrit(
        &mut self,
        c: Change<'_>,
        (main, par): (Main, &Main),
        projet: &Project,
        non_lus: &mut Vec<NonLu>,
    ) {
        let retire = non_lus.iter().rfind(|n| n.quoi.id() == c.id);
        if c.pose && retire.is_some_and(|n| n.lu == c.ecrit) {
            return;
        }
        if c.pose && self.mes_mots.rendus.get(c.id) == Some(&c.ecrit) {
            non_lus.extend(non_lu(projet, (c.id, c.ecrit), main, par));
            return;
        }
        if let Some((_, textes)) = self.mes_mots.miens.get_mut(c.id).filter(|_| !c.pose) {
            textes.retain(|k| !c.textes.contains(k));
            if !textes.is_empty() {
                return;
            }
        }
        self.mes_mots.miens.remove(c.id);
        self.mes_mots.rendus.remove(c.id);
        non_lus.retain(|n| n.quoi.id() != c.id);
    }
}

/// Ce nœud, si mes mots n'y sont pas ceux que l'autre lisait. Vidé de ma main, il n'a rien à rendre.
fn non_lu(
    projet: &Project,
    (id, lu): (&str, Option<String>),
    main: Main,
    par: &Main,
) -> Option<NonLu> {
    let (tableau, quoi) = Quoi::chercher(projet, id)?;
    sont_neufs(&quoi.mots(), &lu).then(|| NonLu {
        tableau,
        quoi,
        lu,
        main,
        par: par.clone(),
    })
}

/// **Les storyboards que ce geste efface en entier**, si une de leurs cases n'a pas été lue : un nœud revient tout entier. Ses cases
/// le suivent, et n'ont plus rien à rendre.
fn storyboards_partis(
    geste: &GestePartage,
    projet: &Project,
    non_lus: Option<&[NonLu]>,
) -> Vec<NonLu> {
    let effaces = geste.editions.iter().filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Storyboard { board, slot }) if slot.after.is_none() => {
            Some((board, &slot.before.as_deref()?.id))
        }
        _ => None,
    });
    let entier = |(tableau, id): (&String, &String)| {
        let n = non_lus?.iter().find(|n| match &n.quoi {
            Quoi::Case(c) => c.storyboard == *id && n.tableau == *tableau,
            Quoi::Noeud(..) | Quoi::Storyboard(..) => false,
        })?;
        Some(NonLu {
            tableau: tableau.clone(),
            quoi: Quoi::storyboard(projet, tableau, id)?,
            lu: None,
            main: n.main.clone(),
            par: n.par.clone(),
        })
    };
    effaces.filter_map(entier).collect()
}

/// **Ce à quoi il tenait, et qui est parti, ne le retient pas** : il reste où il était, visible, ses mots avec lui.
fn detacher(noeud: &mut Annotation, ici: &Board, projet: &Project) {
    let avant = noeud.clone();
    match noeud {
        // Un rideau n'a qu'une porte, et sa membrane a pu partir avec lui.
        Annotation::Membrane { curtains, .. } => curtains.clear(),
        Annotation::Arrow {
            source_id,
            target_id,
            source_text_sel,
            target_text_sel,
            ..
        } => {
            // Sur un autre tableau, un bout n'est pas parti.
            let la = |id: &str| {
                (projet.boards.iter()).any(|b| {
                    b.annotation(id).is_some() || b.image(id).is_some() || b.dossier(id).is_some()
                })
            };
            for (bout, phrase) in [(source_id, source_text_sel), (target_id, target_text_sel)] {
                if bout.as_deref().is_some_and(|id| !la(id)) {
                    (*bout, *phrase) = (None, None);
                }
            }
        }
        Annotation::Text { .. } | Annotation::Sticky { .. } => {}
    }
    let partie = |m: &str| ici.annotation(m).is_none();
    if noeud.membrane_id().is_some_and(partie) {
        noeud.set_membrane_id(None);
    }
    changer_sans_elle(noeud, &avant);
}

impl NonLu {
    /// **Ce qui rend mes mots**, le geste de l'autre appliqué. Rien si le nœud les porte encore, ou si son tableau n'est plus là.
    fn rendre(&self, projet: &mut Project) -> Vec<Edit> {
        match &self.quoi {
            Quoi::Noeud(rang, noeud) => self
                .rendre_le_noeud(projet, *rang, noeud)
                .into_iter()
                .collect(),
            Quoi::Storyboard(rang, storyboard, cases) => {
                reposer_le_storyboard(projet, &self.tableau, (*rang, storyboard), cases)
            }
            Quoi::Case(case) => {
                let ici = projet.boards.iter_mut().find(|b| b.id == self.tableau);
                match ici.and_then(|b| b.panels.iter_mut().enumerate().find(|c| c.1.id == case.id))
                {
                    Some((rang, la)) => self.recrire_la_case(rang, la, case),
                    None => reposer_la_case(projet, &self.tableau, case),
                }
            }
        }
    }

    /// Remise telle qu'il la lisait : mes mots l'y rejoignent, à sa place d'aujourd'hui.
    fn recrire_la_case(
        &self,
        rang: usize,
        la: &mut StoryboardPanel,
        mienne: &StoryboardPanel,
    ) -> Vec<Edit> {
        if Some(mots_de_la_case(la)) != self.lu {
            return Vec::new();
        }
        let avant = la.clone();
        la.description.clone_from(&mienne.description);
        la.textes.clone_from(&mienne.textes);
        let slot = Slot::changed(rang, avant, la.clone());
        let board = self.tableau.clone();
        vec![Edit::Panel { board, slot }]
    }

    fn rendre_le_noeud(&self, projet: &Project, rang: usize, noeud: &Annotation) -> Option<Edit> {
        if let Some((tableau, la_bas)) = chercher(projet, noeud.id()) {
            // Rangé dans un dossier tel qu'il le lisait : mes mots l'y rejoignent.
            let la = projet.boards.iter().find(|b| b.id == tableau)?;
            let avant = la.annotations[la_bas].clone();
            if mots(&avant) != self.lu {
                return None;
            }
            let mut apres = avant.clone();
            dire(&mut apres, mots(noeud));
            return Some(Edit::Annotation {
                board: tableau.to_string(),
                slot: Slot::changed(la_bas, avant, apres),
            });
        }
        let ici = projet.boards.iter().find(|b| b.id == self.tableau)?;
        let mut noeud = noeud.clone();
        detacher(&mut noeud, ici, projet);
        Some(Edit::Annotation {
            board: ici.id.clone(),
            slot: Slot::inserted(rang.min(ici.annotations.len()), noeud),
        })
    }
}

impl Store {
    /// **Repose ce que les autres viennent de retirer sans avoir lu mes mots**, comme un geste ordinaire, hors de la pile de
    /// `Ctrl+Z`. Le nœud choisi le reste : on y écrit peut-être encore.
    pub(super) fn reposer_mes_mots(&mut self, mut non_lus: Vec<NonLu>, choisis: &Choix) {
        non_lus.sort_by_key(|n| n.quoi.tour());
        for n in non_lus {
            let parti = !n.quoi.y_est(&self.project);
            let edits = n.rendre(&mut self.project);
            let id = n.quoi.id().to_string();
            if edits.is_empty() {
                // Revenue avec son storyboard : l'autre peut encore y remettre ce qu'il lisait.
                if let Some(p) = self.partage.as_mut().filter(|_| !parti) {
                    p.mes_mots.rendus.insert(id, n.lu);
                }
                continue;
            }
            match n.quoi {
                Quoi::Case(_) | Quoi::Storyboard(..) => {
                    self.publier_une_suite(n.main, Transaction { edits })
                }
                Quoi::Noeud(..) => {
                    let geste = Transaction { edits }.a_partager(&self.project);
                    self.faire_de_la_salle_de(n.main, &geste);
                }
            }
            if choisis.contains(&id) && !self.selected_annotation_ids.contains(&id) {
                self.selected_annotation_ids.push(id.clone());
            }
            if let Some(p) = self.partage.as_mut() {
                p.mes_mots.rendus.insert(id.clone(), n.lu);
                // Remis entre-temps, ou rangé ailleurs, il n'a manqué à personne : il n'y a rien à dire.
                if parti {
                    p.mots_reposes.push((id, n.par));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "mes_mots_tests.rs"]
mod tests;
