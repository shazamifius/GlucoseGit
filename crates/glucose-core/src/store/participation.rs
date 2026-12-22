//! **CLIENT-1 — participer à un canevas partagé** (fiche 117), le greffier aveugle de la fiche 113
//! vu du client.
//!
//! # Ce que le client montre : la salle, plus ses propres gestes
//!
//! La salle numérote les gestes sans les lire ; chaque Glucose les rejoue dans son ordre. Un geste
//! s'applique pourtant **tout de suite** chez celui qui le fait, puis part, et revient numéroté —
//! entre-temps il est **en attente**. Le canevas montré est donc toujours *la salle, plus mes gestes
//! en attente* : la « server reconciliation » (Replicache, Weidner 2024-2025). Quand le geste d'un
//! autre arrive, le client défait ses gestes en attente, applique celui de l'autre, puis refait les
//! siens — tout **par le nom** (PARTAGE-1), dans l'ordre que la salle donne à tous : tous convergent.
//! Quand c'est le sien qui revient, il n'y a rien à faire : il était déjà là.
//!
//! # `Ctrl+Z` défait **mon** dernier geste
//!
//! Le dernier geste de la pile peut être celui d'un autre (Liveblocks, Figma, Google Slides : chacun
//! ne défait que les siens). La pile est **une pile par main, par le nom** : défaire applique
//! l'inverse de mon geste, qui part à son tour comme un geste ; ce que l'annulation a **vraiment**
//! fait va sur la pile de rétablissement (Figma : *« an undo operation modifies redo history at the
//! time of the undo »*) — défaire, puis tout rétablir, ne change rien. Un nœud qu'un autre a retiré
//! entre-temps : **rien** ne se passe (Figma, Google Slides).
//!
//! # Jamais pendant un geste ouvert, jamais avant ce qui part
//!
//! Un glisser écrit dans le document à chaque mouvement, par les rangs, et doit pouvoir s'abandonner
//! (`Échap`) : ce qui arrive pendant ce temps attend qu'il se ferme. Et **appliquer ce qui arrive
//! commence par faire partir ce qui part** : un geste fait ici mais pas encore en attente ne serait
//! pas rejoué par-dessus celui de l'autre — la salle le mettrait après, ce Glucose avant, et les deux
//! divergeraient. Même règle pour le disque ([`Store::ecrits_a_consigner`]) : aucun geste ne quitte
//! la file sans être parti.

use super::journal::partage::{emporter_les_fleches_orphelines, GestePartage, Rencontre};
use super::journal::{Ecrit, Etiquette, Main, Transaction};
use super::Store;
use crate::types::Project;
use std::collections::{HashMap, HashSet, VecDeque};

/// **Ce qui part** : la base du canevas, une fois, puis des gestes.
#[derive(Debug, Clone, PartialEq)]
pub enum Envoi {
    Base(Box<Project>),
    Geste(GestePartage),
    /// **L'écrit d'une IA sur un geste** (fiche 269) : le nom du geste dans la salle, et le texte.
    Ecrit {
        geste: String,
        texte: String,
    },
}

/// **Une lettre à envoyer** : son nom (`<marque>-<compteur>`), sa main, et ce qu'elle porte.
#[derive(Debug, Clone, PartialEq)]
pub struct Sortant {
    pub id: String,
    pub main: Main,
    pub envoi: Envoi,
}

/// **Un geste arrivé de la salle**, entier : son numéro dans l'ordre de la salle, son nom, sa main
/// (déjà telle qu'elle signe ici — un participant, ou l'agent d'un participant).
#[derive(Debug, Clone, PartialEq)]
pub struct Arrivee {
    pub n: u64,
    pub id: String,
    pub main: Main,
    pub geste: GestePartage,
}

/// **Un croisement** (FUSION-132, fiche 366) : un champ qu'un autre et moi avons changé en même
/// temps. `ici_l_emporte` : c'est mon geste, numéroté après le sien, qui l'a remplacé — sinon, le
/// sien a remplacé ce qui était là (le mien, ou celui d'un troisième).
#[derive(Debug, Clone, PartialEq)]
pub struct Croisement {
    pub rencontre: Rencontre,
    /// L'auteur du geste arrivé.
    pub par: Main,
    pub ici_l_emporte: bool,
}

