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

mod arrivees;
mod file;
mod pile;
pub(super) mod portes;

use super::interdit::{sans_ceux_des_autres, DeQui};
use super::journal::noms_morts::NomsMorts;
use super::journal::partage::{GestePartage, Rencontre};
use super::journal::reste_ici::{pour_la_file, pour_la_salle, tableaux_d_ici};
use super::journal::{Ecrit, Etiquette, Main, Transaction};
use super::rideau_ouvert::ouverts_dits;
use super::Store;
use crate::types::Project;
use file::{etat_present_de, pose_un_tableau, rebaser, retraits_en_squelette, EnAttente};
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
    /// Les membranes, qu'un autre avait retirées, qui sont revenues : mon rideau personnel y vit.
    pub portes_reposees: Vec<String>,
    /// **Les rideaux repris**, dont le nom ouvert ne revient pas : ce que disent les lettres numérotées, les mêmes pour tous.
    pub(super) morts: NomsMorts,
    /// Ce qu'il reste à dire : le propriétaire de chaque rideau qu'il vient de reprendre, et que je voyais.
    pub rideaux_repris: Vec<String>,
    /// Quelqu'un de présent a un Glucose qui ne connaît pas la règle des rideaux ouverts : aucun ne s'ouvre.
    pub sans_la_regle: bool,
    /// Relié à la salle, et pas seulement participant ([`Store::relier_a_la_salle`]).
    pub(super) relie: bool,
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

    /// Le nom d'une lettre neuve : la marque, et un compteur qui ne revient jamais en arrière.
    fn nouvel_id(&mut self) -> String {
        self.compteur += 1;
        format!("{}-{}", self.marque, self.compteur)
    }

    /// **Une lettre qui ne fait rien ici** : elle n'agit qu'à son retour. `apres` : le document tel qu'elle le ferait.
    pub(super) fn envoyer_sans_rien_faire(
        &mut self,
        main: Main,
        geste: &GestePartage,
        (apres, moi): (&Project, Option<&str>),
    ) {
        let part = pour_la_salle(geste, &tableaux_d_ici(apres, None), moi);
        let id = self.nouvel_id();
        (self.en_attente).push_back((id.clone(), main.clone(), None, part.clone()));
        let envoi = Envoi::Geste(part);
        self.sortants.push(Sortant { id, main, envoi });
    }

    /// Un geste fait ici part : en attente jusqu'à son retour, puis à la salle. Rend son nom.
    ///
    /// **Ce qui ne regarde qu'un tableau d'ici ne part pas** (PARTAGE-3, 🐞 137), et n'attend pas non plus : la file ne se
    /// défait et ne se refait que de ce que la salle reçoit. Un geste tout entier d'ici n'a aucun nom.
    fn envoyer(
        &mut self,
        main: Main,
        geste: GestePartage,
        (ici, (appareil, moi)): (&HashSet<String>, DeQui),
    ) -> Option<String> {
        let part = sans_ceux_des_autres(pour_la_salle(&geste, ici, moi), appareil);
        if part.editions.is_empty() {
            return None;
        }
        let id = self.nouvel_id();
        self.en_attente.push_back((
            id.clone(),
            main.clone(),
            Some(pour_la_file(&geste, ici, moi)),
            part.clone(),
        ));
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
    /// sautée encore, l'état d'ici repart, sous un nom neuf : rien ne se perd, ni ici ni ailleurs.
    /// Le canevas d'ici rejoue alors l'ordre que la salle
    /// donnera à tous : le mien revenu, la suite déjà partie, puis les renvoyées. Rend ce qui a
    /// été appliqué ; les rencontres de ce rejeu sont entre mes propres gestes : elles se taisent.
    fn reprendre_les_sautees(
        &mut self,
        (projet, (appareil, moi)): (&mut Project, DeQui),
        i: usize,
        revenu: &GestePartage,
    ) -> Transaction {
        let poses = self.en_attente.clone();
        let sautees: Vec<EnAttente> = self.en_attente.drain(..i).collect();
        // La mienne se refait telle qu'elle attendait, sans rien de mes rideaux personnels.
        let revenue = self.en_attente.pop_front();
        let revenu = (revenue.as_ref()).map_or(revenu, |l| l.2.as_ref().unwrap_or(revenu));
        let revenu = &self.morts.trier(revenu);
        if let Some((.., part)) = &revenue {
            self.morts.apprendre(part);
        }
        if let Some((id, ..)) = &revenue {
            self.renvoyees.remove(id);
        }
        for (id, main, geste, part) in sautees {
            let Some(g) = geste else {
                // Une reprise perdue laisse le rideau ouvert (`reprendre`) ; la base, rien d'ici ne la refait.
                self.sautees_a_dire.1 += usize::from(part.editions.is_empty());
                continue;
            };
            // Sautée une fois : elle repart sous son nom. Sautée encore, sans refus (un refus
            // fait de ce Glucose un lecteur : `la_salle_refuse_d_ecrire`), c'est une panne :
            // l'état d'ici reste, et repart comme un geste neuf, sous un nom neuf.
            //
            // Un tableau qu'elle pose repart ainsi dès la première fois : ce qu'on y a mis depuis est dans une lettre que
            // la salle numérote avant lui, et n'y trouverait pas sa place.
            let premiere = self.renvoyees.insert(id.clone());
            let (id, g, part) = if premiere && !pose_un_tableau(&part) {
                (id, g, part)
            } else {
                self.renvoyees.remove(&id);
                let g = sans_ceux_des_autres(etat_present_de(&g, projet), appareil);
                let ici = tableaux_d_ici(projet, None);
                let mut neuve = pour_la_salle(&g, &ici, moi);
                neuve.editions.extend(retraits_en_squelette(part, projet));
                (self.nouvel_id(), pour_la_file(&g, &ici, moi), neuve)
            };
            self.sortants.push(Sortant {
                id: id.clone(),
                main: main.clone(),
                // Ce qui ne regarde qu'ici ne part pas davantage la seconde fois (PARTAGE-3).
                envoi: Envoi::Geste(part.clone()),
            });
            self.en_attente.push_back((id, main, Some(g), part));
            self.sautees_a_dire.0 += 1;
        }
        let file = (&poses, &self.en_attente);
        let (tx, _entre_mes_gestes, _) =
            rebaser(projet, file, &mut self.realises, (revenu, &self.morts));
        let restent: HashSet<&String> = self.en_attente.iter().map(|(id, ..)| id).collect();
        self.realises.retain(|id, _| restent.contains(id));
        tx
    }

    /// La salle répond ([`Store::relier_a_la_salle`]).
    pub fn relie(&self) -> bool {
        self.relie
    }

    /// Combien de mes gestes attendent leur numéro.
    pub fn en_attente(&self) -> usize {
        self.en_attente.len()
    }
}

