//! **Quoi de neuf** (MCP-NEUF, fiche 144 : *« ce qui
//! a changé depuis ma dernière lecture, qui l'a fait (toi, ton autre appareil, une IA), où et
//! quand »*). La Time Machine rend des gestes ; une IA qui revient veut des **nœuds** : chacun une
//! fois, posé, changé ou retiré, par qui, quand, où, et sa première phrase — de quoi choisir ce
//! qu'elle relit, sans relire le tableau (ses jetons, sa priorité du 24/11).
//!
//! Depuis quand : le rang qu'elle donne (`depuis`, le `jusqu_a` de sa lecture d'avant) ; sans lui,
//! **depuis son dernier geste** — ce que les autres ont fait depuis qu'elle a agi ; une IA qui n'a
//! jamais agi lit les derniers gestes, comme l'histoire.

use super::decrit::internet_en_json;
use super::temps::{auteur_en_mots, relire, DERNIERS};
use super::Args;
use crate::agents::json::Json;
use crate::agents::lecture::premiere_phrase;
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::{Auteur, Note, Ouvert};
use glucose_core::store::agents::Decrit;
use glucose_core::store::journal::Effet;
use glucose_core::store::mettre_en_ordre::RANGEMENT_DEFAIT;
use std::collections::HashMap;
use tri::Tri;

mod tri;

/// Un nœud que les gestes lus ont touché.
pub(crate) struct Neuf {
    pub board: String,
    pub id: String,
    sorte: &'static str,
    /// Il existait avant le premier de ces gestes ; il existe après le dernier.
    pub avant: bool,
    pub apres: bool,
    /// Les mains qui l'ont touché, en mots (« agent claude-code », le nom d'un appareil).
    pub par: Vec<String>,
    dernier: usize,
    /// Son texte avant le premier de ces gestes, et après le dernier.
    textes: [Option<String>; 2],
}

impl Neuf {
    /// Ce qui lui est arrivé, en un mot.
    fn fait(&self) -> &'static str {
        match (self.avant, self.apres) {
            (false, _) => "pose",
            (true, false) => "retire",
            // 🐞 49 : déplacé, agrandi, rangé, mais pas une lettre écrite.
            (true, true) if self.textes[0] == self.textes[1] => "retouche",
            (true, true) => "change",
        }
    }
}

/// **Ce qui a changé** depuis un rang : les nœuds, les plus récents d'abord, et le reste en mots.
pub(crate) struct Nouvelles {
    pub(crate) histoire: std::sync::Arc<Ouvert>,
    pub depuis: usize,
    /// L'instant du dernier geste de la main qui demande, quand c'est de lui qu'on part.
    pub mon_dernier_geste: Option<i64>,
    pub neufs: Vec<Neuf>,
    autres: Vec<(String, usize)>,
}

impl GlucoseApp {
    /// **Ce qui a changé** depuis le rang `depuis` (ou le dernier geste de cet agent) : les nœuds,
    /// les plus récents d'abord, puis le reste en mots, et `jusqu_a`, d'où repartir la fois suivante.
    pub(super) fn agent_quoi_de_neuf(&mut self, a: &Args<'_>) -> Result<Json, String> {
        let depuis = match a.nombre("depuis") {
            Some(n) if n >= 0.0 && n.fract() == 0.0 => Some(n as usize),
            Some(n) => return Err(format!("« {n} » n'est pas le rang d'un geste")),
            None => None,
        };
        let tri = Tri::demande(a, &self.store.journal.main)?;
        let Nouvelles {
            histoire: o,
            depuis,
            mut neufs,
            mut autres,
            ..
        } = self.ce_qui_est_neuf(depuis)?;
        if tri.choisit() {
            self.trier(&tri, &mut neufs);
            autres.clear();
        }
        let (neufs, retouches) = rangements(&o, neufs);
        let noeuds = self.neufs_en_json(&o, neufs);
        let autres = (autres.into_iter())
            .map(|(m, fois)| {
                Json::texte(if fois > 1 {
                    format!("{m} (×{fois})")
                } else {
                    m
                })
            })
            .collect();
        let mut champs = vec![
            ("depuis", Json::Nombre(depuis as f64)),
            ("jusqu_a", Json::Nombre(o.gestes.len() as f64)),
            ("noeuds", Json::Liste(noeuds)),
            ("autres", Json::Liste(autres)),
        ];
        if !retouches.is_empty() {
            champs.push(("retouches", Json::Liste(retouches)));
        }
        // Sur quoi il se concentre (REGARD-1, fiche 177), seulement s'il a choisi quelque chose.
        let regards = self.regards_en_json();
        if !regards.is_empty() {
            champs.push(("regards", Json::Liste(regards)));
        }
        Ok(Json::objet(champs))
    }