/// **L'état d'un participant.**
#[derive(Debug, Clone, Default)]
pub struct Participation {
    /// Sa marque (ID-2), dans le nom de ses nœuds et de ses lettres.
    pub marque: String,
    /// Peut-il écrire ? Le code « lire » ne fait que regarder.
    pub ecrivain: bool,
    /// Le numéro de la salle du dernier geste appliqué ici.
    pub confirme: u64,
    /// **Le premier numéro jamais appliqué ici** (🐞 133, fiche 366) : une lettre refusée (d'une
    /// version plus neuve) ou illisible. Les suivantes s'appliquent, mais le document ne contient
    /// pas celle-là : sa borne s'arrête avant ([`Store::borne_sure`]).
    trou: Option<u64>,
    compteur: u64,
    /// Mes lettres parties et pas encore revenues numérotées ; la base n'a pas de geste.
    en_attente: VecDeque<EnAttente>,
    /// Mes lettres en attente telles qu'elles sont **réellement** posées ici, aux rangs où elles se
    /// sont refaites : ce qui les défait. Leur intention (`en_attente`) ne change pas.
    realises: HashMap<String, GestePartage>,
    sortants: Vec<Sortant>,
    /// Ce qui défait mes gestes, et ce qui refait ce que j'ai défait — par le nom.
    defaire: Vec<GestePartage>,
    refaire: Vec<GestePartage>,
    /// L'étiquette du sommet de `defaire` (FONDRE-145).
    sommet: Option<Etiquette>,
    arrivees: VecDeque<Arrivee>,
    /// Les gestes d'un lecteur, défaits aussitôt depuis la dernière lecture : ce qu'on lui dit.
    pub defaits_au_lecteur: usize,
    /// Mes lettres que la salle a sautées, renvoyées une fois sous leur nom (🐞 83) : sautée encore,
    /// l'état d'ici repart sous un nom neuf.
    renvoyees: HashSet<String>,
    /// Ce qu'il reste à dire : mes lettres sautées qui repartent, puis celles que rien ne refait
    /// (la base).
    sautees_a_dire: (usize, usize),
}

impl Participation {
    fn nouvelle(marque: &str, ecrivain: bool, confirme: u64) -> Self {
        Self {
            marque: marque.to_string(),
            ecrivain,
            confirme,
            ..Self::default()
        }
    }

    /// Ce qui défait mon geste entre dans la pile — fondu dans le sommet s'il est un pas de la même
    /// saisie (FONDRE-145, fiche 145) : on défait alors le dernier pas d'abord, son inverse devant.
    fn empiler(&mut self, inverse: GestePartage, etiquette: Option<Etiquette>) {
        let meme = etiquette.is_some() && etiquette == self.sommet;
        match self.defaire.last_mut().filter(|_| meme) {
            Some(sommet) => {
                let anciens = std::mem::replace(&mut sommet.editions, inverse.editions);
                sommet.editions.extend(anciens);
            }
            None => {
                self.defaire.push(inverse);
                self.sommet = etiquette;
            }
        }
        self.refaire.clear();
    }

    /// Le nom d'une lettre neuve : la marque, et un compteur qui ne revient jamais en arrière.
    fn nouvel_id(&mut self) -> String {
        self.compteur += 1;
        format!("{}-{}", self.marque, self.compteur)
    }

    /// Un geste fait ici part : en attente jusqu'à son retour, puis à la salle. Rend son nom.
    ///
    /// **Ce qui ne regarde qu'un tableau d'ici ne part pas** (PARTAGE-3, 🐞 137) : la lettre porte
    /// le reste ; le geste entier attend son retour, et se rejoue tel quel par-dessus ceux des
    /// autres. Un geste tout entier d'ici ne part pas du tout : rien à attendre, aucun nom.
    fn envoyer(
        &mut self,
        main: Main,
        geste: GestePartage,
        (projet, moi): (&Project, Option<&str>),
    ) -> Option<String> {
        let part = super::journal::reste_ici::pour_la_salle(&geste, projet, moi);
        if part.editions.is_empty() {
            return None;
        }
        let id = self.nouvel_id();
        self.en_attente
            .push_back((id.clone(), main.clone(), Some(geste)));
        self.sortants.push(Sortant {
            id: id.clone(),
            main,
            envoi: Envoi::Geste(part),
        });
        Some(id)
    }

    /// **L'écrit d'une IA part avec le geste qu'il commente** ([`Store::partager_un_ecrit`]) — d'une
    /// participation mise de côté aussi, pendant qu'on regarde le passé ; jamais d'un lecteur.
    pub fn partager_un_ecrit(&mut self, main: Main, geste: String, texte: String) {
        if self.ecrivain {
            let id = self.nouvel_id();
            let envoi = Envoi::Ecrit { geste, texte };
            self.sortants.push(Sortant { id, main, envoi });
        }
    }