impl Store {
    /// **Partage ce canevas** sous cette marque : la base part la première, puis chaque geste.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn partager_ce_canevas(&mut self, marque: &str) -> bool {
        if !self.participer(marque) {
            return false;
        }
        self.nommer_selon_le_lieu(&HashSet::new());
        self.refermer_pour_une_salle_neuve();
        let mut p = Participation::nouvelle(marque, true, 0);
        let id = p.nouvel_id();
        p.en_attente
            .push_back((id.clone(), Main::Humain, None, GestePartage::default()));
        p.sortants.push(Sortant {
            id,
            main: Main::Humain,
            // Sans les tableaux des rideaux personnels (PARTAGE-3, 🐞 137).
            envoi: Envoi::Base(Box::new(super::journal::reste_ici::projet_pour_la_salle(
                &self.project,
            ))),
        });
        self.entrer(p);
        true
    }

    /// **Rejoint un canevas** dont la base vient d'être chargée (`load_project`), arrivée au numéro
    /// `n` de la salle ; les gestes suivants viendront.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn rejoindre(&mut self, marque: &str, ecrivain: bool, n: u64) -> bool {
        super::journal::reste_ici::sans_les_noms_d_ici_d_un_autre(&mut self.project);
        self.rentrer(marque, ecrivain, n)
    }

    /// La même, pour un document à moi qui revient dans sa salle : les noms d'ici qu'il porte sont les miens.
    pub(super) fn rentrer(&mut self, marque: &str, ecrivain: bool, n: u64) -> bool {
        let entre = self.participer(marque);
        if entre {
            self.entrer(Participation::nouvelle(marque, ecrivain, n));
        }
        entre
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

    /// **Quitte le partage** : le canevas redevient à soi seul, sa pile repart de rien. Il garde sa marque : ce qui y naît
    /// maintenant reviendra peut-être dans la salle (🐞 282).
    pub fn quitter_le_partage(&mut self) {
        if self.partage.take().is_some() {
            self.journal.partager(false);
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
            appareil,
            ..
        } = self
        else {
            return;
        };
        let mut refuses = 0;
        let faits = journal.nommer_ce_qui_part(project);
        let ici = tableaux_d_ici(project, None);
        for (place, geste, main, etiquette) in faits {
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
            if let Some(nom) = p.envoyer(main, geste, (&ici, (appareil, proprietaire.as_deref()))) {
                journal.nommer_dans_la_salle(place, nom);
            }
        }
        if refuses > 0 {
            p.defaits_au_lecteur += refuses;
            self.settle_navigation();
            self.bump_version();
        }
    }

    /// **Une lettre qui ouvre un rideau attend de partir** : elle ne part qu'une fois l'ouverture sur le disque. Partie avant,
    /// et le courant coupé, la salle montrerait ouvert ce que mon fichier dit fermé.
    pub fn une_ouverture_part(&self) -> bool {
        self.partage.as_ref().is_some_and(|p| {
            p.sortants.iter().any(|s| match &s.envoi {
                Envoi::Geste(g) => super::rideau_ouvert::ouverts_dits(g, true).next().is_some(),
                Envoi::Base(_) | Envoi::Ecrit { .. } => false,
            })
        })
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

    /// **La salle refuse que j'écrive** (🐞 83, fiche 337) : « ce code ne fait que lire ». Elle ne
    /// nomme pas la lettre, mais ce refus vaut pour toutes : aucune de celles qui attendent ne
    /// sera numérotée. Ce Glucose devient lecteur — ses gestes en attente se défont ici, et se
    /// disent comme ceux d'un lecteur ; les suivants se défont aussitôt (LECTEUR-1).
    ///
    /// Ce qu'elle a numéroté avant de refuser est arrivé avant : cela s'applique d'abord, et n'attend plus.
    pub fn la_salle_refuse_d_ecrire(&mut self) {
        self.appliquer_les_arrivees();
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
        // Elles se défont ici : aucune ne doit plus partir.
        p.sortants.clear();
        // Une porte rendue tout à l'heure est l'une de ces lettres : le rideau la garde.
        let portes = portes::portes_de(project);
        let mut defait = Transaction::default();
        let mut ouverts = Vec::new();
        for (id, _, g, _) in std::mem::take(&mut p.en_attente).iter().rev() {
            let Some(g) = g else { continue };
            // Une ouverture ne se défait pas, elle se referme : ce que le rideau contenait était là avant elle.
            let neufs: Vec<String> = ouverts_dits(g, true).map(str::to_string).collect();
            if !neufs.is_empty() {
                ouverts.extend(neufs);
                p.realises.remove(id);
                continue;
            }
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
        self.refermer(&ouverts);
        self.reposer_mes_portes(portes);
    }

    /// **Ce qu'il reste à dire des lettres que la salle a sautées** (🐞 83) : combien sont
    /// reparties, combien sont perdues, depuis la dernière fois.
    pub fn prendre_les_sautees(&mut self) -> (usize, usize) {
        (self.partage.as_mut()).map_or((0, 0), |p| std::mem::take(&mut p.sautees_a_dire))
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

#[cfg(test)]
#[path = "participation_retour_tests.rs"]
mod retour_tests;

#[cfg(test)]
#[path = "participation_secret_singe_tests.rs"]
mod secret_singe;

#[cfg(test)]
#[path = "participation_partager_tests.rs"]
mod partager_tests;

#[cfg(test)]
#[path = "participation_rideau_scenes_tests.rs"]
mod rideau_scenes;

#[cfg(test)]
#[path = "participation_rideau_fuite_tests.rs"]
mod rideau_fuite;

#[cfg(test)]
#[path = "participation_rideau_singe_tests.rs"]
mod rideau_singe;

#[cfg(test)]
#[path = "participation_rideau_emporte_tests.rs"]
mod rideau_emporte;

#[cfg(test)]
#[path = "participation_rideau_que_des_noeuds_tests.rs"]
mod rideau_que_des_noeuds;

#[cfg(test)]
#[path = "participation_rideau_appareil_tests.rs"]
mod rideau_appareil;

#[cfg(test)]
#[path = "participation_rideau_attaque_tests.rs"]
mod rideau_attaque;

#[cfg(test)]
#[path = "participation_rideau_retour_tests.rs"]
mod rideau_retour;

#[cfg(test)]
#[path = "participation_rideau_trous_tests.rs"]
mod rideau_trous;

#[cfg(test)]
#[path = "participation_rideau_attente_tests.rs"]
mod rideau_attente;