    /// **Ce qui a changé depuis ce rang** — sans lui, depuis le dernier geste de la main qui
    /// demande : une IA pendant son appel, sa main à lui hors de tout appel (fiche 203). La même
    /// lecture pour les deux voies.
    pub(crate) fn ce_qui_est_neuf(&mut self, depuis: Option<usize>) -> Result<Nouvelles, String> {
        let o = self
            .lire_l_histoire()
            .ok_or("ce document n'a pas encore d'histoire : aucun geste n'y a été fait")?;
        let chemin = (self.disque.ecriture.as_ref())
            .map(|e| e.chemin.clone())
            .ok_or("ce document n'a pas de fichier")?;
        let mut fichier = std::fs::File::open(&chemin).map_err(|e| e.to_string())?;
        let mien = depuis
            .is_none()
            .then(|| self.mon_dernier_geste(&o))
            .flatten();
        let depuis = match (depuis, mien) {
            (Some(n), _) => n.min(o.gestes.len()),
            (None, Some(k)) => k + 1,
            (None, None) => o.gestes.len().saturating_sub(DERNIERS),
        };
        let (mut neufs, mut autres) = (Vec::<Neuf>::new(), Vec::<(String, usize)>::new());
        for rang in depuis..o.gestes.len() {
            let repere = o.gestes[rang];
            let Some(geste) = relire(&mut fichier, repere) else {
                continue;
            };
            let qui = auteur_en_mots(&o, repere.auteur);
            for effet in geste.transaction.effets() {
                match effet {
                    Effet::Noeud(t) => match neufs.iter_mut().find(|n| n.id == t.id) {
                        Some(n) => {
                            n.apres = t.apres;
                            n.dernier = rang;
                            n.textes[1] = t.textes[1].clone();
                            if !n.par.contains(&qui) {
                                n.par.push(qui.clone());
                            }
                        }
                        None => neufs.push(Neuf {
                            board: t.board,
                            id: t.id,
                            sorte: t.sorte,
                            avant: t.avant,
                            apres: t.apres,
                            par: vec![qui.clone()],
                            dernier: rang,
                            textes: t.textes,
                        }),
                    },
                    Effet::Autre(mots) => match autres.iter_mut().find(|(m, _)| *m == mots) {
                        Some((_, fois)) => *fois += 1,
                        None => autres.push((mots, 1)),
                    },
                }
            }
        }
        // Venu et reparti entre deux lectures : rien n'a changé pour qui revient.
        neufs.retain(|n| n.avant || n.apres);
        neufs.sort_by_key(|n| std::cmp::Reverse(n.dernier));
        Ok(Nouvelles {
            mon_dernier_geste: mien.map(|k| o.gestes[k].instant),
            histoire: o,
            depuis,
            neufs,
            autres,
        })
    }

    /// Le rang du dernier geste de cette main, s'il y en a un.
    ///
    /// Sa main à lui signe d'un identifiant tiré **à chaque lancement**, que le fichier ne déclare
    /// pas (MAIN-1) — les IA et les participants, si : ses gestes sont ceux d'un auteur non
    /// déclaré, d'un lancement à l'autre.
    fn mon_dernier_geste(&self, o: &Ouvert) -> Option<usize> {
        let moi = Auteur::d_une_main(&self.store.journal.main).map(|a| a.id);
        let est_moi = |auteur: u64| match moi {
            Some(id) => auteur == id,
            None => !o.auteurs.contains_key(&auteur),
        };
        // Un déplacement qui s'est retiré n'est pas un geste de l'IA : partir de lui lui cacherait qui l'a croisé (🐞 382).
        let retire = |rang: usize| {
            let ici = |n: &&Note| n.geste as usize == rang && n.texte == RANGEMENT_DEFAIT;
            moi.is_some() && o.notes.iter().any(|n| ici(&n))
        };
        (0..o.gestes.len())
            .rev()
            .find(|k| est_moi(o.gestes[*k].auteur) && !retire(*k))
    }