    /// **Mon geste revient, mais pas en tête** (🐞 83, fiche 337) : les `i` lettres d'avant, la
    /// salle ne les a jamais reçues — elle numérote dans l'ordre où elles arrivent, et une
    /// connexion les porte dans l'ordre où elles partent. Elles ne reviendront plus d'elles-mêmes :
    /// les attendre en tête verrouillait la file jusqu'à la fermeture. Chacune repart une fois,
    /// sous son nom, derrière ce qui est déjà parti (la salle ne dédoublonne pas, et n'en a aucune) ;
    /// sautée encore, l'état d'ici repart, sous un nom neuf : rien ne se perd, ni ici ni ailleurs
    /// (le chef, 11/12 20 h 49). Le canevas d'ici rejoue alors l'ordre que la salle
    /// donnera à tous : le mien revenu, la suite déjà partie, puis les renvoyées. Rend ce qui a
    /// été appliqué ; les rencontres de ce rejeu sont entre mes propres gestes : elles se taisent.
    fn reprendre_les_sautees(
        &mut self,
        projet: &mut Project,
        i: usize,
        revenu: &GestePartage,
    ) -> Transaction {
        let poses = self.en_attente.clone();
        let sautees: Vec<EnAttente> = self.en_attente.drain(..i).collect();
        if let Some((id, ..)) = self.en_attente.pop_front() {
            self.renvoyees.remove(&id);
        }
        for (id, main, geste) in sautees {
            let Some(g) = geste else {
                self.sautees_a_dire.1 += 1; // La base : rien d'ici ne la refait.
                continue;
            };
            // Sautée une fois : elle repart sous son nom. Sautée encore, sans refus (un refus
            // fait de ce Glucose un lecteur : `la_salle_refuse_d_ecrire`), c'est une panne :
            // l'état d'ici reste, et repart comme un geste neuf, sous un nom neuf.
            let (id, g) = match self.renvoyees.insert(id.clone()) {
                true => (id, g),
                false => {
                    self.renvoyees.remove(&id);
                    (self.nouvel_id(), etat_present_de(&g, projet))
                }
            };
            self.sortants.push(Sortant {
                id: id.clone(),
                main: main.clone(),
                envoi: Envoi::Geste(g.clone()),
            });
            self.en_attente.push_back((id, main, Some(g)));
            self.sautees_a_dire.0 += 1;
        }
        let file = (&poses, &self.en_attente);
        let (tx, _entre_mes_gestes, _) = rebaser(projet, file, &mut self.realises, revenu);
        let restent: HashSet<&String> = self.en_attente.iter().map(|(id, ..)| id).collect();
        self.realises.retain(|id, _| restent.contains(id));
        tx
    }

    /// Combien de mes gestes attendent leur numéro.
    pub fn en_attente(&self) -> usize {
        self.en_attente.len()
    }
}

/// **L'état présent de ce que ce geste touche, en geste** (🐞 83, fiche 337) : ce qui, appliqué là
/// où il n'a jamais été, y pose ce qu'on voit ici. Défait sur une copie, le geste rend ce qu'il
/// avait changé ; l'inverse de ce défait part de là où le geste n'était pas, et arrive ici.
fn etat_present_de(geste: &GestePartage, projet: &Project) -> GestePartage {
    let mut copie = projet.clone();
    let defait = geste.inverse().appliquer_sans_balai(&mut copie).realisee;
    defait.a_partager(&copie).inverse()
}

/// Une lettre en attente : son nom, sa main, et son geste d'origine (absent s'il n'a rien fait).
type EnAttente = (String, Main, Option<GestePartage>);

/// **Rejoue l'ordre de la salle** : mes gestes en attente défaits, le sien appliqué, les miens
/// refaits — par le nom. Rend tout ce qui a été appliqué, en une transaction, et les rencontres :
/// celles du geste arrivé (il a pris quelque chose d'ici), puis celles de mes gestes refaits par-dessus
/// (ils lui ont pris quelque chose : numérotés après lui, ils l'emportent partout).
///
/// Mes gestes se défont **là où ils se sont réellement refaits** (`realises`), pas aux rangs de
/// leur naissance : défaits ailleurs que là où ils sont, ils remettaient les piles dans un autre
/// ordre (graine 4 du singe à deux) ; refaits, c'est toujours leur intention qui compte — un geste
/// qui n'a rien trouvé à faire hier peut le faire demain (graine 6).
fn rebaser(
    projet: &mut Project,
    (poses, a_refaire): (&VecDeque<EnAttente>, &VecDeque<EnAttente>),
    realises: &mut HashMap<String, GestePartage>,
    geste: &GestePartage,
) -> (Transaction, Vec<Rencontre>, Vec<Rencontre>) {
    let mut tx = Transaction::default();
    for (id, _, g) in poses.iter().rev() {
        let Some(g) = g else { continue };
        let pose = realises.get(id).unwrap_or(g);
        tx.edits
            .extend(pose.inverse().appliquer_sans_balai(projet).realisee.edits);
    }
    let a = geste.appliquer(projet);
    tx.edits.extend(a.realisee.edits);
    let chez_moi = a.rencontres;
    let mut les_miens = Vec::new();
    for (id, _, g) in a_refaire.iter() {
        let Some(g) = g else { continue };
        let a = g.appliquer(projet);
        realises.insert(id.clone(), a.realisee.a_partager(projet));
        tx.edits.extend(a.realisee.edits);
        les_miens.extend(a.rencontres);
    }
    // Au bout, quel qu'ait été le chemin : aucune flèche ne reste sur un bout qui n'est plus là.
    emporter_les_fleches_orphelines(projet, &mut tx);
    (tx, chez_moi, les_miens)
}

impl Store {
    /// **Partage ce canevas** sous cette marque : la base part la première, puis chaque geste.
    pub fn partager_ce_canevas(&mut self, marque: &str) -> bool {
        if !self.participer(marque) {
            return false;
        }
        let mut p = Participation::nouvelle(marque, true, 0);
        let id = p.nouvel_id();
        p.en_attente.push_back((id.clone(), Main::Humain, None));
        p.sortants.push(Sortant {
            id,
            main: Main::Humain,
            // Sans les tableaux des rideaux personnels (PARTAGE-3, 🐞 137).
            envoi: Envoi::Base(Box::new(super::journal::reste_ici::projet_pour_la_salle(
                &self.project,
                self.proprietaire.as_deref(),
            ))),
        });
        self.entrer(p);
        true
    }

    /// **Rejoint un canevas** dont la base vient d'être chargée (`load_project`), arrivée au numéro
    /// `n` de la salle ; les gestes suivants viendront.
    pub fn rejoindre(&mut self, marque: &str, ecrivain: bool, n: u64) -> bool {
        if !self.participer(marque) {
            return false;
        }
        self.entrer(Participation::nouvelle(marque, ecrivain, n));
        true
    }

    /// **Reprend une participation mise de côté** (le voyage de la Time Machine) : rien ne s'est
    /// perdu, ce qui est arrivé entre-temps attend dans le fil.
    pub fn reprendre_le_partage(&mut self, p: Participation) {
        self.participant = Some(p.marque.clone());
        self.entrer(p);
    }

    fn entrer(&mut self, p: Participation) {
        self.journal.partager(true);
        self.partage = Some(p);
    }

    /// **Quitte le partage** : le canevas redevient à soi seul, sa pile repart de rien.
    pub fn quitter_le_partage(&mut self) {
        if self.partage.take().is_some() {
            self.journal.partager(false);
            self.participant = None;
        }
    }

    /// **La file à écrire au disque** (JRN-5), une fois parti ce qui part.
    pub fn ecrits_a_consigner(&mut self) -> Vec<Ecrit> {
        self.partager_les_gestes();
        self.journal.prendre_les_ecrits_signes()
    }