    /// Chaque nœud en JSON : ce qui lui est arrivé, par qui, quand, et — s'il est encore là — sa
    /// membrane et sa première phrase, lues sur son tableau tel qu'il est.
    fn neufs_en_json(&self, o: &Ouvert, neufs: Vec<Neuf>) -> Vec<Json> {
        let mut tableaux: HashMap<String, Vec<Decrit>> = HashMap::new();
        let mut rendus = Vec::with_capacity(neufs.len());
        let moi = Auteur::d_une_main(&self.store.journal.main);
        for n in neufs {
            let fait = n.fait();
            let quand = quand(o, n.dernier);
            let mut champs = vec![
                ("id".to_string(), Json::texte(n.id.clone())),
                ("sorte".to_string(), Json::texte(n.sorte)),
                ("fait".to_string(), Json::texte(fait)),
                (
                    "par".to_string(),
                    Json::Liste(n.par.into_iter().map(Json::texte).collect()),
                ),
                ("quand".to_string(), Json::texte(quand)),
                ("tableau".to_string(), Json::texte(n.board.clone())),
            ];
            let decrits = (tableaux.entry(n.board.clone())).or_insert_with(|| {
                (self.store.decrire_pour_un_agent(&n.board)).unwrap_or_default()
            });
            if let Some(d) = decrits.iter().find(|d| d.id == n.id).filter(|_| n.apres) {
                if let Some(m) = &d.membrane {
                    champs.push(("membrane".to_string(), Json::texte(m.clone())));
                }
                if let Some(p) = d.texte.as_deref().and_then(premiere_phrase) {
                    champs.push(("debut".to_string(), Json::texte(p)));
                }
            }
            if let ([Some(avant), Some(apres)], true) = (&n.textes, n.avant && n.apres) {
                if avant != apres {
                    champs.push(("changements".to_string(), changements(avant, apres, RELIRE)));
                }
            }
            let ecrits = self.store.journal.provenances.get(&n.board);
            let p = ecrits.and_then(|e| e.get(&n.id));
            internet_en_json(
                p.is_some_and(|p| p.ecrit_d_internet(moi.as_ref())),
                &mut champs,
            );
            rendus.push(Json::Objet(champs));
        }
        rendus
    }
}

/// L'instant de ce geste, à l'heure d'ici.
fn quand(o: &Ouvert, rang: usize) -> String {
    crate::plateforme::heure::heure_locale(o.gestes[rang].instant)
        .map_or_else(String::new, |h| h.to_string())
}

/// **Un rangement se dit en une ligne** : les nœuds que les mêmes mains ont seulement retouchés sur un tableau, dès qu'il y en a
/// deux. Une IA range cent nœuds d'un geste ; cent nœuds dits un par un coûtaient à la suivante dix mille jetons, sans un mot à
/// lire. Rend ce qui se dit nœud par nœud, puis ces lignes.
fn rangements(o: &Ouvert, neufs: Vec<Neuf>) -> (Vec<Neuf>, Vec<Json>) {
    let meme = |a: &Neuf, b: &Neuf| a.board == b.board && a.par == b.par;
    let (touches, mut seuls): (Vec<Neuf>, Vec<Neuf>) =
        neufs.into_iter().partition(|n| n.fait() == "retouche");
    let mut groupes: Vec<Vec<Neuf>> = Vec::new();
    for n in touches {
        match groupes.iter_mut().find(|g| meme(&g[0], &n)) {
            Some(g) => g.push(n),
            None => groupes.push(vec![n]),
        }
    }
    let (plusieurs, un): (Vec<_>, Vec<_>) = groupes.into_iter().partition(|g| g.len() > 1);
    seuls.extend(un.into_iter().flatten());
    seuls.sort_by_key(|n| std::cmp::Reverse(n.dernier));
    let en_ligne = |g: Vec<Neuf>| {
        // Le plus récent d'abord : c'est lui qui date la ligne.
        let premier = &g[0];
        let par = premier.par.iter().cloned().map(Json::texte).collect();
        Json::objet([
            ("combien", Json::Nombre(g.len() as f64)),
            ("par", Json::Liste(par)),
            ("quand", Json::texte(quand(o, premier.dernier))),
            ("tableau", Json::texte(premier.board.clone())),
            (
                "ids",
                Json::Liste(g.iter().map(|n| Json::texte(n.id.clone())).collect()),
            ),
        ])
    };
    (seuls, plusieurs.into_iter().map(en_ligne).collect())
}

/// Un texte d'aujourd'hui, trop récrit pour dire ses lignes.
const RELIRE: &str = "récrit : relis-le entier (glucose_lire, ids)";

/// **Ce qui a changé dans son texte** (MCP-CHANGE, fiche 180) :
/// chaque changement à sa ligne, ce qu'elle disait et ce qu'elle dit — sa réponse sous une
/// question se lit seule. Plus long que le texte, il se relit entier : `recrit` dit comment.
pub(super) fn changements(avant: &str, apres: &str, recrit: &str) -> Json {
    let Some(changes) = crate::agents::difference::changements(avant, apres) else {
        return Json::texte(recrit);
    };
    let en_json = |c: crate::agents::difference::Changement| {
        let mut champs = vec![("ligne".to_string(), Json::Nombre(c.ligne as f64))];
        champs.extend(c.avant.map(|t| ("avant".to_string(), Json::texte(t))));
        champs.extend(c.apres.map(|t| ("apres".to_string(), Json::texte(t))));
        Json::Objet(champs)
    };
    Json::Liste(changes.into_iter().map(en_json).collect())
}