    /// **Nomme les gestes faits ici depuis la dernière fois** et les fait partir. Un lecteur (son
    /// code ne fait que regarder) les voit se défaire aussitôt.
    pub fn partager_les_gestes(&mut self) {
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            ..
        } = self
        else {
            return;
        };
        let mut refuses = 0;
        for (place, geste, main, etiquette) in journal.nommer_ce_qui_part(project) {
            if geste.editions.is_empty() {
                continue;
            }
            if !p.ecrivain {
                // Un filet : le journal refuse déjà ce qu'un lecteur ferait (LECTEUR-1) ; ce qui
                // y échapperait ne part pas, et se défait aussitôt.
                let defait = geste.inverse().appliquer(project).realisee;
                journal.publier_tel(defait, Main::Humain, None);
                refuses += 1;
                continue;
            }
            p.empiler(geste.inverse(), etiquette);
            if let Some(nom) = p.envoyer(main, geste, (project, proprietaire.as_deref())) {
                journal.nommer_dans_la_salle(place, nom);
            }
        }
        if refuses > 0 {
            p.defaits_au_lecteur += refuses;
            self.settle_navigation();
            self.bump_version();
        }
    }

    /// Les lettres à sceller et envoyer, dans l'ordre.
    pub fn prendre_les_sortants(&mut self) -> Vec<Sortant> {
        self.partage
            .as_mut()
            .map(|p| std::mem::take(&mut p.sortants))
            .unwrap_or_default()
    }

    /// **L'écrit d'une IA part avec le geste qu'il commente** (fiche 269), nommé par sa lettre ;
    /// rien hors d'un canevas partagé, ni pour un lecteur (il n'écrit pas dans la salle).
    pub fn partager_un_ecrit(&mut self, main: Main, geste: String, texte: String) {
        if let Some(p) = self.partage.as_mut() {
            p.partager_un_ecrit(main, geste, texte);
        }
    }

    /// **Des gestes arrivés attendent encore d'être appliqués** : un écrit venu après eux attend
    /// qu'ils s'écrivent ici.
    pub fn des_arrivees_attendent(&self) -> bool {
        self.partage
            .as_ref()
            .is_some_and(|p| !p.arrivees.is_empty())
    }

    /// **Une lettre numérotée qui ne s'appliquera pas ici** (🐞 133) : refusée ou illisible.
    pub fn un_trou(&mut self, n: u64) {
        if let Some(p) = self.partage.as_mut() {
            p.trou = Some(p.trou.map_or(n, |t| t.min(n)));
        }
    }

    /// **Le numéro que ce document contient à coup sûr**, et tout ce qui le précède : le dernier
    /// appliqué — sauf un trou avant lui. Au-delà, la borne d'un retour (REVENIR) prendrait le
    /// geste manquant pour un changement d'ici, et l'annulerait chez tous (🐞 133).
    pub fn borne_sure(&self) -> Option<u64> {
        let p = self.partage.as_ref()?;
        Some(
            p.trou
                .map_or(p.confirme, |t| p.confirme.min(t.saturating_sub(1))),
        )
    }

    /// **Un geste est arrivé** de la salle : il attend [`Store::appliquer_les_arrivees`].
    pub fn recevoir(&mut self, arrivee: Arrivee) {
        if let Some(p) = self.partage.as_mut() {
            p.arrivees.push_back(arrivee);
        }
    }

    /// **Applique ce qui est arrivé**, dans l'ordre de la salle — sauf pendant un geste ouvert. Rend
    /// les croisements : où un autre et moi avons touché la même chose, et qui l'a emporté.
    pub fn appliquer_les_arrivees(&mut self) -> Vec<Croisement> {
        self.partager_les_gestes();
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            ..
        } = self
        else {
            return Vec::new();
        };
        if journal.is_open() {
            return Vec::new();
        }
        let mut rencontres = Vec::new();
        let mut change = false;
        let mut retires = Transaction::default();
        while let Some(a) = p.arrivees.pop_front() {
            if a.n <= p.confirme {
                continue; // Déjà appliqué : la salle le répète, on ne le rejoue pas.
            }
            p.confirme = a.n;
            // Le mien, revenu, reconnu par son nom et non par sa place (🐞 83, fiche 337).
            match p.en_attente.iter().position(|(id, ..)| *id == a.id) {
                Some(0) => {
                    p.en_attente.pop_front(); // En tête : il était déjà là.
                    p.realises.remove(&a.id);
                    p.renvoyees.remove(&a.id);
                }
                Some(i) => {
                    let tx = p.reprendre_les_sautees(project, i, &a.geste);
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
                None => {
                    let file = (&p.en_attente, &p.en_attente);
                    // Rien de ce qui arrive ne touche un tableau d'ici (PARTAGE-3, 🐞 137).
                    let moi = proprietaire.as_deref();
                    let geste = super::journal::reste_ici::ce_qui_arrive(&a.geste, project, moi);
                    let (tx, chez_moi, les_miens) = rebaser(project, file, &mut p.realises, &geste);
                    let croise = |rencontre, ici_l_emporte| Croisement {
                        rencontre,
                        par: a.main.clone(),
                        ici_l_emporte,
                    };
                    rencontres.extend(chez_moi.into_iter().map(|r| croise(r, false)));
                    rencontres.extend(les_miens.into_iter().map(|r| croise(r, true)));
                    retires.edits.extend(tx.edits.iter().cloned());
                    journal.publier_tel(tx, a.main, Some(a.id));
                    change = true;
                }
            }
        }
        super::undo::oublier_les_retires(self, &retires);
        if change {
            // Un pair d'une autre version peut sortir du monde : ramené, dit (fiche 405 § 6.4).
            self.ramener_au_monde();
            self.settle_navigation();
            self.bump_version();
        }
        rencontres
    }

    /// **La salle refuse que j'écrive** (🐞 83, fiche 337) : « ce code ne fait que lire ». Elle ne
    /// nomme pas la lettre, mais ce refus vaut pour toutes : aucune de celles qui attendent ne
    /// sera numérotée. Ce Glucose devient lecteur — ses gestes en attente se défont ici, et se
    /// disent comme ceux d'un lecteur ; les suivants se défont aussitôt (LECTEUR-1).
    pub fn la_salle_refuse_d_ecrire(&mut self) {
        let Store {
            partage: Some(p),
            journal,
            project,
            ..
        } = self
        else {
            return;
        };
        p.ecrivain = false;
        let mut defait = Transaction::default();
        for (id, _, g) in std::mem::take(&mut p.en_attente).iter().rev() {
            let Some(g) = g else { continue };
            let pose = p.realises.remove(id).unwrap_or_else(|| g.clone());
            defait
                .edits
                .extend(pose.inverse().appliquer(project).realisee.edits);
            p.defaits_au_lecteur += 1;
        }
        p.renvoyees.clear();
        if !defait.edits.is_empty() {
            journal.publier_tel(defait, Main::Humain, None);
            self.settle_navigation();
            self.bump_version();
        }
    }

    /// **Ce qu'il reste à dire des lettres que la salle a sautées** (🐞 83) : combien sont
    /// reparties, combien sont perdues, depuis la dernière fois.
    pub fn prendre_les_sautees(&mut self) -> (usize, usize) {
        (self.partage.as_mut()).map_or((0, 0), |p| std::mem::take(&mut p.sautees_a_dire))
    }

    /// **`Ctrl+Z` et `Ctrl+Maj+Z` partagés** : défaire mon dernier geste, ou refaire ce que j'ai
    /// défait. Rend `false` s'il n'y a rien — ou si ce qu'il touchait n'est plus là.
    pub(super) fn pas_partage(&mut self, en_arriere: bool) -> bool {
        // Le geste qui vient d'être fait doit être sur la pile avant qu'on la lise.
        self.partager_les_gestes();
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            ..
        } = self
        else {
            return false;
        };
        if journal.is_open() {
            return false;
        }
        let pris = if en_arriere {
            p.defaire.pop()
        } else {
            p.refaire.pop()
        };
        let Some(geste) = pris else {
            return false;
        };
        p.sommet = None;
        let realisee = geste.appliquer(project).realisee;
        if realisee.is_empty() {
            return false;
        }
        let fait = realisee.a_partager(project);
        let retour = fait.inverse();
        if en_arriere {
            p.refaire.push(retour);
        } else {
            p.defaire.push(retour);
        }
        let nom = p.envoyer(Main::Humain, fait, (project, proprietaire.as_deref()));
        journal.publier_tel(realisee.clone(), Main::Humain, nom);
        super::undo::oublier_les_retires(self, &realisee);
        self.settle_navigation();
        self.bump_version();
        true
    }

    /// Combien de mes gestes je peux défaire, et refaire, sur ce canevas partagé.
    pub(super) fn profondeurs_partagees(&self) -> Option<(usize, usize)> {
        self.partage
            .as_ref()
            .map(|p| (p.defaire.len(), p.refaire.len()))
    }
}

#[cfg(test)]
#[path = "participation_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "participation_singe_tests.rs"]
mod singe_tests;

#[cfg(test)]
#[path = "participation_gardes_tests.rs"]
mod gardes;

#[cfg(test)]
#[path = "participation_noms_tests.rs"]
mod noms;

#[cfg(test)]
#[path = "participation_sautees_tests.rs"]
mod sautees;

#[cfg(test)]
#[path = "participation_fusion_tests.rs"]
mod fusion;

#[cfg(test)]
#[path = "participation_trou_tests.rs"]
mod trou;

#[cfg(test)]
#[path = "participation_rideaux_tests.rs"]
mod rideaux;
